//! What the web app can ask for. Every handler that takes [`Me`] needs a
//! signed-in person, and reads through that person's scope.

use std::{collections::HashMap, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, Query},
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use teamspace_agents::prompts::Job;
use teamspace_connectors::{Target, email, email::is_address};
use teamspace_core::{ActionKind, PersonId, Role, approval::Draft};
use teamspace_store::{
    actions::{Action, NewAction},
    knowledge::{Decision, Doc, Hit, Item, Writer},
    live::Event,
    notices::NewNotice,
    rooms::{Message, Room},
    runs::{Run, Step, UsageRow},
    settings::{Activity, Connection, Lines, Mine, Person, Profile, Workspace},
};
use time::{UtcOffset, format_description::well_known::Rfc3339};
use ts_rs::TS;
use uuid::Uuid;

use crate::{
    Shared,
    auth::{self, Me, clean_name},
    company,
    desk::one_line,
    error::{Answer, ApiError},
    live,
    models::{self, AGENTS, Secret},
    rules::{self, Rule},
};

const MINUTE: Duration = Duration::from_secs(60);

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/setup", get(auth::setup))
        .route("/signup", post(auth::sign_up))
        .route("/signup/code", post(auth::send_code))
        .route("/signup/check", post(auth::check_code))
        .route("/requests", get(company::requests).post(auth::ask_to_join))
        .route("/login", post(auth::log_in))
        .route("/logout", post(auth::log_out))
        .route("/forgot", post(auth::forgot))
        .route("/reset", post(auth::reset))
        .route("/invite/look", post(auth::look_at_invite))
        .route("/invite/accept", post(auth::accept_invite))
        .route("/invites", get(auth::invites).post(auth::invite))
        .route("/invites/cancel", post(auth::cancel_invite))
        .route("/me", get(me).put(save_me))
        .route("/me/password", post(auth::change_password))
        .route("/people", get(people))
        .route("/people/{id}", axum::routing::delete(remove_person))
        .route("/rooms", get(rooms).post(create_room))
        .route("/rooms/{id}", put(save_room))
        .route("/rooms/{id}/members", get(members).post(add_member))
        .route("/rooms/{id}/messages", get(messages).post(post_message))
        .route("/rooms/{id}/notify", put(set_notify))
        .route("/messages/{id}/thread", get(thread))
        .route("/rooms/{id}/members/{person}", axum::routing::delete(company::remove_member))
        .route("/messages/{id}", put(company::edit_message).delete(company::delete_message))
        .route("/rooms/{id}/read", post(mark_read))
        .route("/runs", get(runs))
        .route("/runs/{id}", get(run))
        .route("/runs/{id}/stop", post(stop_run))
        .route("/actions", get(actions).post(create_action))
        .route("/actions/{id}", put(edit_action))
        .route("/actions/{id}/approve", post(approve))
        .route("/actions/{id}/reject", post(reject))
        .route("/actions/{id}/check", post(check))
        .route("/docs", get(docs).post(create_doc))
        .route("/docs/{id}", get(doc).put(save_doc))
        .route("/docs/{id}/share", post(share_doc))
        .route("/decisions", get(decisions).post(add_decision))
        .route("/decisions/{id}/save", post(save_decision))
        .route("/decisions/{id}", axum::routing::delete(delete_decision))
        .route("/items", get(items))
        .route("/search", get(search))
        .route("/workspace", put(save_workspace))
        .route("/connections", get(connections))
        .route("/connections/{kind}", put(connect).delete(disconnect))
        .route("/usage", get(usage))
        .route("/activity", get(activity))
        .route("/activity/export", get(activity_file))
        .route("/live", get(live::stream))
        .merge(company::routes())
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Start {
    pub person: Person,
    pub workspace: Workspace,
    /// Agents that have a model connected.
    pub agents: Vec<String>,
    /// Services that drafts can be sent through.
    pub senders: Vec<String>,
    /// Every connected service, without its settings.
    pub connected: Vec<String>,
    pub mine: Mine,
}

async fn me(me: Me) -> Answer<Start> {
    let mut s = me.scope().await?;
    // Once a minute is enough to show who is here.
    if me.at_most("seen", 1, MINUTE).is_ok() {
        me.app.store.seen(&mut s, &me.token).await?;
    }
    let own = company::mailbox_kind(me.id);
    let kinds: Vec<String> = s
        .connections()
        .await?
        .into_iter()
        .filter_map(|c| match c.kind.starts_with("gmail:") {
            true => (c.kind == own).then(|| "gmail".to_owned()),
            false => Some(c.kind),
        })
        .collect();
    let has = |k: &str| kinds.iter().any(|x| x == k);
    let start = Start {
        person: s.person_by_id(me.id.0).await?,
        workspace: s.workspace().await?,
        agents: AGENTS.iter().filter(|(_, k)| has(k)).map(|(a, _)| (*a).to_owned()).collect(),
        senders: ["email", "github", "gitlab"]
            .into_iter()
            .filter(|k| has(k) || (*k == "email" && has("gmail")))
            .map(str::to_owned)
            .collect(),
        mine: s.mine().await?,
        connected: kinds.clone(),
    };
    s.commit().await?;
    Ok(Json(start))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SaveMe {
    pub name: String,
    pub face: i16,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub writing: String,
}

async fn save_me(me: Me, Json(f): Json<SaveMe>) -> Answer<Value> {
    let mut s = me.scope().await?;
    if f.title.chars().count() > 80 || f.writing.chars().count() > 1000 {
        return Err(ApiError::bad("Please keep it shorter."));
    }
    s.save_me(&Profile {
        name: &clean_name(&f.name, "your name")?,
        face: auth::face(f.face),
        title: &one_line(&f.title),
        writing: f.writing.trim(),
    })
    .await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn people(me: Me) -> Answer<Vec<Person>> {
    Ok(Json(me.scope().await?.people().await?))
}

async fn remove_person(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    me.must_be_admin()?;
    let mut s = me.scope().await?;
    let who = s.person_by_id(id).await?;
    if who.role == "owner" && me.role != Role::Owner {
        return Err(ApiError::owners_only());
    }
    s.remove_person(id).await?;
    // Only that person can reach these, so they are cleared up as them.
    let mut theirs = me.app.store.scope(me.ws, PersonId(id)).await?;
    theirs.forget_person(&company::mailbox_kind(PersonId(id))).await?;
    theirs.commit().await?;
    s.note("people", &format!("removed {}", who.name)).await?;
    s.tell(Event::SignedOut { person: id }).await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn rooms(me: Me) -> Answer<Vec<Room>> {
    Ok(Json(me.scope().await?.rooms().await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewRoom {
    pub name: String,
    pub private: bool,
    pub people: Vec<Uuid>,
    #[serde(default)]
    pub agents: Vec<String>,
    /// People to take out, when a room changes. Anyone not named stays, so
    /// an old copy of the list cannot remove someone.
    #[serde(default)]
    pub remove: Vec<Uuid>,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Made {
    pub id: Uuid,
}

async fn create_room(me: Me, Json(f): Json<NewRoom>) -> Answer<Made> {
    me.at_most("room", 30, Duration::from_secs(3600))?;
    let name = clean_name(&f.name, "a room name")?;
    let mut s = me.scope().await?;
    let id = s.create_room(&name, f.private).await?;
    s.save_room(id, &name, &known_agents(f.agents)).await?;
    for p in f.people.iter().take(200) {
        s.add_member(id, *p).await?;
    }
    s.tell(Event::Rooms).await?;
    s.commit().await?;
    Ok(Json(Made { id }))
}

fn known_agents(mut names: Vec<String>) -> Vec<String> {
    names.retain(|n| AGENTS.iter().any(|(a, _)| a == n));
    names.truncate(AGENTS.len());
    names
}

async fn save_room(me: Me, Path(room): Path<Uuid>, Json(f): Json<NewRoom>) -> Answer<Value> {
    let name = clean_name(&f.name, "a room name")?;
    let mut s = me.scope().await?;
    s.save_room(room, &name, &known_agents(f.agents)).await?;
    let now = s.members(room).await?;
    for p in f.people.iter().filter(|p| !now.contains(p)).take(200) {
        s.add_member(room, *p).await?;
    }
    if s.room_kind(room).await? == "private" {
        for p in now.into_iter().filter(|p| *p != me.id.0 && f.remove.contains(p)) {
            s.remove_member(room, p).await?;
        }
    }
    s.tell(Event::Rooms).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

/// What a person wants to hear about a room.
#[derive(Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Hear {
    All,
    Mentions,
    Mute,
}
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SetNotify {
    pub notify: Hear,
}

async fn set_notify(me: Me, Path(room): Path<Uuid>, Json(f): Json<SetNotify>) -> Answer<Value> {
    let word = match f.notify {
        Hear::All => "all",
        Hear::Mentions => "mentions",
        Hear::Mute => "mute",
    };
    let mut s = me.scope().await?;
    s.set_notify(room, word).await?;
    s.tell(Event::Notices { person: me.id.0 }).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn thread(me: Me, Path(id): Path<Uuid>) -> Answer<Vec<Message>> {
    Ok(Json(me.scope().await?.thread_messages(id).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct AddMember {
    pub person: Uuid,
}

async fn members(me: Me, Path(room): Path<Uuid>) -> Answer<Vec<Uuid>> {
    Ok(Json(me.scope().await?.members(room).await?))
}

async fn add_member(me: Me, Path(room): Path<Uuid>, Json(f): Json<AddMember>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.add_member(room, f.person).await?;
    s.tell(Event::Rooms).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Page {
    before: Option<i64>,
}

async fn messages(me: Me, Path(room): Path<Uuid>, Query(p): Query<Page>) -> Answer<Vec<Message>> {
    Ok(Json(me.scope().await?.messages(room, p.before).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewMessage {
    /// Chosen by the screen, so a repeated send posts once.
    pub id: Uuid,
    pub body: String,
    /// Which agent should answer. Empty means nobody, except in Ask Teamspace.
    pub agent: Option<String>,
    pub job: Option<String>,
    /// The message this one answers.
    #[serde(default)]
    pub parent: Option<Uuid>,
    /// People picked from the list, for when two share a first name.
    #[serde(default)]
    pub mentions: Vec<Uuid>,
}

async fn post_message(me: Me, Path(room): Path<Uuid>, Json(f): Json<NewMessage>) -> Answer<Message> {
    me.at_most("message", 120, MINUTE)?;
    let body = f.body.trim();
    if body.is_empty() || body.chars().count() > 20_000 {
        return Err(ApiError::bad("Please write a message, up to 20,000 characters."));
    }
    let mut s = me.scope().await?;
    let kind = s.room_kind(room).await?;
    let ask = kind == "ask";
    if let Some(a) = f.agent.as_deref() {
        // Agents never read what two people write to each other.
        if kind == "direct" {
            return Err(ApiError::bad("Agents cannot read direct messages. Ask in a room, or in Ask Teamspace."));
        }
        if !ask && a != "teamspace" && !s.room_agents(room).await?.iter().any(|x| x == a) {
            return Err(ApiError::bad("That agent is not in this room. Add it with the plus button at the top."));
        }
    }
    let picked = f.mentions.get(..f.mentions.len().min(50)).unwrap_or_default();
    let (message, new) = s.post(f.id, room, body, f.parent, picked).await?;
    if new && !ask {
        company::tell_people(&me, &mut s, &message, &kind).await?;
    }
    let agent = f.agent.as_deref().or(ask.then_some("teamspace"));
    if let (true, Some(agent)) = (new, agent) {
        me.at_most("run", 20, MINUTE)?;
        let known = agent == "teamspace" || AGENTS.iter().any(|(a, _)| *a == agent);
        let job = f.job.as_deref().unwrap_or("general");
        if !known || Job::parse(job).is_none() {
            return Err(ApiError::bad("There is no such agent."));
        }
        let run = s.start_run(room, agent, job, body, message.parent_id, Some(message.id)).await?;
        s.tell(Event::Run { room, run: run.id }).await?;
    }
    s.tell(Event::Message { room }).await?;
    s.commit().await?;
    Ok(Json(message))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct ReadUpTo {
    #[ts(type = "number")]
    pub seq: i64,
}

async fn mark_read(me: Me, Path(room): Path<Uuid>, Json(f): Json<ReadUpTo>) -> Answer<Value> {
    let mut s = me.scope().await?;
    // Your other devices forget the count too.
    if s.mark_read(room, f.seq).await? {
        s.tell(Event::Notices { person: me.id.0 }).await?;
    }
    s.commit().await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct InRoom {
    room: Option<Uuid>,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct RunDetail {
    pub run: Run,
    pub steps: Vec<Step>,
}

async fn runs(me: Me, Query(q): Query<InRoom>) -> Answer<Vec<Run>> {
    Ok(Json(me.scope().await?.runs(q.room).await?))
}

async fn run(me: Me, Path(id): Path<Uuid>) -> Answer<RunDetail> {
    let mut s = me.scope().await?;
    Ok(Json(RunDetail { run: s.run(id).await?, steps: s.steps(id).await? }))
}

async fn stop_run(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.stop_run(id).await?;
    let room = s.run(id).await?.room_id;
    s.tell(Event::Run { room, run: id }).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn actions(me: Me) -> Answer<Vec<Action>> {
    Ok(Json(me.scope().await?.actions().await?))
}

/// The text exactly as it is on the person's screen.
#[derive(Deserialize, TS)]
#[ts(export)]
pub struct DraftText {
    pub target: String,
    pub subject: String,
    pub body: String,
}

fn check_target(kind: ActionKind, target: &str) -> Result<(), ApiError> {
    let ok = match kind {
        ActionKind::Email => is_address(target),
        ActionKind::GithubIssue | ActionKind::GitlabIssue => Target::parse(target).is_some_and(|t| t.number.is_none()),
        ActionKind::GithubComment | ActionKind::GitlabComment => {
            Target::parse(target).is_some_and(|t| t.number.is_some())
        }
    };
    let help = if kind == ActionKind::Email {
        "Please enter one email address."
    } else {
        "Write it as owner/name, or owner/name#12 for a comment."
    };
    if ok { Ok(()) } else { Err(ApiError::bad(help)) }
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewDraft {
    pub kind: ActionKind,
    pub text: DraftText,
}

async fn create_action(me: Me, Json(f): Json<NewDraft>) -> Answer<Action> {
    check_target(f.kind, &f.text.target)?;
    let mut s = me.scope().await?;
    let t = &f.text;
    let a = s
        .add_action(&NewAction {
            kind: f.kind,
            target: &t.target,
            subject: &t.subject,
            body: &t.body,
            run: None,
            read_outside: false,
            agent: None,
        })
        .await?;
    changed(&me, s).await?;
    Ok(Json(a))
}

async fn changed(me: &Me, mut s: teamspace_store::Scope) -> Result<(), ApiError> {
    s.tell(Event::Actions { person: me.id.0 }).await?;
    Ok(s.commit().await?)
}

async fn edit_action(me: Me, Path(id): Path<Uuid>, Json(f): Json<DraftText>) -> Answer<Action> {
    let mut s = me.scope().await?;
    let old = s.action(id).await?;
    check_target(old.draft()?.kind, &f.target)?;
    let a = s.edit_action(id, &f.target, &f.subject, &f.body).await?;
    if old.status == "asked" {
        tell_admins(&mut s, a.owner_id).await?;
    }
    changed(&me, s).await?;
    Ok(Json(a))
}

/// The screens of owners and admins show what waits for them.
async fn tell_admins(s: &mut teamspace_store::Scope, writer: Uuid) -> Result<(), ApiError> {
    for p in admins(s, writer).await? {
        s.tell(Event::Actions { person: p }).await?;
    }
    Ok(())
}

async fn admins(s: &mut teamspace_store::Scope, writer: Uuid) -> Result<Vec<Uuid>, ApiError> {
    let all = s.people().await?;
    Ok(all.iter().filter(|p| !p.removed && p.role != "member" && p.id != writer).map(|p| p.id).collect())
}

/// Records the writer's own yes. Where the company asks for a second one, the
/// draft waits for an owner or admin instead of going out.
pub async fn say_yes(s: &mut teamspace_store::Scope, me: &Me, a: &Action, seen: &Draft) -> Result<Action, ApiError> {
    let rule = rules::for_draft(s, a).await?;
    if rule == Rule::Never {
        return Err(ApiError::bad("Your company does not let agents write what you send. Write it yourself instead."));
    }
    let a = s.approve_action(a.id, &seen.fingerprint(), rule == Rule::Admin).await?;
    if rule == Rule::Admin {
        s.note("agents", &format!("asked for a second yes for {}", what_left(&a))).await?;
        let title = format!("{} needs your yes", my_name(me, s).await?);
        // The words stay in the draft, which closes again after the answer.
        let body = "Something an agent wrote is ready to go out.";
        let link = format!("emails/{}", a.id);
        for p in admins(s, a.owner_id).await? {
            s.notify(p, &NewNotice { kind: "approval", title: &title, body, link: &link, about: None }).await?;
        }
        tell_admins(s, a.owner_id).await?;
    } else {
        s.note("agents", &format!("approved {}", what_left(&a))).await?;
    }
    s.tell(Event::Actions { person: me.id.0 }).await?;
    Ok(a)
}

/// The answer of an owner or admin to somebody else's draft. They can read it
/// only while it asks, and the change is made as its writer, in one step with
/// the line in the log.
async fn second_answer(me: &Me, a: &Action, yes: Option<&Draft>) -> Result<Action, ApiError> {
    me.must_be_admin()?;
    let mut s = me.app.store.scope(me.ws, PersonId(a.owner_id)).await?;
    let name = s.person_by_id(me.id.0).await?.name;
    let (new, did, title) = if let Some(seen) = yes {
        if rules::for_draft(&mut s, a).await? == Rule::Never {
            return Err(ApiError::bad("The company's rules do not allow this any more."));
        }
        (s.second_yes(a.id, me.id, &seen.fingerprint()).await?, "gave the second yes for", "said yes to your draft")
    } else {
        (s.second_no(a.id).await?, "said no to", "said no to your draft")
    };
    s.note_about(me.id.0, &format!("{did} {}", what_left(a)), "done").await?;
    let (title, link) = (format!("{name} {title}"), format!("emails/{}", a.id));
    s.notify(a.owner_id, &NewNotice { kind: "approval", title: &title, body: &a.subject, link: &link, about: None })
        .await?;
    s.tell(Event::Actions { person: a.owner_id }).await?;
    tell_admins(&mut s, a.owner_id).await?;
    s.commit().await?;
    Ok(new)
}

/// The yes covers what the person saw, so their screen sends it back. If the
/// saved text differs, nothing is approved.
async fn approve(me: Me, Path(id): Path<Uuid>, Json(f): Json<DraftText>) -> Answer<Action> {
    me.at_most("approve", 60, MINUTE)?;
    let mut s = me.scope().await?;
    let a = s.action(id).await?;
    let (owner, kind) = (PersonId(a.owner_id), a.draft()?.kind);
    let seen = Draft { owner, kind, target: f.target, subject: f.subject, body: f.body };
    if owner != me.id {
        drop(s);
        return Ok(Json(second_answer(&me, &a, Some(&seen)).await?));
    }
    let a = say_yes(&mut s, &me, &a, &seen).await?;
    s.commit().await?;
    Ok(Json(a))
}

async fn reject(me: Me, Path(id): Path<Uuid>) -> Answer<Action> {
    let mut s = me.scope().await?;
    let old = s.action(id).await?;
    if old.owner_id != me.id.0 {
        drop(s);
        return Ok(Json(second_answer(&me, &old, None).await?));
    }
    let a = s.reject_action(id).await?;
    if old.status == "asked" {
        tell_admins(&mut s, a.owner_id).await?;
    }
    changed(&me, s).await?;
    Ok(Json(a))
}

async fn check(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    me.at_most("check", 10, MINUTE)?;
    let mut s = me.scope().await?;
    s.queue_check(id).await?;
    changed(&me, s).await?;
    Ok(Json(json!({})))
}

async fn docs(me: Me) -> Answer<Vec<Doc>> {
    Ok(Json(me.scope().await?.docs().await?))
}
async fn doc(me: Me, Path(id): Path<Uuid>) -> Answer<Doc> {
    Ok(Json(me.scope().await?.doc(id).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewDoc {
    pub title: String,
    pub agreement: bool,
}

async fn my_name(me: &Me, s: &mut teamspace_store::Scope) -> Result<String, ApiError> {
    Ok(s.person_by_id(me.id.0).await?.name)
}

async fn create_doc(me: Me, Json(f): Json<NewDoc>) -> Answer<Doc> {
    let mut s = me.scope().await?;
    let name = my_name(&me, &mut s).await?;
    let kind = if f.agreement { "agreement" } else { "page" };
    let d = s.create_doc(f.title.trim(), kind, "", Writer { name: &name, read_outside: false }).await?;
    s.tell(Event::Docs).await?;
    s.commit().await?;
    Ok(Json(d))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SaveDoc {
    pub version: i32,
    pub title: String,
    pub body: String,
}

async fn save_doc(me: Me, Path(id): Path<Uuid>, Json(f): Json<SaveDoc>) -> Answer<Doc> {
    let mut s = me.scope().await?;
    let name = my_name(&me, &mut s).await?;
    let d = s.save_doc(id, f.version, f.title.trim(), &f.body, Writer { name: &name, read_outside: false }).await?;
    s.tell(Event::Docs).await?;
    s.commit().await?;
    Ok(Json(d))
}

async fn share_doc(me: Me, Path(id): Path<Uuid>) -> Answer<Doc> {
    let mut s = me.scope().await?;
    let d = s.share_doc(id).await?;
    s.note("people", &format!("shared the page {}", d.title)).await?;
    s.tell(Event::Docs).await?;
    s.commit().await?;
    Ok(Json(d))
}

async fn decisions(me: Me) -> Answer<Vec<Decision>> {
    Ok(Json(me.scope().await?.decisions().await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct NewDecision {
    pub body: String,
    pub why: String,
}

async fn add_decision(me: Me, Json(f): Json<NewDecision>) -> Answer<Decision> {
    let mut s = me.scope().await?;
    let name = my_name(&me, &mut s).await?;
    let d = s.add_decision(&one_line(&f.body), &one_line(&f.why), &name).await?;
    s.tell(Event::Decisions).await?;
    s.commit().await?;
    Ok(Json(d))
}

async fn save_decision(me: Me, Path(id): Path<Uuid>) -> Answer<Decision> {
    let mut s = me.scope().await?;
    let name = my_name(&me, &mut s).await?;
    let d = s.save_decision(id, &name).await?;
    s.tell(Event::Decisions).await?;
    s.commit().await?;
    Ok(Json(d))
}

async fn delete_decision(me: Me, Path(id): Path<Uuid>) -> Answer<Value> {
    let mut s = me.scope().await?;
    s.delete_decision(id).await?;
    s.note("people", "deleted a decision").await?;
    s.tell(Event::Decisions).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

async fn items(me: Me) -> Answer<Vec<Item>> {
    Ok(Json(me.scope().await?.items().await?))
}

#[derive(Deserialize)]
struct Words {
    q: String,
}

async fn search(me: Me, Query(w): Query<Words>) -> Answer<Vec<Hit>> {
    me.at_most("search", 120, MINUTE)?;
    let words: String = w.q.chars().take(200).collect();
    Ok(Json(me.scope().await?.search(&words, 30, None, false).await?))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct SaveWorkspace {
    pub name: String,
    pub goal: String,
    pub goal_done: i32,
    pub goal_target: i32,
    #[ts(type = "number")]
    pub monthly_tokens: i64,
    pub default_agent: String,
    #[serde(default)]
    pub goal_unit: String,
    /// As `2027-01-31`.
    #[serde(default)]
    pub goal_by: Option<String>,
}

async fn save_workspace(me: Me, Json(f): Json<SaveWorkspace>) -> Answer<Workspace> {
    me.must_be_admin()?;
    let known = f.default_agent == "teamspace" || AGENTS.iter().any(|(a, _)| *a == f.default_agent);
    let day = time::macros::format_description!("[year]-[month]-[day]");
    let by_ok = f.goal_by.as_deref().is_none_or(|d| time::Date::parse(d, day).is_ok());
    if !known || !by_ok || f.goal.chars().count() > 200 || f.goal_unit.chars().count() > 40 {
        return Err(ApiError::bad("Please check the goal, up to 200 characters, and the agent."));
    }
    let mut s = me.scope().await?;
    let mut w = s.workspace().await?;
    w.name = clean_name(&f.name, "the company name")?;
    w.goal = f.goal.trim().to_owned();
    (w.goal_done, w.goal_target, w.monthly_tokens, w.default_agent) =
        (f.goal_done, f.goal_target, f.monthly_tokens, f.default_agent);
    w.goal_unit = one_line(&f.goal_unit);
    w.goal_by = f.goal_by;
    s.save_workspace(&w).await?;
    s.note("people", "changed the company settings").await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(w))
}

/// A connection as owners see it. The key itself never comes back.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ConnectionInfo {
    pub kind: String,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
}

async fn connections(me: Me) -> Answer<Vec<ConnectionInfo>> {
    me.must_be_admin()?;
    let all = me.scope().await?.connections().await?;
    // Another person's mailbox is theirs alone, even its address.
    let own = company::mailbox_kind(me.id);
    let mine = |c: &Connection| !c.kind.starts_with("gmail:") || c.kind == own;
    Ok(Json(
        all.into_iter()
            .filter(mine)
            .map(|c| ConnectionInfo {
                kind: c.kind.split(':').next().unwrap_or_default().to_owned(),
                settings: c.settings,
            })
            .collect(),
    ))
}

#[derive(Deserialize, TS)]
#[ts(export)]
pub struct Connect {
    /// Empty keeps the key that is already saved.
    pub key: String,
    pub model: Option<String>,
    /// What a million tokens cost to read, in pence. Without it, usage shows tokens.
    pub price: Option<i64>,
    /// The same for tokens it writes, which usually cost more.
    #[serde(default)]
    pub price_out: Option<i64>,
    pub base: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub from: Option<String>,
}
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Connected {
    /// For GitHub and GitLab, shown once: where to send news, and the secret.
    pub hook_url: Option<String>,
    pub hook_secret: Option<String>,
}

async fn connect(me: Me, Path(kind): Path<String>, Json(f): Json<Connect>) -> Answer<Connected> {
    me.must_be_admin()?;
    let known = AGENTS.iter().any(|(_, k)| *k == kind) || ["github", "gitlab", "email"].contains(&kind.as_str());
    if !known {
        return Err(ApiError::not_found());
    }
    let trim = |v: Option<String>| v.map(|v| v.trim().to_owned()).unwrap_or_default();
    let base = trim(f.base);
    if !base.is_empty() {
        me.app.net.check(&base).map_err(|e| ApiError::bad(e.to_string()))?;
    }
    let settings = if kind == "email" {
        let server = email::Server {
            host: trim(f.host),
            port: f.port.unwrap_or(587),
            user: trim(f.user),
            from: trim(f.from),
            plain: false,
        };
        if server.host.is_empty() || !server.from.contains('@') {
            return Err(ApiError::bad("Please enter the mail server and the sender address."));
        }
        me.app
            .net
            .find_host(&server.host, server.port)
            .await
            .map_err(|_| ApiError::bad("That mail server was not found, or is private."))?;
        serde_json::to_value(server).map_err(|e| ApiError::inside("settings", e))?
    } else {
        // What is left empty stays as it was, so a new key keeps the limit.
        let kept = me.scope().await?.connection(&kind).await.map(|c| c.settings).unwrap_or_default();
        let mut model = trim(f.model);
        if model.is_empty() {
            model = kept.get("model").and_then(Value::as_str).unwrap_or_default().to_owned();
        }
        let price = |new: Option<i64>, name: &str| {
            new.or_else(|| kept.get(name).and_then(Value::as_i64)).map(|p| p.clamp(0, 1_000_000))
        };
        let needs_model = matches!(kind.as_str(), "openai" | "xai" | "custom");
        if (needs_model && model.is_empty()) || (kind == "custom" && base.is_empty()) {
            return Err(ApiError::bad("Please enter the model name, and the address for your own model."));
        }
        let read = price(f.price, "price").unwrap_or(0);
        json!({"model": model, "base": base, "price": read, "price_out": price(f.price_out, "price_out").unwrap_or(read)})
    };
    let mut s = me.scope().await?;
    let old = match s.connection(&kind).await {
        Ok(c) => Some(c),
        Err(teamspace_store::Error::NotFound) => None,
        Err(e) => return Err(e.into()),
    };
    let mut secret = old.as_ref().and_then(|c| models::open_secret(&me.app.vault, me.ws, c).ok()).unwrap_or_default();
    // A saved key must not be sent to a new address that someone just typed.
    let place =
        |v: &Value| ["base", "host", "user"].map(|k| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned());
    let old_base = old.as_ref().map(|c| place(&c.settings)[0].clone()).unwrap_or_default();
    let moved = old.is_some_and(|c| place(&c.settings) != place(&settings));
    // Questions and email go to the model, so only an owner may point it at
    // another address.
    if place(&settings)[0] != old_base && me.role != Role::Owner {
        return Err(ApiError(StatusCode::FORBIDDEN, "Only an owner can choose another address.".into()));
    }
    match f.key.trim() {
        "" if moved => return Err(ApiError::bad("The address changed, so please enter the key again.")),
        "" if secret.key.is_empty() && kind != "custom" => return Err(ApiError::bad("Please enter the key.")),
        "" => {}
        k => secret.key = k.to_owned(),
    }
    let hooks = matches!(kind.as_str(), "github" | "gitlab");
    let new_hook = hooks && secret.hook.is_empty();
    if new_hook {
        secret.hook = auth::new_token();
    }
    let text = serde_json::to_string(&Secret { key: secret.key, hook: secret.hook.clone() })
        .map_err(|e| ApiError::inside("secret", e))?;
    let sealed = me.app.vault.seal(me.ws, &kind, &text).map_err(|e| ApiError::inside("vault", e))?;
    s.save_connection(&Connection { kind: kind.clone(), settings, secret: sealed }).await?;
    let host = base.split('/').nth(2).map(|h| format!(" at {h}")).unwrap_or_default();
    s.note("security", &format!("connected {kind}{host}")).await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(Connected {
        hook_url: hooks.then(|| format!("{}/hooks/{kind}/{}", me.app.config.url, me.ws.0)),
        hook_secret: new_hook.then_some(secret.hook),
    }))
}

async fn disconnect(me: Me, Path(kind): Path<String>) -> Answer<Value> {
    me.must_be_admin()?;
    // A mailbox belongs to one person, and only they can disconnect it.
    if kind.starts_with("gmail") {
        return Err(ApiError::not_found());
    }
    let mut s = me.scope().await?;
    s.delete_connection(&kind).await?;
    s.note("security", &format!("disconnected {kind}")).await?;
    s.tell(Event::People).await?;
    s.commit().await?;
    Ok(Json(json!({})))
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct Usage {
    #[ts(type = "number")]
    pub limit: i64,
    #[ts(type = "number")]
    pub used: i64,
    /// The month that counts now, such as `2026-12`.
    pub month: String,
    pub rows: Vec<UsageRow>,
}

async fn usage(me: Me) -> Answer<Usage> {
    let mut s = me.scope().await?;
    let mut rows = s.usage().await?;
    if me.role == Role::Member {
        // Members see what the company spends, and only their own part of it.
        for r in rows.iter_mut().filter(|r| r.person_id != me.id.0) {
            r.person_id = Uuid::nil();
        }
    }
    let month = s.this_month().await?;
    Ok(Json(Usage { limit: s.workspace().await?.monthly_tokens, used: s.tokens_this_month().await?, month, rows }))
}

#[derive(Deserialize)]
pub struct WhichLines {
    before: Option<i64>,
    kind: Option<String>,
    outcome: Option<String>,
}

async fn activity(me: Me, Query(q): Query<WhichLines>) -> Answer<Vec<Activity>> {
    me.must_be_admin()?;
    let lines = Lines { before: q.before, kind: q.kind.as_deref(), outcome: q.outcome.as_deref() };
    Ok(Json(me.scope().await?.activity(&lines, 100).await?))
}

/// The newest lines as a file for a spreadsheet, up to this many.
const MOST_LINES: i64 = 50_000;

async fn activity_file(me: Me) -> Result<impl IntoResponse, ApiError> {
    me.must_be_admin()?;
    me.at_most("activity-file", 10, MINUTE * 60)?;
    let mut s = me.scope().await?;
    let people: HashMap<Uuid, String> = s.people().await?.into_iter().map(|p| (p.id, p.name)).collect();
    let all = s.activity(&Lines::default(), MOST_LINES).await?;
    let mut file = String::from("When (UTC),Person,Agent,Kind,What,Outcome\n");
    for a in &all {
        let when = a.created_at.to_offset(UtcOffset::UTC).format(&Rfc3339).unwrap_or_default();
        let who = a.person_id.and_then(|p| people.get(&p)).map_or("", String::as_str);
        let row = [&when, who, a.agent.as_deref().unwrap_or_default(), &a.kind, &a.what, &a.outcome].map(cell);
        file.push_str(&row.join(","));
        file.push('\n');
    }
    s.note("security", "downloaded the activity log").await?;
    s.commit().await?;
    let name = "attachment; filename=\"activity.csv\"";
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, name)], file))
}

/// One cell of the file. Names come from people, and a cell that starts with
/// one of these signs could run as a formula in a spreadsheet.
fn cell(text: &str) -> String {
    let guard = if text.starts_with(['=', '+', '-', '@', '\t', '\r']) { "'" } else { "" };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// What an approval was for. The address of an email stays out of the log,
/// because everyone who runs the company can read it.
pub fn what_left(a: &Action) -> String {
    if a.kind == "email" { "an email".to_owned() } else { format!("{} to {}", a.kind.replace('_', " "), a.target) }
}
