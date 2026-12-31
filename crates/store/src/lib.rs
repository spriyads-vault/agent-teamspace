//! PostgreSQL. Every company query goes through [`Scope`], which tells the
//! database which company and which person is asking.

pub mod accounts;
pub mod actions;
pub mod demo;
pub mod knowledge;
pub mod live;
pub mod notices;
pub mod queue;
pub mod rooms;
pub mod runs;
pub mod settings;
pub mod work;

use std::time::Duration;

use sqlx::{
    PgPool, Postgres, Transaction,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use teamspace_core::{PersonId, WorkspaceId};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not found")]
    NotFound,
    #[error("someone else changed it first")]
    Conflict,
    #[error("{0}")]
    Refused(&'static str),
    #[error("database: {0}")]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => Self::NotFound,
            sqlx::Error::Database(d) if d.is_unique_violation() => Self::Conflict,
            sqlx::Error::Database(d) if d.is_check_violation() => Self::Refused("That is empty, or too long."),
            sqlx::Error::Database(d) if d.is_foreign_key_violation() => Self::NotFound,
            _ => Self::Database(e),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone)]
pub struct Store {
    pub(crate) pool: PgPool,
}

/// One transaction, acting for one person in one company. Dropping it without
/// [`Scope::commit`] undoes everything.
pub struct Scope {
    pub(crate) tx: Transaction<'static, Postgres>,
    pub(crate) ws: WorkspaceId,
    pub(crate) me: PersonId,
}

impl Store {
    /// Connects, checks that row security applies to us, and stops if not.
    ///
    /// # Errors
    /// If the database is unreachable or the role could bypass row security.
    pub async fn connect(url: &str, connections: u32) -> Result<Self> {
        let options: PgConnectOptions = url.parse().map_err(Error::Database)?;
        let options = options.application_name("teamspace").options([
            // Our queries are short, and compiling each one costs more than it saves.
            ("jit", "off"),
            ("statement_timeout", "10000"),
            ("idle_in_transaction_session_timeout", "30000"),
        ]);
        let pool = PgPoolOptions::new()
            .max_connections(connections)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(options)
            .await?;
        let unsafe_role: bool =
            sqlx::query_scalar("select rolsuper or rolbypassrls from pg_roles where rolname = current_user")
                .fetch_one(&pool)
                .await?;
        if unsafe_role {
            return Err(Error::Refused(
                "This database role can bypass row security. Use a plain role, as docs/self-hosting.md shows.",
            ));
        }
        Ok(Self { pool })
    }

    /// Creates or updates the tables.
    ///
    /// # Errors
    /// If a migration fails.
    pub async fn migrate(&self) -> std::result::Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!().run(&self.pool).await
    }

    /// Starts work for one person.
    ///
    /// # Errors
    /// If no connection is free.
    pub async fn scope(&self, ws: WorkspaceId, me: PersonId) -> Result<Scope> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("select set_config('app.workspace', $1, true), set_config('app.person', $2, true)")
            .bind(ws.0.to_string())
            .bind(me.0.to_string())
            .execute(&mut *tx)
            .await?;
        Ok(Scope { tx, ws, me })
    }

    /// Starts work for a company with no person, such as a GitHub delivery.
    /// Rooms, messages, drafts and private pages stay invisible.
    ///
    /// # Errors
    /// If no connection is free.
    pub async fn machine_scope(&self, ws: WorkspaceId) -> Result<Scope> {
        self.scope(ws, PersonId(uuid::Uuid::nil())).await
    }

    /// Is the database answering?
    ///
    /// # Errors
    /// If it is not.
    pub async fn ping(&self) -> Result<()> {
        sqlx::query("select 1").execute(&self.pool).await?;
        Ok(())
    }
}

impl Scope {
    /// Saves everything done in this scope.
    ///
    /// # Errors
    /// If the database refuses.
    pub async fn commit(self) -> Result<()> {
        Ok(self.tx.commit().await?)
    }
    #[must_use]
    pub fn person(&self) -> PersonId {
        self.me
    }
}
