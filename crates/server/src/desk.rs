//! What happens when an agent uses a tool. Each tool runs as the person who
//! asked, in its own transaction, so an agent can never see more than they can.

use async_trait::async_trait;
use serde_json::Value;
use teamspace_agents::{Desk, ToolAnswer, Used};
use teamspace_connectors::{Target, email::is_address};
use teamspace_core::{ActionKind, PersonId, Role, WorkspaceId, trust::Trust};
use teamspace_store::{
    Error, Scope,
    actions::NewAction,
    knowledge::{Hit, Writer},
    live::Event,
    notices::NewNotice,
    runs::{Card, Source, Spent},
    settings::Did,
};
use uuid::Uuid;

use crate::{
    Shared, company,
    models::{self, agent_name},
    rules,
    worker::Speaker,
};

/// A page this long is cut before a model reads it, to save tokens.
const PAGE: usize = 60_000;

pub struct AgentDesk {
    pub app: Shared,
    pub ws: WorkspaceId,
    pub me: PersonId,
    /// `None` when checking a draft, which is not a run people can open.
    pub run: Option<Uuid>,
    pub room: Option<Uuid>,
    /// Set when other people will read the answer. Limits what can be found.
    pub shown_in: Option<Uuid>,
    /// True when the whole company can read the room.
    pub open_room: bool,
    pub agent: String,
    pub model: String,
    pub speaker: Speaker,
    pub first: std::sync::atomic::AtomicBool,
    /// Thousandths of a penny for each token. Zero when unknown.
    pub price: i64,
    pub price_out: i64,
    /// Cached tokens cost this many times less.
    pub cache_discount: i64,
    /// Collected while it works, and shown under the answer.
    pub cards: std::sync::Mutex<Vec<Card>>,
}

fn arg<'a>(v: &'a Value, name: &str) -> &'a str {
    v.get(name).and_then(Value::as_str).unwrap_or_default().trim()
}

fn cut(text: &str, most: usize) -> &str {
    text.char_indices().nth(most).and_then(|(i, _)| text.get(..i)).unwrap_or(text)
}

/// Decisions go into every agent's instructions, one on each line. A line break
/// in one could pass for an instruction of its own.
#[must_use]
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Done {
    answer: ToolAnswer,
    step: (String, String),
    tell: Option<Event>,
    /// Where it looked, to show under the step.
    sources: Vec<Source>,
    /// What to show under the answer.
    card: Option<Card>,
    /// A rule stopped it, which goes into the activity log as such.
    blocked: bool,
}
impl Done {
    fn card(self, kind: &str, id: impl ToString) -> Self {
        Self { card: Some(Card { kind: kind.into(), id: id.to_string() }), ..self }
    }
}

/// How many results came from each place, in the order people know them by.
fn sources(hits: &[Hit]) -> Vec<Source> {
    [("message", "Rooms"), ("doc", "Pages"), ("decision", "Decisions"), ("item", "Code")]
        .into_iter()
        .map(|(kind, name)| (name, hits.iter().filter(|h| h.kind == kind).count()))
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| Source { name: name.into(), count: n.to_string() })
        .collect()
}
fn done(answer: ToolAnswer, title: &str, detail: impl Into<String>, tell: Option<Event>) -> Done {
    Done { answer, step: (title.into(), detail.into()), tell, sources: Vec::new(), card: None, blocked: false }
}
fn wrong(why: &str) -> Done {
    done(ToolAnswer::failed(why), "Tried something that did not fit", why, None)
}
fn blocked(why: &str) -> Done {
    Done { blocked: true, ..done(ToolAnswer::failed(why), "Was stopped by a rule", why, None) }
}

/// For the activity log: what was done, and what was tried. Everyone who runs
/// the company can read it, so it never says what was found or written.
fn in_the_log(tool: &str) -> Option<(&'static str, &'static str)> {
    Some(match tool {
        "search" => ("searched the company", "tried to search the company"),
        "read_page" => ("read a page", "tried to read a page"),
        "create_page" => ("wrote a page", "tried to write a page"),
        "edit_page" => ("changed a page", "tried to change a page"),
        "draft_email" => ("prepared an email", "tried to prepare an email"),
        "draft_code_item" => ("prepared an issue or comment", "tried to prepare an issue or comment"),
        "suggest_decision" => ("suggested a decision", "tried to suggest a decision"),
        "stop_for_conflict" => ("stopped at a saved decision", "tried to stop at a saved decision"),
        _ => return None,
    })
}

impl AgentDesk {
    /// Tells the person who asked that something needs them.
    async fn tell_owner(&self, s: &mut Scope, kind: &str, what: &str, body: &str, link: &str) -> Result<(), Error> {
        let title = format!("{} {what}", agent_name(&self.agent));
        s.notify(self.me.0, &NewNotice { kind, title: &title, body, link, about: None }).await
    }

    /// The work is done by now, so a problem with the log only goes to the
    /// server's own log.
    async fn write_down(&self, tool: &str, outcome: &str) {
        let Some((did, tried)) = in_the_log(tool) else { return };
        let what = if outcome == "done" { did } else { tried };
        let save = async {
            let mut s = self.app.work.scope(self.ws, self.me).await?;
            s.agent_did(&Did { agent: &self.agent, what, outcome }).await?;
            s.commit().await
        };
        if let Err(e) = save.await {
            tracing::error!(error = %e, tool, outcome, "the activity log could not be written");
        }
    }

    async fn work(&self, name: &str, v: &Value, trust: Trust) -> Result<Done, Error> {
        let mut s = self.app.work.scope(self.ws, self.me).await?;
        // Asked again for each tool, so a new rule counts for work under way.
        let role = Role::parse(&s.person_by_id(self.me.0).await?.role);
        if !rules::may_use(&s.workspace().await?.prefs, &self.agent, role, name) {
            return Ok(blocked("The company's rules do not allow this. Tell the person, and do not try another way."));
        }
        let by = Writer { name: &self.agent, read_outside: trust == Trust::Outside };
        let mine = Some(Event::Actions { person: self.me.0 });
        let d = match name {
            "search" => {
                let words = arg(v, "words");
                let hits = s.search(words, 12, self.shown_in, true).await?;
                let trust = if hits.iter().any(|h| h.outside) { Trust::Outside } else { Trust::Inside };
                let text = if hits.is_empty() {
                    "Nothing found.".into()
                } else {
                    serde_json::to_string(&hits).unwrap_or_default()
                };
                let found = if hits.len() == 1 { "1 result".to_owned() } else { format!("{} results", hits.len()) };
                let used: Vec<Uuid> =
                    hits.iter().filter(|h| h.kind == "decision").filter_map(|h| h.id.parse().ok()).collect();
                s.count_uses(&used).await?;
                let d = done(
                    ToolAnswer { trust, ..ToolAnswer::ok(text) },
                    &format!("Searched for “{}”", cut(words, 80)),
                    found,
                    None,
                );
                Done { sources: sources(&hits), ..d }
            }
            "read_page" => {
                let Ok(id) = arg(v, "id").parse() else { return Ok(wrong("That is not a page id. Search first.")) };
                let p = s.doc(id).await?;
                if self.shown_in.is_some() && p.private {
                    return Ok(blocked("This page is private, and others can read this room."));
                }
                let trust = if p.read_outside { Trust::Outside } else { Trust::Inside };
                let mut text = format!(
                    "Version {}
Title: {}

{}",
                    p.version,
                    p.title,
                    cut(&p.body, PAGE)
                );
                if p.body.chars().count() > PAGE {
                    text.push_str(
                        "

[The page is longer. You can only see the start, so you cannot edit it.]",
                    );
                }
                done(ToolAnswer { trust, ..ToolAnswer::ok(text) }, "Read a page", p.title, None)
            }
            "create_page" => {
                let kind = if arg(v, "kind") == "agreement" { "agreement" } else { "page" };
                let p = s.create_doc(cut(arg(v, "title"), 200), kind, arg(v, "body"), by).await?;
                done(
                    ToolAnswer::ok(format!("Created page {} (private until shared).", p.id)),
                    "Wrote a page",
                    p.title,
                    Some(Event::Docs),
                )
                .card("page", p.id)
            }
            "edit_page" => {
                let (Ok(id), Ok(version)) = (arg(v, "id").parse(), arg(v, "version").parse()) else {
                    return Ok(wrong("Read the page first, then use its id and version."));
                };
                let old = s.doc(id).await?;
                let private = old.private;
                if self.shown_in.is_some() && private {
                    return Ok(blocked("This page is private, and others can read this room."));
                }
                if old.body.chars().count() > PAGE {
                    return Ok(wrong("This page is too long for you to replace, because you cannot see all of it."));
                }
                // This run may have read private things. Written on a page that
                // everyone sees, they would no longer be private.
                if !private && !self.open_room {
                    return Ok(blocked(
                        "Everyone can see this page, and this conversation is private. Write your version as a new page, and the person will decide.",
                    ));
                }
                let p = s.save_doc(id, version, cut(arg(v, "title"), 200), arg(v, "body"), by).await?;
                company::agreement_changed(&mut s, p.id, p.version, &agent_name(&self.agent)).await?;
                done(
                    ToolAnswer::ok(format!("Saved as version {}.", p.version)),
                    "Changed a page",
                    p.title,
                    Some(Event::Docs),
                )
                .card("page", p.id)
            }
            "draft_email" => {
                let to = arg(v, "to");
                if !is_address(to) {
                    return Ok(wrong("That is not one email address. Ask the person for it."));
                }
                let a = NewAction {
                    kind: ActionKind::Email,
                    target: to,
                    subject: arg(v, "subject"),
                    body: arg(v, "body"),
                    run: self.run,
                    read_outside: by.read_outside,
                    agent: Some(&self.agent),
                };
                let made = s.add_action(&a).await?;
                self.tell_owner(&mut s, "approval", "waits for your yes", a.subject, &format!("emails/{}", made.id))
                    .await?;
                done(
                    ToolAnswer::ok("The draft is waiting for the person's approval. It was not sent."),
                    "Prepared an email",
                    to,
                    mine,
                )
                .card("draft", made.id)
            }
            "draft_code_item" => {
                let target = arg(v, "target");
                let Some(t) = Target::parse(target) else {
                    return Ok(wrong("Write the target as owner/name or owner/name#12."));
                };
                let kind = match (arg(v, "where"), t.number.is_some()) {
                    ("github", false) => ActionKind::GithubIssue,
                    ("github", true) => ActionKind::GithubComment,
                    ("gitlab", false) => ActionKind::GitlabIssue,
                    ("gitlab", true) => ActionKind::GitlabComment,
                    _ => return Ok(wrong("Say github or gitlab.")),
                };
                let a = NewAction {
                    kind,
                    target,
                    subject: arg(v, "title"),
                    body: arg(v, "body"),
                    run: self.run,
                    read_outside: by.read_outside,
                    agent: Some(&self.agent),
                };
                let made = s.add_action(&a).await?;
                self.tell_owner(&mut s, "approval", "waits for your yes", a.subject, &format!("emails/{}", made.id))
                    .await?;
                done(
                    ToolAnswer::ok("The draft is waiting for the person's approval. It was not posted."),
                    "Prepared a code item",
                    target,
                    mine,
                )
                .card("draft", made.id)
            }
            "suggest_decision" => {
                s.suggest_decision(&one_line(arg(v, "decision")), &one_line(arg(v, "why")), by).await?;
                done(
                    ToolAnswer::ok("Suggested. The person will confirm it."),
                    "Suggested a decision",
                    arg(v, "decision"),
                    Some(Event::Decisions),
                )
            }
            "stop_for_conflict" => {
                self.tell_owner(&mut s, "conflict", "stopped at a decision", arg(v, "decision"), "decisions").await?;
                let text = format!(
                    "I stopped, because this goes against a saved decision.\n\n**You decided:** {}\n\n**The problem:** {}\n\nTell me to keep the decision, or change it in Decisions and ask me again.",
                    arg(v, "decision"),
                    arg(v, "problem")
                );
                done(
                    ToolAnswer { halt: true, ..ToolAnswer::ok(text) },
                    "Stopped at a saved decision",
                    arg(v, "decision"),
                    None,
                )
            }
            _ => wrong("There is no such tool."),
        };
        s.commit().await?;
        Ok(d)
    }
}

#[async_trait]
impl Desk for AgentDesk {
    async fn use_tool(&self, name: &str, input: &Value, trust: Trust) -> ToolAnswer {
        let d = match self.work(name, input, trust).await {
            Ok(d) => d,
            Err(Error::Database(e)) => {
                tracing::error!(error = %e, tool = name, "a tool failed");
                wrong("Teamspace could not do this right now.")
            }
            Err(e) => wrong(&e.to_string()),
        };
        let outcome = match (d.blocked, d.answer.failed) {
            (true, _) => "blocked",
            (false, true) => "failed",
            (false, false) => "done",
        };
        self.write_down(name, outcome).await;
        self.speaker.step(self.run, self.room, &d.step.0, &d.step.1, &d.sources).await;
        if let (Some(c), Ok(mut all)) = (d.card, self.cards.lock())
            && !all.contains(&c)
        {
            all.push(c);
        }
        if let Some(e) = d.tell {
            self.speaker.tell(e).await;
        }
        d.answer
    }

    async fn refused(&self, name: &str) {
        self.write_down(name, "blocked").await;
    }

    async fn spent(&self, used: Used) -> bool {
        let first = self.first.swap(false, std::sync::atomic::Ordering::Relaxed);
        let record = async {
            let mut s = self.app.work.scope(self.ws, self.me).await?;
            if let Some(run) = self.run {
                s.add_tokens(run, used.input, used.output).await?;
            }
            let tokens = used.input + used.output;
            let cost = models::cost(used, self.price, self.price_out, self.cache_discount);
            s.record_usage(
                &self.agent,
                &self.model,
                Spent { tokens, cost, cached: used.cached, new_run: first, finished: false },
            )
            .await?;
            let w = s.workspace().await?;
            let left = w.monthly_tokens - s.tokens_this_month().await?;
            let now = s.cost_this_month(&self.agent).await?;
            company::warn_of_limit(&mut s, &self.agent, now - cost, now).await?;
            let within = match company::limit(&w.prefs, &self.agent) {
                Some(pounds) => now < pounds * 100_000,
                None => true,
            };
            s.commit().await?;
            Ok::<_, Error>(left > 0 && within)
        };
        // If spending cannot be recorded, spending stops.
        record.await.unwrap_or_else(|e| {
            tracing::error!(error = %e, "tokens could not be recorded");
            false
        })
    }

    async fn may_continue(&self) -> bool {
        // Another worker may have taken over after a pause.
        if matches!(self.app.work.renew_job(&self.speaker.job).await, Ok(false)) {
            return false;
        }
        let Some(run) = self.run else { return true };
        // A short problem with the database is not the person pressing Stop.
        for _ in 0..3 {
            let look = async {
                let mut s = self.app.work.scope(self.ws, self.me).await?;
                s.must_be_active().await?;
                s.run(run).await
            };
            match look.await {
                Ok(r) => return r.status == "working",
                Err(Error::NotFound) => return false,
                Err(e) => tracing::warn!(error = %e, "could not check a run; trying again"),
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
        false
    }

    async fn new_text(&self) {
        self.speaker.start_again();
    }
}
