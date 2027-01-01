//! The company, its people, its connections and its activity log.

use serde::Serialize;
use serde_json::Value;
use sqlx::FromRow;
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub goal: String,
    pub goal_done: i32,
    pub goal_target: i32,
    #[ts(type = "number")]
    pub monthly_tokens: i64,
    pub default_agent: String,
    /// The word after the number, such as "cafés".
    pub goal_unit: String,
    /// The day the goal should be reached, as `2027-01-31`.
    pub goal_by: Option<String>,
    /// Choices for the whole company, such as what agents may do.
    #[ts(type = "Record<string, unknown>")]
    pub prefs: Value,
    /// Set by a hosted edition only.
    #[ts(type = "Record<string, unknown> | null")]
    pub plan: Option<Value>,
    pub demo: bool,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Person {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub role: String,
    /// The robot: shape, plus 6 times expression, plus 36 times colour.
    pub face: i16,
    pub removed: bool,
    pub title: String,
    pub about: String,
    /// Empty, or for example "until 2 pm".
    pub away: String,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub seen_at: OffsetDateTime,
}

/// What only the person themselves sees and sets.
#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Mine {
    /// How agents should write for this person.
    pub writing: String,
    #[ts(type = "Record<string, unknown>")]
    pub prefs: Value,
}

/// What a person may change about themselves.
pub struct Profile<'a> {
    pub name: &'a str,
    pub face: i16,
    pub title: &'a str,
    pub writing: &'a str,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Activity {
    #[ts(type = "number")]
    pub id: i64,
    pub person_id: Option<Uuid>,
    /// Set when an agent did it.
    pub agent: Option<String>,
    /// `people`, `agents` or `security`.
    pub kind: String,
    pub what: String,
    /// `done`, `blocked` or `failed`.
    pub outcome: String,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

/// A line for the log about an agent.
pub struct Did<'a> {
    pub agent: &'a str,
    /// What it did, without titles, names or words from private things.
    pub what: &'a str,
    pub outcome: &'a str,
}

/// Which lines to read.
#[derive(Debug, Default)]
pub struct Lines<'a> {
    /// Only lines older than this one.
    pub before: Option<i64>,
    pub kind: Option<&'a str>,
    pub outcome: Option<&'a str>,
}

/// The secret is encrypted before it reaches this crate.
#[derive(Debug, Clone, FromRow)]
pub struct Connection {
    pub kind: String,
    pub settings: Value,
    pub secret: Vec<u8>,
}

const PERSON: &str = "id, name, email, role, face, title, about, away, seen_at, removed_at is not null as removed";

impl Scope {
    /// # Errors
    /// If the database fails.
    pub async fn workspace(&mut self) -> Result<Workspace> {
        Ok(sqlx::query_as(
            "select id, name, goal, goal_done, goal_target, monthly_tokens, default_agent, goal_unit,
             to_char(goal_by, 'YYYY-MM-DD') as goal_by, prefs, plan, demo from workspaces",
        )
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// If a value is out of range.
    pub async fn save_workspace(&mut self, w: &Workspace) -> Result<()> {
        sqlx::query(
            "update workspaces
             set name=$1, goal=$2, goal_done=$3, goal_target=$4, monthly_tokens=$5, default_agent=$6,
               goal_unit=$7, goal_by=$8::date",
        )
        .bind(&w.name)
        .bind(&w.goal)
        .bind(w.goal_done)
        .bind(w.goal_target)
        .bind(w.monthly_tokens)
        .bind(&w.default_agent)
        .bind(&w.goal_unit)
        .bind(&w.goal_by)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// # Errors
    /// If the database fails.
    pub async fn people(&mut self) -> Result<Vec<Person>> {
        Ok(sqlx::query_as(&format!("select {PERSON} from people order by created_at")).fetch_all(&mut *self.tx).await?)
    }

    /// # Errors
    /// [`Error::NotFound`] if there is no such person here.
    pub async fn person_by_id(&mut self, id: Uuid) -> Result<Person> {
        Ok(sqlx::query_as(&format!("select {PERSON} from people where id=$1"))
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    /// # Errors
    /// If the name is empty or too long.
    pub async fn save_me(&mut self, p: &Profile<'_>) -> Result<()> {
        sqlx::query("update people set name=$2, face=$3, title=$4, writing=$5 where id=$1")
            .bind(self.me.0)
            .bind(p.name)
            .bind(p.face)
            .bind(p.title)
            .bind(p.writing)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// # Errors
    /// If the database fails.
    pub async fn mine(&mut self) -> Result<Mine> {
        Ok(sqlx::query_as("select writing, prefs from people where id=$1")
            .bind(self.me.0)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn connections(&mut self) -> Result<Vec<Connection>> {
        Ok(sqlx::query_as("select kind, settings, secret from connections order by kind")
            .fetch_all(&mut *self.tx)
            .await?)
    }

    /// # Errors
    /// [`Error::NotFound`] if it is not connected.
    pub async fn connection(&mut self, kind: &str) -> Result<Connection> {
        Ok(sqlx::query_as("select kind, settings, secret from connections where kind=$1")
            .bind(kind)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    /// # Errors
    /// If the kind is unknown.
    pub async fn save_connection(&mut self, c: &Connection) -> Result<()> {
        sqlx::query(
            "insert into connections (workspace_id, kind, settings, secret) values ($1,$2,$3,$4)
             on conflict (workspace_id, kind) do update
             set settings=excluded.settings, secret=excluded.secret, updated_at=now()",
        )
        .bind(self.ws.0)
        .bind(&c.kind)
        .bind(&c.settings)
        .bind(&c.secret)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Saves where a mailbox was read up to. It never brings a connection back:
    /// if the person disconnected or changed the password meanwhile, this fails.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is no longer the same connection.
    pub async fn update_connection(&mut self, c: &Connection) -> Result<()> {
        let n = sqlx::query("update connections set settings=$2, updated_at=now() where kind=$1 and secret=$3")
            .bind(&c.kind)
            .bind(&c.settings)
            .bind(&c.secret)
            .execute(&mut *self.tx)
            .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Clears up after a person who was removed: their mailbox password, their
    /// emails, and work that agents still do for them.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn forget_person(&mut self, kind: &str) -> Result<()> {
        sqlx::query(
            "update runs set status='stopped', finished_at=now()
             where asked_by=$1 and status in ('queued','working','paused')",
        )
        .bind(self.me.0)
        .execute(&mut *self.tx)
        .await?;
        sqlx::query("delete from connections where kind=$1").bind(kind).execute(&mut *self.tx).await?;
        sqlx::query("delete from work where kind='mail' and owner_id=$1")
            .bind(self.me.0)
            .execute(&mut *self.tx)
            .await?;
        self.end_mail().await
    }

    /// # Errors
    /// [`Error::NotFound`] if it is not connected.
    pub async fn delete_connection(&mut self, kind: &str) -> Result<()> {
        let n = sqlx::query("delete from connections where kind=$1").bind(kind).execute(&mut *self.tx).await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Adds a line to the activity log. Never put message text or keys in it.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn note(&mut self, kind: &str, what: &str) -> Result<()> {
        self.line(kind, self.me.0, None, what, "done").await
    }

    /// What an agent did, or was stopped from doing, for this person.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn agent_did(&mut self, d: &Did<'_>) -> Result<()> {
        self.line("agents", self.me.0, Some(d.agent), d.what, d.outcome).await
    }

    /// What became of a message, or what somebody else did with this person's
    /// draft.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn note_about(&mut self, who: Uuid, what: &str, outcome: &str) -> Result<()> {
        self.line("agents", who, None, what, outcome).await
    }

    async fn line(&mut self, kind: &str, who: Uuid, agent: Option<&str>, what: &str, outcome: &str) -> Result<()> {
        sqlx::query(
            "insert into activity (workspace_id, person_id, what, kind, agent, outcome)
             values ($1, nullif($2, '00000000-0000-0000-0000-000000000000'::uuid), $3, $4, $5, $6)",
        )
        .bind(self.ws.0)
        .bind(who)
        .bind(what)
        .bind(kind)
        .bind(agent)
        .bind(outcome)
        .execute(&mut *self.tx)
        .await?;
        // When an owner or admin adds a line, a few that are older than a year
        // go. The database refuses to remove newer ones.
        sqlx::query(
            "delete from activity where created_at < now() - interval '1 year'
             and id in (select id from activity where workspace_id = $1 order by id limit 20)",
        )
        .bind(self.ws.0)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// # Errors
    /// If the database fails.
    pub async fn activity(&mut self, show: &Lines<'_>, most: i64) -> Result<Vec<Activity>> {
        Ok(sqlx::query_as(
            "select id, person_id, agent, kind, what, outcome, created_at from activity
             where ($1::bigint is null or id < $1) and ($2::text is null or kind = $2)
               and ($3::text is null or outcome = $3)
             order by id desc limit $4",
        )
        .bind(show.before)
        .bind(show.kind)
        .bind(show.outcome)
        .bind(most)
        .fetch_all(&mut *self.tx)
        .await?)
    }
}
