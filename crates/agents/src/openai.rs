//! ChatGPT, Grok, and every model that speaks the same language, including
//! models on your own computer.

use std::collections::BTreeMap;

use async_trait::async_trait;
use reqwest::Client;
use serde_json::{Value, json};

use crate::{Block, Failed, Model, ModelError, Reply, Request, Stop, Used, Who, Words, sse};

pub const OPENAI: &str = "https://api.openai.com/v1";
pub const XAI: &str = "https://api.x.ai/v1";

pub struct ChatModel {
    pub client: Client,
    pub base: String,
    pub key: String,
    pub model: String,
    /// Only for OpenAI. Requests with the same name find the same cache.
    pub cache_key: Option<String>,
}

fn body(model: &str, cache_key: Option<&str>, r: &Request<'_>) -> Value {
    let mut messages = vec![json!({"role": "system", "content": r.system})];
    for t in r.turns {
        let mut text = String::new();
        let mut calls = Vec::new();
        for b in &t.blocks {
            match b {
                Block::Text(s) => text.push_str(s),
                Block::Call { id, name, input } => calls.push(json!({
                    "id": id, "type": "function", "function": {"name": name, "arguments": input.to_string()}})),
                Block::Result { id, text, .. } => {
                    messages.push(json!({"role": "tool", "tool_call_id": id, "content": text}))
                }
                Block::Opaque(_) => {}
            }
        }
        if !text.is_empty() || !calls.is_empty() {
            let mut m = json!({"role": if t.who == Who::Person { "user" } else { "assistant" }, "content": text});
            if let (false, Some(o)) = (calls.is_empty(), m.as_object_mut()) {
                o.insert("tool_calls".into(), calls.into());
            }
            messages.push(m);
        }
    }
    let tools: Vec<Value> = r
        .tools
        .iter()
        .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.about, "parameters": t.input}}))
        .collect();
    let mut b =
        json!({"model": model, "messages": messages, "stream": true, "stream_options": {"include_usage": true}});
    if let (false, Some(o)) = (tools.is_empty(), b.as_object_mut()) {
        o.insert("tools".into(), tools.into());
    }
    if let (Some(k), Some(o)) = (cache_key, b.as_object_mut()) {
        o.insert("prompt_cache_key".into(), k.into());
    }
    b
}

#[derive(Default)]
struct Reader {
    text: String,
    calls: BTreeMap<u64, (String, String, String)>,
    stop: Option<Stop>,
    used: Used,
}

impl Reader {
    fn event(&mut self, v: &Value, words: Words<'_>) -> Result<(), ModelError> {
        if v.get("error").is_some_and(|e| !e.is_null()) {
            return Err(ModelError::Busy);
        }
        if let Some(n) = v.pointer("/usage/prompt_tokens").and_then(Value::as_i64) {
            let count = |p| v.pointer(p).and_then(Value::as_i64).unwrap_or(0);
            self.used = Used {
                input: n,
                output: count("/usage/completion_tokens"),
                cached: count("/usage/prompt_tokens_details/cached_tokens"),
            };
        }
        let Some(c) = v.pointer("/choices/0") else { return Ok(()) };
        if let Some(t) = c.pointer("/delta/content").and_then(Value::as_str).filter(|t| !t.is_empty()) {
            self.text.push_str(t);
            words(t);
        }
        for call in c.pointer("/delta/tool_calls").and_then(Value::as_array).into_iter().flatten() {
            let slot = self.calls.entry(call.get("index").and_then(Value::as_u64).unwrap_or(0)).or_default();
            let part = |p: &str| call.pointer(p).and_then(Value::as_str).unwrap_or_default();
            slot.0.push_str(part("/id"));
            slot.1.push_str(part("/function/name"));
            slot.2.push_str(part("/function/arguments"));
        }
        if let Some(why) = c.get("finish_reason").and_then(Value::as_str) {
            self.stop = Some(match why {
                "length" => Stop::TooLong,
                "content_filter" => Stop::Declined,
                // Some servers say "stop" even when they ask for a tool.
                _ if !self.calls.is_empty() => Stop::Tools,
                _ => Stop::Done,
            });
        }
        Ok(())
    }

    fn finish(self) -> Result<Reply, ModelError> {
        let stop = self.stop.ok_or(ModelError::Broken)?;
        let mut blocks = Vec::new();
        if !self.text.is_empty() {
            blocks.push(Block::Text(self.text));
        }
        if stop == Stop::Tools {
            for (id, name, args) in self.calls.into_values() {
                let input = if args.trim().is_empty() {
                    json!({})
                } else {
                    serde_json::from_str(&args).map_err(|_| ModelError::Broken)?
                };
                blocks.push(Block::Call { id, name, input });
            }
        }
        Ok(Reply { blocks, stop, used: self.used })
    }
}

#[async_trait]
impl Model for ChatModel {
    fn name(&self) -> &str {
        &self.model
    }

    async fn reply(&self, r: &Request<'_>, words: Words<'_>) -> Result<Reply, Failed> {
        let mut post = self.client.post(format!("{}/chat/completions", self.base.trim_end_matches('/')));
        if !self.key.is_empty() {
            post = post.bearer_auth(&self.key);
        }
        let reply = post
            .json(&body(&self.model, self.cache_key.as_deref(), r))
            .send()
            .await
            .map_err(|_| ModelError::Unreachable)?;
        if !reply.status().is_success() {
            let status = reply.status().as_u16();
            tracing::warn!(status, model = self.model, "a model refused a request");
            return Err(ModelError::from_status(status).into());
        }
        let mut reader = Reader::default();
        let read = sse::read(reply, |v| reader.event(&v, words)).await;
        let used = reader.used;
        read.and_then(|()| reader.finish()).map_err(|error| Failed { error, used })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_words_and_tool_calls() {
        let mut r = Reader::default();
        for v in [
            json!({"choices":[{"delta":{"content":"Hi"}}]}),
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"a","function":{"name":"search","arguments":"{\"wo"}}]}}]}),
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"rds\":\"x\"}"}}]}}]}),
            json!({"choices":[{"delta":{},"finish_reason":"stop"}]}),
            json!({"choices":[],"usage":{"prompt_tokens":7,"completion_tokens":3}}),
        ] {
            r.event(&v, &|_| ()).unwrap();
        }
        let r = r.finish().unwrap();
        assert_eq!(r.stop, Stop::Tools);
        assert_eq!(r.blocks[1], Block::Call { id: "a".into(), name: "search".into(), input: json!({"words":"x"}) });
        assert_eq!((r.used.input, r.used.output), (7, 3));
        assert!(matches!(Reader::default().finish(), Err(ModelError::Broken)));
    }
}
