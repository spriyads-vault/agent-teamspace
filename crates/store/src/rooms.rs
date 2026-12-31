//! Rooms and messages.

use serde::Serialize;
use sqlx::FromRow;
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Room {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    #[ts(type = "number")]
    pub unread: i64,
    pub joined: bool,
    /// Agents that people here usually ask.
    pub agents: Vec<String>,
    /// For a direct room, the other person.
    pub with: Option<Uuid>,
    /// What you want to hear about it: `all`, `mentions` or `mute`.
    pub notify: String,
    /// You may rename it and remove people.
    pub manage: bool,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Message {
    pub id: Uuid,
    #[ts(type = "number")]
    pub seq: i64,
    pub room_id: Uuid,
    pub person_id: Option<Uuid>,
    pub agent: Option<String>,
    pub run_id: Option<Uuid>,
    pub body: String,
    /// The message this one answers, when it is part of a thread.
    pub parent_id: Option<Uuid>,
    /// How many answers are under it.
    #[ts(type = "number")]
    pub replies: i64,
    /// Its words are gone, and only the answers under it are left.
    pub deleted: bool,
    /// People it calls by name.
    pub mentions: Vec<Uuid>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[ts(type = "string | null")]
    pub edited_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

/// Someone who should hear about a message.
#[derive(Debug, FromRow)]
pub struct Listener {
    pub id: Uuid,
    pub name: String,
}

/// A line of conversation, as an agent reads it.
#[derive(Debug, FromRow)]
pub struct Line {
    pub who: String,
    pub body: String,
    pub outside: bool,
}

const MESSAGE: &str = "id, seq, room_id, person_id, agent, run_id, body, parent_id, mentions, edited_at,
  created_at, deleted_at is not null as deleted,
  (select count(*) from messages r where r.parent_id = messages.id) as replies";

impl Scope {
    /// # Errors
    /// If the database fails.
    pub async fn rooms(&mut self) -> Result<Vec<Room>> {
        Ok(sqlx::query_as(
            "select r.id, r.name, r.kind, r.agents, m.person_id is not null as joined,
               coalesce(m.notify, 'mentions') as notify,
               r.kind in ('open','private') and (r.created_by = $1 or exists (select 1 from people p
                 where p.id = $1 and p.role in ('owner','admin'))) as manage,
               (select o.person_id from room_members o
                 where r.kind = 'direct' and o.room_id = r.id and o.person_id <> $1) as with,
               case when m.person_id is null or m.notify = 'mute' then 0 else (select count(*)
             from (select x.person_id from messages x where x.room_id = r.id and x.seq > m.read_seq and x.parent_id is null
             order by x.seq limit 200) n where n.person_id is distinct from $1) end as unread
             from rooms r left join room_members m on m.room_id = r.id and m.person_id = $1
             order by r.kind = 'ask' desc, r.created_at",
        )
        .bind(self.me.0)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// The rooms this person may see. The live stream filters with it.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn visible_rooms(&mut self) -> Result<Vec<Uuid>> {
        Ok(sqlx::query_scalar("select id from rooms").fetch_all(&mut *self.tx).await?)
    }

    pub(crate) async fn insert_room(&mut self, name: &str, kind: &str) -> Result<Uuid> {
        let id = Uuid::now_v7();
        sqlx::query("insert into rooms (id, workspace_id, name, kind, created_by) values ($1,$2,$3,$4,$5)")
            .bind(id)
            .bind(self.ws.0)
            .bind(name)
            .bind(kind)
            .bind(self.me.0)
            .execute(&mut *self.tx)
            .await?;
        sqlx::query("insert into room_members (workspace_id, room_id, person_id) values ($1,$2,$3)")
            .bind(self.ws.0)
            .bind(id)
            .bind(self.me.0)
            .execute(&mut *self.tx)
            .await?;
        Ok(id)
    }

    /// An open room starts with everyone in it, so everyone sees what is new.
    ///
    /// # Errors
    /// If the name is empty or too long.
    pub async fn create_room(&mut self, name: &str, private: bool) -> Result<Uuid> {
        let id = self.insert_room(name, if private { "private" } else { "open" }).await?;
        if !private {
            sqlx::query(
                "insert into room_members (workspace_id, room_id, person_id)
                 select workspace_id, $1, id from people where removed_at is null
                 on conflict do nothing",
            )
            .bind(id)
            .execute(&mut *self.tx)
            .await?;
        }
        Ok(id)
    }

    /// Opens the private room between you and one other person.
    ///
    /// # Errors
    /// [`Error::NotFound`] if there is no such person, or it is you.
    pub async fn direct_room(&mut self, other: Uuid) -> Result<Uuid> {
        if other == self.me.0 {
            return Err(Error::NotFound);
        }
        let name: String = sqlx::query_scalar("select name from people where id = $1 and removed_at is null")
            .bind(other)
            .fetch_one(&mut *self.tx)
            .await?;
        let pair = format!("{} {}", other.min(self.me.0), other.max(self.me.0));
        // Two people may open it at the same moment. The lock makes one wait.
        sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))").bind(&pair).execute(&mut *self.tx).await?;
        let old = sqlx::query_scalar("select id from rooms where pair = $1").bind(&pair);
        if let Some(id) = old.fetch_optional(&mut *self.tx).await? {
            return Ok(id);
        }
        let id = self.insert_room(&name, "direct").await?;
        sqlx::query("update rooms set pair = $2 where id = $1").bind(id).bind(&pair).execute(&mut *self.tx).await?;
        sqlx::query("insert into room_members (workspace_id, room_id, person_id) values ($1,$2,$3)")
            .bind(self.ws.0)
            .bind(id)
            .bind(other)
            .execute(&mut *self.tx)
            .await?;
        Ok(id)
    }

    /// May this person rename the room and remove people? The one who made it
    /// can, and so can owners and admins who can see it.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn may_manage(&mut self, room: Uuid) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "select kind in ('open','private') and (created_by = $2 or exists (select 1 from people p
               where p.id = $2 and p.role in ('owner','admin'))) from rooms where id = $1",
        )
        .bind(room)
        .bind(self.me.0)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// Changes a room's name and agents.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you may not manage it.
    pub async fn save_room(&mut self, room: Uuid, name: &str, agents: &[String]) -> Result<()> {
        if !self.may_manage(room).await? {
            return Err(Error::NotFound);
        }
        let n = sqlx::query("update rooms set name = $2, agents = $3 where id = $1")
            .bind(room)
            .bind(name)
            .bind(agents)
            .execute(&mut *self.tx)
            .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Puts a new person in every open room. Older messages count as read.
    pub(crate) async fn join_open_rooms(&mut self) -> Result<()> {
        sqlx::query(
            "insert into room_members (workspace_id, room_id, person_id, read_seq)
             select r.workspace_id, r.id, $1, coalesce((select max(seq) from messages m
             where m.room_id = r.id), 0) from rooms r where r.kind = 'open' on conflict do nothing",
        )
        .bind(self.me.0)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Who is in a room.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn members(&mut self, room: Uuid) -> Result<Vec<Uuid>> {
        self.room_kind(room).await?;
        Ok(sqlx::query_scalar("select person_id from room_members where room_id = $1 order by person_id limit 5000")
            .bind(room)
            .fetch_all(&mut *self.tx)
            .await?)
    }

    /// Adds someone. You must be able to see the room, and nobody can be added
    /// to another person's Ask room.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn add_member(&mut self, room: Uuid, person: Uuid) -> Result<()> {
        self.room_kind(room)
            .await
            .and_then(|k| if k == "ask" || k == "direct" { Err(Error::NotFound) } else { Ok(()) })?;
        let active: bool =
            sqlx::query_scalar("select exists (select 1 from people where id = $1 and removed_at is null)")
                .bind(person)
                .fetch_one(&mut *self.tx)
                .await?;
        if !active {
            return Err(Error::NotFound);
        }
        sqlx::query(
            "insert into room_members (workspace_id, room_id, person_id) values ($1,$2,$3)
             on conflict do nothing",
        )
        .bind(self.ws.0)
        .bind(room)
        .bind(person)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn room_kind(&mut self, room: Uuid) -> Result<String> {
        Ok(sqlx::query_scalar("select kind from rooms where id = $1").bind(room).fetch_one(&mut *self.tx).await?)
    }

    /// The agents that may work in a room.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn room_agents(&mut self, room: Uuid) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar("select agents from rooms where id = $1").bind(room).fetch_one(&mut *self.tx).await?)
    }

    /// Chooses what you hear about a room.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you are not in it.
    pub async fn set_notify(&mut self, room: Uuid, notify: &str) -> Result<()> {
        let n = sqlx::query("update room_members set notify = $3 where room_id = $1 and person_id = $2")
            .bind(room)
            .bind(self.me.0)
            .bind(notify)
            .execute(&mut *self.tx)
            .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// The newest 60 messages in time order, without the answers under them.
    /// Each says how many answers it has. `before` pages back.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn messages(&mut self, room: Uuid, before: Option<i64>) -> Result<Vec<Message>> {
        self.room_kind(room).await?;
        let mut rows: Vec<Message> = sqlx::query_as(&format!(
            "select {MESSAGE} from messages where room_id = $1 and seq < $2 and parent_id is null order by seq desc limit 60"
        ))
        .bind(room)
        .bind(before.unwrap_or(i64::MAX))
        .fetch_all(&mut *self.tx)
        .await?;
        rows.reverse();
        Ok(rows)
    }

    /// The message that started a thread, and the newest 300 answers to it.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn thread_messages(&mut self, first: Uuid) -> Result<Vec<Message>> {
        let mut rows: Vec<Message> =
            sqlx::query_as(&format!("select {MESSAGE} from messages where parent_id = $1 order by seq desc limit 300"))
                .bind(first)
                .fetch_all(&mut *self.tx)
                .await?;
        rows.push(self.message(first).await?);
        rows.reverse();
        Ok(rows)
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn message(&mut self, id: Uuid) -> Result<Message> {
        let sql = format!("select {MESSAGE} from messages where id = $1");
        Ok(sqlx::query_as(&sql).bind(id).fetch_one(&mut *self.tx).await?)
    }

    /// Every message in a room after `after`, a thousand at a time.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn every_message(&mut self, room: Uuid, after: i64) -> Result<Vec<Message>> {
        let sql = format!("select {MESSAGE} from messages where room_id = $1 and seq > $2 order by seq limit 1000");
        Ok(sqlx::query_as(&sql).bind(room).bind(after).fetch_all(&mut *self.tx).await?)
    }

    /// Posts as this person. `picked` are people chosen from the list, for
    /// when two share a first name. Sending the same id twice posts once.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room, or the thread is not in it.
    pub async fn post(
        &mut self,
        id: Uuid,
        room: Uuid,
        body: &str,
        parent: Option<Uuid>,
        picked: &[Uuid],
    ) -> Result<(Message, bool)> {
        self.room_kind(room).await?;
        let parent = self.thread(room, parent).await?;
        let mentions = self.called(room, body, picked).await?;
        let new: Option<Message> = sqlx::query_as(&format!(
            "insert into messages (id, workspace_id, room_id, person_id, body, parent_id, mentions)
             values ($1,$2,$3,$4,$5,$6,$7) on conflict (id) do nothing returning {MESSAGE}"
        ))
        .bind(id)
        .bind(self.ws.0)
        .bind(room)
        .bind(self.me.0)
        .bind(body)
        .bind(parent)
        .bind(&mentions)
        .fetch_optional(&mut *self.tx)
        .await?;
        if let Some(m) = new {
            // An answer in a thread does not mean the room above it was read.
            if m.parent_id.is_none() {
                self.mark_read(room, m.seq).await?;
            }
            return Ok((m, true));
        }
        let old = sqlx::query_as(&format!(
            "select {MESSAGE} from messages where id = $1 and room_id = $2 and person_id = $3"
        ))
        .bind(id)
        .bind(room)
        .bind(self.me.0)
        .fetch_one(&mut *self.tx)
        .await?;
        Ok((old, false))
    }

    /// The first message of a thread. An answer to an answer joins the same
    /// thread, so nobody has to follow a tree.
    async fn thread(&mut self, room: Uuid, parent: Option<Uuid>) -> Result<Option<Uuid>> {
        let Some(p) = parent else { return Ok(None) };
        let first: Uuid =
            sqlx::query_scalar("select coalesce(parent_id, id) from messages where id = $1 and room_id = $2")
                .bind(p)
                .bind(room)
                .fetch_one(&mut *self.tx)
                .await?;
        Ok(Some(first))
    }

    /// People in the room that `body` calls with `@Maya` or `@everyone`. Only
    /// people who can already read the room are called.
    async fn called(&mut self, room: Uuid, body: &str, picked: &[Uuid]) -> Result<Vec<Uuid>> {
        let text = body.to_lowercase();
        let words: Vec<&str> = text
            .split(|c: char| c.is_whitespace() || "(),;:!?\"'’".contains(c))
            .filter_map(|w| w.strip_prefix('@'))
            .map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric()))
            .collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let here: Vec<Listener> = sqlx::query_as(
            "select p.id, lower(split_part(p.name, ' ', 1)) as name from people p
             join room_members m on m.person_id = p.id and m.room_id = $1
             where p.removed_at is null and p.id <> $2",
        )
        .bind(room)
        .bind(self.me.0)
        .fetch_all(&mut *self.tx)
        .await?;
        let all = words.iter().any(|w| ["everyone", "channel", "here"].contains(w));
        let named: Vec<Listener> = here.into_iter().filter(|l| all || words.contains(&l.name.as_str())).collect();
        // Someone chosen from the list settles which of two Mayas is meant.
        let chosen = |name: &str| named.iter().any(|l| l.name == name && picked.contains(&l.id));
        Ok(named.iter().filter(|l| all || !chosen(&l.name) || picked.contains(&l.id)).map(|l| l.id).collect())
    }

    /// What each person in a room wants to hear about it.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn wishes(&mut self, room: Uuid) -> Result<Vec<(Uuid, String)>> {
        let sql = "select person_id, notify from room_members where room_id = $1 and notify <> 'mentions'";
        Ok(sqlx::query_as(sql).bind(room).fetch_all(&mut *self.tx).await?)
    }

    /// Everyone who wrote in a thread and can still read the room.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn thread_people(&mut self, first: Uuid) -> Result<Vec<Uuid>> {
        Ok(sqlx::query_scalar(
            "select distinct x.person_id from messages x join room_members m
               on m.room_id = x.room_id and m.person_id = x.person_id
             where x.id = $1 or x.parent_id = $1",
        )
        .bind(first)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Changes your own words. Agents and other people's messages stay.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not yours.
    pub async fn edit_message(&mut self, id: Uuid, body: &str) -> Result<Message> {
        let m = sqlx::query_as(&format!(
            "update messages set body = $3, edited_at = now()
             where id = $1 and person_id = $2 and deleted_at is null returning {MESSAGE}"
        ))
        .bind(id)
        .bind(self.me.0)
        .bind(body)
        .fetch_one(&mut *self.tx)
        .await?;
        sqlx::query("update runs set question = $2 where message_id = $1")
            .bind(id)
            .bind(body)
            .execute(&mut *self.tx)
            .await?;
        Ok(m)
    }

    /// Deletes your own words everywhere, also from notices and agent work. If
    /// others answered, an empty message stays so that their words do too.
    /// Returns its room.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not yours.
    pub async fn delete_message(&mut self, id: Uuid) -> Result<Uuid> {
        // Someone may be answering right now. The lock waits for them, and the
        // look for answers below then sees theirs.
        sqlx::query("select 1 from messages where id = $1 and person_id = $2 for update")
            .bind(id)
            .bind(self.me.0)
            .fetch_one(&mut *self.tx)
            .await?;
        let room = sqlx::query_scalar(
            "update messages set body = '', mentions = '{}', deleted_at = now()
             where id = $1 and person_id = $2 returning room_id",
        )
        .bind(id)
        .bind(self.me.0)
        .fetch_one(&mut *self.tx)
        .await?;
        sqlx::query(
            "update runs set question = '', finished_at = coalesce(finished_at, now()),
               status = case when status in ('queued','working','paused') then 'stopped' else status end
             where message_id = $1",
        )
        .bind(id)
        .execute(&mut *self.tx)
        .await?;
        sqlx::query(
            "delete from messages m where id = $1 and not exists (select 1 from messages r where r.parent_id = m.id)",
        )
        .bind(id)
        .execute(&mut *self.tx)
        .await?;
        Ok(room)
    }

    /// Leaves a room, or removes someone from a room you manage.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you may not.
    pub async fn remove_member(&mut self, room: Uuid, person: Uuid) -> Result<()> {
        if person != self.me.0 && !self.may_manage(room).await? {
            return Err(Error::NotFound);
        }
        let n = sqlx::query(
            "delete from room_members m using rooms r
             where r.id = m.room_id and m.room_id = $1 and m.person_id = $2 and r.kind in ('open','private')",
        )
        .bind(room)
        .bind(person)
        .execute(&mut *self.tx)
        .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// # Errors
    /// If the database fails.
    pub async fn post_as_agent(&mut self, room: Uuid, agent: &str, run: Uuid, body: &str) -> Result<Message> {
        Ok(sqlx::query_as(&format!(
            "insert into messages (id, workspace_id, room_id, agent, run_id, body, parent_id)
             values ($1,$2,$3,$4,$5,$6, (select thread_id from runs where id = $5)) returning {MESSAGE}"
        ))
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(room)
        .bind(agent)
        .bind(run)
        .bind(body)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// True if this was news.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn mark_read(&mut self, room: Uuid, seq: i64) -> Result<bool> {
        let n = sqlx::query(
            "update room_members set read_seq = $3
             where room_id = $1 and person_id = $2 and read_seq < $3",
        )
        .bind(room)
        .bind(self.me.0)
        .bind(seq)
        .execute(&mut *self.tx)
        .await?;
        Ok(n.rows_affected() == 1)
    }

    /// The last few messages before a run started, oldest first.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn history(&mut self, room: Uuid, before: OffsetDateTime, thread: Option<Uuid>) -> Result<Vec<Line>> {
        let mut rows: Vec<Line> = sqlx::query_as(
            "select coalesce(p.name, m.agent, '') as who, left(m.body, 1500) as body, coalesce(u.read_outside,
               false) as outside
             from messages m left join people p on p.id = m.person_id
             left join runs u on u.id = m.run_id where m.room_id = $1 and m.created_at < $2
               and coalesce(m.parent_id, m.id) is not distinct from coalesce($3, coalesce(m.parent_id, m.id))
             order by m.seq desc limit 20",
        )
        .bind(room)
        .bind(before)
        .bind(thread)
        .fetch_all(&mut *self.tx)
        .await?;
        rows.reverse();
        Ok(rows)
    }
}
