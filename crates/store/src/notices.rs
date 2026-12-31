//! Tells a person that something needs them. Each notice belongs to one person.

use serde::Serialize;
use sqlx::FromRow;
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Result, Scope, live::Event};

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Notice {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    /// Where it opens, such as `room/<id>` or `emails/<id>`.
    pub link: String,
    pub read: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

pub struct NewNotice<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub body: &'a str,
    pub link: &'a str,
    /// The message it is about, whose words it shows.
    pub about: Option<Uuid>,
}

impl Scope {
    /// Adds a notice for someone, and tells their screens.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn notify(&mut self, person: Uuid, n: &NewNotice<'_>) -> Result<()> {
        let cut = |t: &str, most: usize| t.chars().take(most).collect::<String>();
        sqlx::query(
            "insert into notices (id, workspace_id, person_id, kind, title, body, link, about) values ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(person)
        .bind(n.kind)
        .bind(cut(n.title, 200))
        .bind(cut(n.body, 300))
        .bind(n.link)
        .bind(n.about)
        .execute(&mut *self.tx)
        .await?;
        self.tell(Event::Notices { person }).await
    }

    /// Your newest notices.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn notices(&mut self) -> Result<Vec<Notice>> {
        Ok(sqlx::query_as(
            "select n.id, n.kind, n.title, coalesce(left(m.body, 300), n.body) as body, n.link, n.read_at is not null as read,
               n.created_at from notices n left join messages m on m.id = n.about order by n.created_at desc limit 50",
        )
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Marks notices with this link as read. An empty link means all of them.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn read_notices(&mut self, link: &str) -> Result<()> {
        sqlx::query("update notices set read_at = now() where read_at is null and ($1 = '' or link = $1)")
            .bind(link)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }
}
