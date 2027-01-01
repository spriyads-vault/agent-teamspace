//! Who may use which agent for what, the second yes, and the activity log.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod common;
use common::*;
use serde_json::{Value, json};

fn text(a: &Value) -> Value {
    json!({"target": a["target"], "subject": a["subject"], "body": a["body"]})
}
fn path(a: &Value, what: &str) -> String {
    format!("/actions/{}/{what}", a["id"].as_str().unwrap())
}
fn issue() -> Vec<Value> {
    uses("draft_code_item", json!({"where":"github","target":"a/b","title":"Fix it","body":"Private words"}))
}
/// Bo asks Claude for a GitHub issue, and gets a draft.
async fn drafted(s: &Site, bo: &Person) -> Value {
    *s.world.claude.lock().unwrap() = vec![issue(), says("Ready.")];
    let room = bo.ask_room().await;
    bo.ask(&room, "Report the bug", "claude").await;
    bo.get("/actions").await[0].clone()
}
fn tools(asked: &Value) -> Vec<String> {
    asked["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
}
fn lines(log: &Value) -> String {
    log.to_string()
}

#[tokio::test]
async fn the_strictest_rule_wins_for_each_agent_and_role() {
    let s = site().await;
    let a = s.company("Alpha").await;
    s.connect(&a, "anthropic").await;
    let bo = s.colleague(&a, "Bo").await;
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"agent:claude":{"write":"never"},"role:member":{"send":"never"}}}))
        .await;
    for p in [&a, &bo] {
        let room = p.ask_room().await;
        p.ask(&room, "hello", "claude").await;
    }
    let asked = s.world.asked.lock().unwrap().clone();
    let (owner, member) = (tools(&asked[0]), tools(&asked[1]));
    assert!(owner.contains(&"draft_email".into()) && !owner.contains(&"create_page".into()), "{owner:?}");
    assert!(member.contains(&"search".into()) && !member.contains(&"draft_email".into()), "{member:?}");
    assert!(!member.contains(&"create_page".into()), "{member:?}");
}

#[tokio::test]
async fn only_known_rules_are_saved_and_only_by_admins() {
    let s = site().await;
    let a = s.company("Alpha").await;
    let bo = s.colleague(&a, "Bo").await;
    let save = async |p: &Person, rules: Value| p.call("PUT", "/workspace/prefs", json!({"rules":rules})).await.0;
    assert_eq!(save(&bo, json!({})).await, 403);
    for bad in [
        json!({"role:owner":{"send":"never"}}),
        json!({"agent:claude":{"send":"always"}}),
        json!({"agent:claude":{"read":"admin"}}),
        json!({"agent:claude":{"pay":"never"}}),
        json!({"everyone":{"send":"never"}}),
        json!("never"),
    ] {
        assert_eq!(save(&a, bad.clone()).await, 422, "{bad}");
    }
    assert_eq!(save(&a, json!({"role:admin":{"send":"admin","write":"never"}})).await, 200);
}

#[tokio::test]
async fn a_member_needs_a_second_yes_for_the_same_words() {
    let s = site().await;
    let a = s.company("Alpha").await;
    s.connect(&a, "anthropic").await;
    s.connect(&a, "github").await;
    let (bo, cy) = (s.colleague(&a, "Bo").await, s.colleague(&a, "Cy").await);
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"send":"admin"}}})).await;
    let d = drafted(&s, &bo).await;
    assert_eq!(a.get("/actions").await, json!([]), "a draft is private until its owner asks");

    let asked = bo.ok("POST", &path(&d, "approve"), text(&d)).await;
    assert_eq!(asked["status"], "asked");
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    assert!(s.world.issues.lock().unwrap().is_empty(), "one yes is not enough");

    assert_eq!(cy.get("/actions").await, json!([]));
    assert_eq!(cy.call("POST", &path(&d, "approve"), text(&d)).await.0, 404);
    assert_eq!(a.get("/actions").await[0]["body"], "Private words");
    assert!(a.get("/notices").await.to_string().contains("needs your yes"));
    // An admin may say yes or no, but not change somebody else's words.
    let mut other = text(&d);
    other["body"] = "Other words".into();
    assert_eq!(a.call("POST", &path(&d, "approve"), other.clone()).await.0, 409);
    assert!(a.call("PUT", &format!("/actions/{}", d["id"].as_str().unwrap()), other).await.0 >= 400);
    assert!(a.call("POST", &path(&d, "check"), json!({})).await.0 >= 400);
    assert_eq!(bo.call("POST", &path(&d, "approve"), text(&d)).await.0, 409, "not your own second yes");

    a.ok("POST", &path(&d, "approve"), text(&d)).await;
    wait(async || (bo.get("/actions").await[0]["status"] == "sent").then_some(())).await;
    assert_eq!(s.world.issues.lock().unwrap().len(), 1);
    assert_eq!(a.get("/actions").await, json!([]), "and it is private again");
}

#[tokio::test]
async fn a_no_gives_the_draft_back_and_a_change_needs_a_new_yes() {
    let s = site().await;
    let a = s.company("Alpha").await;
    s.connect(&a, "anthropic").await;
    s.connect(&a, "github").await;
    let bo = s.colleague(&a, "Bo").await;
    a.ok("PUT", "/workspace/prefs", json!({"agents":{"send":"admin"}})).await;
    let d = drafted(&s, &bo).await;
    bo.ok("POST", &path(&d, "approve"), text(&d)).await;
    a.ok("POST", &path(&d, "reject"), json!({})).await;
    let back = bo.get("/actions").await[0].clone();
    assert_eq!(back["status"], "waiting");
    assert!(back["result"].as_str().unwrap().contains("said no"));
    assert_eq!(a.get("/actions").await, json!([]));

    // Asked again, then changed: what an admin may have seen no longer counts.
    bo.ok("POST", &path(&d, "approve"), text(&d)).await;
    let mut new = text(&d);
    new["body"] = "New words".into();
    bo.ok("PUT", &format!("/actions/{}", d["id"].as_str().unwrap()), new).await;
    assert_eq!(a.call("POST", &path(&d, "approve"), text(&d)).await.0, 404);
    assert!(s.world.issues.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_rule_made_after_the_yes_still_counts() {
    let s = quiet_site(|_| ()).await;
    let a = s.company("Alpha").await;
    s.connect(&a, "anthropic").await;
    s.connect(&a, "github").await;
    let bo = s.colleague(&a, "Bo").await;
    s.start_workers();
    let d = drafted(&s, &bo).await;
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"agent:claude":{"send":"never"}}})).await;
    assert_eq!(bo.call("POST", &path(&d, "approve"), text(&d)).await.0, 422);
    // What people write themselves is theirs to send.
    let own = json!({"kind":"github_issue","text":{"target":"a/b","subject":"Mine","body":"B"}});
    let own = bo.ok("POST", "/actions", own).await;
    bo.ok("POST", &path(&own, "approve"), text(&own)).await;
    wait(async || (s.world.issues.lock().unwrap().len() == 1).then_some(())).await;
}

#[tokio::test]
async fn the_log_shows_what_agents_did_and_what_was_blocked() {
    let s = site().await;
    let a = s.company("Alpha").await;
    s.connect(&a, "anthropic").await;
    let bo = s.colleague(&a, "Bo").await;
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"write":"never"}}})).await;
    *s.world.claude.lock().unwrap() = vec![
        uses("search", json!({"words":"secret merger"})),
        uses("create_page", json!({"title":"Hidden title","kind":"page","body":"x"})),
        says("Done."),
    ];
    let room = bo.ask_room().await;
    bo.ask(&room, "Look for it", "claude").await;
    let log = a.get("/activity").await;
    let found = |what: &str| log.as_array().unwrap().iter().find(|l| l["what"] == what).cloned();
    let (search, page) = (found("searched the company").unwrap(), found("tried to write a page").unwrap());
    assert_eq!((search["agent"].as_str(), search["outcome"].as_str()), (Some("claude"), Some("done")));
    assert_eq!(page["outcome"], "blocked");
    assert!(!page["person_id"].is_null(), "it says for whom");
    assert!(!lines(&log).contains("merger") && !lines(&log).contains("Hidden"), "never the private words");

    let only = a.get("/activity?outcome=blocked").await;
    assert_eq!(only.as_array().unwrap().len(), 1);
    let older = a.get(&format!("/activity?before={}", search["id"])).await;
    assert!(older.as_array().unwrap().iter().all(|l| l["id"].as_i64() < search["id"].as_i64()));
    assert_eq!(bo.call("GET", "/activity/export", Value::Null).await.0, 403);
    assert_eq!(a.call("GET", "/activity/export", Value::Null).await.0, 200);
    let newest = a.get("/activity").await[0].clone();
    assert_eq!(newest["what"], "downloaded the activity log");
}

#[tokio::test]
async fn a_yes_from_somebody_who_is_no_longer_admin_does_not_count() {
    let s = quiet_site(|_| ()).await;
    let a = s.company("Alpha").await;
    s.connect(&a, "github").await;
    let (bo, cy) = (s.colleague(&a, "Bo").await, s.colleague(&a, "Cy").await);
    let role = async |p: &Person, role: &str| {
        let id = p.get("/me").await["person"]["id"].as_str().unwrap().to_owned();
        a.ok("PUT", &format!("/people/{id}/role"), json!({"role":role})).await;
    };
    role(&cy, "admin").await;
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"send":"admin"}}})).await;
    let own = json!({"kind":"github_issue","text":{"target":"a/b","subject":"S","body":"B"}});
    let d = bo.ok("POST", "/actions", own).await;
    // As if an agent had written it. No worker runs yet.
    let id: uuid::Uuid = d["id"].as_str().unwrap().parse().unwrap();
    let pool = sqlx::PgPool::connect(&s.db).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    let me = bo.get("/me").await;
    for (name, v) in [("app.workspace", &me["workspace"]["id"]), ("app.person", &me["person"]["id"])] {
        let v = v.as_str().unwrap();
        sqlx::query("select set_config($1,$2,true)").bind(name).bind(v).execute(&mut *tx).await.unwrap();
    }
    sqlx::query("update actions set agent='claude' where id=$1").bind(id).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();

    bo.ok("POST", &path(&d, "approve"), text(&d)).await;
    cy.ok("POST", &path(&d, "approve"), text(&d)).await;
    role(&cy, "member").await;
    s.start_workers();
    let end = wait(async || {
        let now = bo.get("/actions").await[0].clone();
        (now["status"] == "failed").then_some(now)
    })
    .await;
    assert!(end["result"].as_str().unwrap().contains("not an admin"), "{end}");
    assert!(s.world.issues.lock().unwrap().is_empty());
    assert!(a.get("/activity?outcome=failed").await.to_string().contains("tried to send"));
}

#[tokio::test]
async fn the_log_cannot_be_rewritten() {
    let s = site().await;
    let a = s.company("Alpha").await;
    a.ok("PUT", "/workspace/prefs", json!({"agents":{"send":"never"}})).await;
    let before = a.get("/activity").await;
    assert!(!before.as_array().unwrap().is_empty());
    let me = a.get("/me").await;
    let id = |v: &Value| v["id"].as_str().unwrap().to_owned();
    let pool = sqlx::PgPool::connect(&s.db).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    for (name, v) in [("app.workspace", id(&me["workspace"])), ("app.person", id(&me["person"]))] {
        sqlx::query("select set_config($1,$2,true)").bind(name).bind(v).execute(&mut *tx).await.unwrap();
    }
    let seen: i64 = sqlx::query_scalar("select count(*) from activity").fetch_one(&mut *tx).await.unwrap();
    assert!(seen > 0, "the test can see the log");
    for q in ["update activity set what = 'nothing'", "delete from activity"] {
        assert_eq!(sqlx::query(q).execute(&mut *tx).await.unwrap().rows_affected(), 0, "{q}");
    }
}

#[tokio::test]
async fn a_prepared_reply_follows_the_rules_for_sending() {
    let letters = [
        "From: Jonas <jonas@halden.example>\r\nTo: bo@gmail.example\r\nSubject: Numbers\r\nMessage-ID: <1@h>\r\nDate: Wed, 30 Dec 2026 09:00:00 +0000\r\n\r\nCan you send them?",
    ];
    let port = imap("bo@gmail.example", "goodpassword", &letters).await;
    let s = site_with(|c| c.test_mail = Some(("127.0.0.1".into(), port))).await;
    let a = s.company("Alpha").await;
    let bo = s.colleague(&a, "Bo").await;
    s.connect(&a, "anthropic").await;
    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"send":"admin"}}})).await;
    let kept =
        json!({"needs":true,"why":"He asks","due":"","task":"Answer","base":"Hi Jonas.","short":"Hi.","warm":"Hello!"});
    s.world.claude.lock().unwrap().push(uses("read_email", kept));
    bo.ok("PUT", "/mailbox", json!({"address":"bo@gmail.example","password":"goodpassword"})).await;
    let mail = wait(async || bo.get("/work").await.as_array().filter(|w| !w.is_empty()).map(|w| w[0].clone())).await;
    let send = format!("/work/{}/send", mail["id"].as_str().unwrap());

    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"send":"never"}}})).await;
    assert_eq!(bo.call("POST", &send, json!({"body":"Hi Jonas, changed."})).await.0, 422);
    assert_eq!(bo.get("/work").await[0]["work"]["sent"], false, "nothing is lost");

    a.ok("PUT", "/workspace/prefs", json!({"rules":{"role:member":{"send":"admin"}}})).await;
    bo.ok("POST", &send, json!({"body":"Hi Jonas, changed."})).await;
    let asked = a.get("/actions").await[0].clone();
    assert_eq!((asked["status"].as_str(), asked["target"].as_str()), (Some("asked"), Some("jonas@halden.example")));
    // The inbox itself stays closed to everybody else.
    assert_eq!(a.get("/work").await, json!([]));
}
