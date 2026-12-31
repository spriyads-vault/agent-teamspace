//! One run is one piece of work by one agent.

use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json};
use time::OffsetDateTime;
use ts_rs::TS;
use uuid::Uuid;

use crate::{Error, Result, Scope};

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Run {
    pub id: Uuid,
    pub room_id: Uuid,
    pub asked_by: Uuid,
    pub agent: String,
    pub job: String,
    pub model: String,
    pub status: String,
    pub question: String,
    pub answer: String,
    pub error: String,
    pub read_outside: bool,
    #[ts(type = "number")]
    pub input_tokens: i64,
    #[ts(type = "number")]
    pub output_tokens: i64,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[ts(type = "string | null")]
    pub finished_at: Option<OffsetDateTime>,
    /// How many steps it took so far.
    #[ts(type = "number")]
    pub steps: i64,
    /// Set for a long task. Empty for a question in a room.
    pub title: String,
    /// What the agent is working out first, before its first step.
    pub think: String,
    /// What to show under the answer.
    #[ts(as = "Vec<Card>")]
    pub cards: Json<Vec<Card>>,
    /// Questions a person may want to ask next.
    #[ts(as = "Vec<String>")]
    pub chips: Json<Vec<String>>,
    /// Set when the question was asked inside a thread.
    pub thread_id: Option<Uuid>,
}

/// Something an answer points to. The screen shows it as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Card {
    /// `work`, `page`, `draft`, `run`, `item`, or a view such as `code`.
    pub kind: String,
    /// Empty for a view.
    pub id: String,
}

/// Where a step looked, and how much it found.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Source {
    pub name: String,
    pub count: String,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct Step {
    #[ts(type = "number")]
    pub id: i64,
    pub title: String,
    pub detail: String,
    #[ts(as = "Vec<Source>")]
    pub sources: Json<Vec<Source>>,
    #[serde(with = "time::serde::rfc3339")]
    #[ts(type = "string")]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, FromRow, TS)]
#[ts(export)]
pub struct UsageRow {
    pub day: String,
    pub agent: String,
    pub person_id: Uuid,
    #[ts(type = "number")]
    pub runs: i64,
    #[ts(type = "number")]
    pub tokens: i64,
    /// Work that ended with an answer.
    #[ts(type = "number")]
    pub finished: i64,
    /// In thousandths of a penny. Zero when the owner has not told Teamspace what the model costs.
    #[ts(type = "number")]
    pub cost: i64,
    /// Tokens that were read from the provider's cache, at a lower price.
    #[ts(type = "number")]
    pub cached: i64,
}

/// What one request to a model used.
#[derive(Default)]
pub struct Spent {
    pub tokens: i64,
    pub cost: i64,
    pub cached: i64,
    pub new_run: bool,
    pub finished: bool,
}

pub struct Outcome<'a> {
    pub status: &'a str,
    /// Who really answered, when the person asked for any agent.
    pub agent: &'a str,
    pub model: &'a str,
    pub answer: &'a str,
    pub error: &'a str,
    pub read_outside: bool,
}

const RUN: &str = "id, room_id, asked_by, agent, job, model, status, question, answer, error, read_outside,
  input_tokens, output_tokens, created_at, finished_at, title, think, cards, chips, thread_id,
  (select count(*) from run_steps s where s.run_id = runs.id) as steps";

impl Scope {
    /// Queues work for an agent.
    ///
    /// # Errors
    /// [`Error::NotFound`] if you cannot see the room.
    pub async fn start_run(
        &mut self,
        room: Uuid,
        agent: &str,
        job: &str,
        question: &str,
        thread: Option<Uuid>,
        message: Option<Uuid>,
    ) -> Result<Run> {
        self.room_kind(room).await?;
        let run: Run = sqlx::query_as(&format!(
            "insert into runs (id, workspace_id, room_id, asked_by, agent, job, status, question, thread_id, message_id)
             values ($1,$2,$3,$4,$5,$6,'queued',$7,$8,$9) returning {RUN}"
        ))
        .bind(Uuid::now_v7())
        .bind(self.ws.0)
        .bind(room)
        .bind(self.me.0)
        .bind(agent)
        .bind(job)
        .bind(question)
        .bind(thread)
        .bind(message)
        .fetch_one(&mut *self.tx)
        .await?;
        self.queue("run", run.id).await?;
        Ok(run)
    }

    /// # Errors
    /// [`Error::NotFound`] if you cannot see it.
    pub async fn run(&mut self, id: Uuid) -> Result<Run> {
        Ok(sqlx::query_as(&format!("select {RUN} from runs where id = $1")).bind(id).fetch_one(&mut *self.tx).await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn runs(&mut self, room: Option<Uuid>) -> Result<Vec<Run>> {
        Ok(sqlx::query_as(&format!(
            "select {RUN} from runs where $1::uuid is null or room_id = $1 order by created_at desc limit 50"
        ))
        .bind(room)
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn steps(&mut self, run: Uuid) -> Result<Vec<Step>> {
        Ok(sqlx::query_as("select id, title, detail, sources, created_at from run_steps where run_id = $1 order by id")
            .bind(run)
            .fetch_all(&mut *self.tx)
            .await?)
    }

    /// Marks a run as working. False means it already ended.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn begin_run(&mut self, id: Uuid) -> Result<bool> {
        Ok(sqlx::query("update runs set status = 'working' where id = $1 and status = 'queued'")
            .bind(id)
            .execute(&mut *self.tx)
            .await?
            .rows_affected()
            == 1)
    }

    /// # Errors
    /// If the database fails.
    pub async fn add_step(&mut self, run: Uuid, title: &str, detail: &str, sources: &[Source]) -> Result<Step> {
        Ok(sqlx::query_as(
            "insert into run_steps (workspace_id, run_id, title, detail, sources) values ($1,$2,$3,$4,$5)
             returning id, title, detail, sources, created_at",
        )
        .bind(self.ws.0)
        .bind(run)
        .bind(title)
        .bind(detail)
        .bind(Json(sources))
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// Counts tokens as they are used, so a crash cannot hide spending.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn add_tokens(&mut self, run: Uuid, input: i64, output: i64) -> Result<()> {
        sqlx::query(
            "update runs set input_tokens = input_tokens + $2, output_tokens = output_tokens + $3
             where id = $1",
        )
        .bind(run)
        .bind(input)
        .bind(output)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Ends a run once. False means it had already ended.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn finish_run(&mut self, id: Uuid, o: &Outcome<'_>) -> Result<bool> {
        Ok(sqlx::query(
            "update runs
             set status=$2, model=$3, answer=$4, error=$5, read_outside=$6, agent=$7, finished_at=now()
             where id = $1 and status in ('queued','working')",
        )
        .bind(id)
        .bind(o.status)
        .bind(o.model)
        .bind(o.answer)
        .bind(o.error)
        .bind(o.read_outside)
        .bind(o.agent)
        .execute(&mut *self.tx)
        .await?
        .rows_affected()
            == 1)
    }

    /// Only the person who asked can stop a run.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not theirs or already ended.
    pub async fn stop_run(&mut self, id: Uuid) -> Result<()> {
        let n = sqlx::query(
            "update runs set status = 'stopped', finished_at = now()
             where id = $1 and asked_by = $2 and status in ('queued','working','paused')",
        )
        .bind(id)
        .bind(self.me.0)
        .execute(&mut *self.tx)
        .await?;
        if n.rows_affected() == 1 { Ok(()) } else { Err(Error::NotFound) }
    }

    /// Tokens used by everyone this month. The usage table holds totals only,
    /// so it can count private rooms without showing them.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn tokens_this_month(&mut self) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "select coalesce(sum(tokens),0)::bigint from usage
             where workspace_id = $1 and day >= date_trunc('month', now())::date",
        )
        .bind(self.ws.0)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// # Errors
    /// If the database fails.
    pub async fn record_usage(&mut self, agent: &str, model: &str, u: Spent) -> Result<()> {
        sqlx::query(
            "insert into usage (workspace_id, day, agent, model, person_id, runs, tokens, finished, cost, cached)
             values ($1, now()::date, $2, $3, $4, $5, $6, $7, $8, $9)
             on conflict (workspace_id, day, agent, model, person_id) do update
             set runs = usage.runs + excluded.runs, tokens = usage.tokens + excluded.tokens,
               finished = usage.finished + excluded.finished, cost = usage.cost + excluded.cost,
               cached = usage.cached + excluded.cached",
        )
        .bind(self.ws.0)
        .bind(agent)
        .bind(model)
        .bind(self.me.0)
        .bind(i64::from(u.new_run))
        .bind(u.tokens)
        .bind(i64::from(u.finished))
        .bind(u.cost)
        .bind(u.cached)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// The month that counts now, in the database's own time.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn this_month(&mut self) -> Result<String> {
        Ok(sqlx::query_scalar("select to_char(now(), 'YYYY-MM')").fetch_one(&mut *self.tx).await?)
    }

    /// What one agent cost this month, in thousandths of a penny.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn cost_this_month(&mut self, agent: &str) -> Result<i64> {
        Ok(sqlx::query_scalar(
            "select coalesce(sum(cost),0)::bigint from usage
             where day >= date_trunc('month', now())::date and agent = $1",
        )
        .bind(agent)
        .fetch_one(&mut *self.tx)
        .await?)
    }

    /// Two months, day by day, so this month can be compared with the last.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn usage(&mut self) -> Result<Vec<UsageRow>> {
        Ok(sqlx::query_as(
            "select to_char(day, 'YYYY-MM-DD') as day, agent, person_id, sum(runs)::bigint as runs,
               sum(tokens)::bigint as tokens, sum(finished)::bigint as finished, sum(cost)::bigint as cost, sum(cached)::bigint as cached
             from usage where day >= date_trunc('month', now())::date - interval '1 month'
             group by 1, 2, 3 order by 1",
        )
        .fetch_all(&mut *self.tx)
        .await?)
    }

    /// Everything that goes with an answer: what to show, and what to ask next.
    ///
    /// # Errors
    /// If the database fails.
    pub async fn dress_run(&mut self, id: Uuid, think: &str, cards: &[Card], chips: &[String]) -> Result<()> {
        sqlx::query("update runs set think = $2, cards = $3, chips = $4 where id = $1")
            .bind(id)
            .bind(think)
            .bind(Json(cards))
            .bind(Json(chips))
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Pauses a task, or starts a paused one again from the beginning. A sample
    /// company has no real work behind its tasks, so nothing is queued there.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it already ended or is not yours to pause.
    pub async fn pause_run(&mut self, id: Uuid, pause: bool, sample: bool) -> Result<()> {
        let (to, from) = match (pause, sample) {
            (true, _) => ("paused", ["queued", "working"]),
            (false, true) => ("working", ["paused", "paused"]),
            (false, false) => ("queued", ["paused", "paused"]),
        };
        let n = sqlx::query(
            "update runs set status = $2 where id = $1 and status = any($3)
             and (asked_by = $4 or exists (select 1 from people where id = $4 and role in ('owner','admin')))",
        )
        .bind(id)
        .bind(to)
        .bind(from)
        .bind(self.me.0)
        .execute(&mut *self.tx)
        .await?;
        if n.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        if to != "queued" {
            return Ok(());
        }
        // It goes on as the person who asked, with their rights and not those
        // of whoever pressed Resume.
        let asked_by: Uuid =
            sqlx::query_scalar("select asked_by from runs where id = $1").bind(id).fetch_one(&mut *self.tx).await?;
        self.queue_for(asked_by, "run", id).await
    }
}
