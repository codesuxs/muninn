mod credentials;
pub mod health;
mod identity;
mod ingestion;
mod jobs;
mod live;
mod query;
pub use ingestion::ingestion_metrics;
mod operations;
mod revisions;
mod routes;
use axum::{
    Json,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use credentials::{bearer, digest, issue, password};
pub use identity::offline;
use muninn_application::auth::{Action, Role};
pub use routes::{api, contract};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::ToSchema;
use uuid::Uuid;

type Tx = Transaction<'static, Postgres>;
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone, Copy, Debug)]
pub enum Error {
    Invalid,
    Unauthorized,
    Denied,
    Conflict,
    Stale(i64),
    Busy,
    Unavailable,
}
impl Error {
    fn status(self) -> StatusCode {
        match self {
            Self::Invalid => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Denied => StatusCode::FORBIDDEN,
            Self::Conflict | Self::Stale(_) => StatusCode::CONFLICT,
            Self::Busy => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}
impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        match err.as_database_error().and_then(|e| e.code()).as_deref() {
            Some("23505" | "23503") => Error::Conflict,
            Some("23514") => Error::Invalid,
            _ => Error::Unavailable,
        }
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let mut response = self.status().into_response();
        if let Error::Stale(version) = self {
            response.extensions_mut().insert(CurrentVersion(version));
        }
        response
    }
}

#[derive(Clone, Copy)]
struct CurrentVersion(i64);
#[derive(Serialize, ToSchema)]
struct Failure {
    code: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    current_version: Option<i64>,
    message: String,
    request_id: Uuid,
}

#[derive(Clone)]
struct Context {
    pool: PgPool,
    request: Uuid,
    headers: HeaderMap,
    op: Option<Uuid>,
    target: Option<Uuid>,
    after: Option<String>,
}
struct Account {
    id: Uuid,
    admin: bool,
    create: bool,
}

impl Context {
    async fn begin(&self, op: Option<Uuid>) -> Result<Tx> {
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "SELECT set_config('statement_timeout','5s',true),
        set_config('idle_in_transaction_session_timeout','15s',true),
        set_config('muninn.operation_id',coalesce($1::uuid::text,''),true),
        set_config('muninn.user_id','',true)",
        )
        .bind(op)
        .execute(&mut *tx)
        .await?;
        Ok(tx)
    }
    async fn account(&self, tx: &mut Tx) -> Result<Account> {
        let (id, admin, create) = sqlx::query_as::<_, (Uuid, bool, bool)>(
            "SELECT a.id,a.administrator,a.may_create FROM core.sessions s JOIN core.accounts a
             ON a.id=s.account AND s.generation=a.generation
             WHERE s.digest=$1 AND s.expires>clock_timestamp() FOR SHARE OF a",
        )
        .bind(bearer(&self.headers)?)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Error::Unauthorized)?;
        Ok(Account { id, admin, create })
    }
    async fn audit(
        &self,
        tx: &mut Tx,
        actor: Option<Uuid>,
        target: Option<Uuid>,
        action: &'static str,
        success: bool,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO core.audit(operation_id,actor,target,action,success,request_id,id)
            VALUES(core.scope(),$1,$2,$3,$4,$5,$6)",
        )
        .bind(actor)
        .bind(target)
        .bind(action)
        .bind(success)
        .bind(self.request)
        .bind(Uuid::now_v7())
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
    async fn reject<T>(
        &self,
        mut tx: Tx,
        actor: Option<Uuid>,
        action: &'static str,
        error: Error,
    ) -> Result<T> {
        self.audit(&mut tx, actor, None, action, false).await?;
        tx.commit().await?;
        Err(error)
    }
}
