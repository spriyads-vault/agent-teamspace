//! Claude, through Anthropic's Messages API.

use async_trait::async_trait;
use reqwest::Client;
use serde_json::{Map, Value, json};

use crate::{Block, Failed, Model, ModelError, Reply, Request, Stop, Used, Who, Words, sse};

pub const DEFAULT_MODEL: &str = "claude-opus-5-6";
const API: &str = "https://api.anthropic.com";

pub struct Claude {
    pub client: Client,
    pub key: String,
    pub model: String,
    /// For a gateway or a test. `None` means Anthropic.
    pub base: Option<String>,
}

fn block(b: &Block) -> Value {
    match b {
        Block::Text(t) => json!({"type": "text", "text": t}),
        Block::Call { id, name, input } => json!({"type": "tool_use", "id": id, "name": name, "input": input}),
        Block::Result { id, text, failed } => {
            json!({"type": "tool_result", "tool_use_id": id, "content": text, "is_error": failed})
        }
        Block::Opaque(v) => v.clone(),
    }
}

fn body(model: &str, r: &Request<'_>) -> Value {
    let messages: Vec<Value> = r
        .turns
        .iter()
        .map(|t| {
            json!({
                "role": if t.who == Who::Person { "user" } else { "assistant" },
                "content": t.blocks.iter().map(block).collect::<Vec<_>>(),
            })
        })
        .collect();
    let tools: Vec<Value> = r
        .tools
        .iter()
        .map(|t| json!({"name": t.name, "description": t.about, "input_schema": t.input, "strict": true}))
        .collect();
    json!({
        "model": model,
        "max_tokens": 16_000,
        "stream": true,
        // The rules and tools never change during a run, and the last turn is
        // read again on the next step, so both are cached to save tokens.
        "cache_control": {"type": "ephemeral"},
        "system": [{"type": "text", "text": r.system, "cache_control": {"type": "ephemeral"}}],
        "tools": tools,
        "messages": messages,
    })
}

/// A block while it is still arriving.
struct Growing {
    start: Map<String, Value>,
    json: String,
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Growing>,
    stop: Option<Stop>,
    used: Used,
}

impl Reader {
    fn event(&mut self, v: &Value, words: Words<'_>) -> Result<(), ModelError> {
        let count = |p: &str| v.pointer(p).and_then(Value::as_i64).unwrap_or(0);
        match v.get("type").and_then(Value::as_str).unwrap_or_default() {
            "message_start" => {
                let u = "/message/usage/";
                self.used.cached = count(&format!("{u}cache_read_input_tokens"));
                self.used.input = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
                    .iter()
                    .map(|k| count(&format!("{u}{k}")))
                    .sum();
            }
            "content_block_start" => {
                let start = v.get("content_block").and_then(Value::as_object).cloned().ok_or(ModelError::Broken)?;
                self.blocks.push(Growing { start, json: String::new() });
            }
            "content_block_delta" => {
                let at = usize::try_from(count("/index")).map_err(|_| ModelError::Broken)?;
                let b = self.blocks.get_mut(at).ok_or(ModelError::Broken)?;
                let d = v.get("delta").and_then(Value::as_object).ok_or(ModelError::Broken)?;
                for (key, part) in d.iter().filter_map(|(k, p)| p.as_str().map(|p| (k.as_str(), p))) {
                    match key {
                        "type" => {}
                        "partial_json" => b.json.push_str(part),
                        _ => {
                            if key == "text" {
                                words(part);
                            }
                            match b.start.get_mut(key) {
                                Some(Value::String(s)) => s.push_str(part),
                                _ => drop(b.start.insert(key.to_owned(), part.into())),
                            }
                        }
                    }
                }
            }
            "message_delta" => {
                self.used.output = count("/usage/output_tokens");
                self.stop = Some(match v.pointer("/delta/stop_reason").and_then(Value::as_str).unwrap_or_default() {
                    "end_turn" | "stop_sequence" => Stop::Done,
                    "tool_use" => Stop::Tools,
                    "max_tokens" | "model_context_window_exceeded" => Stop::TooLong,
                    "refusal" => Stop::Declined,
                    // Includes "schema_enforcement_failed": the reply must be
                    // thrown away, and asking again can work.
                    _ => return Err(ModelError::Broken),
                });
            }
            "error" => {
                let busy = matches!(
                    v.pointer("/error/type").and_then(Value::as_str),
                    Some("overloaded_error" | "rate_limit_error" | "api_error")
                );
                return Err(if busy { ModelError::Busy } else { ModelError::Refused });
            }
            _ => {}
        }
        Ok(())
    }

    fn finish(self) -> Result<Reply, ModelError> {
        // Without a stop reason the connection broke halfway.
        let stop = self.stop.ok_or(ModelError::Broken)?;
        let mut blocks = Vec::new();
        for mut b in self.blocks {
            let get = |k: &str| b.start.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
            blocks.push(match get("type").as_str() {
                "text" if get("text").is_empty() => continue,
                "text" => Block::Text(get("text")),
                "tool_use" => {
                    // An unfinished tool call must never run.
                    if stop != Stop::Tools {
                        continue;
                    }
                    let input = if b.json.is_empty() {
                        json!({})
                    } else {
                        serde_json::from_str(&b.json).map_err(|_| ModelError::Broken)?
                    };
                    Block::Call { id: get("id"), name: get("name"), input }
                }
                _ => Block::Opaque(Value::Object(std::mem::take(&mut b.start))),
            });
        }
        Ok(Reply { blocks, stop, used: self.used })
    }
}

#[async_trait]
impl Model for Claude {
    fn name(&self) -> &str {
        &self.model
    }

    async fn reply(&self, r: &Request<'_>, words: Words<'_>) -> Result<Reply, Failed> {
        let base = self.base.as_deref().unwrap_or(API).trim_end_matches('/');
        let reply = self
            .client
            .post(format!("{base}/v1/messages"))
            .header("x-api-key", &self.key)
            .header("anthropic-version", "2023-06-01")
            .json(&body(&self.model, r))
            .send()
            .await
            .map_err(|_| ModelError::Unreachable)?;
        if !reply.status().is_success() {
            let status = reply.status().as_u16();
            // The status and the request id only. The body could hold company text.
            let id = reply.headers().get("request-id").and_then(|h| h.to_str().ok()).unwrap_or("-");
            tracing::warn!(status, id, "Claude refused a request");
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

    fn play(events: &[Value]) -> Result<(Reply, String), ModelError> {
        let heard = std::sync::Mutex::new(String::new());
        let mut r = Reader::default();
        for e in events {
            r.event(e, &|w| heard.lock().unwrap().push_str(w))?;
        }
        Ok((r.finish()?, heard.into_inner().unwrap()))
    }
    fn start(i: u8, b: Value) -> Value {
        json!({"type":"content_block_start","index":i,"content_block":b})
    }
    fn delta(i: u8, d: Value) -> Value {
        json!({"type":"content_block_delta","index":i,"delta":d})
    }
    fn stop(why: &str) -> Value {
        json!({"type":"message_delta","delta":{"stop_reason":why},"usage":{"output_tokens":9}})
    }

    #[test]
    fn joins_words_tools_and_thinking() {
        let (r, heard) = play(&[
            json!({"type":"message_start","message":{"usage":{"input_tokens":5,"cache_read_input_tokens":20}}}),
            start(0, json!({"type":"thinking","thinking":"","signature":""})),
            delta(0, json!({"type":"thinking_delta","thinking":"hm"})),
            delta(0, json!({"type":"signature_delta","signature":"sig"})),
            start(1, json!({"type":"text","text":""})),
            delta(1, json!({"type":"text_delta","text":"Hel"})),
            delta(1, json!({"type":"text_delta","text":"lo"})),
            start(2, json!({"type":"tool_use","id":"t1","name":"search","input":{}})),
            delta(2, json!({"type":"input_json_delta","partial_json":"{\"words\":"})),
            delta(2, json!({"type":"input_json_delta","partial_json":"\"nda\"}"})),
            stop("tool_use"),
        ])
        .unwrap();
        assert_eq!(heard, "Hello");
        assert_eq!((r.used, r.stop), (Used { input: 25, output: 9, cached: 20 }, Stop::Tools));
        assert_eq!(r.blocks[0], Block::Opaque(json!({"type":"thinking","thinking":"hm","signature":"sig"})));
        assert_eq!(r.blocks[2], Block::Call { id: "t1".into(), name: "search".into(), input: json!({"words":"nda"}) });
    }

    #[test]
    fn a_broken_stream_is_never_a_finished_answer() {
        let half =
            [start(0, json!({"type":"text","text":""})), delta(0, json!({"type":"text_delta","text":"The price is"}))];
        assert!(matches!(play(&half), Err(ModelError::Broken)));
        assert!(matches!(play(&[stop("something_new")]), Err(ModelError::Broken)));
        assert!(matches!(play(&[json!({"type":"error","error":{"type":"overloaded_error"}})]), Err(ModelError::Busy)));
    }

    #[test]
    fn a_tool_call_that_was_cut_off_does_not_run() {
        let (r, _) = play(&[
            start(0, json!({"type":"tool_use","id":"t","name":"draft_email","input":{}})),
            delta(0, json!({"type":"input_json_delta","partial_json":"{\"to\":"})),
            stop("max_tokens"),
        ])
        .unwrap();
        assert!(r.blocks.is_empty());
        assert_eq!(r.stop, Stop::TooLong);
    }
}
