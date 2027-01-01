//! Background work: running agents, checking drafts and sending what was
//! approved.

use std::{
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use teamspace_agents::{
    Block, Brief, Limits, Turn, Who,
    prompts::{self, Job as Work, Setting},
    tools,
};
use teamspace_connectors::{SendError, email, github, gitlab};
use teamspace_core::{
    ActionKind, Role, WorkspaceId,
    trust::{Power, Trust},
};
use teamspace_store::{
    Error,
    actions::Action,
    live::Event,
    notices::NewNotice,
    queue::Job,
    runs::{Card, Outcome, Source, Spent},
};
use time::OffsetDateTime;
use tokio::{
    sync::{Notify, mpsc},
    time::MissedTickBehavior,
};
use tokio_util::task::TaskTracker;
use uuid::Uuid;

use crate::{
    Shared, company, demo,
    desk::AgentDesk,
    mail, models,
    rules::{self, Rule},
};

/// After this many tries the person is told.
const MAX_TRIES: i32 = 5;
/// No answer needs longer than this.
const LONGEST: Duration = Duration::from_secs(20 * 60);

/// Starts the workers. Cancel `app.stop`, then wait on the tracker, to end
/// well. The first worker only sends, so an approved message never waits for
/// a slow agent.
pub fn start(app: &Shared, wake: &Arc<Notify>) -> TaskTracker {
    let tracker = TaskTracker::new();
    for n in 0..app.config.workers.max(2) {
        tracker.spawn(work(app.clone(), wake.clone(), n == 0));
    }
    tracker.close();
    tracker
}

async fn work(app: Shared, wake: Arc<Notify>, only_sends: bool) {
    // Where strangers can sign up, no company may keep every worker busy.
    let all = i64::try_from(app.config.workers).unwrap_or(8).max(2);
    let share = if app.config.open_signup { (all / 2).max(1) } else { all };
    while !app.stop.is_cancelled() {
        // Starts to listen before looking, so news in between is not missed.
        let mut news = std::pin::pin!(wake.notified());
        news.as_mut().enable();
        match app.work.take_job(only_sends, share).await {
            Ok(Some(job)) => hold(&app, &job).await,
            Ok(None) => tokio::select! {
                () = app.stop.cancelled() => {}
                () = news => {}
                () = tokio::time::sleep(Duration::from_secs(5)) => {}
            },
            Err(e) => {
                tracing::warn!(error = %e, "could not take work");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

/// Does a job while renewing its lease. If the lease is lost, another server
/// has the job, so this one stops at once.
async fn hold(app: &Shared, job: &Job) {
    let renew = async {
        let mut failed = 0;
        // Three failures take us to the end of the two-minute lease.
        while failed < 3 {
            tokio::time::sleep(Duration::from_secs(30)).await;
            match app.work.renew_job(job).await {
                Ok(true) => failed = 0,
                Ok(false) => return,
                Err(e) => {
                    failed += 1;
                    tracing::warn!(error = %e, "could not renew a job");
                }
            }
        }
    };
    tokio::select! {
        () = renew => tracing::warn!(kind = job.kind, "lost a job to another worker"),
        done = handle(app, job) => match done {
            Ok(Next::End) => log(app.work.end_job(job).await),
            Ok(Next::Later(seconds)) => log(app.work.delay_job(job, seconds).await),
            Err(e) => {
                tracing::error!(error = %e, kind = job.kind, "a job failed");
                // Waits longer each time, up to about ten minutes.
                let wait = 10 << (job.attempts - 1).clamp(0, 6);
                log(app.work.delay_job(job, wait).await);
            }
        },
    }
}

pub(crate) fn log(r: Result<(), Error>) {
    if let Err(e) = r {
        tracing::error!(error = %e, "could not update a job");
    }
}

enum Next {
    End,
    Later(i32),
}

async fn handle(app: &Shared, job: &Job) -> Result<Next, Error> {
    if let Err(e) = active(app, job).await {
        // A person who was removed leaves no work behind that still runs.
        return if matches!(e, Error::NotFound) { Ok(Next::End) } else { Err(e) };
    }
    let result = match job.kind.as_str() {
        "run" => run_agent(app, job).await.map(|()| Next::End),
        "check" => check(app, job).await.map(|()| Next::End),
        "mail" => mail::read_new(app, job).await.map(Next::Later),
        _ => send(app, job).await,
    };
    match result {
        // It was deleted meanwhile, so there is nothing left to do.
        Err(Error::NotFound) => Ok(Next::End),
        other => other,
    }
}

async fn active(app: &Shared, job: &Job) -> Result<(), Error> {
    app.work.scope(job.workspace, job.person).await?.must_be_active().await
}

/// Shows progress on people's screens. Problems here never stop the work.
#[derive(Clone)]
pub struct Speaker {
    app: Shared,
    pub(crate) job: Job,
    words: Option<mpsc::UnboundedSender<Said>>,
}

pub(crate) enum Said {
    Words(String),
    StartAgain,
}

impl Speaker {
    pub(crate) fn new(app: &Shared, job: &Job, words: mpsc::UnboundedSender<Said>) -> Self {
        Self { app: app.clone(), job: job.clone(), words: Some(words) }
    }
    pub async fn tell(&self, e: Event) {
        log(self.app.work.tell(self.job.workspace, e).await);
    }
    pub async fn step(&self, run: Option<Uuid>, room: Option<Uuid>, title: &str, detail: &str, sources: &[Source]) {
        let (Some(run), Some(room)) = (run, room) else { return };
        let save = async {
            let mut s = self.app.work.scope(self.job.workspace, self.job.person).await?;
            s.add_step(run, title, detail, sources).await?;
            s.tell(Event::Run { room, run }).await?;
            s.commit().await
        };
        log(save.await);
    }
    pub fn say(&self, words: &str) {
        if let Some(w) = &self.words {
            let _ = w.send(Said::Words(words.to_owned()));
        }
    }
    pub fn start_again(&self) {
        if let Some(w) = &self.words {
            let _ = w.send(Said::StartAgain);
        }
    }
}

/// Joins words into small groups, about ten a second, so a fast model does
/// not flood the database.
pub(crate) async fn speak(
    app: Shared,
    ws: WorkspaceId,
    room: Uuid,
    run: Uuid,
    mut heard: mpsc::UnboundedReceiver<Said>,
) {
    let (mut at, mut held) = (0, String::new());
    let mut tick = tokio::time::interval(Duration::from_millis(100));
    // Without this, a long silence would be followed by a burst.
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let more = tokio::select! {
            said = heard.recv() => said,
            _ = tick.tick(), if !held.is_empty() => {
                let cut = held.char_indices().map(|(i, _)| i).find(|i| *i >= 3_000).unwrap_or(held.len());
                let rest = held.split_off(cut);
                let text = std::mem::replace(&mut held, rest);
                let letters = text.encode_utf16().count();
                log(app.work.tell(ws, Event::Words { room, run, at, text }).await);
                at += letters;
                continue;
            }
        };
        match more {
            Some(Said::Words(w)) => held.push_str(&w),
            Some(Said::StartAgain) => (at, held) = (0, String::new()),
            // The finished message is about to appear and has every word.
            None => return,
        }
    }
}

#[derive(Default)]
struct End<'a> {
    status: &'a str,
    model: String,
    answer: String,
    error: String,
    outside: bool,
    agent: String,
    cards: Vec<Card>,
}

async fn run_agent(app: &Shared, job: &Job) -> Result<(), Error> {
    let mut s = app.work.scope(job.workspace, job.person).await?;
    let run = s.run(job.about).await?;
    if !s.begin_run(run.id).await? {
        // It was already working when we took it, so a server stopped halfway.
        // Running it again could repeat drafts, so the person decides.
        if run.status == "working" {
            let end = End {
                status: "failed",
                model: String::new(),
                answer: String::new(),
                error: "Teamspace restarted while this was running. Please ask again.".into(),
                outside: run.read_outside,
                agent: run.agent.clone(),
                cards: Vec::new(),
            };
            drop(s);
            return finish(app, job, run.room_id, &end).await;
        }
        return Ok(());
    }
    s.tell(Event::Run { room: run.room_id, run: run.id }).await?;
    let kind = s.room_kind(run.room_id).await?;
    let shared = kind != "ask";
    let ours = s.workspace().await?;
    let person = s.person_by_id(job.person.0).await?;
    let history = s.history(run.room_id, run.created_at, run.thread_id).await?;
    let decisions = saved(&mut s).await?;
    let chosen = models::choose(&mut s, job.workspace, &app.vault, &app.net, &run.agent, None).await;
    let over = match &chosen {
        Ok(Some(c)) => !company::may_spend(&mut s, &c.agent).await?,
        _ => false,
    };
    s.commit().await?;

    let fail = |error: String| End {
        status: "failed",
        model: String::new(),
        answer: String::new(),
        error,
        outside: false,
        agent: run.agent.clone(),
        cards: Vec::new(),
    };
    let end = match chosen {
        Err(why) => fail(why),
        Ok(None) if ours.demo => return demo::answer(app, job, &run).await,
        Ok(None) => without_model(app, job, &run.question, shared.then_some(run.room_id)).await?,
        Ok(Some(_)) if over => fail(teamspace_agents::RunError::Budget.to_string()),
        Ok(Some(c)) => {
            let (tx, rx) = mpsc::unbounded_channel();
            let speaking = tokio::spawn(speak(app.clone(), job.workspace, run.room_id, run.id, rx));
            let speaker = Speaker::new(app, job, tx);
            let desk = AgentDesk {
                app: app.clone(),
                ws: job.workspace,
                me: job.person,
                run: Some(run.id),
                room: Some(run.room_id),
                shown_in: shared.then_some(run.room_id),
                open_room: kind == "open",
                agent: c.agent.clone(),
                model: c.model.name().to_owned(),
                speaker: speaker.clone(),
                first: AtomicBool::new(true),
                price: c.price,
                price_out: c.price_out,
                cache_discount: c.cache_discount,
                cards: std::sync::Mutex::default(),
            };
            let system = prompts::system(
                Work::parse(&run.job).unwrap_or(Work::General),
                &Setting {
                    company: &ours.name,
                    goal: &ours.goal,
                    person: &person.name,
                    today: &today(),
                    decisions: &decisions,
                },
            );
            let trust = if history.iter().any(|l| l.outside) { Trust::Outside } else { Trust::Inside };
            let past: Vec<String> = history.iter().map(|l| format!("{}: {}", l.who, l.body)).collect();
            let ask = if past.is_empty() {
                run.question.clone()
            } else {
                format!(
                    "Earlier in this room:\n{}\n\nThe task, from {}:\n{}",
                    past.join("\n"),
                    person.name,
                    run.question
                )
            };
            let role = Role::parse(&person.role);
            let may = |tool: &str| rules::may_use(&ours.prefs, &c.agent, role, tool);
            let tools: Vec<_> = tools::all().into_iter().filter(|t| may(t.name)).collect();
            let brief = Brief {
                system: &system,
                tools: &tools,
                turns: vec![Turn { who: Who::Person, blocks: vec![Block::Text(ask)] }],
                trust,
            };
            let say = |w: &str| speaker.say(w);
            let work = teamspace_agents::run(&*c.model, &desk, brief, Limits::default(), &say);
            let result = tokio::time::timeout(LONGEST, work).await;
            let cards = desk.cards.lock().map(|c| c.clone()).unwrap_or_default();
            drop((desk, speaker));
            let _ = speaking.await;
            let model = c.model.name().to_owned();
            match result.unwrap_or(Err(teamspace_agents::RunError::TooLong)) {
                Ok(f) => End {
                    status: "done",
                    model,
                    answer: f.answer,
                    error: String::new(),
                    outside: f.trust == Trust::Outside,
                    agent: c.agent,
                    cards,
                },
                Err(e) => End { model, agent: c.agent, outside: true, cards, ..fail(e.to_string()) },
            }
        }
    };
    // Paused and started again meanwhile? Then another worker has it now, and
    // this answer must not end that work.
    if !app.work.renew_job(job).await? {
        return Ok(());
    }
    finish(app, job, run.room_id, &end).await
}

async fn saved(s: &mut teamspace_store::Scope) -> Result<Vec<String>, Error> {
    Ok(s.saved_decisions()
        .await?
        .into_iter()
        .map(|d| if d.why.is_empty() { d.body } else { format!("{} (because: {})", d.body, d.why) })
        .collect())
}

async fn finish(app: &Shared, job: &Job, room: Uuid, end: &End<'_>) -> Result<(), Error> {
    let mut s = app.work.scope(job.workspace, job.person).await?;
    let o = Outcome {
        status: end.status,
        agent: &end.agent,
        model: &end.model,
        answer: &end.answer,
        error: &end.error,
        read_outside: end.outside,
    };
    // False means the person pressed Stop, so nothing more is posted.
    if s.finish_run(job.about, &o).await? {
        if !end.cards.is_empty() {
            s.dress_run(job.about, "", &end.cards, &[]).await?;
        }
        if end.status == "done" && !end.model.is_empty() {
            s.record_usage(&end.agent, &end.model, Spent { finished: true, ..Spent::default() }).await?;
        }
        let text = if end.error.is_empty() { &end.answer } else { &end.error };
        let text: String = text.chars().take(39_000).collect();
        let text = if text.trim().is_empty() { "I have no answer for this." } else { &text };
        let m = s.post_as_agent(room, &end.agent, job.about, text).await?;
        let thread = m.parent_id.map(|p| format!("/{p}")).unwrap_or_default();
        let title = format!("{} answered", models::agent_name(&end.agent));
        let link = format!("room/{room}{thread}");
        let n = NewNotice { kind: "message", title: &title, body: "", link: &link, about: Some(m.id) };
        s.notify(job.person.0, &n).await?;
        s.tell(Event::Message { room }).await?;
    }
    s.tell(Event::Run { room, run: job.about }).await?;
    s.commit().await
}

/// "Friday 2 January 2026", in UTC.
fn today() -> String {
    let d = OffsetDateTime::now_utc().date();
    format!("{} {} {} {}", d.weekday(), d.day(), d.month(), d.year())
}

/// With no model connected, Teamspace still finds things.
async fn without_model(app: &Shared, job: &Job, question: &str, shown_in: Option<Uuid>) -> Result<End<'static>, Error> {
    // Any word may match, because a question holds words nobody wrote down.
    let words: Vec<&str> = question
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 2 && !w.eq_ignore_ascii_case("or"))
        .take(20)
        .collect();
    let mut s = app.work.scope(job.workspace, job.person).await?;
    let hits: Vec<_> = s
        .search(&words.join(" or "), 8, shown_in, true)
        .await?
        .into_iter()
        .filter(|h| h.text.trim() != question.trim())
        .take(6)
        .collect();
    let answer = if hits.is_empty() {
        "I found nothing about this. No AI model is connected, so I can only search. An owner can add one in Settings."
            .to_owned()
    } else {
        let lines: Vec<String> = hits
            .iter()
            .map(|h| format!("- **{}**: {}", h.title, h.text.chars().take(160).collect::<String>().replace('\n', " ")))
            .collect();
        format!(
            "Here is what I found. No AI model is connected, so this is a search, not an answer.\n\n{}",
            lines.join("\n")
        )
    };
    Ok(End {
        status: "done",
        model: "none".into(),
        answer,
        error: String::new(),
        outside: hits.iter().any(|h| h.outside),
        agent: "teamspace".into(),
        cards: Vec::new(),
    })
}

/// A second agent reads a draft before the person approves it.
async fn check(app: &Shared, job: &Job) -> Result<(), Error> {
    let mut s = app.work.scope(job.workspace, job.person).await?;
    let a = s.action(job.about).await?;
    let author = match a.run_id {
        Some(r) => s.run(r).await.map(|r| r.agent).ok(),
        None => None,
    };
    let ours = s.workspace().await?;
    let person = s.person_by_id(job.person.0).await?;
    let decisions = saved(&mut s).await?;
    let chosen = models::choose(&mut s, job.workspace, &app.vault, &app.net, "teamspace", author.as_deref()).await;
    let over = match &chosen {
        Ok(Some(c)) => !company::may_spend(&mut s, &c.agent).await?,
        _ => false,
    };
    s.commit().await?;
    let note = match chosen {
        _ if job.attempts > 1 => "The check was interrupted. Please try again.".to_owned(),
        Err(why) => why,
        Ok(None) => "Connect an AI model in Settings to use this.".to_owned(),
        Ok(Some(_)) if over => teamspace_agents::RunError::Budget.to_string(),
        Ok(Some(c)) => {
            let system = prompts::system(
                Work::Check,
                &Setting {
                    company: &ours.name,
                    goal: &ours.goal,
                    person: &person.name,
                    today: &today(),
                    decisions: &decisions,
                },
            );
            let speaker = Speaker { app: app.clone(), job: job.clone(), words: None };
            let desk = AgentDesk {
                app: app.clone(),
                ws: job.workspace,
                me: job.person,
                run: None,
                room: None,
                shown_in: None,
                open_room: false,
                agent: c.agent.clone(),
                model: c.model.name().to_owned(),
                speaker,
                first: AtomicBool::new(true),
                price: c.price,
                price_out: c.price_out,
                cache_discount: c.cache_discount,
                cards: std::sync::Mutex::default(),
            };
            let only_reading: Vec<_> = tools::all()
                .into_iter()
                .filter(|t| t.power == Power::Read && t.name != "stop_for_conflict")
                .filter(|t| rules::may_use(&ours.prefs, &c.agent, Role::parse(&person.role), t.name))
                .collect();
            let ask = format!(
                "Check this {} before it is sent.\n\nTo: {}\nSubject: {}\n\n{}",
                a.kind.replace('_', " "),
                a.target,
                a.subject,
                a.body
            );
            let brief = Brief {
                system: &system,
                tools: &only_reading,
                turns: vec![Turn { who: Who::Person, blocks: vec![Block::Text(ask)] }],
                trust: Trust::Outside,
            };
            match teamspace_agents::run(&*c.model, &desk, brief, Limits { rounds: 6, tokens: 100_000 }, &|_| ()).await {
                Ok(f) => f.answer,
                Err(e) => e.to_string(),
            }
        }
    };
    let mut s = app.work.scope(job.workspace, job.person).await?;
    s.save_check(&a, &note).await?;
    s.tell(Event::Actions { person: job.person.0 }).await?;
    s.commit().await
}

/// Sends one approved draft, once.
async fn send(app: &Shared, job: &Job) -> Result<Next, Error> {
    let mut s = app.work.scope(job.workspace, job.person).await?;
    let Some(a) = s.claim_send(job.about).await? else {
        s.tell(Event::Actions { person: job.person.0 }).await?;
        s.commit().await?;
        return Ok(Next::End);
    };
    s.commit().await?;

    let (status, result, next) = match deliver(app, job, &a).await {
        Ok(link) => ("sent", link, Next::End),
        Err(SendError::TryAgain(why)) if job.attempts < MAX_TRIES => {
            ("approved", format!("{why} Trying again soon."), Next::Later(10 * job.attempts * job.attempts))
        }
        Err(SendError::TryAgain(why) | SendError::Refused(why)) => ("failed", why, Next::End),
        Err(SendError::Unsure(why)) => ("unsure", format!("{why} Check before you send it again."), Next::End),
    };
    let mut s = app.work.scope(job.workspace, job.person).await?;
    s.end_send(a.id, status, &result).await?;
    let what = crate::api::what_left(&a);
    match status {
        "sent" => s.note("agents", &format!("sent {what}")).await?,
        "approved" => {}
        _ => s.note_about(a.owner_id, &format!("tried to send {what}"), "failed").await?,
    }
    s.tell(Event::Actions { person: job.person.0 }).await?;
    s.commit().await?;
    Ok(next)
}

/// The only place that lets something leave. The approval is checked here,
/// right before sending, against the exact text being sent.
async fn deliver(app: &Shared, job: &Job, a: &Action) -> Result<String, SendError> {
    let refused = |e: String| SendError::Refused(e);
    let ours = |e: Error| {
        tracing::error!(error = %e, "preparing to send");
        SendError::TryAgain("Teamspace had a problem.".into())
    };
    let yes = a.approval().ok_or_else(|| refused("This was not approved.".into()))?;
    let second = a.second();
    let mut s = app.work.scope(job.workspace, job.person).await.map_err(ours)?;
    s.must_be_active().await.map_err(ours)?;
    // The rules may have changed since the yes.
    match rules::for_draft(&mut s, a).await.map_err(ours)? {
        Rule::Never => return Err(refused("Your company does not let agents write what you send.".into())),
        Rule::Admin if second.is_none() => {
            return Err(refused("Your company now asks for a second yes. Please approve it again.".into()));
        }
        _ => {}
    }
    let (draft, now) = (a.draft().map_err(ours)?, OffsetDateTime::now_utc());
    let ready = match &second {
        None => draft.authorise(&yes, now),
        Some(second) => {
            let p = s.person_by_id(second.approver.0).await.map_err(ours)?;
            if p.removed || p.role == "member" {
                return Err(refused("The person who gave the second yes is not an admin any more.".into()));
            }
            draft.authorise_with(&yes, second, now)
        }
    };
    let ready = ready.map_err(|e| refused(e.to_string()))?;
    let d = ready.content();
    let kind = match d.kind {
        ActionKind::Email => "email",
        ActionKind::GithubIssue | ActionKind::GithubComment => "github",
        ActionKind::GitlabIssue | ActionKind::GitlabComment => "gitlab",
    };
    let own = company::mailbox_kind(job.person);
    // A person's own Gmail comes first, so people see who really wrote.
    let found = match (kind, s.connection(&own).await) {
        ("email", Ok(c)) => Ok(c),
        _ => s.connection(kind).await,
    };
    let c = match found {
        Err(Error::NotFound) => {
            return Err(refused(format!("{kind} is not connected. An owner can connect it in Settings.")));
        }
        c => c.map_err(ours)?,
    };
    drop(s);
    let secret = models::open_secret(&app.vault, job.workspace, &c).map_err(refused)?;
    let base = models::setting(&c, "base");
    match kind {
        "email" => {
            let server = if c.kind == own {
                mail::sender(&c).map_err(refused)?
            } else {
                models::mail_server(&c).map_err(refused)?
            };
            email::send(&app.net, &server, &secret.key, &a.id.to_string(), &d.target, &d.subject, &d.body).await
        }
        "github" => github::send(&app.net, base.as_deref(), &secret.key, &d.target, &d.subject, &d.body).await,
        _ => {
            let base = base.unwrap_or_else(|| "https://gitlab.com".into());
            gitlab::send(&app.net, &base, &secret.key, &d.target, &d.subject, &d.body).await
        }
    }
}
