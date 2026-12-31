//! Finds the model behind each agent's name.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use teamspace_agents::{
    Model, Used,
    anthropic::{self, Claude},
    openai::{self, ChatModel},
};
use teamspace_connectors::{email::Server, net::Net, vault::Vault};
use teamspace_core::WorkspaceId;
use teamspace_store::{Error, Scope, settings::Connection};

/// Agent name and the connection it needs.
pub const AGENTS: [(&str, &str); 4] =
    [("claude", "anthropic"), ("chatgpt", "openai"), ("grok", "xai"), ("local", "custom")];

/// The secret half of a connection.
#[derive(Default, Serialize, Deserialize)]
pub struct Secret {
    #[serde(default)]
    pub key: String,
    /// The shared secret GitHub or GitLab signs deliveries with.
    #[serde(default)]
    pub hook: String,
}

/// # Errors
/// If the saved secret cannot be read with this server's key.
pub fn open_secret(vault: &Vault, ws: WorkspaceId, c: &Connection) -> Result<Secret, String> {
    let text = vault.open(ws, &c.kind, &c.secret).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|_| "This saved key cannot be read.".to_owned())
}

pub fn setting(c: &Connection, name: &str) -> Option<String> {
    c.settings.get(name).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned)
}

/// # Errors
/// If the saved settings are not a mail server.
pub fn mail_server(c: &Connection) -> Result<Server, String> {
    serde_json::from_value(c.settings.clone()).map_err(|_| "Please check the email settings.".to_owned())
}

/// The name people know an agent by.
#[must_use]
pub fn agent_name(agent: &str) -> String {
    match agent {
        "claude" => "Claude",
        "chatgpt" => "ChatGPT",
        "grok" => "Grok",
        "local" => "Your own model",
        _ => "Teamspace",
    }
    .into()
}

/// An agent that is ready to work.
pub struct Chosen {
    pub agent: String,
    /// Pence for a million tokens. Zero when the owner did not say.
    pub price: i64,
    /// The same for tokens the model writes.
    pub price_out: i64,
    /// Cached tokens cost this many times less, as far as we know.
    pub cache_discount: i64,
    pub model: Box<dyn Model>,
}

impl Chosen {
    /// What a request cost, in thousandths of a penny.
    #[must_use]
    pub fn cost(&self, used: Used) -> i64 {
        cost(used, self.price, self.price_out, self.cache_discount)
    }
}

/// Pence for a million tokens is the same as thousandths of a penny for a
/// thousand tokens.
#[must_use]
pub fn cost(used: Used, price: i64, price_out: i64, cache_discount: i64) -> i64 {
    let read = used.input - used.cached + used.cached / cache_discount.max(1);
    (read * price + used.output * price_out) / 1000
}

/// Picks the model for `agent`. `teamspace` means the company's favourite, or
/// any that is connected. `None` means no model, so Teamspace only searches.
///
/// # Errors
/// A message for the person, if a named agent is not connected.
pub async fn choose(
    s: &mut Scope,
    ws: WorkspaceId,
    vault: &Vault,
    net: &Net,
    agent: &str,
    not: Option<&str>,
) -> Result<Option<Chosen>, String> {
    let failed = |e: Error| {
        tracing::error!(error = %e, "choosing a model");
        "Something went wrong on our side. Please try again.".to_owned()
    };
    let connected = s.connections().await.map_err(failed)?;
    let find = |name: &str| {
        let kind = AGENTS.iter().find(|(a, _)| *a == name)?.1;
        connected.iter().find(|c| c.kind == kind)
    };
    let (name, c) = if agent == "teamspace" {
        let favourite = s.workspace().await.map_err(failed)?.default_agent;
        let order = std::iter::once(favourite.as_str()).chain(AGENTS.iter().map(|(a, _)| *a));
        let mut ready = order.filter_map(|n| find(n).map(|c| (n.to_owned(), c)));
        // A second opinion is worth more from a different model.
        let first = ready.next();
        let other = first.iter().map(|(n, c)| (n.clone(), *c)).chain(ready).find(|(n, _)| Some(n.as_str()) != not);
        match other.or(first) {
            Some(x) => x,
            None => return Ok(None),
        }
    } else {
        let c = find(agent)
            .ok_or_else(|| "This agent is not connected yet. An owner can add its key in Settings.".to_owned())?;
        (agent.to_owned(), c)
    };
    let key = open_secret(vault, ws, c)?.key;
    let client = net.client().clone();
    let model = setting(c, "model");
    let base = match setting(c, "base") {
        Some(b) => Some(net.check(&b).map_err(|e| e.to_string())?.to_string()),
        None => None,
    };
    let need = || model.clone().ok_or_else(|| "An owner needs to choose a model name in Settings.".to_owned());
    // Requests with the same name reach the same cache at OpenAI.
    let cache_key = (c.kind == "openai").then(|| format!("teamspace-{}", ws.0));
    let chat = |base: String, model| -> Box<dyn Model> {
        Box::new(ChatModel { client: client.clone(), base, key: key.clone(), model, cache_key: cache_key.clone() })
    };
    let model: Box<dyn Model> = match c.kind.as_str() {
        "anthropic" => {
            Box::new(Claude { client, key, model: model.unwrap_or_else(|| anthropic::DEFAULT_MODEL.into()), base })
        }
        "openai" => chat(base.unwrap_or_else(|| openai::OPENAI.into()), need()?),
        "xai" => chat(base.unwrap_or_else(|| openai::XAI.into()), need()?),
        _ => chat(base.ok_or("The model's address is missing in Settings.")?, need()?),
    };
    let price = c.settings.get("price").and_then(Value::as_i64).unwrap_or(0);
    let price_out = c.settings.get("price_out").and_then(Value::as_i64).unwrap_or(price);
    // Anthropic publishes one tenth for every model. Others differ by model,
    // so this counts half.
    let cache_discount = if c.kind == "anthropic" { 10 } else { 2 };
    Ok(Some(Chosen { agent: name, price, price_out, cache_discount, model }))
}
