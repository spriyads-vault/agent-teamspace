//! The company's work that is not a message, a page or a decision: emails to
//! answer, agreements, outreach, the goal and reviews.
//!
//! Every kind lives in one table. [`Work`] says what each kind holds, and only
//! text that fits it can be saved or read.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{FromRow, types::Json};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

/// Three ways to say the same reply. A person picks one and edits it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Reply {
    pub base: String,
    pub short: String,
    pub warm: String,
}

/// Something an agent said about its work, and what a test found.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Claim {
    pub claim: String,
    pub test: String,
    pub proven: bool,
}

/// A short title with one line of detail.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Line {
    pub title: String,
    pub detail: String,
}

/// Dates are written as `2026-12-30`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum Work {
    /// An email that needs its owner. Always private to that person.
    Mail {
        name: String,
        org: String,
        address: String,
        subject: String,
        preview: String,
        body: String,
        why: String,
        /// When it is due, in a few words, such as "Due tonight".
        due: String,
        /// What to do about it, in one line. Empty means "Answer" and the name.
        task: String,
        reply: Option<Reply>,
        /// A page to open instead of a reply.
        doc: Option<Uuid>,
        sent: bool,
        /// The day it is due, such as `2026-12-31`. Screens make the words from it.
        #[serde(default)]
        due_on: Option<String>,
    },
    Agreement {
        company: String,
        covers: String,
        stage: Stage,
        /// What happened last, in a few words, and the same with more detail.
        news: String,
        detail: String,
        due: String,
        signed_on: Option<String>,
        doc: Option<Uuid>,
        /// Who is looking at it, and what they asked for.
        checker: Option<String>,
        notes: Vec<String>,
        changes: String,
    },
    /// One person the company wants to reach.
    Contact {
        name: String,
        org: String,
        group: String,
        stage: ContactStage,
        /// The day it was sent, or is planned for.
        on: String,
        accepted_on: Option<String>,
        note_ready: bool,
    },
    /// Where the goal stood on a day.
    Point { on: String, value: i32 },
    /// What holds the goal back.
    Blocker { title: String, detail: String },
    /// A step towards the goal that waits for a yes.
    Move { title: String, why: String, agent: String, approved: bool, news: String },
    /// A good idea that does not help the goal now.
    Parked { title: String },
    /// Finished work, with each claim tested.
    Review {
        title: String,
        by: String,
        about: String,
        touches: Vec<String>,
        leaves_alone: Vec<String>,
        claims: Vec<Claim>,
        checks: Vec<Line>,
        state: ReviewState,
    },
    /// An agent stopped because its work goes against a decision.
    Conflict {
        agent: String,
        decision: String,
        why: String,
        decided_on: String,
        problem: String,
        problem_from: String,
        said: String,
        source: String,
        state: ConflictState,
    },
    /// One useful suggestion about the code.
    Tip {
        person: Uuid,
        short: String,
        text: String,
        button: String,
        message: String,
        task: String,
        why: String,
        done: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Stage {
    Draft,
    Sent,
    Opened,
    Signed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ContactStage {
    Planned,
    Sent,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReviewState {
    Open,
    Fixing,
    Live,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ConflictState {
    Open,
    Kept,
    Changed,
}

impl Work {
    fn kind(&self) -> &'static str {
        match self {
            Self::Mail { .. } => "mail",
            Self::Agreement { .. } => "agreement",
            Self::Contact { .. } => "contact",
            Self::Point { .. } => "point",
            Self::Blocker { .. } => "blocker",
            Self::Move { .. } => "move",
            Self::Parked { .. } => "parked",
            Self::Review { .. } => "review",
            Self::Conflict { .. } => "conflict",
            Self::Tip { .. } => "tip",
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Record {
    pub id: Uuid,
    pub work: Work,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub updated_at: OffsetDateTime,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    data: Json<Work>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl From<Row> for Record {
    fn from(r: Row) -> Self {
        Self { id: r.id, work: r.data.0, created_at: r.created_at, updated_at: r.updated_at }
    }
}

const ROW: &str = "id, data, created_at, updated_at";

impl Scope {
    /// The newest 300 emails and 2,000 other things this person may see, oldest
    /// first.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn work(&mut self) -> Result<Vec<Record>> {
        let rows: Vec<Row> = sqlx::query_as(&format!(
            "select * from ((select {ROW} from work where kind = 'mail' order by created_at desc, id desc limit 300)
               union all (select {ROW} from work where kind <> 'mail' order by created_at desc, id desc limit 2000)) w
             order by created_at, id"
        ))
        .fetch_all(&mut *self.tx)
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn work_item(&mut self, id: Uuid) -> Result<Record> {
        let row: Row =
            sqlx::query_as(&format!("select {ROW} from work where id = $1")).bind(id).fetch_one(&mut *self.tx).await?;
        Ok(row.into())
    }

    /// Email is private to the person it was sent to. All else is shared.
    ///
    /// # Errors
    /// If it is too long.
    pub async fn add_work(&mut self, w: &Work) -> Result<Record> {
        let private = matches!(w, Work::Mail { .. });
        self.room_for_more().await?;
        let row: Row = sqlx::query_as(&format!(
            "insert into work (id, workspace_id, kind, owner_id, data) values ($1,$2,$3,$4,$5) returning {ROW}"
        ))
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(w.kind())
        .bind(private.then_some(self.me.0))
        .bind(Json(w))
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(row.into())
    }

    /// Everyone's screen loads this list, so the company's part has a limit.
    async fn room_for_more(&mut self) -> Result<()> {
        let (n, letters): (i64, i64) = sqlx::query_as(
            "select count(*), coalesce(sum(length(data::text)), 0)::bigint from work where kind <> 'mail'",
        )
        .fetch_one(&mut *self.tx)
        .await?;
        if n >= 2_000 || letters > 5_000_000 {
            return Err(Error::Refused("This list is full. Please delete something you no longer need."));
        }
        Ok(())
    }

    /// Adds one email. `source` names it, so reading it again adds nothing. A
    /// letter that cannot be saved is skipped, and never stops the ones after it.
    ///
    /// # Errors
    /// If the database cannot go on.
    pub async fn add_mail(&mut self, source: &str, at: OffsetDateTime, w: &Work) -> Result<Option<Uuid>> {
        sqlx::query("savepoint letter").execute(&mut *self.tx).await?;
        let id: std::result::Result<Option<Uuid>, _> = sqlx::query_scalar(
            "insert into work (id, workspace_id, kind, owner_id, data, source, created_at) values ($1,$2,$3,$4,$5,$6,$7)
             on conflict (owner_id, source) where source is not null do nothing returning id",
        )
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(w.kind())
        .bind(self.me.0)
        .bind(Json(w))
        .bind(source)
        .bind(at)
        .fetch_optional(&mut *self.tx)
        .await;
        match id {
            Ok(id) => Ok(id),
            Err(e) => {
                tracing::warn!(error = %e, "an email could not be saved, so it was skipped");
                sqlx::query("rollback to savepoint letter").execute(&mut *self.tx).await?;
                Ok(None)
            }
        }
    }

    /// Like [`Scope::work_item`], but makes others wait until this one is done,
    /// so that two presses cannot both send.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn hold_work(&mut self, id: Uuid) -> Result<Record> {
        let sql = format!("select {ROW} from work where id = $1 for update");
        let row: Row = sqlx::query_as(&sql).bind(id).fetch_one(&mut *self.tx).await?;
        Ok(row.into())
    }

    /// Sets when it happened, for the sample company.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn date_work(&mut self, id: Uuid, at: OffsetDateTime) -> Result<()> {
        sqlx::query("update work set created_at = $2 where id = $1").bind(id).bind(at).execute(&mut *self.tx).await?;
        Ok(())
    }

    /// Replaces it. The kind never changes, so email can never become shared.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see it, or it is of another kind.
    pub async fn save_work(&mut self, id: Uuid, w: &Work) -> Result<Record> {
        let row: Row = sqlx::query_as(&format!(
            "update work set data = $3, updated_at = now() where id = $1 and kind = $2 returning {ROW}"
        ))
        .bind(id)
        .bind(w.kind())
        .bind(Json(w))
        .fetch_one(&mut *self.tx)
        .await?;
        Ok(row.into())
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn delete_work(&mut self, id: Uuid) -> Result<()> {
        let n = sqlx::query("delete from work where id = $1").bind(id).execute(&mut *self.tx).await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Saves small choices for one person, such as which news they want. Only
    /// the choices given change; the others stay.
    ///
    /// # Errors
    /// If they are too long.
    pub async fn save_my_prefs(&mut self, prefs: &Value) -> Result<()> {
        sqlx::query("update people set prefs = prefs || $2 where id = $1")
            .bind(self.me.0)
            .bind(prefs)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Saves choices for the whole company, such as what agents may do.
    ///
    /// # Errors
    /// If they are too long.
    pub async fn save_company_prefs(&mut self, prefs: &Value) -> Result<()> {
        sqlx::query("update workspaces set prefs = prefs || $1").bind(prefs).execute(&mut *self.tx).await?;
        Ok(())
    }
}
