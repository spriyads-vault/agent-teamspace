//! `teamspace-load <address> <people> <seconds>`
//!
//! Makes one company with that many people, opens one live screen for each,
//! posts messages and measures the time until every screen hears of them.
//! Use a test server only: it creates accounts.

use std::{
    collections::HashMap,
    error::Error,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::Semaphore,
    task::JoinSet,
};
use uuid::Uuid;

type Fail = Box<dyn Error + Send + Sync>;

/// When each message was posted, and how long each screen waited.
#[derive(Default)]
struct Score {
    posted: HashMap<String, Instant>,
    waits: Vec<Duration>,
}
type Shared = Arc<Mutex<Score>>;

struct Site {
    http: reqwest::Client,
    url: String,
    host: String,
}

impl Site {
    async fn send(&self, path: &str, cookie: &str, body: &Value) -> Result<(String, Value), Fail> {
        let r = self.http.post(format!("{}/api{path}", self.url)).header("x-teamspace", "1").header("cookie", cookie);
        // Each made-up person comes from a made-up address, so that the limits
        // for strangers do not stop the test. Needs TEAMSPACE_TRUST_PROXY=true.
        let from = Uuid::now_v7().as_u128() as u32;
        let from = std::net::Ipv4Addr::from(from).to_string();
        let r = r.header("x-forwarded-for", from).json(body).send().await?.error_for_status()?;
        let cookie = r.headers().get("set-cookie").and_then(|c| c.to_str().ok()).unwrap_or_default();
        let cookie = cookie.split(';').next().unwrap_or_default().to_owned();
        Ok((cookie, r.json().await?))
    }
}

/// Reads one live stream by hand, which costs far less memory than a full web
/// client for each screen.
async fn screen(host: String, cookie: String, score: Shared, ready: tokio::sync::mpsc::Sender<()>) -> Result<(), Fail> {
    let mut c = TcpStream::connect(&host).await?;
    c.write_all(format!("GET /api/live HTTP/1.1\r\nhost: {host}\r\ncookie: {cookie}\r\n\r\n").as_bytes()).await?;
    let mut buffer = [0u8; 2048];
    let mut started = false;
    loop {
        let n = c.read(&mut buffer).await?;
        if n == 0 {
            return Err("a screen was closed".into());
        }
        let heard = String::from_utf8_lossy(buffer.get(..n).unwrap_or_default()).into_owned();
        if !started {
            if !heard.starts_with("HTTP/1.1 200") {
                return Err(heard.lines().next().unwrap_or("no answer").to_owned().into());
            }
            started = true;
            ready.send(()).await?;
        }
        for part in heard.split("\"type\":\"message\",\"room\":\"").skip(1) {
            let room = part.get(..36).unwrap_or_default();
            let mut s = score.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(wait) = s.posted.get(room).map(Instant::elapsed) {
                s.waits.push(wait);
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Fail> {
    let mut words = std::env::args().skip(1);
    let url = words.next().ok_or("say the address, such as http://localhost:8080")?;
    let people: usize = words.next().and_then(|w| w.parse().ok()).unwrap_or(1000);
    let seconds: u64 = words.next().and_then(|w| w.parse().ok()).unwrap_or(20);
    let host = url.trim_start_matches("http://").trim_end_matches('/').to_owned();
    let site = Arc::new(Site { http: reqwest::Client::new(), url: url.trim_end_matches('/').to_owned(), host });

    let owner = format!("owner-{}@load.example", Uuid::now_v7());
    let form = json!({"company":"Load","name":"Owner","email":owner,"password":"a long password"});
    let (cookie, _) = site.send("/signup", "", &form).await?;

    // Twenty screens for each account, which is the most one person may open.
    let accounts = people.div_ceil(20);
    println!("creating {accounts} accounts");
    let mut cookies = vec![cookie.clone()];
    let mut making = JoinSet::new();
    let few = Arc::new(Semaphore::new(4));
    for n in 1..accounts {
        let form = json!({"company":format!("Load {n}"),"name":"Owner","email":format!("{n}-{owner}"),"password":"a long password"});
        let (site, few) = (site.clone(), few.clone());
        making.spawn(async move {
            let _turn = few.acquire().await?;
            Ok::<_, Fail>(site.send("/signup", "", &form).await?.0)
        });
    }
    while let Some(c) = making.join_next().await {
        cookies.push(c??);
    }

    let score = Shared::default();
    let (ready, mut opened) = tokio::sync::mpsc::channel(1000);
    let start = Instant::now();
    let mut screens = JoinSet::new();
    for n in 0..people {
        let cookie = cookies.get(n / 20).cloned().unwrap_or_default();
        screens.spawn(screen(site.host.clone(), cookie, score.clone(), ready.clone()));
        if n % 200 == 199 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    for _ in 0..people {
        tokio::select! {
            _ = opened.recv() => {}
            Some(end) = screens.join_next() => return Err(format!("a screen failed: {end:?}").into()),
        }
    }
    println!("{people} screens open in {:.1} s", start.elapsed().as_secs_f32());

    // One message in every company, again and again, until the time is over.
    let mut posts = 0usize;
    let mut post_times = Vec::new();
    let mut rooms = Vec::new();
    for c in &cookies {
        let all: Value =
            site.http.get(format!("{}/api/rooms", site.url)).header("cookie", c).send().await?.json().await?;
        let open = all.as_array().into_iter().flatten().find(|r| r.get("kind").and_then(Value::as_str) == Some("open"));
        rooms.push(open.and_then(|r| r.get("id")).and_then(Value::as_str).unwrap_or_default().to_owned());
    }
    let start = Instant::now();
    let mut beat = tokio::time::interval(Duration::from_millis(10));
    while start.elapsed().as_secs() < seconds {
        beat.tick().await;
        let at = posts % cookies.len();
        let (Some(room), Some(cookie)) = (rooms.get(at), cookies.get(at)) else { break };
        let body = json!({"id":Uuid::now_v7(),"body":"load test","agent":null,"job":null});
        let sent = Instant::now();
        score.lock().unwrap_or_else(PoisonError::into_inner).posted.insert(room.clone(), sent);
        site.send(&format!("/rooms/{room}/messages"), cookie, &body).await?;
        post_times.push(sent.elapsed());
        posts += 1;
    }
    tokio::time::sleep(Duration::from_secs(2)).await;

    let show = |name: &str, times: &mut Vec<Duration>| {
        times.sort_unstable();
        let at = |part: usize| times.get((times.len() * part / 100).min(times.len().saturating_sub(1)));
        let ms = |d: Option<&Duration>| d.map_or(0.0, |d| d.as_secs_f64() * 1000.0);
        println!("{name}: half {:.1} ms, 95% {:.1} ms, 99% {:.1} ms", ms(at(50)), ms(at(95)), ms(at(99)));
    };
    let mut waits = std::mem::take(&mut score.lock().unwrap_or_else(PoisonError::into_inner).waits);
    println!("{posts} messages posted, {} of {} deliveries arrived", waits.len(), posts * 20);
    println!("{} screens still open", screens.len());
    show("saving a message", &mut post_times);
    show("reaching a screen", &mut waits);
    Ok(())
}
