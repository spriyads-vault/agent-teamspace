//! News from GitHub and GitLab. Nothing is believed until its signature is
//! checked, and the text is always treated as written by a stranger.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use teamspace_connectors::{Incoming, github, gitlab};
use teamspace_core::WorkspaceId;
use teamspace_store::{knowledge::Item, live::Event};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::{AcquireError, Semaphore};
use uuid::Uuid;

use crate::{Shared, models};

pub fn routes() -> Router<Shared> {
    Router::new().route("/github/{ws}", post(from_github)).route("/gitlab/{ws}", post(from_gitlab))
}

/// Unknown company, no connection and wrong signature all look the same.
const NO: StatusCode = StatusCode::UNAUTHORIZED;

async fn hook_secret(app: &Shared, ws: WorkspaceId, kind: &str) -> Result<String, StatusCode> {
    let mut s = app.store.machine_scope(ws).await.map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let c = match s.connection(kind).await {
        Ok(c) => c,
        Err(teamspace_store::Error::NotFound) => return Err(NO),
        Err(_) => return Err(StatusCode::SERVICE_UNAVAILABLE),
    };
    models::open_secret(&app.vault, ws, &c).map(|s| s.hook).map_err(|_| NO)
}

/// Only this many large deliveries are held in memory at once.
static READING: Semaphore = Semaphore::const_new(32);
/// How many of those one company may use, so that it cannot block the others.
const FOR_ONE: usize = 4;
static BY_COMPANY: LazyLock<Mutex<HashMap<Uuid, Arc<Semaphore>>>> = LazyLock::new(Mutex::default);

fn seats_of(ws: WorkspaceId) -> Arc<Semaphore> {
    let mut all = BY_COMPANY.lock().unwrap_or_else(PoisonError::into_inner);
    // A company that is reading nothing needs no entry.
    all.retain(|_, s| Arc::strong_count(s) > 1);
    all.entry(ws.0).or_insert_with(|| Arc::new(Semaphore::new(FOR_ONE))).clone()
}

/// Reads a delivery. GitHub does not send a refused one again by itself, so
/// when it is busy we wait a little before we refuse.
async fn read_all(ws: WorkspaceId, body: Body) -> Result<Bytes, StatusCode> {
    let own = seats_of(ws);
    let wait = async { Ok::<_, AcquireError>((own.acquire().await?, READING.acquire().await?)) };
    let Ok(Ok(_seats)) = tokio::time::timeout(Duration::from_secs(8), wait).await else {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    };
    match tokio::time::timeout(Duration::from_secs(10), to_bytes(body, 5_000_000)).await {
        Ok(Ok(b)) => Ok(b),
        Ok(Err(_)) => Err(StatusCode::PAYLOAD_TOO_LARGE),
        Err(_) => Err(StatusCode::REQUEST_TIMEOUT),
    }
}

fn header<'a>(h: &'a HeaderMap, name: &str) -> &'a str {
    h.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default()
}

async fn from_github(
    State(app): State<Shared>,
    Path(ws): Path<Uuid>,
    h: HeaderMap,
    body: Body,
) -> Result<StatusCode, StatusCode> {
    let ws = WorkspaceId(ws);
    let secret = hook_secret(&app, ws, "github").await?;
    let body = read_all(ws, body).await?;
    if !github::is_genuine(&secret, &body, header(&h, "x-hub-signature-256")) {
        return Err(NO);
    }
    let json = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    save(&app, ws, github::read(header(&h, "x-github-event"), &json)).await
}

async fn from_gitlab(
    State(app): State<Shared>,
    Path(ws): Path<Uuid>,
    h: HeaderMap,
    body: Body,
) -> Result<StatusCode, StatusCode> {
    let ws = WorkspaceId(ws);
    let secret = hook_secret(&app, ws, "gitlab").await?;
    if !gitlab::is_genuine(&secret, header(&h, "x-gitlab-token")) {
        return Err(NO);
    }
    let body = read_all(ws, body).await?;
    let json = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    save(&app, ws, gitlab::read(&json)).await
}

/// GitHub writes `2026-01-02T03:04:05Z`, and GitLab `2026-01-02 03:04:05 UTC`.
fn when(text: &str) -> OffsetDateTime {
    let standard = text.replacen(' ', "T", 1).replace(" UTC", "Z");
    OffsetDateTime::parse(&standard, &Rfc3339).unwrap_or_else(|_| OffsetDateTime::now_utc())
}

async fn save(app: &Shared, ws: WorkspaceId, news: Option<Incoming>) -> Result<StatusCode, StatusCode> {
    let Some(n) = news else { return Ok(StatusCode::NO_CONTENT) };
    let item = Item {
        source: n.source.into(),
        updated_at: when(&n.updated_at),
        repo: n.repo,
        number: n.number,
        kind: n.kind.into(),
        title: n.title,
        body: n.body,
        state: n.state,
        author: n.author,
        url: n.url,
        waits_for: n.waits_for,
        checks: String::new(),
        created_at: n.created_at.as_deref().map(when),
        closed_at: n.closed_at.as_deref().map(when),
    };
    let done = async {
        let mut s = app.store.machine_scope(ws).await?;
        s.save_item(&item).await?;
        s.tell(Event::Items).await?;
        s.commit().await
    };
    done.await.map(|()| StatusCode::NO_CONTENT).map_err(|e| {
        tracing::error!(error = %e, "saving news");
        StatusCode::SERVICE_UNAVAILABLE
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_both_ways_of_writing_a_time() {
        let a = super::when("2026-01-02T03:04:05Z");
        assert_eq!(a, super::when("2026-01-02 03:04:05 UTC"));
    }
}
