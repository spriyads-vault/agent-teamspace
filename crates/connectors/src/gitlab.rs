//! GitLab, on gitlab.com or your own server.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::{Incoming, SendError, Target, created, github::safe_link, names, net::Net, waits_for};

/// GitLab sends the shared secret itself. Hashing both sides first means the
/// comparison takes the same time however much of a guess is right.
#[must_use]
pub fn is_genuine(secret: &str, header: &str) -> bool {
    !secret.is_empty() && Sha256::digest(secret.as_bytes()) == Sha256::digest(header.as_bytes())
}

/// Reads issue and merge request news. Everything else is ignored.
#[must_use]
pub fn read(v: &Value) -> Option<Incoming> {
    let text = |p: &str| v.pointer(p).and_then(Value::as_str).unwrap_or_default().to_owned();
    let kind = match text("/object_kind").as_str() {
        "issue" => "issue",
        "merge_request" => "change",
        _ => return None,
    };
    let state = match text("/object_attributes/state").as_str() {
        "opened" | "reopened" => "open".to_owned(),
        other => other.to_owned(),
    };
    let people = names(v.get(if kind == "change" { "reviewers" } else { "assignees" }), "username");
    let draft = v.pointer("/object_attributes/draft").and_then(Value::as_bool) == Some(true);
    let updated = text("/object_attributes/updated_at");
    let ended = matches!(state.as_str(), "merged" | "closed");
    Some(Incoming {
        source: "gitlab",
        waits_for: waits_for(kind, &state, draft, &people),
        created_at: Some(text("/object_attributes/created_at")).filter(|t| !t.is_empty()),
        // GitLab does not say when it closed, but this news arrives at once.
        closed_at: ended.then_some(updated),
        repo: text("/project/path_with_namespace"),
        number: v.pointer("/object_attributes/iid")?.as_i64()?,
        kind,
        title: text("/object_attributes/title"),
        body: text("/object_attributes/description"),
        state,
        author: text("/user/username"),
        url: safe_link(&text("/object_attributes/url")),
        updated_at: text("/object_attributes/updated_at"),
    })
}

/// Creates an issue, or a comment when the target names one.
///
/// # Errors
/// [`SendError`] says whether it may have gone out anyway.
pub async fn send(
    net: &Net,
    base: &str,
    key: &str,
    target: &str,
    title: &str,
    body: &str,
) -> Result<String, SendError> {
    let t = Target::parse(target)
        .ok_or_else(|| SendError::Refused("Write the project as group/name, or group/name#12.".into()))?;
    let base = net.check(base).map_err(|e| SendError::Refused(e.to_string()))?;
    let base = base.as_str().trim_end_matches('/');
    let project = t.repo.replace('/', "%2F");
    let (url, json, link) = match t.number {
        Some(n) => (format!("{base}/api/v4/projects/{project}/issues/{n}/notes"), json!({ "body": body }), "none"),
        None => (
            format!("{base}/api/v4/projects/{project}/issues"),
            json!({ "title": title, "description": body }),
            "web_url",
        ),
    };
    let sent = net
        .client()
        .post(url)
        .header("private-token", key)
        .timeout(std::time::Duration::from_secs(30))
        .json(&json)
        .send()
        .await;
    created(sent, link).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_shared_secret_and_reads_an_issue() {
        assert!(is_genuine("s", "s"));
        assert!(!is_genuine("s", "t") && !is_genuine("", ""));
        let v = json!({"object_kind":"issue","user":{"username":"u"},"project":{"path_with_namespace":"g/s/p"},
            "object_attributes":{"iid":4,"title":"T","description":"D","state":"opened","url":"https://x/4","updated_at":"2026-01-01 00:00:00 UTC"}});
        let i = read(&v).unwrap();
        assert_eq!((i.repo.as_str(), i.number, i.state.as_str(), i.url.as_str()), ("g/s/p", 4, "open", "https://x/4"));
        assert!(read(&json!({"object_kind":"push"})).is_none());
    }
}
