//! One loop runs every agent. A model asks for tools, we run them, and we
//! stop at clear limits.

pub mod anthropic;
pub mod openai;
pub mod prompts;
mod sse;
pub mod tools;

use async_trait::async_trait;
use serde_json::Value;
use teamspace_core::trust::{Power, Trust};

/// One part of a conversation.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Text(String),
    Call {
        id: String,
        name: String,
        input: Value,
    },
    Result {
        id: String,
        text: String,
        failed: bool,
    },
    /// Something only the provider understands. It must go back unchanged.
    Opaque(Value),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Person,
    Agent,
}

#[derive(Debug, Clone)]
pub struct Turn {
    pub who: Who,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Done,
    Tools,
    TooLong,
    Declined,
}

/// Tokens that one request used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    /// Everything the model read, with what came from the cache.
    pub input: i64,
    pub output: i64,
    /// The part of `input` that the provider had kept from an earlier request.
    pub cached: i64,
}
impl Used {
    #[must_use]
    pub fn total(self) -> i64 {
        self.input + self.output
    }
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub blocks: Vec<Block>,
    pub stop: Stop,
    pub used: Used,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("The model's access key was refused. An owner can fix it in Settings.")]
    Key,
    #[error("The model is busy. Please try again in a minute.")]
    Busy,
    #[error("The model was not found. Check its name in Settings.")]
    NoModel,
    #[error("The model could not be reached.")]
    Unreachable,
    #[error("The model did not accept the request.")]
    Refused,
    #[error("The model's answer kept breaking off. Please try again.")]
    Broken,
}

/// A request that failed, and the tokens it may still have cost.
#[derive(Debug)]
pub struct Failed {
    pub error: ModelError,
    pub used: Used,
}

impl From<ModelError> for Failed {
    fn from(error: ModelError) -> Self {
        Self { error, used: Used::default() }
    }
}

impl ModelError {
    pub(crate) fn from_status(status: u16) -> Self {
        match status {
            401 | 403 => Self::Key,
            404 => Self::NoModel,
            429 | 500..=599 => Self::Busy,
            _ => Self::Refused,
        }
    }
    fn may_pass(&self) -> bool {
        matches!(self, Self::Busy | Self::Unreachable | Self::Broken)
    }
}

/// A tool as the model sees it.
#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub name: &'static str,
    pub about: &'static str,
    pub input: Value,
    pub power: Power,
}

pub struct Request<'a> {
    pub system: &'a str,
    pub turns: &'a [Turn],
    pub tools: &'a [ToolSpec],
}

/// Hears words as they arrive.
pub type Words<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// Any model from any company.
#[async_trait]
pub trait Model: Send + Sync {
    fn name(&self) -> &str;
    async fn reply(&self, r: &Request<'_>, words: Words<'_>) -> Result<Reply, Failed>;
}

/// What came back from a tool.
pub struct ToolAnswer {
    pub text: String,
    pub failed: bool,
    /// Could a stranger have written this text?
    pub trust: Trust,
    /// Ends the run and hands over to the person.
    pub halt: bool,
}

impl ToolAnswer {
    #[must_use]
    pub fn ok(text: impl Into<String>) -> Self {
        Self { text: text.into(), failed: false, trust: Trust::Inside, halt: false }
    }
    #[must_use]
    pub fn failed(text: impl Into<String>) -> Self {
        Self { failed: true, ..Self::ok(text) }
    }
}

/// The part of Teamspace an agent can touch.
#[async_trait]
pub trait Desk: Send + Sync {
    /// Runs one tool. `trust` says how far this run can be trusted by now.
    async fn use_tool(&self, name: &str, input: &Value, trust: Trust) -> ToolAnswer;
    /// Writes down that the model asked for a tool it may not use now.
    async fn refused(&self, name: &str);
    /// Records tokens. False means the company's limit is reached.
    async fn spent(&self, used: Used) -> bool;
    /// False means a person pressed Stop, or another server took over.
    async fn may_continue(&self) -> bool;
    /// The model starts a new piece of text, so the old one is finished.
    async fn new_text(&self);
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub rounds: usize,
    pub tokens: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rounds: 12, tokens: 400_000 }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error("This took more steps than allowed, so Teamspace stopped it. Try a smaller question.")]
    TooManySteps,
    #[error("This took too long, so Teamspace stopped it. Try a smaller question.")]
    TooLong,
    #[error("The limit for this month is used up. An owner or admin can raise it in Settings, Agents.")]
    Budget,
    #[error("Stopped.")]
    Stopped,
}

/// What a run starts with.
pub struct Brief<'a> {
    pub system: &'a str,
    pub tools: &'a [ToolSpec],
    pub turns: Vec<Turn>,
    /// How far the starting text can be trusted.
    pub trust: Trust,
}

pub struct Finished {
    pub answer: String,
    pub trust: Trust,
}

/// Runs an agent until it has an answer or reaches a limit.
///
/// # Errors
/// [`RunError`] says why it stopped. The message is safe to show.
pub async fn run(
    model: &dyn Model,
    desk: &dyn Desk,
    brief: Brief<'_>,
    limits: Limits,
    words: Words<'_>,
) -> Result<Finished, RunError> {
    let Brief { system, tools, mut turns, mut trust } = brief;
    let mut used = 0;
    for _ in 0..limits.rounds {
        if !desk.may_continue().await {
            return Err(RunError::Stopped);
        }
        let reply = patient(model, &Request { system, turns: &turns, tools }, words, desk).await?;
        let now = counted(system, &turns, &reply);
        used += now.total();
        let within_budget = desk.spent(now).await;
        let text = text_of(&reply.blocks);
        match reply.stop {
            Stop::Done => return Ok(Finished { answer: text, trust }),
            Stop::TooLong => {
                return Ok(Finished {
                    answer: format!("{text}\n\n(This answer was cut off because it was too long.)"),
                    trust,
                });
            }
            Stop::Declined => {
                return Ok(Finished { answer: "The model declined to answer this.".into(), trust });
            }
            Stop::Tools => {}
        }
        // Checked after a finished answer, so an answer already paid for is kept.
        if !within_budget {
            return Err(RunError::Budget);
        }
        if used > limits.tokens {
            return Err(RunError::TooManySteps);
        }
        let mut results = Vec::new();
        let mut halt = None;
        for block in &reply.blocks {
            let Block::Call { id, name, input } = block else { continue };
            let answer = match tools.iter().find(|t| t.name == name) {
                None => {
                    desk.refused(name).await;
                    ToolAnswer::failed("There is no such tool.")
                }
                Some(t) if !trust.allows(t.power) => {
                    desk.refused(name).await;
                    ToolAnswer::failed(
                        "Refused. This run has read text from outside the company, so it may not change existing work. Suggest the change to the person instead.",
                    )
                }
                // Pressing Stop also stops tools the model has already asked for.
                Some(_) if !desk.may_continue().await => return Err(RunError::Stopped),
                Some(_) if halt.is_some() => ToolAnswer::failed("Not run, because the work was stopped."),
                Some(_) => desk.use_tool(name, input, trust).await,
            };
            trust = trust.after(answer.trust);
            if answer.halt {
                halt = Some(answer.text.clone());
            }
            results.push(Block::Result { id: id.clone(), text: answer.text, failed: answer.failed });
        }
        if let Some(answer) = halt {
            return Ok(Finished { answer, trust });
        }
        if results.is_empty() {
            return Err(ModelError::Broken.into());
        }
        turns.push(Turn { who: Who::Agent, blocks: reply.blocks });
        turns.push(Turn { who: Who::Person, blocks: results });
    }
    Err(RunError::TooManySteps)
}

/// Tries again when a model is briefly busy or breaks off. That is safe: no
/// tool runs before a reply is whole, and the screen starts the text again.
async fn patient(model: &dyn Model, r: &Request<'_>, words: Words<'_>, desk: &dyn Desk) -> Result<Reply, RunError> {
    let mut wait = std::time::Duration::from_secs(1);
    let mut tries = 0;
    loop {
        tries += 1;
        desk.new_text().await;
        let failed = match model.reply(r, words).await {
            Ok(reply) => return Ok(reply),
            Err(failed) => failed,
        };
        // A broken answer still costs money.
        let within_budget = failed.used.total() == 0 || desk.spent(failed.used).await;
        if !failed.error.may_pass() || tries == 4 {
            return Err(failed.error.into());
        }
        if !within_budget {
            return Err(RunError::Budget);
        }
        tokio::time::sleep(wait).await;
        wait *= 3;
        if !desk.may_continue().await {
            return Err(RunError::Stopped);
        }
    }
}

/// Some servers never say how many tokens they used. Then we estimate, at
/// about four letters each, so that the monthly limit still works.
fn counted(system: &str, turns: &[Turn], reply: &Reply) -> Used {
    if reply.used.total() > 0 {
        return reply.used;
    }
    let size = |blocks: &[Block]| -> usize {
        blocks
            .iter()
            .map(|b| match b {
                Block::Text(t) | Block::Result { text: t, .. } => t.len(),
                Block::Call { input, .. } | Block::Opaque(input) => input.to_string().len(),
            })
            .sum()
    };
    let tokens = |letters: usize| i64::try_from(letters / 4 + 1).unwrap_or(i64::MAX);
    let input = tokens(system.len() + turns.iter().map(|t| size(&t.blocks)).sum::<usize>());
    Used { input, output: tokens(size(&reply.blocks)), cached: 0 }
}

fn text_of(blocks: &[Block]) -> String {
    let parts: Vec<&str> =
        blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.trim()) } else { None }).collect();
    parts.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::ModelError;

    #[test]
    fn a_status_becomes_the_right_words() {
        let words = |s| ModelError::from_status(s).to_string();
        assert!(words(401).contains("key") && words(403).contains("key"));
        assert!(words(404).contains("not found"));
        assert!(words(429).contains("busy") && words(500).contains("busy") && words(529).contains("busy"));
        assert!(words(400).contains("did not accept"));
    }
}
