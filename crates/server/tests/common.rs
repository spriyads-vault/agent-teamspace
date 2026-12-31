#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing, clippy::panic)]
//! A real server on a real PostgreSQL, with stand-ins for Claude, GitHub and
//! the mail server. Set TEST_DATABASE_URL to a role that may create databases.

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{Json, Router, extract::State, http::StatusCode, response::IntoResponse, routing::post};
use futures_util::StreamExt;
use serde_json::{Value, json};
use sqlx::{Connection, PgConnection};
use teamspace_server::{App, Shared, config::Config, live, router, worker};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::Notify,
};
use uuid::Uuid;

pub struct Site {
    pub app: Shared,
    pub url: String,
    pub world: Arc<World>,
    pub db: String,
    pub wake: Arc<Notify>,
}

/// Stand-ins for the outside world, and what they received.
#[derive(Default)]
pub struct World {
    pub url: Mutex<String>,
    /// What the fake Claude says next, one list of events for each request.
    pub claude: Mutex<Vec<Vec<Value>>>,
    /// How long the fake Claude thinks, in milliseconds.
    pub slow: Mutex<u64>,
    pub asked: Mutex<Vec<Value>>,
    pub issues: Mutex<Vec<Value>>,
    pub issue_status: Mutex<u16>,
    pub mails: Mutex<Vec<String>>,
    pub mail_port: Mutex<u16>,
}

pub fn says(text: &str) -> Vec<Value> {
    vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":100}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":text}}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":20}}),
    ]
}
pub fn uses(tool: &str, input: Value) -> Vec<Value> {
    vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":100}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t1","name":tool,"input":{}}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":input.to_string()}}),
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":20}}),
    ]
}

async fn claude(State(w): State<Arc<World>>, Json(v): Json<Value>) -> impl IntoResponse {
    w.asked.lock().unwrap().push(v);
    let slow = *w.slow.lock().unwrap();
    tokio::time::sleep(Duration::from_millis(slow)).await;
    let next = {
        let mut c = w.claude.lock().unwrap();
        if c.is_empty() { says("Fine.") } else { c.remove(0) }
    };
    next.iter().map(|e| format!("event: x\ndata: {e}\n\n")).collect::<String>()
}
async fn issue(State(w): State<Arc<World>>, Json(v): Json<Value>) -> impl IntoResponse {
    w.issues.lock().unwrap().push(v);
    let s = *w.issue_status.lock().unwrap();
    (
        StatusCode::from_u16(if s == 0 { 201 } else { s }).unwrap(),
        Json(json!({"html_url":"https://github.com/a/b/issues/1"})),
    )
}

async fn mail(w: Arc<World>, listener: TcpListener) {
    while let Ok((sock, _)) = listener.accept().await {
        let w = w.clone();
        tokio::spawn(async move {
            let (r, mut out) = sock.into_split();
            let mut lines = BufReader::new(r).lines();
            out.write_all(b"220 test\r\n").await.unwrap();
            let (mut body, mut reading) = (String::new(), false);
            while let Ok(Some(l)) = lines.next_line().await {
                let say = if reading {
                    if l == "." {
                        reading = false;
                        w.mails.lock().unwrap().push(std::mem::take(&mut body));
                        "250 ok\r\n"
                    } else {
                        body.push_str(&l);
                        body.push('\n');
                        continue;
                    }
                } else if l == "DATA" {
                    reading = true;
                    "354 go\r\n"
                } else if l == "QUIT" {
                    break;
                } else {
                    "250 ok\r\n"
                };
                out.write_all(say.as_bytes()).await.unwrap();
            }
        });
    }
}

/// A stand-in for Gmail with some letters in the inbox. Returns its port.
pub async fn imap(user: &'static str, password: &'static str, letters: &[&str]) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let letters: Arc<Vec<String>> = Arc::new(letters.iter().map(|l| (*l).to_owned()).collect());
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            let letters = letters.clone();
            tokio::spawn(async move {
                let (r, mut out) = sock.into_split();
                let mut lines = BufReader::new(r).lines();
                out.write_all(b"* OK ready\r\n").await.unwrap();
                while let Ok(Some(l)) = lines.next_line().await {
                    let (tag, ask) = l.split_once(' ').unwrap();
                    let mut say = String::new();
                    if ask.starts_with("LOGIN") {
                        if !(ask.contains(user) && ask.contains(&format!("\"{password}\""))) {
                            out.write_all(format!("{tag} NO wrong\r\n").as_bytes()).await.unwrap();
                            continue;
                        }
                    } else if ask.starts_with("EXAMINE") {
                        say = format!("* {} EXISTS\r\n", letters.len());
                    } else if ask.starts_with("UID SEARCH") {
                        let all: Vec<String> = (1..=letters.len()).map(|n| n.to_string()).collect();
                        say = format!("* SEARCH {}\r\n", all.join(" "));
                    } else if ask.starts_with("UID FETCH") {
                        assert!(ask.contains("BODY.PEEK"), "reading must not mark mail as read");
                        for (n, t) in letters.iter().enumerate() {
                            let n = n + 1;
                            say.push_str(&format!("* {n} FETCH (UID {n} BODY[]<0> {{{}}}\r\n{t})\r\n", t.len()));
                        }
                    }
                    out.write_all(format!("{say}{tag} OK done\r\n").as_bytes()).await.unwrap();
                }
            });
        }
    });
    port
}

pub async fn site() -> Site {
    site_with(|_| ()).await
}

/// A site that can send email. The second value holds what was sent.
pub async fn mailing_site() -> (Site, Arc<World>) {
    let world = Arc::new(World::default());
    let smtp = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = smtp.local_addr().unwrap().port();
    tokio::spawn(mail(world.clone(), smtp));
    let server = teamspace_connectors::email::Server {
        host: "127.0.0.1".into(),
        port,
        user: String::new(),
        from: "teamspace@team.example".into(),
        plain: true,
    };
    (site_with(|c| c.mail = Some((server, String::new()))).await, world)
}

pub async fn site_with(change: impl FnOnce(&mut Config)) -> Site {
    let s = quiet_site(change).await;
    s.start_workers();
    s
}

/// A site where background work waits until the test starts it.
pub async fn quiet_site(change: impl FnOnce(&mut Config)) -> Site {
    let admin = std::env::var("TEST_DATABASE_URL").expect("set TEST_DATABASE_URL, as docs/development.md shows");
    let name = format!("teamspace_test_{}", Uuid::now_v7().simple());
    let mut c = PgConnection::connect(&admin).await.unwrap();
    sqlx::query(&format!("create database {name}")).execute(&mut c).await.unwrap();
    let db = format!("{}/{name}", admin.rsplit_once('/').unwrap().0);

    let world = Arc::new(World::default());
    let outside = TcpListener::bind("127.0.0.1:0").await.unwrap();
    *world.url.lock().unwrap() = format!("http://{}", outside.local_addr().unwrap());
    let r = Router::new()
        .route("/v1/messages", post(claude))
        .route("/repos/{a}/{b}/issues", post(issue))
        .route("/repos/{a}/{b}/issues/{n}/comments", post(issue))
        .with_state(world.clone());
    tokio::spawn(async move { axum::serve(outside, r).await });
    let smtp = TcpListener::bind("127.0.0.1:0").await.unwrap();
    *world.mail_port.lock().unwrap() = smtp.local_addr().unwrap().port();
    tokio::spawn(mail(world.clone(), smtp));

    let mut config = Config {
        database_url: db.clone(),
        secret_key: "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=".into(),
        url: "http://teamspace.test".into(),
        port: 0,
        web_dir: "nowhere".into(),
        open_signup: true,
        setup_code: None,
        allow_private_network: true,
        trust_proxy: false,
        max_screens: 100,
        workers: 2,
        db_connections: 8,
        mail: None,
        test_mail: None,
    };
    change(&mut config);
    let app = App::start(config).await.unwrap();
    let wake = Arc::new(Notify::new());
    tokio::spawn(live::listen(app.clone(), wake.clone()));
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let service = router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move { axum::serve(l, service).await });
    Site { app, url, world, db, wake }
}

/// One person's browser.
#[derive(Clone)]
pub struct Person {
    pub http: reqwest::Client,
    pub url: String,
    pub cookie: String,
}

impl Person {
    pub async fn log_in(mut self, email: &str, password: &str) -> Self {
        let body = json!({"email":email,"password":password});
        let r = self.http.post(format!("{}/api/login", self.url)).header("x-teamspace", "1").json(&body).send();
        let r = r.await.unwrap();
        assert_eq!(r.status(), 200);
        self.cookie = cookie_of(&r);
        self
    }
    pub async fn call(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let m = reqwest::Method::from_bytes(method.as_bytes()).unwrap();
        let mut r = self
            .http
            .request(m, format!("{}/api{path}", self.url))
            .header("x-teamspace", "1")
            .header("cookie", &self.cookie);
        if method != "GET" {
            r = r.json(&body);
        }
        let r = r.send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }
    pub async fn get(&self, path: &str) -> Value {
        let (s, v) = self.call("GET", path, Value::Null).await;
        assert_eq!(s, 200, "GET {path}: {v}");
        v
    }
    pub async fn ok(&self, method: &str, path: &str, body: Value) -> Value {
        let (s, v) = self.call(method, path, body).await;
        assert_eq!(s, 200, "{method} {path}: {v}");
        v
    }
    pub async fn ask_room(&self) -> String {
        let rooms = self.get("/rooms").await;
        rooms.as_array().unwrap().iter().find(|r| r["kind"] == "ask").unwrap()["id"].as_str().unwrap().into()
    }
    pub async fn room(&self, name: &str) -> String {
        let rooms = self.get("/rooms").await;
        rooms.as_array().unwrap().iter().find(|r| r["name"] == name).unwrap()["id"].as_str().unwrap().into()
    }
    pub async fn say(&self, room: &str, body: &str, agent: Option<&str>) {
        self.ok(
            "POST",
            &format!("/rooms/{room}/messages"),
            json!({"id":Uuid::now_v7(),"body":body,"agent":agent,"job":null}),
        )
        .await;
    }
    /// Asks and waits until the newest run ends.
    pub async fn ask(&self, room: &str, body: &str, agent: &str) -> Value {
        self.say(room, body, Some(agent)).await;
        wait(async || {
            let runs = self.get(&format!("/runs?room={room}")).await;
            let r = runs[0].clone();
            (r["question"] == body && r["finished_at"] != Value::Null).then_some(r)
        })
        .await
    }
    /// Opens the live stream and collects what arrives.
    pub async fn watch(&self) -> Arc<Mutex<String>> {
        let r = self.http.get(format!("{}/api/live", self.url)).header("cookie", &self.cookie).send().await.unwrap();
        assert_eq!(r.status(), 200);
        let heard = Arc::new(Mutex::new(String::new()));
        let h = heard.clone();
        tokio::spawn(async move {
            let mut s = r.bytes_stream();
            while let Some(Ok(b)) = s.next().await {
                h.lock().unwrap().push_str(&String::from_utf8_lossy(&b));
            }
            h.lock().unwrap().push_str("[ended]");
        });
        wait(async || heard.lock().unwrap().contains("hello").then_some(())).await;
        heard
    }
}

pub async fn wait<T>(mut look: impl AsyncFnMut() -> Option<T>) -> T {
    for _ in 0..1200 {
        if let Some(t) = look().await {
            return t;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("waited 30 seconds and it never happened");
}

fn cookie_of(r: &reqwest::Response) -> String {
    r.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().into()
}

impl Site {
    pub fn start_workers(&self) {
        worker::start(&self.app, &self.wake);
    }
    pub fn nobody(&self) -> Person {
        Person { http: reqwest::Client::new(), url: self.url.clone(), cookie: String::new() }
    }
    pub async fn company(&self, name: &str) -> Person {
        let mut p = self.nobody();
        let email = format!("owner@{}.example", name.to_lowercase());
        let body = json!({"company":name,"name":format!("{name} Owner"),"email":email,"password":"a long password"});
        let r = p
            .http
            .post(format!("{}/api/signup", self.url))
            .header("x-teamspace", "1")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        p.cookie = cookie_of(&r);
        p
    }
    pub async fn colleague(&self, owner: &Person, name: &str) -> Person {
        let email = format!("{}@team.example", name.to_lowercase().replace(' ', "."));
        let made = owner.ok("POST", "/invites", json!({"email":email,"role":"member"})).await;
        let token = made["link"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
        let mut p = self.nobody();
        let body = json!({"token":token,"name":name,"password":"a long password"});
        let r = p
            .http
            .post(format!("{}/api/invite/accept", self.url))
            .header("x-teamspace", "1")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        p.cookie = cookie_of(&r);
        p
    }
    pub async fn connect(&self, p: &Person, kind: &str) -> Value {
        let base = self.world.url.lock().unwrap().clone();
        p.ok(
            "PUT",
            &format!("/connections/{kind}"),
            json!({"key":"secret-key-123","model":"claude-opus-5-6","base":base}),
        )
        .await
    }
}
