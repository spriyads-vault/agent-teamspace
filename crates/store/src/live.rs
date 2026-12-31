//! Live updates between servers, using PostgreSQL notifications.

use serde::{Deserialize, Serialize};
use sqlx::postgres::PgListener;
use teamspace_core::WorkspaceId;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Result, Scope, Store};

/// Tells screens what changed. It carries ids, not content, except for the
/// words of an answer as they arrive.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum Event {
    Message {
        room: Uuid,
    },
    Rooms,
    Run {
        room: Uuid,
        run: Uuid,
    },
    Words {
        room: Uuid,
        run: Uuid,
        at: usize,
        text: String,
    },
    Actions {
        person: Uuid,
    },
    Docs,
    Decisions,
    Items,
    Work,
    Notices {
        person: Uuid,
    },
    People,
    /// Some of this person's sessions ended. Servers use it; screens never see it.
    SignedOut {
        person: Uuid,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub ws: WorkspaceId,
    pub event: Event,
}

const BEAT: &str = "beat";

/// PostgreSQL allows 8,000 bytes for one notification.
const MAX_NOTE: usize = 7_900;

impl Scope {
    /// Sent when the scope commits, so nobody hears about undone work.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn tell(&mut self, event: Event) -> Result<()> {
        if let Some(text) = envelope(self.ws, event) {
            sqlx::query("select pg_notify('teamspace_live', $1)").bind(text).execute(&mut *self.tx).await?;
        }
        Ok(())
    }
}

fn envelope(ws: WorkspaceId, event: Event) -> Option<String> {
    serde_json::to_string(&Envelope { ws, event }).ok().filter(|t| t.len() <= MAX_NOTE)
}

/// What a server hears.
pub enum Heard {
    Live(Envelope),
    Jobs,
    /// Proof that the connection still works.
    Beat,
    /// The connection broke, so some events were missed.
    Gap,
}

pub struct Listener(PgListener);

impl Listener {
    /// # Errors
    /// If the connection cannot be made again.
    pub async fn next(&mut self) -> Result<Heard> {
        loop {
            let Some(note) = self.0.try_recv().await? else { return Ok(Heard::Gap) };
            if note.channel() == "teamspace_jobs" {
                return Ok(Heard::Jobs);
            }
            if note.payload() == BEAT {
                return Ok(Heard::Beat);
            }
            if let Ok(e) = serde_json::from_str(note.payload()) {
                return Ok(Heard::Live(e));
            }
        }
    }
}

impl Store {
    /// Sends the beat that every listener waits for.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn beat(&self) -> Result<()> {
        sqlx::query("select pg_notify('teamspace_live', $1)").bind(BEAT).execute(&self.pool).await?;
        Ok(())
    }

    /// # Errors
    /// If the database fails.
    pub async fn tell(&self, ws: WorkspaceId, event: Event) -> Result<()> {
        if let Some(text) = envelope(ws, event) {
            sqlx::query("select pg_notify('teamspace_live', $1)").bind(text).execute(&self.pool).await?;
        }
        Ok(())
    }

    /// # Errors
    /// If the database fails.
    pub async fn listen(&self) -> Result<Listener> {
        let mut l = PgListener::connect_with(&self.pool).await?;
        l.listen_all(["teamspace_live", "teamspace_jobs"]).await?;
        Ok(Listener(l))
    }
}
