//! GitHub: news comes in by webhook, issues and comments go out by API.

use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::{Incoming, SendError, Target, created, names, net::Net, waits_for};

const API: &str = "https://api.github.com";

/// Checks that a delivery came from GitHub and was not changed on the way.
#[must_use]
pub fn is_genuine(secret: &str, body: &[u8], header: &str) -> bool {
    let Some(given) = header.strip_prefix("sha256=").and_then(|h| hex::decode(h).ok()) else { return false };
    if secret.is_empty() {
        return false;
    }
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else { return false };
    mac.update(body);
    mac.verify_slice(&given).is_ok()
}

fn text(v: &Value, path: &str) -> String {
    v.pointer(path).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// Reads issue and pull request news. Everything else is ignored.
#[must_use]
pub fn read(event: &str, v: &Value) -> Option<Incoming> {
    let (kind, key) = match event {
        "issues" => ("issue", "issue"),
        "pull_request" => ("change", "pull_request"),
        _ => return None,
    };
    let it = v.get(key)?;
    let gone = matches!(text(v, "/action").as_str(), "deleted" | "transferred");
    let state = if gone {
        "deleted".to_owned()
    } else if it.get("merged").and_then(Value::as_bool) == Some(true) {
        "merged".to_owned()
    } else {
        text(it, "/state")
    };
    let people = names(it.get(if kind == "change" { "requested_reviewers" } else { "assignees" }), "login");
    let draft = it.get("draft").and_then(Value::as_bool) == Some(true);
    let time = |path| Some(text(it, path)).filter(|t| !t.is_empty());
    Some(Incoming {
        source: "github",
        waits_for: waits_for(kind, &state, draft, &people),
        created_at: time("/created_at"),
        closed_at: time("/merged_at").or_else(|| time("/closed_at")),
        repo: text(v, "/repository/full_name"),
        number: it.get("number")?.as_i64()?,
        kind,
        title: text(it, "/title"),
        body: text(it, "/body"),
        state,
        author: text(it, "/user/login"),
        url: safe_link(&text(it, "/html_url")),
        updated_at: text(it, "/updated_at"),
    })
}

/// Only web links may become clickable.
pub(crate) fn safe_link(url: &str) -> String {
    if url.starts_with("https://") { url.to_owned() } else { String::new() }
}

/// Creates an issue, or a comment when the target names one.
///
/// # Errors
/// [`SendError`] says whether it may have gone out anyway.
pub async fn send(
    net: &Net,
    api: Option<&str>,
    key: &str,
    target: &str,
    title: &str,
    body: &str,
) -> Result<String, SendError> {
    let t = Target::parse(target).filter(|t| t.repo.split('/').count() == 2);
    let t = t.ok_or_else(|| SendError::Refused("Write the repository as owner/name, or owner/name#12.".into()))?;
    let api = api.unwrap_or(API).trim_end_matches('/');
    let (url, json) = match t.number {
        Some(n) => (format!("{api}/repos/{}/issues/{n}/comments", t.repo), json!({ "body": body })),
        None => (format!("{api}/repos/{}/issues", t.repo), json!({ "title": title, "body": body })),
    };
    let sent = net
        .client()
        .post(url)
        .bearer_auth(key)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .timeout(std::time::Duration::from_secs(30))
        .json(&json)
        .send()
        .await;
    created(sent, "html_url").await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_example_in_githubs_own_documentation() {
        let good = "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        let secret = "It's a Secret to Everybody";
        assert!(is_genuine(secret, b"Hello, World!", good));
        assert!(!is_genuine(secret, b"Hello, World?", good));
        assert!(!is_genuine("wrong", b"Hello, World!", good));
        assert!(!is_genuine("", b"Hello, World!", good));
        assert!(!is_genuine(secret, b"Hello, World!", "sha256="));
        assert!(!is_genuine(secret, b"Hello, World!", "757107ea"));
    }

    #[test]
    fn reads_a_merged_change_and_drops_unsafe_links() {
        let v = json!({"action":"closed","repository":{"full_name":"a/b"},"pull_request":{"number":7,"title":"T",
            "body":null,"state":"closed","merged":true,"user":{"login":"x"},"html_url":"javascript:alert(1)","updated_at":"2026-01-01T00:00:00Z"}});
        let i = read("pull_request", &v).unwrap();
        assert_eq!(
            (i.state.as_str(), i.number, i.kind, i.url.as_str(), i.body.as_str()),
            ("merged", 7, "change", "", "")
        );
        assert!(read("star", &v).is_none());
        assert!(read("issues", &v).is_none());
    }

    #[test]
    fn targets_cannot_change_the_address() {
        assert_eq!(Target::parse("a/b#3"), Some(Target { repo: "a/b".into(), number: Some(3) }));
        for bad in ["a", "a/", "../x", "a/..", "a/b#0", "a/b#x", "a/b?x=1", "a/b c", "a/b%2f", "/a/b", "a/b#1#2"] {
            assert_eq!(Target::parse(bad), None, "{bad}");
        }
    }
}
