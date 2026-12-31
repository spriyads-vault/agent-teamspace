//! The only code that talks to outside services on the company's behalf.

pub mod email;
pub mod github;
pub mod gitlab;
pub mod gmail;
pub mod net;
pub mod vault;

/// What happened when we tried to send something.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    /// It certainly did not go. Trying again will not help.
    #[error("{0}")]
    Refused(String),
    /// It certainly did not go. Trying again may help.
    #[error("{0}")]
    TryAgain(String),
    /// It may have gone. A person must check before it is sent again.
    #[error("{0}")]
    Unsure(String),
}

/// News about an issue or a code change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub source: &'static str,
    pub repo: String,
    pub number: i64,
    /// `issue` or `change`.
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    pub state: String,
    pub author: String,
    pub url: String,
    pub updated_at: String,
    pub created_at: Option<String>,
    pub closed_at: Option<String>,
    /// What it waits for, in words people understand.
    pub waits_for: String,
}

/// Who has to do something next. `people` are its reviewers or assignees.
fn waits_for(kind: &str, state: &str, draft: bool, people: &[&str]) -> String {
    match (kind, state, people.first()) {
        ("change", "open", _) if draft => "Still being written".into(),
        ("change", "open", None) => "Needs a reviewer".into(),
        ("change", "open", Some(p)) => format!("Waiting for {p}"),
        ("issue", "open", None) => "Nobody has it yet".into(),
        ("issue", "open", Some(p)) => format!("{p} is on it"),
        ("issue", "closed", _) => "Closed".into(),
        _ => String::new(),
    }
}

/// Names in a list such as `[{"login": "maya"}]`.
fn names<'a>(list: Option<&'a serde_json::Value>, field: &str) -> Vec<&'a str> {
    let all = list.and_then(serde_json::Value::as_array).into_iter().flatten();
    all.filter_map(|p| p.get(field).and_then(serde_json::Value::as_str)).collect()
}

/// A place in a repository: `owner/repo`, or `owner/repo#12`.
#[derive(Debug, PartialEq, Eq)]
pub struct Target {
    pub repo: String,
    pub number: Option<u64>,
}

impl Target {
    /// Accepts only plain names, so a target can never change which address
    /// is called.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (repo, number) = match text.split_once('#') {
            Some((r, n)) => (r, Some(n.parse().ok().filter(|n| *n > 0)?)),
            None => (text, None),
        };
        let parts: Vec<&str> = repo.split('/').collect();
        let plain = |p: &&str| {
            !p.is_empty()
                && !p.chars().all(|c| c == '.')
                && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        (parts.len() >= 2 && parts.iter().all(plain)).then(|| Self { repo: repo.to_owned(), number })
    }
}

/// Reads the answer to a "create" request.
pub(crate) async fn created(sent: Result<reqwest::Response, reqwest::Error>, link: &str) -> Result<String, SendError> {
    let reply = match sent {
        Ok(r) => r,
        Err(e) if e.is_connect() || e.is_builder() => {
            return Err(SendError::TryAgain("The service could not be reached.".into()));
        }
        Err(_) => return Err(SendError::Unsure("The service stopped answering. It may have been created.".into())),
    };
    let status = reply.status();
    if status.is_success() {
        let body = net::limited(reply, 1_000_000).await.unwrap_or_default();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        return Ok(json.get(link).and_then(|v| v.as_str()).unwrap_or("Created").to_owned());
    }
    let why = match status.as_u16() {
        401 => "The access key was refused. Check it in Settings.",
        403 | 404 => "The repository was not found, or the access key may not write to it.",
        422 | 400 => "The service did not accept this text.",
        429 => return Err(SendError::TryAgain("The service asked us to slow down.".into())),
        500..=599 => return Err(SendError::Unsure("The service had a fault. It may have been created.".into())),
        _ => "The service refused this request.",
    };
    Err(SendError::Refused(why.into()))
}
