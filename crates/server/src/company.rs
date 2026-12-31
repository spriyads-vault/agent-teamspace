//! The company's work and choices: agreements, outreach, the goal, reviews,
//! roles, requests to join, devices and what agents may do.

use std::time::Duration;

use axum::{
    Json, Router,
    extract::{Path, Query},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use teamspace_connectors::gmail::{self, Mailbox};
use teamspace_core::{ActionKind, PersonId, Role, approval::Draft};
use teamspace_store::{
    Scope,
    accounts::{Device, Request},
    actions::NewAction,
    knowledge::Version,
    live::Event,
    notices::{NewNotice, Notice},
    rooms::Message,
    settings::Connection,
    work::{Record, Work},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use ts_rs::TS;
use uuid::Uuid;

use crate::{
    Shared,
    auth::{InviteMade, Me, clean_email, make_invite},
    error::{Answer, ApiError},
    models::{Secret, agent_name},
};

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/work", get(all_work).post(add_work))
        .route("/work/{id}", put(save_work).delete(delete_work))
        .route("/work/{id}/send", post(send_mail))
        .route("/docs/{id}/versions/{version}", get(version))
        .route("/people/{id}/role", put(set_role))
        .route("/people/{id}/room", post(direct_room))
        .route("/runs/{id}/pause", post(pause))
        .route("/runs/{id}/resume", post(resume))
        .route("/me/prefs", put(save_my_prefs))
        .route("/workspace/prefs", put(save_company_prefs))
        .route("/requests/{id}/approve", post(approve_request))
        .route("/requests/{id}", delete(decline_request))
        .route("/devices", get(devices))
        .route("/devices/{id}", delete(end_device))
        .route("/devices/others", delete(end_other_devices))
        .route("/export", get(export))
        .route("/notices", get(notices))
        .route("/notices/read", post(read_notices))
        .route("/mailbox", put(connect_mailbox).delete(disconnect_mailbox))
}

/// What the owner lets every agent do. Sending and paying always wait for a
/// person, so the only choices there are "ask" and "never".
#[must_use]
pub fn may_use(prefs: &Value, tool: &str) -> bool {
    let choice = match tool {
        "search" | "read_page" => "read",
        "create_page" | "edit_page" | "suggest_decision" => "write",
        "draft_email" | "draft_code_item" => "send",
        _ => return true,
    };
    prefs.pointer(&format!("/agents/{choice}")).and_then(Value::as_str) != Some("never")
}

/// The most an agent may cost in a month, in pounds.
#[must_use]
pub fn limit(prefs: &Value, agent: &str) -> Option<i64> {
    if prefs.get("stopLimit") == Some(&Value::Bool(false)) {
        return None;
    }
    limit_set(prefs, agent)
}

fn limit_set(prefs: &Value, agent: &str) -> Option<i64> {
    prefs.pointer(&format!("/limits/{agent}")).and_then(Value::as_i64).filter(|n| *n > 0)
}

/// Is there anything left to spend this month? Asked before the first request,
/// and again after each one.
///
/// # Errors
/// If the database fails.
pub async fn may_spend(s: &mut Scope, agent: &str) -> Result<bool, teamspace_store::Error> {
    let w = s.workspace().await?;
    if s.tokens_this_month().await? >= w.monthly_tokens {
        return Ok(false);
    }
    Ok(match limit(&w.prefs, agent) {
        Some(pounds) => s.cost_this_month(agent).await? < pounds * 100_000,
        None => true,
    })
}

/// Tells owners and admins once, when an agent passes 80% of its limit.
///
/// # Errors
/// If the database fails.
pub async fn warn_of_limit(s: &mut Scope, agent: &str, before: i64, after: i64) -> Result<(), teamspace_store::Error> {
    let prefs = s.workspace().await?.prefs;
    let Some(pounds) = limit_set(&prefs, agent) else { return Ok(()) };
    let line = pounds * 80_000;
    if prefs.get("warn") == Some(&Value::Bool(false)) || before >= line || after < line {
        return Ok(());
    }
    let title = format!("{} used 80% of its monthly limit", agent_name(agent));
    for p in s.people().await?.iter().filter(|p| !p.removed && p.role != "member") {
        let body = format!("The limit is £{pounds}. You can change it in Settings, Agents.");
        s.notify(p.id, &NewNotice { kind: "approval", title: &title, body: &body, link: "agents", about: None })
            .await?;
    }
    Ok(())
}

/// After an agent rewrites an agreement, its notes are answered and the
/// people who follow it see what happened.
///
/// # Errors
/// If the database fails.
pub async fn agreement_changed(
    s: &mut Scope,
    page: Uuid,
    version: i32,
    by: &str,
) -> Result<(), teamspace_store::Error> {
    for r in s.work().await? {
        if !matches!(&r.work, Work::Agreement { doc: Some(d), .. } if *d == page) {
            continue;
        }
        // Read again with a lock, so that nobody's new note is lost.
        let mut work = s.hold_work(r.id).await?.work;
        let Work::Agreement { checker, notes, changes, news, .. } = &mut work else { continue };
        *changes = match (notes.len(), checker.as_deref()) {
            (0, _) | (_, None) => format!("{by} wrote version {version}"),
            (n, Some(who)) => format!("{by} made the {} {who} asked for", count(n, "change")),
        };
        *news = format!("Version {version}, ready to send");
        notes.clear();
        s.save_work(r.id, &work).await?;
        s.tell(Event::Work).await?;
    }
    Ok(())
}

/// "change" for one, "three changes" for three.
fn count(n: usize, word: &str) -> String {
    const WORDS: [&str; 10] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    match (n, WORDS.get(n)) {
        (1, _) => word.to_owned(),
        (_, Some(w)) => format!("{w} {word}s"),
        _ => format!("{n} {word}s"),
    }
}

async fn done(mut s: Scope, e: Event) -> Answer<Value> {
    s.tell(e).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn all_work(me: Me) -> Answer<Vec<Record>> {
    Ok(Json(me.scope().await?.work().await?))
}

async fn add_work(me: Me, Json(w): Json<Work>) -> Answer<Record> {
    me.at_most("work", 120, Duration::from_secs(60))?;
    let mut s = me.scope().await?;
    let r = s.add_work(&w).await?;
    if let Work::Review { title, by, .. } = &r.work {
        for p in s.people().await?.iter().filter(|p| !p.removed && p.role != "member" && p.id != me.id.0) {
            let body = format!("From {}", agent_name(by));
            let n = NewNotice {
                kind: "review",
                title: &format!("{title} is ready to read"),
                body: &body,
                link: "review",
                about: None,
            };
            s.notify(p.id, &n).await?;
        }
    }
    s.tell(Event::Work).await?;
    s.commit().await?;
    Ok(Json(r))
}

#[derive(Deserialize)]
struct Seen {
    /// The `updated_at` of the copy that was changed.
    seen: Option<String>,
}

async fn save_work(me: Me, Path(id): Path<Uuid>, Query(q): Query<Seen>, Json(w): Json<Work>) -> Answer<Record> {
    let mut s = me.scope().await?;
    let now = s.hold_work(id).await?.updated_at.format(&Rfc3339).unwrap_or_default();
    // Saving an old copy would undo what someone else just did.
    if q.seen.is_some_and(|t| t != now) {
        return Err(ApiError(StatusCode::CONFLICT, "Someone changed this a moment ago. Please look again.".into()));
    }
    let r = s.save_work(id, &w).await?;
    s.tell(Event::Work).await?;
    s.commit().await?;
    Ok(Json(r))
}

async fn delete_work(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.delete_work(id).await?;
    done(s, Event::Work).await
}

/// Tells the people a message is for: those it calls by name, the other person
/// in a direct room, and everyone already in the thread. Each hears once.
///
/// # Errors
/// If the database fails.
pub async fn tell_people(me: &Me, s: &mut Scope, m: &Message, kind: &str) -> Result<(), ApiError> {
    let name = s.person_by_id(me.id.0).await?.name;
    let first = name.split(' ').next().unwrap_or(&name).to_owned();
    let mut told = Vec::new();
    let direct = kind == "direct";
    let link = format!("room/{}{}", m.room_id, m.parent_id.map(|p| format!("/{p}")).unwrap_or_default());
    let wishes = s.wishes(m.room_id).await?;
    let muted = |id: &Uuid| wishes.iter().any(|(p, w)| p == id && w == "mute");
    let news = |kind, title| NewNotice { kind, title, body: "", link: &link, about: Some(m.id) };
    let title = if direct { first.clone() } else { format!("{first} mentioned you") };
    let mut also = Vec::new();
    if direct {
        also = s.members(m.room_id).await?;
    } else if let Some(p) = m.parent_id {
        also = s.thread_people(p).await?;
    }
    for id in m.mentions.iter().filter(|id| !muted(id)) {
        told.push(*id);
        s.notify(*id, &news("mention", &title)).await?;
    }
    also.extend(wishes.iter().filter(|(_, w)| w == "all").map(|(p, _)| *p));
    let title = match m.parent_id {
        _ if direct => first,
        Some(_) => format!("{first} answered in a thread"),
        None => format!("{first} wrote"),
    };
    for id in also {
        if id != me.id.0 && !muted(&id) && !told.contains(&id) {
            told.push(id);
            s.notify(id, &news("message", &title)).await?;
        }
    }
    Ok(())
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct EditMessage {
    pub body: String,
}

pub async fn edit_message(me: Me, Path(id): Path<Uuid>, Json(f): Json<EditMessage>) -> Answer<Message> {
    let body = f.body.trim();
    if body.is_empty() || body.chars().count() > 20_000 {
        return Err(ApiError::bad("Please write a message, up to 20,000 characters."));
    }
    let mut s = me.scope().await?;
    let m = s.edit_message(id, body).await?;
    s.tell(Event::Message { room: m.room_id }).await?;
    s.commit().await?;
    Ok(Json(m))
}

pub async fn delete_message(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    let mut s = me.scope().await?;
    let room = s.delete_message(id).await?;
    done(s, Event::Message { room }).await
}

pub async fn remove_member(me: Me, Path((room, person)): Path<(Uuid, Uuid)>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.remove_member(room, person).await?;
    s.tell(Event::SignedOut { person }).await?;
    done(s, Event::Rooms).await
}

async fn notices(me: Me) -> Answer<Vec<Notice>> {
    Ok(Json(me.scope().await?.notices().await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ReadNotices {
    /// Empty means all of them.
    pub link: String,
}

async fn read_notices(me: Me, Json(f): Json<ReadNotices>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.read_notices(&f.link).await?;
    done(s, Event::Notices { person: me.id.0 }).await
}

/// A mailbox belongs to one person, so its name holds their id.
#[must_use]
pub fn mailbox_kind(me: PersonId) -> String {
    format!("gmail:{}", me.0)
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ConnectMailbox {
    pub address: String,
    /// The app password. Empty keeps the saved one.
    pub password: String,
}

/// Anyone can connect their own Gmail. The password is tried before it is saved.
async fn connect_mailbox(me: Me, Json(f): Json<ConnectMailbox>) -> Answer<Value> {
    me.at_most("mailbox", 10, Duration::from_secs(900))?;
    let address = clean_email(&f.address)?;
    let password: String = f.password.chars().filter(|c| !c.is_whitespace()).collect();
    if password.is_empty() {
        return Err(ApiError::bad("Please enter the app password."));
    }
    let mut mailbox = Mailbox::new(&address);
    if let Some((host, port)) = me.app.config.test_mail.clone() {
        (mailbox.imap_host, mailbox.imap_port, mailbox.plain) = (host, port, true);
    }
    gmail::read(&me.app.net, &mailbox, &password).await.map_err(|e| ApiError::bad(e.to_string()))?;
    let kind = mailbox_kind(me.id);
    // The same mailbox goes on from where it was, also with a new password.
    if let Ok(old) = me.scope().await?.connection(&kind).await
        && let Ok(old) = serde_json::from_value::<Mailbox>(old.settings)
        && old.user == mailbox.user
    {
        mailbox.seen = old.seen;
    }
    let text = serde_json::to_string(&Secret { key: password, hook: String::new() })
        .map_err(|e| ApiError::inside("secret", e))?;
    let secret = me.app.vault.seal(me.ws, &kind, &text).map_err(|e| ApiError::inside("vault", e))?;
    let settings = serde_json::to_value(&mailbox).map_err(|e| ApiError::inside("settings", e))?;
    let mut s = me.scope().await?;
    if s.workspace().await?.demo {
        return Err(ApiError::bad("This is a sample company. Create your own to connect real apps."));
    }
    s.save_connection(&Connection { kind, settings, secret }).await?;
    s.queue_mail().await?;
    done(s, Event::People).await
}

async fn disconnect_mailbox(me: Me) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.delete_connection(&mailbox_kind(me.id)).await?;
    s.end_mail().await?;
    done(s, Event::People).await
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SendReply {
    /// The words on the person's screen. They are what gets sent.
    pub body: String,
}

/// Answers an email. Pressing Send is the person's yes to these exact words.
async fn send_mail(me: Me, Path(id): Path<Uuid>, Json(f): Json<SendReply>) -> Answer<Value> {
    me.at_most("approve", 60, Duration::from_secs(60))?;
    let mut s = me.scope().await?;
    let mut mail = s.hold_work(id).await?.work;
    let Work::Mail { address, subject, sent: sent @ false, .. } = &mut mail else {
        return Err(ApiError::bad("This email was already answered."));
    };
    *sent = true;
    // A sample company never sends anything.
    if !s.workspace().await?.demo {
        let own = mailbox_kind(me.id);
        if !s.connections().await?.iter().any(|c| c.kind == "email" || c.kind == own) {
            return Err(ApiError::bad("Connect your email in Settings first. Nothing was sent."));
        }
        let title = if subject.starts_with("Re:") { subject.clone() } else { format!("Re: {subject}") };
        let new = NewAction {
            kind: ActionKind::Email,
            target: address,
            subject: &title,
            body: &f.body,
            run: None,
            read_outside: false,
        };
        let a = s.add_action(&new).await?;
        let seen = Draft {
            owner: PersonId(me.id.0),
            kind: ActionKind::Email,
            target: address.clone(),
            subject: title,
            body: f.body,
        };
        s.approve_action(a.id, &seen.fingerprint()).await?;
        s.note("agents", "approved an email").await?;
        s.tell(Event::Actions { person: me.id.0 }).await?;
    }
    s.save_work(id, &mail).await?;
    done(s, Event::Work).await
}

async fn version(me: Me, Path((id, version)): Path<(Uuid, i32)>) -> Answer<Version> {
    Ok(Json(me.scope().await?.doc_version(id, version).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewRole {
    pub role: Role,
}

async fn set_role(me: Me, Path(id): Path<Uuid>, Json(f): Json<NewRole>) -> Answer<Value> {
    me.must_be_admin()?;
    let mut s = me.scope().await?;
    let who = s.person_by_id(id).await?;
    // Only an owner can make an owner, or change one.
    if (f.role == Role::Owner || who.role == "owner") && me.role != Role::Owner {
        return Err(ApiError::owners_only());
    }
    s.set_role(id, f.role).await?;
    s.note("people", &format!("changed {} from {} to {}", who.name, who.role, f.role.as_str())).await?;
    done(s, Event::People).await
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Direct {
    pub room: Uuid,
}

async fn direct_room(me: Me, Path(id): Path<Uuid>) -> Answer<Direct> {
    let mut s = me.scope().await?;
    let room = s.direct_room(id).await?;
    s.tell(Event::Rooms).await?;
    s.commit().await?;
    Ok(Json(Direct { room }))
}

async fn pause(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    set_paused(&me, id, true).await
}
async fn resume(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    set_paused(&me, id, false).await
}

async fn set_paused(me: &Me, id: Uuid, pause: bool) -> Answer<Value> {
    let mut s = me.scope().await?;
    let sample = s.workspace().await?.demo;
    s.pause_run(id, pause, sample).await?;
    let room = s.run(id).await?.room_id;
    done(s, Event::Run { room, run: id }).await
}

fn must_be_object(v: &Value) -> Result<(), ApiError> {
    if v.is_object() && v.to_string().len() < 8_000 { Ok(()) } else { Err(ApiError::bad("These settings do not fit.")) }
}

async fn save_my_prefs(me: Me, Json(v): Json<Value>) -> Answer<Value> {
    must_be_object(&v)?;
    let mut s = me.scope().await?;
    s.save_my_prefs(&v).await?;
    done(s, Event::Notices { person: me.id.0 }).await
}

async fn save_company_prefs(me: Me, Json(v): Json<Value>) -> Answer<Value> {
    me.must_be_admin()?;
    must_be_object(&v)?;
    if ["send", "pay"].iter().any(|k| v.pointer(&format!("/agents/{k}")).and_then(Value::as_str) == Some("always")) {
        return Err(ApiError::bad("Sending and paying always wait for a person's yes."));
    }
    let mut s = me.scope().await?;
    s.save_company_prefs(&v).await?;
    s.note("security", "changed what agents may do or spend").await?;
    done(s, Event::People).await
}

pub async fn requests(me: Me) -> Answer<Vec<Request>> {
    me.must_be_admin()?;
    Ok(Json(me.scope().await?.requests().await?))
}

async fn approve_request(me: Me, Path(id): Path<Uuid>) -> Answer<InviteMade> {
    me.must_be_admin()?;
    let mut s = me.scope().await?;
    let email = s.end_request(id).await?;
    let made = make_invite(&me, &email, Role::Member).await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(made))
}

async fn decline_request(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    me.must_be_admin()?;
    let mut s = me.scope().await?;
    s.end_request(id).await?;
    done(s, Event::People).await
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Devices {
    pub devices: Vec<Device>,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub password_changed: OffsetDateTime,
}

async fn devices(me: Me) -> Answer<Devices> {
    Ok(Json(Devices {
        devices: me.app.store.devices(me.id, &me.token).await?,
        password_changed: me.app.store.password_changed(me.id).await?,
    }))
}

async fn end_device(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    me.app.store.end_device(me.id, id).await?;
    done(me.scope().await?, Event::SignedOut { person: me.id.0 }).await
}

async fn end_other_devices(me: Me) -> Answer<Value> {
    me.app.store.end_other_sessions(me.id, Some(&me.token)).await?;
    done(me.scope().await?, Event::SignedOut { person: me.id.0 }).await
}

/// Everything this person can see, in one file.
async fn export(me: Me) -> Answer<Value> {
    me.must_be_admin()?;
    me.at_most("export", 5, Duration::from_secs(3600))?;
    let mut s = me.scope().await?;
    let rooms = s.rooms().await?;
    let mut said = Vec::new();
    for r in &rooms {
        let (mut messages, mut after) = (Vec::new(), 0);
        loop {
            let page = s.every_message(r.id, after).await?;
            let Some(last) = page.last() else { break };
            after = last.seq;
            messages.extend(page);
        }
        said.push(json!({"room": r, "messages": messages}));
    }
    let mut pages = Vec::new();
    for id in s.every_doc().await? {
        let d = s.doc(id).await?;
        let mut all = Vec::new();
        for v in d.first_version..=d.version {
            all.push(s.doc_version(d.id, v).await?);
        }
        pages.push(json!({"page": d, "versions": all}));
    }
    Ok(Json(json!({
        "company": s.workspace().await?.name,
        "people": s.people().await?,
        "rooms": said,
        "pages": pages,
        "decisions": s.every_decision().await?,
        "work": s.work().await?,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_keep_to_what_the_owner_chose() {
        let p = json!({"agents": {"send": "never", "read": "always"}, "limits": {"claude": 50, "grok": 0}});
        assert!(!may_use(&p, "draft_email"));
        assert!(may_use(&p, "search"));
        assert!(may_use(&p, "create_page"));
        assert!(may_use(&json!({}), "draft_email"));
        assert_eq!((limit(&p, "claude"), limit(&p, "grok"), limit(&p, "chatgpt")), (Some(50), None, None));
    }
}
