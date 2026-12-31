//! Signing in, and everything that could go wrong with it.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::{site, site_with};
use serde_json::{Value, json};

#[tokio::test]
async fn requests_need_a_session_and_our_header() {
    let s = site().await;
    let p = s.nobody();
    for path in ["/me", "/rooms", "/docs", "/actions", "/live", "/search?q=x", "/usage"] {
        assert_eq!(p.call("GET", path, Value::Null).await.0, 401, "{path}");
    }
    let a = s.company("Alpha").await;
    // Another website can send the cookie, but not our header.
    let r = a.http.post(format!("{}/api/logout", s.url)).header("cookie", &a.cookie).send().await.unwrap();
    assert_eq!(r.status(), 403);
    a.get("/me").await;
    let r = a.http.get(format!("{}/api/setup", s.url)).send().await.unwrap();
    assert!(r.headers()["content-security-policy"].to_str().unwrap().contains("script-src 'self'"));
    assert_eq!(r.headers()["cache-control"], "no-store");
}

#[tokio::test]
async fn passwords_and_sessions() {
    let s = site().await;
    let a = s.company("Alpha").await;
    let p = s.nobody();
    let email = "owner@alpha.example";
    let (wrong, m1) = p.call("POST", "/login", json!({"email":email,"password":"not this one"})).await;
    let (none, m2) = p.call("POST", "/login", json!({"email":"no@one.example","password":"not this one"})).await;
    assert_eq!((wrong, none), (401, 401));
    assert_eq!(m1, m2, "the answer must not show who has an account");
    p.ok("POST", "/login", json!({"email":" Owner@Alpha.example ","password":"a long password"})).await;
    let new = |c: &str| json!({"current":c,"new":"another long one"});
    assert_eq!(a.call("POST", "/me/password", new("wrong wrong")).await.0, 422);
    a.ok("POST", "/me/password", new("a long password")).await;
    assert_eq!(p.call("POST", "/login", json!({"email":email,"password":"a long password"})).await.0, 401);
    a.ok("POST", "/logout", json!({})).await;
    assert_eq!(a.call("GET", "/me", Value::Null).await.0, 401, "the old cookie must stop working");
    let short = json!({"company":"C","name":"N","email":"c@c.example","password":"short"});
    assert_eq!(p.call("POST", "/signup", short).await.0, 422);
}

#[tokio::test]
async fn guessing_is_slowed_down() {
    let s = site().await;
    let p = s.nobody();
    let mut last = 0;
    for _ in 0..11 {
        last = p.call("POST", "/login", json!({"email":"x@y.example","password":"guess guess"})).await.0;
    }
    assert_eq!(last, 429);
}

#[tokio::test]
async fn links_work_once() {
    let s = site().await;
    let a = s.company("Alpha").await;
    let made = a.ok("POST", "/invites", json!({"email":"new@team.example","role":"member"})).await;
    let token = made["link"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
    let p = s.nobody();
    assert_eq!(p.ok("POST", "/invite/look", json!({"token":token})).await["company"], "Alpha");
    let accept = json!({"token":token,"name":"New","password":"a long password"});
    p.ok("POST", "/invite/accept", accept.clone()).await;
    assert_eq!(p.call("POST", "/invite/accept", accept).await.0, 422);

    let link = teamspace_server::auth::reset_link(&s.app, "owner@alpha.example").await.unwrap();
    let old = teamspace_server::auth::reset_link(&s.app, "new@team.example").await.unwrap();
    let _newer = teamspace_server::auth::reset_link(&s.app, "new@team.example").await.unwrap();
    let body = |l: &str| json!({"token":l.rsplit('/').next().unwrap(),"password":"brand new words"});
    assert_eq!(p.call("POST", "/reset", body(&old)).await.0, 422, "a newer link replaces the old one");
    // An invite token is not a reset token.
    p.ok("POST", "/reset", body(&link)).await;
    assert_eq!(p.call("POST", "/reset", body(&link)).await.0, 422);
    assert_eq!(a.call("GET", "/me", Value::Null).await.0, 401, "a reset signs out every device");
}

#[tokio::test]
async fn on_a_private_server_only_the_first_person_can_sign_up() {
    let s = site_with(|c| c.open_signup = false).await;
    let form = |n: u8| json!({"company":"C","name":"N","email":format!("p{n}@c.example"),"password":"a long password"});
    let p = s.nobody();
    let (a, b) = tokio::join!(p.call("POST", "/signup", form(1)), p.call("POST", "/signup", form(2)));
    let mut both = [a.0, b.0];
    both.sort_unstable();
    assert_eq!(both[0], 200);
    assert!(both[1] == 403 || both[1] == 422, "{both:?}");
    assert_eq!(p.call("POST", "/signup", form(3)).await.0, 403);
}

#[tokio::test]
async fn a_removed_owner_cannot_return_through_their_own_invite() {
    let s = site().await;
    let a = s.company("Alpha").await;
    let made = a.ok("POST", "/invites", json!({"email":"second@team.example","role":"owner"})).await;
    let token = |v: &Value| v["link"].as_str().unwrap().rsplit('/').next().unwrap().to_owned();
    let p = s.nobody();
    let r = p
        .http
        .post(format!("{}/api/invite/accept", s.url))
        .header("x-teamspace", "1")
        .json(&json!({"token":token(&made),"name":"Second","password":"a long password"}))
        .send()
        .await
        .unwrap();
    let cookie = r.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let b = common::Person { cookie, ..s.nobody() };
    let back = b.ok("POST", "/invites", json!({"email":"back@door.example","role":"owner"})).await;
    let mine = b.get("/me").await["person"]["id"].as_str().unwrap().to_owned();
    a.ok("DELETE", &format!("/people/{mine}"), json!({})).await;
    let again = json!({"token":token(&back),"name":"Back","password":"a long password"});
    assert_eq!(p.call("POST", "/invite/accept", again).await.0, 422);
    // Owners can see and end open invites.
    a.ok("POST", "/invites", json!({"email":"x@team.example","role":"member"})).await;
    assert_eq!(a.get("/invites").await[0]["email"], "x@team.example");
    a.ok("POST", "/invites/cancel", json!({"email":"x@team.example"})).await;
    assert_eq!(a.get("/invites").await, json!([]));
}

#[tokio::test]
async fn strangers_cannot_lock_someone_out_or_keep_the_server_busy() {
    let s = site_with(|c| c.trust_proxy = true).await;
    let _a = s.company("Alpha").await;
    let http = reqwest::Client::new();
    let from = async |ip: String, path: &str, body: Value| {
        let r = http
            .post(format!("{}/api{path}", s.url))
            .header("x-teamspace", "1")
            .header("x-forwarded-for", ip)
            .json(&body);
        r.send().await.unwrap().status().as_u16()
    };
    let email = "owner@alpha.example";
    // Many addresses in one IPv6 network count as one caller.
    let mut last = 0;
    for n in 0..11 {
        last = from(format!("2001:db8:1:2::{n:x}"), "/login", json!({"email":email,"password":"wrong wrong"})).await;
    }
    assert_eq!(last, 429);
    // The owner, from elsewhere, still gets in.
    assert_eq!(from("9.9.9.9".into(), "/login", json!({"email":email,"password":"a long password"})).await, 200);
    // A made-up link is refused before any slow work, and then slowed down.
    let start = std::time::Instant::now();
    let junk = json!({"token":"nope","password":"a long password"});
    let mut codes = vec![];
    for _ in 0..12 {
        codes.push(from("8.8.4.4".into(), "/reset", junk.clone()).await);
    }
    assert_eq!((codes[0], codes[11]), (422, 429));
    assert!(start.elapsed().as_millis() < 1500, "{:?}", start.elapsed());
    // A huge name is refused, not remembered.
    let huge = json!({"email":"a".repeat(900_000),"password":"a long password"});
    assert_eq!(from("7.7.7.7".into(), "/login", huge).await, 401);
}

#[tokio::test]
async fn signing_out_closes_open_screens_and_one_person_cannot_take_every_seat() {
    let s = site().await;
    let a = s.company("Alpha").await;
    let heard = a.watch().await;
    let mut open = vec![];
    for _ in 0..19 {
        open.push(a.watch().await);
    }
    let r = a.http.get(format!("{}/api/live", s.url)).header("cookie", &a.cookie).send().await.unwrap();
    assert_eq!(r.status(), 503);
    a.ok("POST", "/logout", json!({})).await;
    common::wait(async || heard.lock().unwrap().contains("[ended]").then_some(())).await;
}
