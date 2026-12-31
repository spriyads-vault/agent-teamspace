//! What agents can do. Nothing here sends anything: the strongest tool that
//! reaches outside only prepares a draft for a person to approve.

use serde_json::{Value, json};
use teamspace_core::trust::Power;

use crate::ToolSpec;

fn object(fields: &[(&str, &str)]) -> Value {
    let props: serde_json::Map<String, Value> =
        fields.iter().map(|(k, about)| ((*k).to_owned(), json!({"type": "string", "description": about}))).collect();
    let required: Vec<&str> = fields.iter().map(|(k, _)| *k).collect();
    json!({"type": "object", "properties": props, "required": required, "additionalProperties": false})
}

/// Every tool, in a fixed order so that the prompt cache keeps working.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    let t = |name, about, power, fields: &[(&str, &str)]| ToolSpec { name, about, power, input: object(fields) };
    vec![
        t(
            "search",
            "Searches the company's messages, pages, decisions, GitHub and GitLab items. Use it before answering anything about the company. Try other words if nothing comes back.",
            Power::Read,
            &[("words", "Two to five plain words to look for")],
        ),
        t(
            "read_page",
            "Reads one whole page. Search first to find its id.",
            Power::Read,
            &[("id", "The page id from search")],
        ),
        t(
            "create_page",
            "Writes a new page: a note, a plan, or an agreement such as an NDA. Only the person who asked can see it until they share it.",
            Power::Propose,
            &[("title", "A short title"), ("kind", "page or agreement"), ("body", "The full text, in Markdown")],
        ),
        t(
            "edit_page",
            "Replaces the text of an existing page. Read it first, and send the whole new text. Old versions are kept.",
            Power::Change,
            &[
                ("id", "The page id"),
                ("version", "The version number you read"),
                ("title", "The title"),
                ("body", "The whole new text"),
            ],
        ),
        t(
            "draft_email",
            "Prepares an email. It is not sent. The person reads it and decides.",
            Power::Propose,
            &[("to", "One email address"), ("subject", "The subject line"), ("body", "The full plain text")],
        ),
        t(
            "draft_code_item",
            "Prepares a GitHub or GitLab issue or comment. It is not posted. The person reads it and decides.",
            Power::Propose,
            &[
                ("where", "github or gitlab"),
                ("target", "owner/name for a new issue, or owner/name#12 to comment on issue 12"),
                ("title", "The issue title. Empty for a comment"),
                ("body", "The full text, in Markdown"),
            ],
        ),
        t(
            "suggest_decision",
            "Suggests that something people agreed is saved as a company decision. The person confirms it.",
            Power::Propose,
            &[("decision", "What was decided, in one sentence"), ("why", "The reason, in one sentence")],
        ),
        t(
            "stop_for_conflict",
            "Stops the work when the request goes against a saved company decision, and asks the person what to do.",
            Power::Read,
            &[("decision", "The saved decision, word for word"), ("problem", "What in the request goes against it")],
        ),
    ]
}
