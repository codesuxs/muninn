//! A bounded poller. No payload access or external side effects.
use sqlx::{
    PgPool, Postgres, Transaction,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::time::Duration;
use uuid::Uuid;

type Tx = Transaction<'static, Postgres>;
type Result<T> = std::result::Result<T, sqlx::Error>;

pub struct Worker {
    pool: PgPool,
}
#[derive(Clone, Copy)]
pub struct Lease {
    pub operation: Uuid,
    pub checkpoint: i64,
    token: Uuid,
}

impl Worker {
    pub async fn connect(url: &str) -> Result<Self> {
        let options = url.parse::<PgConnectOptions>()?;
        if !matches!(options.get_host(), "127.0.0.1" | "::1")
            && !matches!(options.get_ssl_mode(), PgSslMode::VerifyFull)
        {
            return Err(sqlx::Error::Protocol(
                "worker requires verified database TLS".into(),
            ));
        }
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .acquire_timeout(Duration::from_secs(3))
            .after_connect(|conn, _| {
                Box::pin(async move {
                    sqlx::query("SET statement_timeout='5s'")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect_with(options)
            .await?;
        let valid=sqlx::query_scalar::<_,bool>("SELECT current_user='muninn_worker' AND to_regprocedure('core.discover()') IS NOT NULL")
            .fetch_one(&pool).await?;
        if !valid {
            return Err(sqlx::Error::Protocol(
                "invalid worker role or schema".into(),
            ));
        }
        Ok(Self { pool })
    }

    async fn scoped(&self, op: Uuid) -> Result<Tx> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT set_config('muninn.operation_id',$1,true),set_config('statement_timeout','5s',true),
            set_config('idle_in_transaction_session_timeout','10s',true)").bind(op.to_string()).execute(&mut *tx).await?;
        Ok(tx)
    }

    pub async fn claim(&self) -> Result<Option<Lease>> {
        let Some(operation) = sqlx::query_scalar::<_, Option<Uuid>>("SELECT core.discover()")
            .fetch_one(&self.pool)
            .await?
        else {
            return Ok(None);
        };
        let mut tx = self.scoped(operation).await?;
        let Some((checkpoint, expired)) =
            sqlx::query_as::<_, (i64, bool)>(include_str!("candidate.sql"))
                .fetch_optional(&mut *tx)
                .await?
        else {
            return Ok(None);
        };
        if expired {
            Self::retry(&mut tx, checkpoint, None).await?;
            tx.commit().await?;
            return Ok(None);
        }
        let token = Uuid::now_v7();
        sqlx::query("WITH claimed AS (
            UPDATE core.jobs SET attempts=attempts+1,state='leased',token=$2,lease_until=clock_timestamp()+interval '15 seconds'
            WHERE operation_id=core.scope() AND checkpoint=$1 AND state='pending'
            RETURNING operation_id,checkpoint,cycle,attempts)
            INSERT INTO core.attempts(operation_id,checkpoint,cycle,attempt)
            SELECT operation_id,checkpoint,cycle,attempts FROM claimed RETURNING checkpoint")
            .bind(checkpoint).bind(token).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(Some(Lease {
            operation,
            checkpoint,
            token,
        }))
    }

    async fn retry(tx: &mut Tx, checkpoint: i64, token: Option<Uuid>) -> Result<()> {
        sqlx::query("WITH retried AS (
            UPDATE core.jobs SET state=CASE WHEN attempts>=3 THEN 'dead' ELSE 'pending' END,
                available_at=clock_timestamp()+make_interval(secs=>1 << (attempts-1)),
                token=NULL,lease_until=NULL
            WHERE operation_id=core.scope() AND checkpoint=$1 AND state='leased'
              AND (($3::uuid IS NULL AND lease_until<=clock_timestamp())
                OR (token=$3 AND lease_until>clock_timestamp()))
            RETURNING operation_id,checkpoint,cycle,attempts)
            UPDATE core.attempts a SET outcome=$2,finished=clock_timestamp() FROM retried r
            WHERE (a.operation_id,a.checkpoint,a.cycle,a.attempt)=(r.operation_id,r.checkpoint,r.cycle,r.attempts)
            AND a.outcome IS NULL RETURNING a.checkpoint").bind(checkpoint).bind(if token.is_some(){"failed"}else{"expired"}).bind(token).fetch_one(&mut **tx).await?;
        Ok(())
    }

    async fn lock(tx: &mut Tx, lease: Lease) -> Result<bool> {
        let row = sqlx::query(
            "SELECT checkpoint FROM core.jobs WHERE operation_id=core.scope()
            AND checkpoint=$1 AND token=$2 AND state='leased' FOR UPDATE",
        )
        .bind(lease.checkpoint)
        .bind(lease.token)
        .fetch_optional(&mut **tx)
        .await?;
        if row.is_none() {
            return Ok(false);
        }
        sqlx::query_scalar(
            "SELECT lease_until>clock_timestamp() FROM core.jobs
            WHERE operation_id=core.scope() AND checkpoint=$1 AND token=$2",
        )
        .bind(lease.checkpoint)
        .bind(lease.token)
        .fetch_one(&mut **tx)
        .await
    }

    pub async fn renew(&self, lease: Lease) -> Result<bool> {
        let mut tx = self.scoped(lease.operation).await?;
        if !Self::lock(&mut tx, lease).await? {
            return Ok(false);
        }
        let updated=sqlx::query("UPDATE core.jobs SET lease_until=clock_timestamp()+interval '15 seconds'
            WHERE operation_id=core.scope() AND checkpoint=$1 AND token=$2 AND lease_until>clock_timestamp()")
            .bind(lease.checkpoint).bind(lease.token).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(updated.rows_affected() == 1)
    }

    pub async fn fail(&self, lease: Lease) -> Result<bool> {
        let mut tx = self.scoped(lease.operation).await?;
        if !Self::lock(&mut tx, lease).await? {
            return Ok(false);
        }
        Self::retry(&mut tx, lease.checkpoint, Some(lease.token)).await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn complete(&self, lease: Lease) -> Result<bool> {
        let mut tx = self.scoped(lease.operation).await?;
        // Serialize progress with other completions and the writer's checkpoint allocation.
        sqlx::query(
            "SELECT checkpoint FROM core.counters WHERE operation_id=core.scope() FOR UPDATE",
        )
        .fetch_one(&mut *tx)
        .await?;
        if !Self::lock(&mut tx, lease).await? {
            return Ok(false);
        }
        sqlx::query(
            "INSERT INTO core.projected_changes(operation_id,checkpoint,kind,resource,revision)
            SELECT operation_id,checkpoint,kind,resource,revision FROM core.changes
            WHERE operation_id=core.scope() AND checkpoint=$1 ON CONFLICT DO NOTHING",
        )
        .bind(lease.checkpoint)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE core.attempts a SET outcome='done',finished=clock_timestamp() FROM core.jobs j
            WHERE j.operation_id=core.scope() AND j.checkpoint=$1 AND j.token=$2 AND a.outcome IS NULL
            AND (a.operation_id,a.checkpoint,a.cycle,a.attempt)=(j.operation_id,j.checkpoint,j.cycle,j.attempts)
            RETURNING a.checkpoint").bind(lease.checkpoint).bind(lease.token).fetch_one(&mut *tx).await?;
        // The current job is still leased. Only this checkpoint may be excluded from the gap search.
        sqlx::query(
            "UPDATE core.counters SET pending=pending-1,projected=coalesce((
              SELECT checkpoint-1 FROM core.jobs WHERE operation_id=core.scope() AND state<>'done'
              AND checkpoint<>$1 ORDER BY checkpoint LIMIT 1),checkpoint)
            WHERE operation_id=core.scope() AND pending>0 RETURNING projected",
        )
        .bind(lease.checkpoint)
        .fetch_one(&mut *tx)
        .await?;
        let fenced=sqlx::query("UPDATE core.jobs SET state='done',lease_until=NULL,token=NULL
            WHERE operation_id=core.scope() AND checkpoint=$1 AND token=$2 AND lease_until>clock_timestamp()")
            .bind(lease.checkpoint).bind(lease.token).execute(&mut *tx).await?;
        if fenced.rows_affected() != 1 {
            return Ok(false);
        }
        tx.commit().await?;
        Ok(true)
    }

    pub async fn run(self) {
        loop {
            match self.claim().await {
                Ok(Some(lease)) => {
                    if self.complete(lease).await.is_err() {
                        eprintln!("projection transaction failed");
                        if self.fail(lease).await.is_err() {
                            eprintln!("attempt update failed, awaiting lease expiry")
                        }
                    }
                }
                Ok(None) => tokio::time::sleep(Duration::from_millis(100)).await,
                Err(_) => {
                    eprintln!("worker claim unavailable");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        }
    }
}
