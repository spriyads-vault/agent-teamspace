//! Tests for the agent loop: limits, trust, stopping, and a busy model.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Mutex;

use async_trait::async_trait;
use serde_json::{Value, json};
use teamspace_agents::prompts::{Job, Setting, system};
use teamspace_agents::{
    Block, Brief, Desk, Failed, Limits, Model, ModelError, Reply, Request, RunError, Stop, ToolAnswer, Turn, Used, Who,
    Words, run, tools,
};
use teamspace_core::trust::Trust;

struct Script(Mutex<Vec<Result<Reply, ModelError>>>, Mutex<Vec<String>>);
#[async_trait]
impl Model for Script {
    fn name(&self) -> &str {
        "script"
    }
    async fn reply(&self, r: &Request<'_>, _: Words<'_>) -> Result<Reply, Failed> {
        if let Some(Turn { blocks, .. }) = r.turns.last() {
            for b in blocks {
                if let Block::Result { text, .. } = b {
                    self.1.lock().unwrap().push(text.clone());
                }
            }
        }
        let mut s = self.0.lock().unwrap();
        let next =
            if s.len() > 1 { s.remove(0) } else { s[0].as_ref().map(Clone::clone).map_err(|_| ModelError::Refused) };
        next.map_err(Failed::from)
    }
}
fn says(blocks: Vec<Block>, stop: Stop) -> Result<Reply, ModelError> {
    Ok(Reply { blocks, stop, used: Used { input: 10, output: 10, cached: 0 } })
}
fn call(name: &str) -> Block {
    Block::Call { id: name.into(), name: name.into(), input: json!({}) }
}
#[derive(Default)]
struct Room {
    used: Mutex<Vec<String>>,
    broke: bool,
    stopped: bool,
    /// The person presses Stop after this many looks.
    stop_after: Option<usize>,
    looks: Mutex<usize>,
    refused: Mutex<Vec<String>>,
    spent: Mutex<Vec<(i64, i64)>>,
}
#[async_trait]
impl Desk for Room {
    async fn use_tool(&self, name: &str, _: &Value, _: Trust) -> ToolAnswer {
        self.used.lock().unwrap().push(name.into());
        let trust = if name == "search" { Trust::Outside } else { Trust::Inside };
        ToolAnswer { trust, halt: name == "stop_for_conflict", ..ToolAnswer::ok("found") }
    }
    async fn refused(&self, name: &str) {
        self.refused.lock().unwrap().push(name.into());
    }
    async fn spent(&self, used: Used) -> bool {
        self.spent.lock().unwrap().push((used.input, used.output));
        !self.broke
    }
    async fn may_continue(&self) -> bool {
        let mut n = self.looks.lock().unwrap();
        *n += 1;
        !self.stopped && self.stop_after.is_none_or(|most| *n <= most)
    }
    async fn new_text(&self) {}
}
async fn go(
    replies: Vec<Result<Reply, ModelError>>,
    desk: &Room,
) -> (Result<teamspace_agents::Finished, RunError>, Vec<String>) {
    let model = Script(Mutex::new(replies), Mutex::default());
    let turns = vec![Turn { who: Who::Person, blocks: vec![Block::Text("hi".into())] }];
    let r = run(
        &model,
        desk,
        Brief { system: "", tools: &tools::all(), turns, trust: Trust::Inside },
        Limits::default(),
        &|_| (),
    )
    .await;
    (r, model.1.into_inner().unwrap())
}

#[tokio::test]
async fn after_reading_outside_text_it_cannot_change_a_page_but_can_still_draft() {
    let desk = Room::default();
    let (r, told) = go(
        vec![
            says(vec![call("search")], Stop::Tools),
            says(vec![call("edit_page"), call("draft_email")], Stop::Tools),
            says(vec![Block::Text("Done".into())], Stop::Done),
        ],
        &desk,
    )
    .await;
    assert_eq!(r.unwrap().trust, Trust::Outside);
    assert_eq!(*desk.used.lock().unwrap(), ["search", "draft_email"]);
    assert!(told[1].starts_with("Refused"));
    assert_eq!(*desk.refused.lock().unwrap(), ["edit_page"], "and it is written down");
}

#[tokio::test]
async fn trust_drops_even_inside_one_reply() {
    let desk = Room::default();
    let _ = go(vec![says(vec![call("search"), call("edit_page")], Stop::Tools), says(vec![], Stop::Done)], &desk).await;
    assert_eq!(*desk.used.lock().unwrap(), ["search"]);
}

#[tokio::test]
async fn it_stops_at_every_limit() {
    let endless = || vec![says(vec![call("read_page")], Stop::Tools)];
    let desk = Room::default();
    assert!(matches!(go(endless(), &desk).await.0, Err(RunError::TooManySteps)));
    assert_eq!(desk.used.lock().unwrap().len(), Limits::default().rounds);
    assert!(matches!(go(endless(), &Room { broke: true, ..Room::default() }).await.0, Err(RunError::Budget)));
    assert!(matches!(go(endless(), &Room { stopped: true, ..Room::default() }).await.0, Err(RunError::Stopped)));
}

#[tokio::test]
async fn a_conflict_ends_the_run_and_later_tools_do_not_run() {
    let desk = Room::default();
    let (r, _) = go(vec![says(vec![call("stop_for_conflict"), call("draft_email")], Stop::Tools)], &desk).await;
    assert_eq!(r.unwrap().answer, "found");
    assert_eq!(*desk.used.lock().unwrap(), ["stop_for_conflict"]);
}

#[tokio::test]
async fn unknown_tools_and_paid_answers() {
    let desk = Room::default();
    let (_, told) = go(vec![says(vec![call("delete_everything")], Stop::Tools), says(vec![], Stop::Done)], &desk).await;
    assert_eq!(told, ["There is no such tool."]);
    let (r, _) =
        go(vec![says(vec![Block::Text("Paid".into())], Stop::Done)], &Room { broke: true, ..Room::default() }).await;
    assert_eq!(r.unwrap().answer, "Paid");
}

#[tokio::test(start_paused = true)]
async fn a_busy_model_is_tried_again_but_a_refused_key_is_not() {
    let desk = Room::default();
    let (r, _) = go(
        vec![Err(ModelError::Busy), Err(ModelError::Unreachable), says(vec![Block::Text("Ok".into())], Stop::Done)],
        &desk,
    )
    .await;
    assert_eq!(r.unwrap().answer, "Ok");
    let (r, _) = go(vec![Err(ModelError::Key), says(vec![], Stop::Done)], &desk).await;
    assert!(matches!(r, Err(RunError::Model(ModelError::Key))));
}

#[tokio::test]
async fn stop_works_between_two_tools_of_one_reply() {
    let desk = Room { stop_after: Some(2), ..Room::default() };
    let (r, _) = go(vec![says(vec![call("read_page"), call("draft_email")], Stop::Tools)], &desk).await;
    assert!(matches!(r, Err(RunError::Stopped)));
    assert_eq!(*desk.used.lock().unwrap(), ["read_page"]);
}

#[tokio::test]
async fn a_run_ends_when_it_used_too_many_tokens() {
    let big = |n| {
        Ok(Reply { blocks: vec![call("read_page")], stop: Stop::Tools, used: Used { input: n, output: n, cached: 0 } })
    };
    let most = Limits::default().tokens;
    let desk = Room::default();
    // Exactly the limit is still allowed. One more round goes over it.
    let (r, _) = go(vec![big(most / 2), big(1), says(vec![], Stop::Done)], &desk).await;
    assert!(matches!(r, Err(RunError::TooManySteps)));
    assert_eq!(desk.used.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn tokens_are_estimated_when_a_server_does_not_say() {
    let desk = Room::default();
    let silent = Reply {
        blocks: vec![Block::Text("x".repeat(400))],
        stop: Stop::Done,
        used: Used { input: 0, output: 0, cached: 0 },
    };
    go(vec![Ok(silent)], &desk).await.0.unwrap();
    // The question is "hi", so about one token went in and a hundred came out.
    assert_eq!(*desk.spent.lock().unwrap(), [(1, 101)]);
    let desk = Room::default();
    go(vec![says(vec![], Stop::Done)], &desk).await.0.unwrap();
    assert_eq!(*desk.spent.lock().unwrap(), [(10, 10)]);
}

struct AlwaysFails(fn() -> Failed, Mutex<u32>);
#[async_trait]
impl Model for AlwaysFails {
    fn name(&self) -> &str {
        "broken"
    }
    async fn reply(&self, _: &Request<'_>, _: Words<'_>) -> Result<Reply, Failed> {
        *self.1.lock().unwrap() += 1;
        Err((self.0)())
    }
}

#[tokio::test(start_paused = true)]
async fn it_gives_up_after_four_tries_and_pays_for_each() {
    let run_it = async |fail: fn() -> Failed, desk: &Room| {
        let model = AlwaysFails(fail, Mutex::new(0));
        let turns = vec![Turn { who: Who::Person, blocks: vec![Block::Text("hi".into())] }];
        let start = tokio::time::Instant::now();
        let brief = Brief { system: "", tools: &[], turns, trust: Trust::Inside };
        let r = run(&model, desk, brief, Limits::default(), &|_| ()).await;
        (r.err().unwrap(), *model.1.lock().unwrap(), start.elapsed().as_secs())
    };
    let cut = || Failed { error: ModelError::Broken, used: Used { input: 7, output: 0, cached: 0 } };
    let desk = Room::default();
    let (e, tries, seconds) = run_it(cut, &desk).await;
    assert!(matches!(e, RunError::Model(ModelError::Broken)));
    assert_eq!((tries, seconds), (4, 1 + 3 + 9));
    assert_eq!(*desk.spent.lock().unwrap(), [(7, 0); 4]);
    // With no money left it does not try again.
    let (e, tries, _) = run_it(cut, &Room { broke: true, ..Room::default() }).await;
    assert!(matches!(e, RunError::Budget));
    assert_eq!(tries, 1);
    // Nor after Stop.
    let (e, tries, _) = run_it(cut, &Room { stop_after: Some(1), ..Room::default() }).await;
    assert!(matches!(e, RunError::Stopped));
    assert_eq!(tries, 1);
}

/// The rules and tools are sent with every request, so their size is a cost
/// that every company pays all day.
#[test]
fn the_fixed_part_of_a_request_stays_small() {
    let s =
        Setting { company: "Mendwell", goal: "40 active cafés", person: "Priya", today: "Wednesday", decisions: &[] };
    let rules = system(Job::General, &s).len();
    let tools: usize = tools::all().iter().map(|t| t.name.len() + t.about.len() + t.input.to_string().len()).sum();
    println!("rules {rules}, tools {tools}");
    assert!(rules < 2_500 && tools < 6_500, "rules {rules}, tools {tools}");
}
