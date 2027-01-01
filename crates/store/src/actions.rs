//! Drafts that wait for a yes, and what happened after it.

use serde::Serialize;
use sqlx::FromRow;
use teamspace_core::{
    ActionKind, PersonId,
    approval::{Approval, Draft, Fingerprint},
};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Action {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub run_id: Option<Uuid>,
    pub kind: String,
    pub target: String,
    pub subject: String,
    pub body: String,
    pub status: String,
    pub result: String,
    pub check_note: String,
    pub read_outside: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub updated_at: OffsetDateTime,
    #[serde(skip)]
    #[ts(skip)]
    pub approved_by: Option<Uuid>,
    #[serde(skip)]
    #[ts(skip)]
    pub approved_print: Option<Vec<u8>>,
    #[serde(skip)]
    #[ts(skip)]
    pub approved_at: Option<OffsetDateTime>,
    /// The agent that wrote it. Empty when a person did.
    pub agent: Option<String>,
    #[serde(skip)]
    #[ts(skip)]
    pub second_by: Option<Uuid>,
    #[serde(skip)]
    #[ts(skip)]
    pub second_print: Option<Vec<u8>>,
    #[serde(skip)]
    #[ts(skip)]
    pub second_at: Option<OffsetDateTime>,
}

impl Action {
    /// # Errors
    /// If the kind is unknown, which means the row was not written by us.
    pub fn draft(&self) -> Result<Draft> {
        Ok(Draft {
            owner: PersonId(self.owner_id),
            kind: ActionKind::parse(&self.kind).ok_or(Error::NotFound)?,
            target: self.target.clone(),
            subject: self.subject.clone(),
            body: self.body.clone(),
        })
    }
    #[must_use]
    pub fn approval(&self) -> Option<Approval> {
        Some(Approval {
            approver: PersonId(self.approved_by?),
            covers: Fingerprint(self.approved_print.clone()?),
            given_at: self.approved_at?,
        })
    }
    /// The yes of an owner or admin, where the company asks for one.
    #[must_use]
    pub fn second(&self) -> Option<Approval> {
        Some(Approval {
            approver: PersonId(self.second_by?),
            covers: Fingerprint(self.second_print.clone()?),
            given_at: self.second_at?,
        })
    }
}

pub struct NewAction<'a> {
    pub kind: ActionKind,
    pub target: &'a str,
    pub subject: &'a str,
    pub body: &'a str,
    pub run: Option<Uuid>,
    pub read_outside: bool,
    /// The agent that wrote it, if one did.
    pub agent: Option<&'a str>,
}

const ACTION: &str = "id, owner_id, run_id, kind, target, subject, body, status, result, check_note, read_outside,
  created_at, updated_at, approved_by, approved_print, approved_at, agent, second_by, second_print, second_at";

impl Scope {
    /// # Errors
    /// If a field is empty or too long.
    pub async fn add_action(&mut self, a: &NewAction<'_>) -> Result<Action> {
        Ok(sqlx::query_as(&format!(
            "insert into actions (id, workspace_id, owner_id, run_id, kind, target, subject, body, read_outside, agent)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) returning {ACTION}"
        ))
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(self.me.0)
        .bind(a.run)
        .bind(a.kind.as_str())
        .bind(a.target)
        .bind(a.subject)
        .bind(a.body)
        .bind(a.read_outside)
        .bind(a.agent)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn actions(&mut self) -> Result<Vec<Action>> {
        Ok(sqlx::query_as(&format!("select {ACTION} from actions order by updated_at desc limit 100"))
            .fetch_all(&mut *self.tx)
            .await?)
    }

    /// # Errors
    /// [`Error::NotFound`] if it is not yours, and nobody asked you about it.
    pub async fn action(&mut self, id: Uuid) -> Result<Action> {
        Ok(sqlx::query_as(&format!("select {ACTION} from actions where id = $1"))
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    /// Changes the text. Any earlier yes and check are removed.
    ///
    /// # Errors
    /// [`Error::Conflict`] once it is on its way.
    pub async fn edit_action(&mut self, id: Uuid, target: &str, subject: &str, body: &str) -> Result<Action> {
        let new = sqlx::query_as(&format!(
            "update actions
             set target=$2, subject=$3, body=$4, status='waiting', approved_by=null, approved_print=null,
               approved_at=null, second_by=null, second_print=null, second_at=null,
               check_note='', result='', updated_at=now()
             where id = $1 and status in ('waiting','asked','failed','unsure','rejected') returning {ACTION}"
        ))
        .bind(id)
        .bind(target)
        .bind(subject)
        .bind(body)
        .fetch_optional(&mut *self.tx)
        .await?;
        self.or_conflict(id, new).await
    }

    /// Records a yes for the text the person saw. If the text changed since,
    /// nothing is approved. With `ask`, it then waits for a second yes.
    ///
    /// # Errors
    /// [`Error::Conflict`] if the text on screen is not the text we hold.
    pub async fn approve_action(&mut self, id: Uuid, seen: &Fingerprint, ask: bool) -> Result<Action> {
        let now: Action = sqlx::query_as(&format!("select {ACTION} from actions where id = $1 for update"))
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await?;
        if now.draft()?.fingerprint() != *seen
            || !matches!(now.status.as_str(), "waiting" | "failed" | "unsure" | "rejected")
        {
            return Err(Error::Conflict);
        }
        let a = sqlx::query_as(&format!(
            "update actions
             set status=$4, approved_by=$2, approved_print=$3, approved_at=now(), result='', updated_at=now(),
               second_by=null, second_print=null, second_at=null
             where id = $1 returning {ACTION}"
        ))
        .bind(id)
        .bind(self.me.0)
        .bind(&seen.0)
        .bind(if ask { "asked" } else { "approved" })
        .fetch_one(&mut *self.tx)
        .await?;
        if !ask {
            self.queue("send", id).await?;
        }
        Ok(a)
    }

    /// The second yes. This scope is the writer's, because only they can change
    /// their draft, and `by` is the owner or admin who read it.
    ///
    /// # Errors
    /// [`Error::Conflict`] if it changed, or nobody asks any more.
    pub async fn second_yes(&mut self, id: Uuid, by: PersonId, seen: &Fingerprint) -> Result<Action> {
        let new = sqlx::query_as(&format!(
            "update actions
             set status='approved', second_by=$2, second_print=$3, second_at=now(), updated_at=now()
             where id = $1 and status='asked' and approved_print=$3 and owner_id <> $2 returning {ACTION}"
        ))
        .bind(id)
        .bind(by.0)
        .bind(&seen.0)
        .fetch_optional(&mut *self.tx)
        .await?;
        let a = self.or_conflict(id, new).await?;
        self.queue("send", id).await?;
        Ok(a)
    }

    /// An owner or admin said no, so the writer has the draft back.
    ///
    /// # Errors
    /// [`Error::Conflict`] if nobody asks any more.
    pub async fn second_no(&mut self, id: Uuid) -> Result<Action> {
        let new = sqlx::query_as(&format!(
            "update actions
             set status='waiting', approved_by=null, approved_print=null, approved_at=null, updated_at=now(),
               result='An owner or admin said no. Change it and ask again, or throw it away.'
             where id = $1 and status='asked' returning {ACTION}"
        ))
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        self.or_conflict(id, new).await
    }

    /// # Errors
    /// [`Error::Conflict`] once it is on its way.
    pub async fn reject_action(&mut self, id: Uuid) -> Result<Action> {
        let new = sqlx::query_as(&format!(
            "update actions set status='rejected', updated_at=now()
             where id = $1 and status in ('waiting','asked','approved','failed','unsure') returning {ACTION}"
        ))
        .bind(id)
        .fetch_optional(&mut *self.tx)
        .await?;
        self.or_conflict(id, new).await
    }

    async fn or_conflict(&mut self, id: Uuid, new: Option<Action>) -> Result<Action> {
        if let Some(a) = new {
            return Ok(a);
        }
        self.action(id).await?;
        Err(Error::Conflict)
    }

    /// Claims an approved draft for sending. If we find one already marked as
    /// sending, a server stopped halfway: it may have gone out, so we ask the
    /// person instead of risking a second copy.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn claim_send(&mut self, id: Uuid) -> Result<Option<Action>> {
        let a = self.action(id).await?;
        match a.status.as_str() {
            "approved" => {
                // Checked again as it changes, because the person may press
                // Reject at this very moment.
                let mine = sqlx::query(
                    "update actions set status='sending', updated_at=now() where id=$1 and status='approved'",
                )
                .bind(id)
                .execute(&mut *self.tx)
                .await?;
                Ok((mine.rows_affected() == 1).then_some(a))
            }
            "sending" => {
                self.end_send(
                    id,
                    "unsure",
                    "Teamspace stopped while this was being sent. Check whether it arrived before you send it again.",
                )
                .await?;
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    /// # Errors
    /// If the database fails.
    pub async fn end_send(&mut self, id: Uuid, status: &str, result: &str) -> Result<()> {
        sqlx::query(
            "update actions set status=$2, result=$3, updated_at=now()
             where id=$1 and status='sending'",
        )
        .bind(id)
        .bind(status)
        .bind(result)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Asks a second agent to look at a draft.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not yours.
    pub async fn queue_check(&mut self, id: Uuid) -> Result<()> {
        if self.action(id).await?.owner_id != self.me.0 {
            return Err(Error::NotFound);
        }
        sqlx::query("update actions set check_note='Checking…' where id=$1").bind(id).execute(&mut *self.tx).await?;
        self.queue("check", id).await
    }

    /// Saves the checker's note, unless the draft changed while it was read.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn save_check(&mut self, checked: &Action, note: &str) -> Result<()> {
        sqlx::query("update actions set check_note=$2 where id=$1 and target=$3 and subject=$4 and body=$5")
            .bind(checked.id)
            .bind(note)
            .bind(&checked.target)
            .bind(&checked.subject)
            .bind(&checked.body)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }
}
