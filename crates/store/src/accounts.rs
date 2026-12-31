//! Sign-in. The only file that reads the tables without row security.

use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::FromRow;
use teamspace_core::{PersonId, Role, WorkspaceId};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope, Store};

/// Only the hash of a token is stored, so a stolen backup cannot sign anyone in.
fn hashed(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub struct Login {
    pub person: PersonId,
    pub workspace: WorkspaceId,
    pub password_hash: String,
}

pub struct Session {
    pub person: PersonId,
    pub workspace: WorkspaceId,
    pub role: Role,
}

#[derive(Clone, Copy)]
pub enum LinkKind {
    Invite,
    Reset,
}
impl LinkKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Invite => "invite",
            Self::Reset => "reset",
        }
    }
}

pub struct Link {
    pub workspace: WorkspaceId,
    pub person: Option<PersonId>,
    pub email: String,
    pub role: Role,
    pub created_by: Option<PersonId>,
}

/// An invite nobody has used yet.
#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct OpenInvite {
    pub email: String,
    pub role: String,
    pub created_by: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub expires_at: OffsetDateTime,
}

pub struct NewPerson<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub password_hash: &'a str,
    /// The robot they picked. Without one, they get the next in line.
    pub face: Option<i16>,
}

/// A place where someone is logged in.
#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Device {
    pub id: Uuid,
    pub device: String,
    pub place: String,
    pub this_one: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub seen_at: OffsetDateTime,
}

/// Someone who asked to join a company.
#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Request {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub why: String,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

type LinkRow = (Uuid, Option<Uuid>, String, String);
fn link((ws, person, email, role): LinkRow) -> Link {
    Link { workspace: WorkspaceId(ws), person: person.map(PersonId), email, role: Role::parse(&role), created_by: None }
}

impl Store {
    /// Is there a real company here? The sample company does not count, so
    /// people can look around first and then create their own.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn has_workspace(&self) -> Result<bool> {
        Ok(sqlx::query_scalar("select exists (select 1 from logins where email not like '%@mendwell.example')")
            .fetch_one(&self.pool)
            .await?)
    }

    /// Can anyone log in here? The sample company counts too.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn has_login(&self) -> Result<bool> {
        Ok(sqlx::query_scalar("select exists (select 1 from logins)").fetch_one(&self.pool).await?)
    }

    /// Creates a company, its owner, and the owner's private Ask room.
    /// With `only_first`, it works only on a server that has no company yet.
    ///
    /// # Errors
    /// [`Error::Conflict`] if the email is already used.
    pub async fn create_workspace(
        &self,
        company: &str,
        p: &NewPerson<'_>,
        only_first: bool,
    ) -> Result<(WorkspaceId, PersonId)> {
        let ws = WorkspaceId(Uuid::now_v7());
        let me = PersonId(Uuid::now_v7());
        let mut s = self.scope(ws, me).await?;
        if only_first {
            // Two people could press the button on a new server together. The
            // lock lets one through, and the other sees a company exists.
            sqlx::query("select pg_advisory_xact_lock(7238001)").execute(&mut *s.tx).await?;
            let taken: bool =
                sqlx::query_scalar("select exists (select 1 from logins where email not like '%@mendwell.example')")
                    .fetch_one(&mut *s.tx)
                    .await?;
            if taken {
                return Err(Error::Refused("Please ask an owner for an invite."));
            }
        }
        sqlx::query("insert into workspaces (id, name) values ($1, $2)")
            .bind(ws.0)
            .bind(company)
            .execute(&mut *s.tx)
            .await?;
        s.add_person(p, Role::Owner).await?;
        s.create_room("General", false).await?;
        s.commit().await?;
        Ok((ws, me))
    }

    /// Uses an invite once and creates the person.
    ///
    /// # Errors
    /// [`Error::NotFound`] if the link is unknown, used or old.
    pub async fn accept_invite(
        &self,
        token: &str,
        name: &str,
        password_hash: &str,
        face: Option<i16>,
    ) -> Result<(WorkspaceId, PersonId)> {
        let mut tx = self.pool.begin().await?;
        let l = link(
            sqlx::query_as(
                "delete from links where token_hash = $1 and kind = 'invite' and expires_at > now()
                 returning workspace_id, person_id, email, role",
            )
            .bind(hashed(token))
            .fetch_one(&mut *tx)
            .await?,
        );
        let me = PersonId(Uuid::now_v7());
        sqlx::query("select set_config('app.workspace', $1, true), set_config('app.person', $2, true)")
            .bind(l.workspace.0.to_string())
            .bind(me.0.to_string())
            .execute(&mut *tx)
            .await?;
        let mut s = Scope { tx, ws: l.workspace, me };
        s.add_person(&NewPerson { name, email: &l.email, password_hash, face }, l.role).await?;
        s.commit().await?;
        Ok((l.workspace, me))
    }

    /// # Errors
    /// [`Error::NotFound`] if nobody has this email.
    pub async fn login(&self, email: &str) -> Result<Login> {
        let (p, w, password_hash): (Uuid, Uuid, String) =
            sqlx::query_as("select person_id, workspace_id, password_hash from logins where email = $1")
                .bind(email)
                .fetch_one(&self.pool)
                .await?;
        Ok(Login { person: PersonId(p), workspace: WorkspaceId(w), password_hash })
    }

    /// Signs a person in. `password_hash` is the one that was just checked: if
    /// the password changed meanwhile, there is no session.
    ///
    /// # Errors
    /// [`Error::NotFound`] if the password changed or the person was removed.
    pub async fn start_session(
        &self,
        me: PersonId,
        password_hash: &str,
        token: &str,
        device: &str,
        until: OffsetDateTime,
    ) -> Result<()> {
        let done = sqlx::query(
            "insert into sessions (token_hash, person_id, workspace_id, expires_at, device)
             select $1, person_id, workspace_id, $4, left($5, 80) from logins
             where person_id = $2 and password_hash = $3 for share",
        )
        .bind(hashed(token))
        .bind(me.0)
        .bind(password_hash)
        .bind(until)
        .bind(device)
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// # Errors
    /// [`Error::NotFound`] if the session is unknown, old, or the person was removed.
    pub async fn session(&self, token: &str) -> Result<Session> {
        let (p, w): (Uuid, Uuid) = sqlx::query_as(
            "select person_id, workspace_id from sessions
             where token_hash = $1 and expires_at > now()",
        )
        .bind(hashed(token))
        .fetch_one(&self.pool)
        .await?;
        let (person, workspace) = (PersonId(p), WorkspaceId(w));
        let mut s = self.scope(workspace, person).await?;
        let role: String = sqlx::query_scalar("select role from people where id = $1 and removed_at is null")
            .bind(p)
            .fetch_one(&mut *s.tx)
            .await?;
        Ok(Session { person, workspace, role: Role::parse(&role) })
    }

    /// # Errors
    /// If the database fails.
    pub async fn end_session(&self, token: &str) -> Result<()> {
        sqlx::query("delete from sessions where token_hash = $1").bind(hashed(token)).execute(&self.pool).await?;
        Ok(())
    }

    /// Signs a person out everywhere, except the session named by `keep`.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn end_other_sessions(&self, me: PersonId, keep: Option<&str>) -> Result<()> {
        sqlx::query("delete from sessions where person_id = $1 and token_hash is distinct from $2")
            .bind(me.0)
            .bind(keep.map(hashed))
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Creates a one-time link. An earlier link of the same kind stops working.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn create_link(&self, kind: LinkKind, l: &Link, token: &str, until: OffsetDateTime) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "delete from links
             where expires_at < now() or (kind = $1 and email = $2 and workspace_id = $3)",
        )
        .bind(kind.as_str())
        .bind(&l.email)
        .bind(l.workspace.0)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "insert into links (token_hash, kind, workspace_id, person_id, email, role, expires_at, created_by)
             values ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(hashed(token))
        .bind(kind.as_str())
        .bind(l.workspace.0)
        .bind(l.person.map(|p| p.0))
        .bind(&l.email)
        .bind(l.role.as_str())
        .bind(until)
        .bind(l.created_by.map(|p| p.0))
        .execute(&mut *tx)
        .await?;
        Ok(tx.commit().await?)
    }

    /// Looks at an invite without using it.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is unknown, used or old.
    pub async fn invite(&self, token: &str) -> Result<(Link, String)> {
        let l = link(
            sqlx::query_as(
                "select workspace_id, person_id, email, role from links
                 where token_hash = $1 and kind = 'invite' and expires_at > now()",
            )
            .bind(hashed(token))
            .fetch_one(&self.pool)
            .await?,
        );
        let by: Option<Uuid> = sqlx::query_scalar("select created_by from links where token_hash = $1")
            .bind(hashed(token))
            .fetch_one(&self.pool)
            .await?;
        let l = Link { created_by: by.map(PersonId), ..l };
        let mut s = self.machine_scope(l.workspace).await?;
        let name = sqlx::query_scalar("select name from workspaces").fetch_one(&mut *s.tx).await?;
        Ok((l, name))
    }

    /// Is this link still good? A cheap look, before slow password work.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is unknown, used or old.
    pub async fn check_link(&self, kind: LinkKind, token: &str) -> Result<()> {
        sqlx::query("select 1 from links where token_hash = $1 and kind = $2 and expires_at > now()")
            .bind(hashed(token))
            .bind(kind.as_str())
            .fetch_one(&self.pool)
            .await?;
        Ok(())
    }

    /// Uses a reset link once, sets the password and signs out every device.
    ///
    /// # Errors
    /// [`Error::NotFound`] if the link is unknown, used or old.
    pub async fn reset_password(&self, token: &str, password_hash: &str) -> Result<(WorkspaceId, PersonId)> {
        let mut tx = self.pool.begin().await?;
        let (ws, person): (Uuid, Uuid) = sqlx::query_as(
            "delete from links where token_hash = $1 and kind = 'reset' and expires_at > now()
             returning workspace_id, person_id",
        )
        .bind(hashed(token))
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("update logins set password_hash = $2, password_at = now() where person_id = $1")
            .bind(person)
            .bind(password_hash)
            .execute(&mut *tx)
            .await?;
        sqlx::query("delete from sessions where person_id = $1").bind(person).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok((WorkspaceId(ws), PersonId(person)))
    }

    /// # Errors
    /// If the database fails.
    pub async fn set_password(&self, me: PersonId, password_hash: &str) -> Result<()> {
        sqlx::query("update logins set password_hash = $2, password_at = now() where person_id = $1")
            .bind(me.0)
            .bind(password_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Deletes sessions and links that have run out.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn tidy(&self) -> Result<()> {
        sqlx::query("delete from sessions where expires_at < now()").execute(&self.pool).await?;
        sqlx::query("delete from links where expires_at < now()").execute(&self.pool).await?;
        Ok(())
    }

    /// Deletes a company and everything in it. Returns how many had this name;
    /// nothing is deleted unless there is exactly one.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn delete_company(&self, name: &str) -> Result<usize> {
        let mut found = Vec::new();
        for ws in sqlx::query_scalar("select distinct workspace_id from logins").fetch_all(&self.pool).await? {
            // Row security hides company names, so each one is asked in turn.
            let mut s = self.machine_scope(WorkspaceId(ws)).await?;
            if s.workspace().await?.name == name {
                found.push(ws);
            }
        }
        if let [ws] = found.as_slice() {
            let mut s = self.machine_scope(WorkspaceId(*ws)).await?;
            sqlx::query("set local statement_timeout = '1h'").execute(&mut *s.tx).await?;
            sqlx::query("delete from workspaces where id = $1").bind(ws).execute(&mut *s.tx).await?;
            s.commit().await?;
        }
        Ok(found.len())
    }
}

impl Store {
    /// Notes that someone would like to join. `join` looks for a company with
    /// this name. Without it, the request goes to the company that runs this
    /// server. The caller never learns what was found.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn ask_to_join(&self, email: &str, company: &str, why: &str, join: bool) -> Result<Option<WorkspaceId>> {
        let all: Vec<Uuid> = sqlx::query_scalar(
            "select workspace_id from logins group by 1 order by min(workspace_id::text) limit 1000",
        )
        .fetch_all(&self.pool)
        .await?;
        for ws in all {
            let mut s = self.machine_scope(WorkspaceId(ws)).await?;
            // Row security hides company names, so each one is asked in turn.
            let w = s.workspace().await?;
            if w.demo {
                continue;
            }
            if join && w.name.to_lowercase() != company.to_lowercase() {
                continue;
            }
            // Some companies only take people they invite.
            if w.prefs.get("join").and_then(serde_json::Value::as_str) == Some("invite") {
                return Ok(None);
            }
            sqlx::query(
                "insert into requests (id, workspace_id, email, company, why) values ($1,$2,$3,$4,$5)
                 on conflict do nothing",
            )
            .bind(Uuid::now_v7())
            .bind(ws)
            .bind(email)
            .bind(company)
            .bind(why)
            .execute(&mut *s.tx)
            .await?;
            s.commit().await?;
            return Ok(Some(WorkspaceId(ws)));
        }
        Ok(None)
    }

    /// Notes that this browser was used. The caller limits how often.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn seen(&self, s: &mut Scope, token: &str) -> Result<()> {
        sqlx::query("update people set seen_at = now() where id = $1").bind(s.me.0).execute(&mut *s.tx).await?;
        sqlx::query("update sessions set seen_at = now() where token_hash = $1")
            .bind(hashed(token))
            .execute(&mut *s.tx)
            .await?;
        Ok(())
    }

    /// Where this person is logged in, newest first.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn devices(&self, me: PersonId, token: &str) -> Result<Vec<Device>> {
        Ok(sqlx::query_as(
            "select id, device, place, token_hash = $2 as this_one, seen_at from sessions
             where person_id = $1 and expires_at > now() order by token_hash = $2 desc, seen_at desc",
        )
        .bind(me.0)
        .bind(hashed(token))
        .fetch_all(&self.pool)
        .await?)
    }

    /// Logs one of your own devices out.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not yours.
    pub async fn end_device(&self, me: PersonId, id: Uuid) -> Result<()> {
        let n = sqlx::query("delete from sessions where id = $1 and person_id = $2")
            .bind(id)
            .bind(me.0)
            .execute(&self.pool)
            .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// # Errors
    /// [`Error::NotFound`] if this person has no login.
    pub async fn password_changed(&self, me: PersonId) -> Result<OffsetDateTime> {
        Ok(sqlx::query_scalar("select password_at from logins where person_id = $1")
            .bind(me.0)
            .fetch_one(&self.pool)
            .await?)
    }
}

impl Scope {
    /// People who asked to join this company.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn requests(&mut self) -> Result<Vec<Request>> {
        Ok(sqlx::query_as(
            "select id, name, email, why, created_at from requests where workspace_id = $1 order by created_at desc limit 200",
        )
        .bind(self.ws.0)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Takes a request off the list and returns its email address.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not for this company.
    pub async fn end_request(&mut self, id: Uuid) -> Result<String> {
        Ok(sqlx::query_scalar("delete from requests where id = $1 and workspace_id = $2 returning email")
            .bind(id)
            .bind(self.ws.0)
            .fetch_one(&mut *self.tx)
            .await?)
    }

    /// Changes what a person may do.
    ///
    /// # Errors
    /// [`Error::Refused`] if the company would have no owner left.
    pub async fn set_role(&mut self, id: Uuid, role: Role) -> Result<()> {
        let owners: Vec<Uuid> = sqlx::query_scalar(
            "select id from people where role = 'owner' and removed_at is null order by id for update",
        )
        .fetch_all(&mut *self.tx)
        .await?;
        if owners == [id] && role != Role::Owner {
            return Err(Error::Refused("A company needs at least one owner."));
        }
        // Invites they made would let them climb back with another address.
        if role != Role::Owner {
            let kept = if role == Role::Admin { "owner" } else { "" };
            sqlx::query("delete from links where created_by = $1 and kind = 'invite' and ($2 = '' or role = $2)")
                .bind(id)
                .bind(kept)
                .execute(&mut *self.tx)
                .await?;
        }
        let n = sqlx::query("update people set role = $2 where id = $1 and removed_at is null")
            .bind(id)
            .bind(role.as_str())
            .execute(&mut *self.tx)
            .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    pub(crate) async fn add_person(&mut self, p: &NewPerson<'_>, role: Role) -> Result<()> {
        sqlx::query(
            "insert into people (id, workspace_id, name, email, role, face)
             values ($1,$2,$3,$4,$5, coalesce($6, ((select count(*) from people) * 43 % 216)::smallint))",
        )
        .bind(self.me.0)
        .bind(self.ws.0)
        .bind(p.name)
        .bind(p.email)
        .bind(role.as_str())
        .bind(p.face)
        .execute(&mut *self.tx)
        .await?;
        sqlx::query("insert into logins (email, person_id, workspace_id, password_hash) values ($1,$2,$3,$4)")
            .bind(p.email)
            .bind(self.me.0)
            .bind(self.ws.0)
            .bind(p.password_hash)
            .execute(&mut *self.tx)
            .await?;
        self.insert_room("Ask Teamspace", "ask").await?;
        self.join_open_rooms().await
    }

    /// Removes a person. Their messages stay; their access ends at once.
    ///
    /// # Errors
    /// [`Error::Refused`] for the last owner.
    pub async fn remove_person(&mut self, id: Uuid) -> Result<()> {
        // Locks the owners, so two owners cannot remove each other together.
        let owners: Vec<Uuid> = sqlx::query_scalar(
            "select id from people where role = 'owner' and removed_at is null order by id for update",
        )
        .fetch_all(&mut *self.tx)
        .await?;
        if owners == [id] {
            return Err(Error::Refused("A company needs at least one owner."));
        }
        let done = sqlx::query("update people set removed_at = now() where id = $1 and removed_at is null")
            .bind(id)
            .execute(&mut *self.tx)
            .await?;
        if done.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        sqlx::query("delete from sessions where person_id = $1").bind(id).execute(&mut *self.tx).await?;
        sqlx::query("delete from links where person_id = $1 or created_by = $1")
            .bind(id)
            .execute(&mut *self.tx)
            .await?;
        sqlx::query("delete from logins where person_id = $1").bind(id).execute(&mut *self.tx).await?;
        Ok(())
    }

    /// Invites that nobody has used yet.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn invites(&mut self) -> Result<Vec<OpenInvite>> {
        Ok(sqlx::query_as(
            "select email, role, created_by, created_at, expires_at from links
             where workspace_id = $1 and kind = 'invite' and expires_at > now()
             order by expires_at desc limit 200",
        )
        .bind(self.ws.0)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Ends an invite.
    ///
    /// # Errors
    /// [`Error::NotFound`] if there is none for this email.
    pub async fn cancel_invite(&mut self, email: &str) -> Result<()> {
        let n = sqlx::query("delete from links where workspace_id = $1 and kind = 'invite' and email = $2")
            .bind(self.ws.0)
            .bind(email)
            .execute(&mut *self.tx)
            .await?;
        if n.rows_affected() == 0 { Err(Error::NotFound) } else { Ok(()) }
    }

    /// Was this person removed? Background work asks before every step that
    /// matters.
    ///
    /// # Errors
    /// [`Error::NotFound`] if they were.
    pub async fn must_be_active(&mut self) -> Result<()> {
        sqlx::query("select 1 from people where id = $1 and removed_at is null")
            .bind(self.me.0)
            .fetch_one(&mut *self.tx)
            .await?;
        Ok(())
    }
}
