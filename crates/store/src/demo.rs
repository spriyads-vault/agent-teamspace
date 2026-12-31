//! Writes the sample company into the database. The story itself is in
//! `crates/server/demo/company.json`. Its days move with the calendar, so the
//! newest news is always from today.

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json;
use teamspace_core::{PersonId, Role, WorkspaceId};
use time::{Date, Duration, OffsetDateTime, Time, macros::format_description};
use uuid::Uuid;

use crate::{Error, Result, Scope, Store, accounts::NewPerson, runs::Card, work::Work};

/// Days before today, and the time of day.
type At = (i64, String);

#[derive(Deserialize)]
struct Sample {
    anchor: String,
    name: String,
    goal: String,
    goal_unit: String,
    goal_done: i32,
    goal_target: i32,
    goal_by: String,
    prefs: Value,
    plan: Value,
    people: Vec<SamplePerson>,
    rooms: Vec<SampleRoom>,
    direct: HashMap<String, String>,
    asked: String,
    tasks: Vec<Task>,
    longer: HashMap<String, String>,
    finished: Vec<Finished>,
    nda: String,
    decisions: Vec<SampleDecision>,
    heard: SampleHeard,
    work: Vec<Value>,
    tip: Value,
    items: Vec<SampleItem>,
    usage: SampleUsage,
    log: Vec<LogLine>,
    devices: Vec<(String, String, At)>,
    password: At,
    invites: Vec<(String, String, At)>,
    requests: Vec<(String, String, At)>,
}
#[derive(Deserialize)]
struct SamplePerson {
    key: String,
    name: String,
    title: String,
    role: String,
    face: i16,
    about: String,
    away: String,
    seen: i64,
    #[serde(default)]
    writing: String,
    prefs: Option<Value>,
}
#[derive(Deserialize)]
struct SampleRoom {
    name: String,
    private: bool,
    people: Vec<String>,
    agents: Vec<String>,
    messages: Vec<Said>,
    #[serde(default)]
    unread: bool,
}
#[derive(Deserialize)]
struct Said {
    who: String,
    at: At,
    text: String,
}
#[derive(Deserialize)]
struct Task {
    agent: String,
    by: String,
    title: String,
    step: usize,
    now: String,
    before: String,
}
#[derive(Deserialize)]
struct Finished {
    agent: String,
    by: String,
    title: String,
    result: String,
}
#[derive(Deserialize)]
struct SampleDecision {
    body: String,
    why: String,
    by: String,
    at: At,
}
#[derive(Deserialize)]
struct SampleHeard {
    body: String,
    by: String,
}
#[derive(Deserialize)]
struct SampleItem {
    number: i64,
    kind: String,
    title: String,
    author: String,
    state: String,
    waits_for: String,
    #[serde(default)]
    checks: String,
    created: Option<At>,
    closed: Option<At>,
}
#[derive(Deserialize)]
struct SampleUsage {
    cost: HashMap<String, Vec<i64>>,
    questions: HashMap<String, i64>,
    shares: HashMap<String, i64>,
    finished: i64,
    last_month: i64,
}
#[derive(Deserialize)]
struct LogLine {
    at: At,
    kind: String,
    who: String,
    what: String,
}

/// The moment the story is told from.
#[derive(Clone, Copy)]
struct Clock {
    now: OffsetDateTime,
    /// How far today is from the day the story was written for.
    moved: Duration,
}

impl Clock {
    fn at(self, at: &At) -> OffsetDateTime {
        let hour = Time::parse(&at.1, format_description!("[hour]:[minute]")).unwrap_or(Time::MIDNIGHT);
        let then = self.now.replace_time(hour) - Duration::days(at.0);
        // Early in the day, some of today's news would be in the future.
        then.min(self.now)
    }

    /// Moves every date such as `2026-12-30` inside a piece of the story.
    fn shift(self, v: &mut Value) {
        match v {
            Value::String(s) => {
                let day = format_description!("[year]-[month]-[day]");
                if let Ok(d) = Date::parse(s, day) {
                    *s = (d + self.moved).to_string();
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|x| self.shift(x)),
            Value::Object(o) => o.values_mut().for_each(|x| self.shift(x)),
            _ => {}
        }
    }
}

fn broken(e: serde_json::Error) -> Error {
    tracing::error!(error = %e, "the sample company does not fit");
    Error::Refused("The sample company could not be read.")
}

impl Store {
    /// # Errors
    /// [`Error::Conflict`] if the sample company is already here.
    pub async fn create_sample(&self, story: &str, password_hash: &str, now: OffsetDateTime) -> Result<()> {
        let mut c: Sample = serde_json::from_str(story).map_err(broken)?;
        let anchor = Date::parse(&c.anchor, format_description!("[year]-[month]-[day]")).unwrap_or(now.date());
        let clock = Clock { now, moved: now.date() - anchor };
        let ws = WorkspaceId(Uuid::now_v7());
        let ids: HashMap<String, Uuid> = c.people.iter().map(|p| (p.key.clone(), Uuid::now_v7())).collect();
        let id = |k: &str| ids.get(k).copied().unwrap_or_default();
        let Some(boss) = c.people.first().map(|p| id(&p.key)) else { return Ok(()) };

        let mut s = self.scope(ws, PersonId(boss)).await?;
        let mut goal_by = Value::String(c.goal_by.clone());
        clock.shift(&mut goal_by);
        sqlx::query(
            "insert into workspaces (id, name, goal, goal_unit, goal_done, goal_target, goal_by, prefs, plan, demo)
             values ($1,$2,$3,$4,$5,$6,$7::date,$8,$9,true)",
        )
        .bind(ws.0)
        .bind(&c.name)
        .bind(&c.goal)
        .bind(&c.goal_unit)
        .bind(c.goal_done)
        .bind(c.goal_target)
        .bind(goal_by.as_str())
        .bind(&c.prefs)
        .bind(&c.plan)
        .execute(&mut *s.tx)
        .await?;
        for (n, p) in c.people.iter().enumerate() {
            s.act_as(id(&p.key)).await?;
            let email = format!("{}@mendwell.example", p.key);
            let new = NewPerson { name: &p.name, email: &email, password_hash, face: Some(p.face) };
            s.add_person(&new, Role::parse(&p.role)).await?;
            sqlx::query(
                "update people set title=$2, about=$3, away=$4, writing=$5, prefs=$6, seen_at=$7, created_at=$8
                 where id=$1",
            )
            .bind(id(&p.key))
            .bind(&p.title)
            .bind(&p.about)
            .bind(&p.away)
            .bind(&p.writing)
            .bind(p.prefs.clone().unwrap_or_else(|| json!({})))
            .bind(now - Duration::minutes(p.seen))
            .bind(now - Duration::days(200) + Duration::minutes(i64::try_from(n).unwrap_or(0)))
            .execute(&mut *s.tx)
            .await?;
        }
        let rooms = s.sample_rooms(&c, &ids, clock).await?;
        s.act_as(boss).await?;
        s.sample_page_and_decisions(&c, clock).await?;
        let page: Uuid = sqlx::query_scalar("select id from docs").fetch_one(&mut *s.tx).await?;
        s.sample_work(&mut c, id("ines"), page, clock).await?;
        s.sample_tasks(&c, &ids, rooms, clock).await?;
        s.act_as(boss).await?;
        s.sample_numbers(&c, &ids, clock).await?;
        sqlx::query("update logins set password_at = $2 where workspace_id = $1")
            .bind(ws.0)
            .bind(clock.at(&c.password))
            .execute(&mut *s.tx)
            .await?;
        s.commit().await
    }
}

impl Scope {
    /// Lets the story be told by several people in one transaction.
    async fn act_as(&mut self, person: Uuid) -> Result<()> {
        self.me = PersonId(person);
        sqlx::query("select set_config('app.person', $1, true)")
            .bind(person.to_string())
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    async fn sample_message(&mut self, room: Uuid, text: &str, at: OffsetDateTime) -> Result<()> {
        let (m, _) = self.post(Uuid::now_v7(), room, text, None, &[]).await?;
        sqlx::query("update messages set created_at = $2 where id = $1")
            .bind(m.id)
            .bind(at)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Returns the open room, where long tasks belong.
    async fn sample_rooms(&mut self, c: &Sample, ids: &HashMap<String, Uuid>, clock: Clock) -> Result<Uuid> {
        let Some(boss) = c.people.first().and_then(|p| ids.get(&p.key)) else { return Err(Error::NotFound) };
        let mut open = Uuid::nil();
        for r in &c.rooms {
            self.act_as(*boss).await?;
            let room = self.create_room(&r.name, r.private).await?;
            self.save_room(room, &r.name, &r.agents).await?;
            for p in r.people.iter().filter_map(|p| ids.get(p)) {
                self.add_member(room, *p).await?;
            }
            for m in &r.messages {
                self.act_as(ids.get(&m.who).copied().unwrap_or_default()).await?;
                self.sample_message(room, &m.text, clock.at(&m.at)).await?;
            }
            self.act_as(*boss).await?;
            if !r.unread {
                self.mark_read(room, i64::MAX).await?;
            }
            if !r.private {
                open = room;
            }
        }
        for p in c.people.iter().skip(1) {
            let Some(text) = c.direct.get(&p.key) else { continue };
            let them = ids.get(&p.key).copied().unwrap_or_default();
            self.act_as(*boss).await?;
            let room = self.direct_room(them).await?;
            self.act_as(them).await?;
            self.sample_message(room, text, clock.at(&(0, "09:00".into()))).await?;
            self.act_as(*boss).await?;
            self.mark_read(room, i64::MAX).await?;
        }
        // The first question was already asked. The worker answers it.
        self.act_as(*boss).await?;
        let ask: Uuid = sqlx::query_scalar("select id from rooms where kind = 'ask'").fetch_one(&mut *self.tx).await?;
        self.post(Uuid::now_v7(), ask, &c.asked, None, &[]).await?;
        self.start_run(ask, "teamspace", "general", &c.asked, None, None).await?;
        Ok(open)
    }

    async fn sample_page_and_decisions(&mut self, c: &Sample, clock: Clock) -> Result<()> {
        let by = crate::knowledge::Writer { name: "Claude", read_outside: false };
        let d = self.create_doc("Halden Tools NDA", "agreement", &c.nda, by).await?;
        let d = self.save_doc(d.id, 1, &d.title, &c.nda, by).await?;
        self.share_doc(d.id).await?;
        for (n, x) in c.decisions.iter().enumerate() {
            let d = self.add_decision(&x.body, &x.why, &x.by).await?;
            sqlx::query("update decisions set created_at = $2, uses = $3 where id = $1")
                .bind(d.id)
                .bind(clock.at(&x.at))
                .bind(i32::try_from(c.decisions.len() - n).unwrap_or(0))
                .execute(&mut *self.tx)
                .await?;
        }
        let by = crate::knowledge::Writer { name: &c.heard.by, read_outside: false };
        self.suggest_decision(&c.heard.body, "", by).await
    }

    async fn sample_work(&mut self, c: &mut Sample, ines: Uuid, page: Uuid, clock: Clock) -> Result<()> {
        let mut tip = std::mem::take(&mut c.tip);
        for (k, v) in [("kind", json!("tip")), ("person", json!(ines)), ("done", json!(false))] {
            if let Some(o) = tip.as_object_mut() {
                o.insert(k.into(), v);
            }
        }
        c.work.push(tip);
        for v in &mut c.work {
            let at = v.get("at").cloned().and_then(|a| serde_json::from_value::<At>(a).ok());
            clock.shift(v);
            let mut w: Work = serde_json::from_value(v.clone()).map_err(broken)?;
            match &mut w {
                Work::Agreement { company, doc, .. } if company == "Halden Tools" => *doc = Some(page),
                Work::Mail { org, doc, .. } if org == "Halden Tools" => *doc = Some(page),
                _ => {}
            }
            let r = self.add_work(&w).await?;
            let at = at.map_or(clock.now, |a| clock.at(&a));
            sqlx::query("update work set created_at = $2, updated_at = $2 where id = $1")
                .bind(r.id)
                .bind(at)
                .execute(&mut *self.tx)
                .await?;
        }
        Ok(())
    }

    /// Long tasks other people gave to agents, and two that are finished.
    async fn sample_tasks(&mut self, c: &Sample, ids: &HashMap<String, Uuid>, room: Uuid, clock: Clock) -> Result<()> {
        for (n, t) in c.tasks.iter().enumerate() {
            let question = c.longer.get(&t.title).unwrap_or(&t.title);
            let status = "working";
            let by = ids.get(&t.by).copied().unwrap_or_default();
            // The first task is the oldest one that is still going.
            let started = clock.now - Duration::minutes(40 - i64::try_from(n).unwrap_or(0));
            let run = self.sample_run(room, by, &t.agent, &t.title, question, status, "", started).await?;
            let before = t.before.trim_start_matches("Before this: ");
            for i in 0..t.step {
                let text = match t.step - i {
                    1 => &t.now,
                    2 => before,
                    _ => "planned the work",
                };
                self.add_step(run, text, "", &[]).await?;
            }
        }
        for (n, t) in c.finished.iter().enumerate() {
            let by = ids.get(&t.by).copied().unwrap_or_default();
            let at = clock.now - Duration::hours(3 + i64::try_from(n).unwrap_or(0));
            self.sample_run(room, by, &t.agent, &t.title, &t.title, "done", &t.result, at).await?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments, reason = "one row of the story, used twice")]
    async fn sample_run(
        &mut self,
        room: Uuid,
        by: Uuid,
        agent: &str,
        title: &str,
        question: &str,
        status: &str,
        answer: &str,
        at: OffsetDateTime,
    ) -> Result<Uuid> {
        let id = Uuid::now_v7();
        sqlx::query(
            "insert into runs (id, workspace_id, room_id, asked_by, agent, job, status, question, answer, title,
               cards, created_at, finished_at)
             values ($1,$2,$3,$4,$5,'general',$6,$7,$8,$9,$10,$11, case when $6 = 'done' then $11 end)",
        )
        .bind(id)
        .bind(self.ws.0)
        .bind(room)
        .bind(by)
        .bind(agent)
        .bind(status)
        .bind(question)
        .bind(answer)
        .bind(title)
        .bind(Json(Vec::<Card>::new()))
        .bind(at)
        .execute(&mut *self.tx)
        .await?;
        Ok(id)
    }

    async fn sample_numbers(&mut self, c: &Sample, ids: &HashMap<String, Uuid>, clock: Clock) -> Result<()> {
        for i in &c.items {
            sqlx::query(
                "insert into items (workspace_id, source, repo, number, kind, title, state, author, updated_at,
                   waits_for, created_at, closed_at, checks)
                 values ($1,'github','mendwell/app',$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(self.ws.0)
            .bind(i.number)
            .bind(&i.kind)
            .bind(&i.title)
            .bind(&i.state)
            .bind(&i.author)
            .bind(clock.at(i.closed.as_ref().or(i.created.as_ref()).unwrap_or(&(0, "09:00".into()))))
            .bind(&i.waits_for)
            .bind(i.created.as_ref().map(|a| clock.at(a)))
            .bind(i.closed.as_ref().map(|a| clock.at(a)))
            .bind(&i.checks)
            .execute(&mut *self.tx)
            .await?;
        }
        self.sample_usage(&c.usage, ids, clock).await?;
        for l in &c.log {
            sqlx::query(
                "insert into activity (workspace_id, person_id, agent, kind, what, created_at)
                 values ($1,$2,$3,$4,$5,$6)",
            )
            .bind(self.ws.0)
            .bind(ids.get(&l.who))
            .bind((!ids.contains_key(&l.who)).then_some(&l.who))
            .bind(&l.kind)
            .bind(&l.what)
            .bind(clock.at(&l.at))
            .execute(&mut *self.tx)
            .await?;
        }
        for (device, place, at) in &c.devices {
            // A session with a random hash. Nobody knows its token, so it only
            // shows in the list.
            sqlx::query(
                "insert into sessions (token_hash, person_id, workspace_id, expires_at, device, place, seen_at)
                 values (decode(md5(random()::text), 'hex'), $1, $2, now() + interval '30 days', $3, $4, $5)",
            )
            .bind(self.me.0)
            .bind(self.ws.0)
            .bind(device)
            .bind(place)
            .bind(clock.at(at))
            .execute(&mut *self.tx)
            .await?;
        }
        for (email, by, at) in &c.invites {
            sqlx::query(
                "insert into links (token_hash, kind, workspace_id, email, role, created_by, created_at, expires_at)
                 values (decode(md5(random()::text), 'hex'), 'invite', $1, $2, 'member', $3, $4, now() + interval '7 days')",
            )
            .bind(self.ws.0)
            .bind(email)
            .bind(ids.get(by))
            .bind(clock.at(at))
            .execute(&mut *self.tx)
            .await?;
        }
        for (name, email, at) in &c.requests {
            sqlx::query(
                "insert into requests (id, workspace_id, email, company, created_at, name) values ($1,$2,$3,$4,$5,$6)",
            )
            .bind(Uuid::now_v7())
            .bind(self.ws.0)
            .bind(email)
            .bind(&c.name)
            .bind(clock.at(at))
            .bind(name)
            .execute(&mut *self.tx)
            .await?;
        }
        Ok(())
    }

    /// Spending for each day of the month, shared out between the people who
    /// asked, and how many questions each of them had.
    async fn sample_usage(&mut self, u: &SampleUsage, ids: &HashMap<String, Uuid>, clock: Clock) -> Result<()> {
        let first = clock.now.date().replace_day(1).unwrap_or(clock.now.date());
        let mut left: Vec<(Uuid, i64)> =
            u.shares.iter().filter_map(|(who, pence)| Some((*ids.get(who)?, *pence))).collect();
        let mut rows: Vec<(Date, &str, Uuid, i64)> = Vec::new();
        for (agent, days) in &u.cost {
            for (n, pence) in days.iter().enumerate() {
                let day = first + Duration::days(i64::try_from(n).unwrap_or(0));
                let mut rest = if day <= clock.now.date() { *pence } else { 0 };
                while rest > 0 {
                    let Some((who, share)) = left.last_mut() else { break };
                    let part = rest.min(*share);
                    rows.push((day, agent, *who, part * 1000));
                    rest -= part;
                    *share -= part;
                    if *share == 0 {
                        left.pop();
                    }
                }
            }
        }
        rows.push((first - Duration::days(5), "claude", Uuid::nil(), u.last_month * 1000));
        for (day, agent, person, cost) in rows {
            sqlx::query(
                "insert into usage (workspace_id, day, agent, model, person_id, cost) values ($1,$2,$3,'sample',$4,$5)",
            )
            .bind(self.ws.0)
            .bind(day)
            .bind(agent)
            .bind(person)
            .bind(cost)
            .execute(&mut *self.tx)
            .await?;
        }
        for (n, (who, questions)) in u.questions.iter().enumerate() {
            sqlx::query(
                "insert into usage (workspace_id, day, agent, model, person_id, runs, finished)
                 values ($1,$2,'teamspace','sample',$3,$4,$5)",
            )
            .bind(self.ws.0)
            .bind(first)
            .bind(ids.get(who))
            .bind(questions)
            .bind(if n == 0 { u.finished } else { 0 })
            .execute(&mut *self.tx)
            .await?;
        }
        Ok(())
    }
}
