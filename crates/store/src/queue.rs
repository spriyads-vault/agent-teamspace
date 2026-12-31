//! Background work. A job is saved in the same transaction as the thing it is
//! about, so a crash can delay work but never lose it.

use teamspace_core::{PersonId, WorkspaceId};
use uuid::Uuid;

use crate::{Result, Scope, Store};

#[derive(Debug, Clone)]
pub struct Job {
    pub id: Uuid,
    pub workspace: WorkspaceId,
    pub person: PersonId,
    pub kind: String,
    pub about: Uuid,
    pub attempts: i32,
}

/// A worker holds a job this long. It must renew before the time is up.
const LEASE: &str = "2 minutes";

impl Scope {
    /// Looks at this person's mailbox soon, and again every few minutes.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn queue_mail(&mut self) -> Result<()> {
        self.queue("mail", self.me.0).await
    }

    /// Stops looking at this person's mailbox.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn end_mail(&mut self) -> Result<()> {
        sqlx::query("delete from jobs where kind = 'mail' and ref_id = $1")
            .bind(self.me.0)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    pub(crate) async fn queue(&mut self, kind: &str, about: Uuid) -> Result<()> {
        self.queue_for(self.me.0, kind, about).await
    }

    /// Asking again while the same work is still running starts it once more.
    /// The new id tells the old worker that its job is no longer its own.
    pub(crate) async fn queue_for(&mut self, person: Uuid, kind: &str, about: Uuid) -> Result<()> {
        sqlx::query(
            "insert into jobs (id, workspace_id, person_id, kind, ref_id) values ($1,$2,$3,$4,$5)
             on conflict (kind, ref_id) do update
             set id=excluded.id, person_id=excluded.person_id, attempts=0, run_at=now(), held_until=null",
        )
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(person)
        .bind(kind)
        .bind(about)
        .execute(&mut *self.tx)
        .await?;
        sqlx::query("select pg_notify('teamspace_jobs', '')").execute(&mut *self.tx).await?;
        Ok(())
    }
}

impl Store {
    /// Takes the next job that is due. Two servers never take the same one.
    /// `only_sends` is for the worker that keeps approved messages moving while
    /// agents are busy. `share` is the most that one company may have running,
    /// and one person may have three, so nobody can keep all workers busy.
    /// People who wait for an answer come before reading email.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn take_job(&self, only_sends: bool, share: i64) -> Result<Option<Job>> {
        let mut tx = self.pool.begin().await?;
        // One at a time, so that two workers cannot both take the last place.
        sqlx::query("select pg_advisory_xact_lock(7238002)").execute(&mut *tx).await?;
        let row: Option<(Uuid, Uuid, Uuid, String, Uuid, i32)> = sqlx::query_as(&format!(
            "update jobs set attempts = attempts + 1, run_at = now() + interval '{LEASE}',
               held_until = now() + interval '{LEASE}'
             where id = (select id from jobs j where run_at <= now() and (kind = 'send' or not $1)
               and (kind = 'send' or (select count(*) < $2 and count(*) filter (where h.person_id = j.person_id) < 3
                 from jobs h where h.workspace_id = j.workspace_id and h.held_until > now() and h.kind <> 'send'))
               and (kind <> 'mail' or (select count(*) < 2 from jobs h where h.kind = 'mail' and h.held_until > now()))
             order by kind = 'mail', run_at limit 1 for update skip locked)
             returning id, workspace_id, person_id, kind, ref_id, attempts"
        ))
        .bind(only_sends)
        .bind(share)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(row.map(|(id, w, p, kind, about, attempts)| Job {
            id,
            workspace: WorkspaceId(w),
            person: PersonId(p),
            kind,
            about,
            attempts,
        }))
    }

    /// Keeps a job. False means another worker has it now, so stop.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn renew_job(&self, j: &Job) -> Result<bool> {
        Ok(sqlx::query(&format!("update jobs set run_at = now() + interval '{LEASE}', held_until = now() + interval '{LEASE}' where id=$1 and attempts=$2"))
            .bind(j.id)
            .bind(j.attempts)
            .execute(&self.pool)
            .await?
            .rows_affected()
            == 1)
    }

    /// # Errors
    /// If the database fails.
    pub async fn end_job(&self, j: &Job) -> Result<()> {
        sqlx::query("delete from jobs where id=$1 and attempts=$2")
            .bind(j.id)
            .bind(j.attempts)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Puts a job back, to be tried again later.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn delay_job(&self, j: &Job, seconds: i32) -> Result<()> {
        sqlx::query(
            "update jobs set run_at = now() + make_interval(secs => $3), held_until = null where id=$1 and attempts=$2",
        )
        .bind(j.id)
        .bind(j.attempts)
        .bind(f64::from(seconds))
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
