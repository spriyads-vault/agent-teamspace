//! What the company knows: pages, decisions, code items, and search.

use serde::Serialize;
use sqlx::FromRow;
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Doc {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub body: String,
    pub version: i32,
    /// The oldest version people may open. Earlier ones were private.
    pub first_version: i32,
    pub private: bool,
    pub updated_by: String,
    /// An agent wrote it after reading outside text, and nobody checked it yet.
    pub read_outside: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub updated_at: OffsetDateTime,
}

/// Who is saving a page.
#[derive(Clone, Copy)]
pub struct Writer<'a> {
    pub name: &'a str,
    /// True for an agent that has read outside text.
    pub read_outside: bool,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Decision {
    pub id: Uuid,
    pub body: String,
    pub why: String,
    pub status: String,
    pub decided_by: String,
    /// Suggested by an agent that had read outside text.
    pub read_outside: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Version {
    pub version: i32,
    pub title: String,
    pub body: String,
    pub updated_by: String,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Item {
    pub source: String,
    pub repo: String,
    #[ts(type = "number")]
    pub number: i64,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub state: String,
    pub author: String,
    pub url: String,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub updated_at: OffsetDateTime,
    /// What it waits for, such as "Needs a reviewer". Empty if not known.
    pub waits_for: String,
    /// For example "tests passed". Empty if not known.
    pub checks: String,
    #[serde(with = "time::serde::rfc3339::option")]
    #[ts(type = "string | null")]
    pub created_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[ts(type = "string | null")]
    pub closed_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Hit {
    /// `message`, `doc`, `decision` or `item`.
    pub kind: String,
    pub id: String,
    pub title: String,
    pub text: String,
    /// The room, for a message.
    pub room_id: Option<Uuid>,
    /// True if a stranger could have written it.
    pub outside: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub at: OffsetDateTime,
}

const DOC: &str = "id, title, kind, body, version, first_version, private_to is not null as private, updated_by, read_outside, updated_at";
const DECISION: &str = "id, body, why, status, decided_by, read_outside, created_at";

impl Scope {
    /// # Errors
    /// If the database fails.
    pub async fn docs(&mut self) -> Result<Vec<Doc>> {
        Ok(sqlx::query_as(
            "select id, title, kind, left(body, 200) as body, version, first_version, private_to is not null as private,
               updated_by, read_outside, updated_at
             from docs order by updated_at desc limit 200",
        )
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn doc(&mut self, id: Uuid) -> Result<Doc> {
        Ok(sqlx::query_as(&format!("select {DOC} from docs where id = $1")).bind(id).fetch_one(&mut *self.tx).await?)
    }

    /// An earlier version of a page.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn doc_version(&mut self, id: Uuid, version: i32) -> Result<Version> {
        Ok(sqlx::query_as(
            "select version, title, body, updated_by, created_at from doc_versions where doc_id = $1 and version = $2",
        )
        .bind(id)
        .bind(version)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// Pages start private. Their author shares them.
    ///
    /// # Errors
    /// If the title is empty or too long.
    pub async fn create_doc(&mut self, title: &str, kind: &str, body: &str, by: Writer<'_>) -> Result<Doc> {
        let id = Uuid::now_v7();
        let doc = sqlx::query_as(&format!(
            "insert into docs (id, workspace_id, title, kind, body, private_to, updated_by, read_outside)
             values ($1,$2,$3,$4,$5,$6,$7,$8) returning {DOC}"
        ))
        .bind(id)
        .bind(self.ws.0)
        .bind(title)
        .bind(kind)
        .bind(body)
        .bind(self.me.0)
        .bind(by.name)
        .bind(by.read_outside)
        .fetch_one(&mut *self.tx)
        .await?;
        self.keep_version(id).await?;
        Ok(doc)
    }

    async fn keep_version(&mut self, id: Uuid) -> Result<()> {
        sqlx::query(
            "insert into doc_versions (workspace_id, doc_id, version, title, body, updated_by)
             select workspace_id, id, version, title, body, updated_by from docs where id = $1",
        )
        .bind(id)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Saves over the version the writer read. If someone saved in between,
    /// nothing is lost: the writer is told.
    ///
    /// # Errors
    /// [`Error::Conflict`] if `version` is no longer the newest.
    pub async fn save_doc(&mut self, id: Uuid, version: i32, title: &str, body: &str, by: Writer<'_>) -> Result<Doc> {
        let new: Option<Doc> = sqlx::query_as(&format!(
            "update docs
             set title=$3, body=$4, updated_by=$5, read_outside=$6, version=version+1, updated_at=now()
             where id=$1 and version=$2 returning {DOC}"
        ))
        .bind(id)
        .bind(version)
        .bind(title)
        .bind(body)
        .bind(by.name)
        .bind(by.read_outside)
        .fetch_optional(&mut *self.tx)
        .await?;
        match new {
            Some(d) => {
                self.keep_version(id).await?;
                Ok(d)
            }
            None => {
                self.doc(id).await?;
                Err(Error::Conflict)
            }
        }
    }

    /// Shows a private page to the whole company, from this version on. What
    /// was written before stays unseen.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn share_doc(&mut self, id: Uuid) -> Result<Doc> {
        Ok(sqlx::query_as(&format!(
            "update docs set private_to = null, read_outside = false,
               first_version = case when private_to is null then first_version else version end where id = $1 returning {DOC}"
        ))
        .bind(id)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn decisions(&mut self) -> Result<Vec<Decision>> {
        Ok(sqlx::query_as(&format!(
            "select {DECISION} from decisions order by status = 'suggested' desc, uses desc, created_at desc limit 200"
        ))
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// The newest saved decisions, for an agent's instructions.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn saved_decisions(&mut self) -> Result<Vec<Decision>> {
        let sql = format!("select {DECISION} from decisions where status = 'saved' order by created_at desc limit 100");
        Ok(sqlx::query_as(&sql).fetch_all(&mut *self.tx).await?)
    }

    /// An agent's suggestion stays private until a person saves it.
    ///
    /// # Errors
    /// If it is empty or too long.
    pub async fn suggest_decision(&mut self, body: &str, why: &str, by: Writer<'_>) -> Result<()> {
        sqlx::query(
            "insert into decisions (id, workspace_id, body, why, status, private_to, decided_by, read_outside)
             values ($1,$2,$3,$4,'suggested',$5,$6,$7)",
        )
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(body)
        .bind(why)
        .bind(self.me.0)
        .bind(by.name)
        .bind(by.read_outside)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// # Errors
    /// If it is empty or too long.
    pub async fn add_decision(&mut self, body: &str, why: &str, by: &str) -> Result<Decision> {
        Ok(sqlx::query_as(&format!(
            "insert into decisions (id, workspace_id, body, why, status, decided_by)
             values ($1,$2,$3,$4,'saved',$5) returning {DECISION}"
        ))
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(body)
        .bind(why)
        .bind(by)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// Counts that an agent found these decisions useful.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn count_uses(&mut self, ids: &[Uuid]) -> Result<()> {
        sqlx::query("update decisions set uses = uses + 1 where id = any($1)").bind(ids).execute(&mut *self.tx).await?;
        Ok(())
    }

    /// A person accepts a suggestion.
    ///
    /// # Errors
    /// [`Error::NotFound`] if there is no such suggestion.
    pub async fn save_decision(&mut self, id: Uuid, by: &str) -> Result<Decision> {
        Ok(sqlx::query_as(&format!(
            "update decisions set status='saved', private_to=null, decided_by=$2
             where id=$1 and status='suggested' returning {DECISION}"
        ))
        .bind(id)
        .bind(by)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// [`Error::NotFound`] if it does not exist.
    pub async fn delete_decision(&mut self, id: Uuid) -> Result<()> {
        let n = sqlx::query("delete from decisions where id=$1").bind(id).execute(&mut *self.tx).await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// # Errors
    /// If the database fails.
    pub async fn items(&mut self) -> Result<Vec<Item>> {
        Ok(sqlx::query_as(
            "select source, repo, number, kind, title, left(body, 4000) as body, state, author, url, updated_at,
               waits_for, checks, created_at, closed_at
             from items where state = 'open' or updated_at > now() - interval '60 days'
             order by state = 'open' desc, updated_at desc limit 500",
        )
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Saves news from GitHub or GitLab. Late, older news is ignored.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn save_item(&mut self, i: &Item) -> Result<()> {
        sqlx::query(
            "insert into items (workspace_id, source, repo, number, kind, title, body, state, author, url, updated_at,
               waits_for, created_at, closed_at)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
             on conflict (workspace_id, source, repo, kind, number) do update
             set title=excluded.title, body=excluded.body, state=excluded.state, author=excluded.author,
               url=excluded.url, updated_at=excluded.updated_at,
               waits_for=excluded.waits_for, created_at=excluded.created_at, closed_at=excluded.closed_at
             where items.updated_at <= excluded.updated_at",
        )
        .bind(self.ws.0)
        .bind(&i.source)
        .bind(&i.repo)
        .bind(i.number)
        .bind(&i.kind)
        .bind(&i.title)
        .bind(&i.body)
        .bind(&i.state)
        .bind(&i.author)
        .bind(&i.url)
        .bind(i.updated_at)
        .bind(&i.waits_for)
        .bind(i.created_at)
        .bind(i.closed_at)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// All pages this person may see, for taking them along.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn every_doc(&mut self) -> Result<Vec<Uuid>> {
        Ok(sqlx::query_scalar("select id from docs order by id").fetch_all(&mut *self.tx).await?)
    }

    /// All decisions this person may see.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn every_decision(&mut self) -> Result<Vec<Decision>> {
        Ok(sqlx::query_as(&format!("select {DECISION} from decisions order by id")).fetch_all(&mut *self.tx).await?)
    }

    /// Searches everything this person may see. Row security limits the rest.
    ///
    /// `shown_in` names a room where the results will be read by others. Then
    /// only things those people can already see are found. `for_agent` leaves
    /// out direct messages, which agents never read.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn search(
        &mut self,
        words: &str,
        limit: i64,
        shown_in: Option<Uuid>,
        for_agent: bool,
    ) -> Result<Vec<Hit>> {
        Ok(sqlx::query_as(SEARCH)
            .bind(words)
            .bind(limit)
            .bind(shown_in)
            .bind(for_agent)
            .fetch_all(&mut *self.tx)
            .await?)
    }
}

/// For a very common word, only the newest matches are compared.
const SEARCH: &str = "
with q as (select websearch_to_tsquery('english', $1) as q),
near as materialized (
  select w.message_id, ts_rank(w.words, q) as score from q, message_words w
  where w.workspace_id = app_ws() and w.words @@ q order by w.seq desc limit 5000)
select kind, id, title, text, room_id, outside, at from (
  (select 'message' as kind, m.id::text, coalesce(p.name, m.agent, '') || ' in ' || r.name as title,
     left(m.body, 600) as text, m.room_id, coalesce(u.read_outside, false) as outside, m.created_at as at, near.score
   from near join messages m on m.id = near.message_id join rooms r on r.id = m.room_id
     left join people p on p.id = m.person_id left join runs u on u.id = m.run_id
   where ($3::uuid is null or r.kind = 'open' or r.id = $3) and (r.kind <> 'direct' or not $4)
   order by near.score desc, at desc limit $2)
  union all
  (select 'doc', d.id::text, d.title, left(d.body, 600), null, d.read_outside, d.updated_at,
     (ts_rank(d.words, q) * 1.5)::real as score
   from q, docs d where d.words @@ q and ($3::uuid is null or d.private_to is null)
   order by score desc limit $2)
  union all
  (select 'decision', c.id::text, c.body, c.why, null, c.status = 'suggested', c.created_at,
     (ts_rank(c.words, q) * 2)::real as score
   from q, decisions c where c.words @@ q and ($3::uuid is null or c.private_to is null)
   order by score desc limit $2)
  union all
  (select 'item', i.source || ':' || i.repo || '#' || i.number, i.title, left(i.body, 600), null, true,
    i.updated_at,
     ts_rank(i.words, q) as score
   from q, items i where i.words @@ q order by score desc limit $2)
) hits order by score desc, at desc limit $2";
