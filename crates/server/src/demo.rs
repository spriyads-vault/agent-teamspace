//! The sample company. `teamspace demo` creates it, so people can try the app
//! without a key. Its answers are written in advance, and nothing it does
//! leaves the server.

use std::time::Duration;

use serde::Deserialize;
use teamspace_store::{
    Error,
    live::Event,
    queue::Job,
    runs::{Card, Outcome, Run, Source},
    work::{ReviewState, Work},
};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::{
    Shared,
    company::agreement_changed,
    worker::{Speaker, speak},
};

#[derive(Deserialize)]
struct Answer {
    /// The answer fits when the question holds a word from every group.
    words: Vec<Vec<String>>,
    think: String,
    steps: Vec<Step>,
    text: String,
    cards: Vec<String>,
    chips: Vec<String>,
    /// What changes in the sample company afterwards.
    #[serde(default)]
    then: String,
}

#[derive(Deserialize)]
struct Step {
    title: String,
    detail: String,
    sources: Vec<Source>,
}

const ANSWERS: &str = include_str!("../demo/answers.json");
const NEW_VERSION: &str = include_str!("../demo/halden-nda-3.txt");

fn find(question: &str) -> Result<Answer, Error> {
    let q = question.to_lowercase();
    let all: Vec<Answer> =
        serde_json::from_str(ANSWERS).map_err(|_| Error::Refused("The sample answers are broken."))?;
    let fits = |a: &Answer| a.words.iter().all(|group| group.iter().any(|w| q.contains(w.as_str())));
    all.into_iter().find(fits).ok_or(Error::NotFound)
}

/// Answers like a real agent would, step by step and word by word.
///
/// # Errors
/// If the database fails.
pub async fn answer(app: &Shared, job: &Job, run: &Run) -> Result<(), Error> {
    let a = find(&run.question)?;
    let (tx, rx) = mpsc::unbounded_channel();
    let speaker = Speaker::new(app, job, tx);
    let mut s = app.work.scope(job.workspace, job.person).await?;
    s.dress_run(run.id, &a.think, &[], &[]).await?;
    s.tell(Event::Run { room: run.room_id, run: run.id }).await?;
    s.commit().await?;
    pause(1300).await;
    for (n, step) in a.steps.iter().enumerate() {
        if stopped(app, job, run.id).await? {
            return Ok(());
        }
        speaker.step(Some(run.id), Some(run.room_id), &step.title, &step.detail, &step.sources).await;
        pause(if n % 2 == 0 { 1400 } else { 1050 }).await;
    }
    let speaking = tokio::spawn(speak(app.clone(), job.workspace, run.room_id, run.id, rx));
    for word in a.text.split_inclusive(' ') {
        speaker.say(word);
        pause(28).await;
    }
    drop(speaker);
    let _ = speaking.await;

    let mut s = app.work.scope(job.workspace, job.person).await?;
    // "work:Jonas Weber" names an item by its first line, because ids differ.
    let work = s.work().await?;
    let tasks = s.runs(None).await?;
    let card = |c: &String| {
        let (kind, name) = c.split_once(':').unwrap_or((c, ""));
        let id = match kind {
            "work" => work.iter().find(|r| title(&r.work) == name).map(|r| r.id.to_string()),
            "run" => tasks.iter().find(|t| t.title == name).map(|t| t.id.to_string()),
            _ => Some(name.to_owned()),
        };
        id.map(|id| Card { kind: kind.to_owned(), id })
    };
    let cards: Vec<Card> = a.cards.iter().filter_map(card).collect();
    s.dress_run(run.id, &a.think, &cards, &a.chips).await?;
    // Nobody pressed Stop, so the answer counts.
    let agent = if run.agent == "teamspace" { "teamspace" } else { &run.agent };
    let o = Outcome { status: "done", agent, model: "sample", answer: &a.text, error: "", read_outside: false };
    if s.finish_run(run.id, &o).await? {
        s.post_as_agent(run.room_id, agent, run.id, &a.text).await?;
        s.tell(Event::Message { room: run.room_id }).await?;
        afterwards(&mut s, &a.then).await?;
    }
    s.tell(Event::Run { room: run.room_id, run: run.id }).await?;
    s.commit().await
}

async fn stopped(app: &Shared, job: &Job, run: Uuid) -> Result<bool, Error> {
    Ok(app.work.scope(job.workspace, job.person).await?.run(run).await?.status != "working")
}

/// The first thing a person reads on a card.
fn title(w: &Work) -> &str {
    match w {
        Work::Mail { name, .. } => name,
        Work::Agreement { company, .. } => company,
        Work::Review { title, .. } => title,
        _ => "",
    }
}

async fn afterwards(s: &mut teamspace_store::Scope, then: &str) -> Result<(), Error> {
    match then {
        "new_version" => {
            let Some(d) = s.docs().await?.into_iter().find(|d| d.kind == "agreement") else { return Ok(()) };
            let by = teamspace_store::knowledge::Writer { name: "Claude", read_outside: false };
            let d = s.save_doc(d.id, d.version, &d.title, NEW_VERSION, by).await?;
            agreement_changed(s, d.id, d.version, "Claude").await?;
            s.tell(Event::Docs).await
        }
        "proven" => {
            for r in s.work().await? {
                let mut work = r.work;
                let Work::Review { claims, state, .. } = &mut work else { continue };
                for c in claims.iter_mut().filter(|c| !c.proven) {
                    c.proven = true;
                    "The same person now gets one email with both".clone_into(&mut c.test);
                }
                *state = ReviewState::Open;
                s.save_work(r.id, &work).await?;
            }
            s.tell(Event::Work).await
        }
        _ => Ok(()),
    }
}

async fn pause(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

/// Creates the sample company. Returns the password for all six people.
///
/// # Errors
/// If it is already here, or the database fails.
pub async fn create(app: &Shared, now: time::OffsetDateTime) -> Result<String, Error> {
    let password = crate::auth::new_token().chars().take(16).collect::<String>();
    let hash = crate::auth::hash_password(app, password.clone())
        .await
        .map_err(|_| Error::Refused("The password could not be prepared."))?;
    app.store.create_sample(include_str!("../demo/company.json"), &hash, now).await?;
    Ok(password)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_suggested_question_has_its_own_answer() {
        let all: Vec<super::Answer> = serde_json::from_str(super::ANSWERS).unwrap();
        for q in all.iter().flat_map(|a| &a.chips) {
            assert!(!super::find(q).unwrap().words.is_empty(), "{q}");
        }
    }
}
