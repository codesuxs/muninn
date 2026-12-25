//! PostgreSQL adapter for authenticated application calls. No unscoped data access.
use muninn_application::{Repository, RepositoryError as Error, Transaction, TransactionManager};
use muninn_domain::*;
use sqlx::{PgPool, Postgres, Row, postgres::PgRow};

type Result<T> = std::result::Result<T, Error>;

fn db(error: sqlx::Error) -> Error {
    match error.as_database_error().and_then(|e| e.code()).as_deref() {
        Some("23505") => Error::AlreadyExists,
        Some("42501" | "23503") => Error::Denied,
        _ => Error::Unavailable,
    }
}

fn uuid(bits: u128) -> String {
    format!("{bits:032x}")
}

fn bits(text: &str) -> Result<u128> {
    u128::from_str_radix(&text.replace('-', ""), 16).map_err(|_| Error::Unavailable)
}

fn timestamp(us: i64) -> Result<Timestamp> {
    Timestamp::new(
        us.div_euclid(1_000_000),
        us.rem_euclid(1_000_000) as u32 * 1000,
    )
    .map_err(Error::Domain)
}

fn principal(p: Principal) -> (String, bool) {
    match p {
        Principal::User(id) => (uuid(id.bits()), false),
        Principal::Service(id) => (uuid(id.bits()), true),
    }
}

fn author(row: &PgRow, operation: OperationId) -> Result<Actor> {
    let id = bits(row.try_get("actor").map_err(db)?)?;
    let id = if row.try_get("service").map_err(db)? {
        Principal::Service(ServiceId::try_from(id).map_err(Error::Domain)?)
    } else {
        Principal::User(UserId::try_from(id).map_err(Error::Domain)?)
    };
    Ok(Scoped { operation, id })
}

pub struct Store(PgPool);

impl Store {
    /// Supply a bounded runtime-only pool. Never share the migration pool.
    pub fn new(pool: PgPool) -> Self {
        Self(pool)
    }
}

pub struct Tx {
    conn: sqlx::Transaction<'static, Postgres>,
    actor: Actor,
}

impl TransactionManager for Store {
    type Tx = Tx;

    async fn begin(&self, actor: Actor) -> Result<Tx> {
        let mut conn = self.0.begin().await.map_err(db)?;
        sqlx::query(
            "SELECT set_config('muninn.operation_id',$1,true),
                   set_config('statement_timeout','5s',true),
                   set_config('idle_in_transaction_session_timeout','15s',true)",
        )
        .bind(uuid(actor.operation.bits()))
        .execute(&mut *conn)
        .await
        .map_err(db)?;
        Ok(Tx { conn, actor })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub event: Scoped<EventId>,
    pub occurred_at: Timestamp,
}

impl Tx {
    fn scope(&self, operation: OperationId) -> Result<String> {
        if self.actor.operation != operation {
            return Err(Error::Denied);
        }
        Ok(uuid(operation.bits()))
    }

    fn scoped<T>(&self, id: T) -> Scoped<T> {
        Scoped {
            operation: self.actor.operation,
            id,
        }
    }

    /// Exclusive descending keyset page. Fetch only the keys and times.
    pub async fn timeline(&mut self, after: Option<Position>, limit: u16) -> Result<Vec<Position>> {
        if !(1..=200).contains(&limit) {
            return Err(Error::Domain(DomainError::InvalidField("limit")));
        }
        if let Some(pos) = after {
            self.scope(pos.event.operation)?;
        }
        let rows = sqlx::query(include_str!("timeline.sql"))
            .bind(uuid(self.actor.operation.bits()))
            .bind(after.map(|pos| pos.occurred_at.unix_micros()))
            .bind(after.map(|pos| uuid(pos.event.id.bits())))
            .bind(i64::from(limit))
            .fetch_all(&mut *self.conn)
            .await
            .map_err(db)?;
        rows.iter()
            .map(|row| {
                Ok(Position {
                    event: self.scoped(
                        EventId::try_from(bits(row.try_get("id").map_err(db)?)?)
                            .map_err(Error::Domain)?,
                    ),
                    occurred_at: timestamp(row.try_get("occurred").map_err(db)?)?,
                })
            })
            .collect()
    }

    fn decode_event(operation: OperationId, row: PgRow) -> Result<Event> {
        let keys: Vec<String> = row.try_get("keys").map_err(db)?;
        let values: Vec<String> = row.try_get("vals").map_err(db)?;
        if keys.len() != values.len() {
            return Err(Error::Unavailable);
        }
        let attrs: Vec<_> = keys
            .iter()
            .zip(&values)
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let schema: i32 = row.try_get("schema_version").map_err(db)?;
        let original = Observation::new(
            SchemaVersion::try_from(schema as u32).map_err(Error::Domain)?,
            row.try_get("external_id").map_err(db)?,
            row.try_get("kind").map_err(db)?,
            timestamp(row.try_get("occurred").map_err(db)?)?,
            row.try_get("summary").map_err(db)?,
            &attrs,
        )
        .map_err(Error::Domain)?;
        let event = Event::new(
            Scoped {
                operation,
                id: EventId::try_from(bits(row.try_get("id").map_err(db)?)?)
                    .map_err(Error::Domain)?,
            },
            Scoped {
                operation,
                id: SourceId::try_from(bits(row.try_get("source").map_err(db)?)?)
                    .map_err(Error::Domain)?,
            },
            author(&row, operation)?,
            timestamp(row.try_get("received").map_err(db)?)?,
            original,
        )
        .map_err(Error::Domain)?;
        if event.digest() != row.try_get::<&[u8], _>("digest").map_err(db)? {
            return Err(Error::Unavailable);
        }
        Ok(event)
    }

    async fn latest<I: Copy, C>(
        &mut self,
        key: Scoped<I>,
        id: u128,
        correction: bool,
        decode: impl FnOnce(&PgRow) -> Result<C> + Send,
    ) -> Result<Option<Revision<I, C>>> {
        let row = sqlx::query(
            "SELECT event_id::text AS event, version, actor_id::text AS actor,
                service, core.micros(recorded_at) AS recorded, body, reason FROM core.revisions
                WHERE operation_id=$1::text::uuid AND stream_id=$2::text::uuid AND correction=$3
                ORDER BY version DESC LIMIT 1",
        )
        .bind(self.scope(key.operation)?)
        .bind(uuid(id))
        .bind(correction)
        .fetch_optional(&mut *self.conn)
        .await
        .map_err(db)?;
        row.map(|r| {
            let v: i64 = r.try_get("version").map_err(db)?;
            Revision::restore(
                key,
                self.scoped(
                    EventId::try_from(bits(r.try_get("event").map_err(db)?)?)
                        .map_err(Error::Domain)?,
                ),
                u32::try_from(v)
                    .ok()
                    .and_then(std::num::NonZeroU32::new)
                    .ok_or(Error::Unavailable)?,
                author(&r, self.actor.operation)?,
                timestamp(r.try_get("recorded").map_err(db)?)?,
                decode(&r)?,
            )
            .map_err(Error::Domain)
        })
        .transpose()
    }

    async fn append<I: Copy, C>(
        &mut self,
        revision: &Revision<I, C>,
        id: u128,
        body: &str,
        reason: Option<&str>,
    ) -> Result<()> {
        if revision.author() != self.actor {
            return Err(Error::Denied);
        }
        let op = self.scope(revision.key().operation)?;
        let (actor, service) = principal(self.actor.id);
        let version = revision.version();
        let current: Option<i64> = sqlx::query_scalar(
            "SELECT version FROM core.revisions
            WHERE operation_id=$1::text::uuid AND stream_id=$2::text::uuid AND correction=$3
            ORDER BY version DESC LIMIT 1",
        )
        .bind(&op)
        .bind(uuid(id))
        .bind(reason.is_some())
        .fetch_optional(&mut *self.conn)
        .await
        .map_err(db)?;
        let actual = current.unwrap_or(0) as u32;
        if actual != version - 1 {
            return Err(Error::Domain(DomainError::VersionConflict {
                expected: version - 1,
                actual,
            }));
        }
        // The primary key arbitrates simultaneous writers even if both read the same tip.
        let result = sqlx::query("INSERT INTO core.revisions
            (operation_id,stream_id,correction,event_id,version,actor_id,service,recorded_at,body,reason)
            VALUES ($1::text::uuid,$2::text::uuid,$3,$4::text::uuid,$5,$6::text::uuid,$7,core.instant($8),$9,$10)
            ON CONFLICT (operation_id,correction,stream_id,version) DO NOTHING")
            .bind(op).bind(uuid(id)).bind(reason.is_some()).bind(uuid(revision.event().id.bits()))
            .bind(i64::from(version)).bind(actor).bind(service).bind(revision.at().unix_micros())
            .bind(body).bind(reason).execute(&mut *self.conn).await.map_err(db)?;
        if result.rows_affected() != 1 {
            return Err(Error::Domain(DomainError::VersionConflict {
                expected: version - 1,
                actual: version,
            }));
        }
        Ok(())
    }
}

macro_rules! event_query {
    ($predicate:literal) => {
        sqlx::query(concat!("SELECT event_id::text AS id, source_id::text AS source, external_id,
            schema_version, kind, core.micros(occurred_at) AS occurred, core.micros(received_at) AS received,
            summary, keys, vals, digest, actor_id::text AS actor, service FROM core.events
            WHERE operation_id=$1::text::uuid AND ", $predicate))
    };
}

impl Repository for Tx {
    async fn operation(&mut self, id: OperationId) -> Result<Option<Operation>> {
        let row = sqlx::query(
            "SELECT name,creator::text AS creator,core.micros(created_at) AS created,archived
            FROM core.operations WHERE operation_id=$1::text::uuid",
        )
        .bind(self.scope(id)?)
        .fetch_optional(&mut *self.conn)
        .await
        .map_err(db)?;
        row.map(|r| {
            Operation::restore(
                id,
                r.try_get("name").map_err(db)?,
                UserId::try_from(bits(r.try_get("creator").map_err(db)?)?)
                    .map_err(Error::Domain)?,
                timestamp(r.try_get("created").map_err(db)?)?,
                if r.try_get("archived").map_err(db)? {
                    OperationStatus::Archived
                } else {
                    OperationStatus::Active
                },
            )
            .map_err(Error::Domain)
        })
        .transpose()
    }

    async fn event(&mut self, key: Scoped<EventId>) -> Result<Option<Event>> {
        let row = event_query!("event_id=$2::text::uuid")
            .bind(self.scope(key.operation)?)
            .bind(uuid(key.id.bits()))
            .fetch_optional(&mut *self.conn)
            .await
            .map_err(db)?;
        row.map(|r| Self::decode_event(self.actor.operation, r))
            .transpose()
    }

    async fn by_source(&mut self, identity: SourceIdentity<'_>) -> Result<Option<Event>> {
        let source = identity.source();
        let row = event_query!("source_id=$2::text::uuid AND external_id=$3")
            .bind(self.scope(source.operation)?)
            .bind(uuid(source.id.bits()))
            .bind(identity.external_id())
            .fetch_optional(&mut *self.conn)
            .await
            .map_err(db)?;
        row.map(|r| Self::decode_event(self.actor.operation, r))
            .transpose()
    }

    async fn annotation(
        &mut self,
        key: Scoped<AnnotationId>,
    ) -> Result<Option<AnnotationRevision>> {
        self.latest(key, key.id.bits(), false, |r| {
            Annotation::new(r.try_get("body").map_err(db)?).map_err(Error::Domain)
        })
        .await
    }

    async fn correction(
        &mut self,
        key: Scoped<CorrectionId>,
    ) -> Result<Option<CorrectionRevision>> {
        self.latest(key, key.id.bits(), true, |r| {
            Correction::new(
                r.try_get("reason").map_err(db)?,
                r.try_get("body").map_err(db)?,
            )
            .map_err(Error::Domain)
        })
        .await
    }
}

impl Transaction for Tx {
    async fn insert_operation(&mut self, op: &Operation) -> Result<()> {
        if self.actor.id != Principal::User(op.creator()) || op.status() != OperationStatus::Active
        {
            return Err(Error::Denied);
        }
        sqlx::query(
            "INSERT INTO core.operations(operation_id,name,creator,created_at)
            VALUES ($1::text::uuid,$2,$3::text::uuid,core.instant($4))",
        )
        .bind(self.scope(op.id())?)
        .bind(op.name())
        .bind(uuid(op.creator().bits()))
        .bind(op.created_at().unix_micros())
        .execute(&mut *self.conn)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn insert_event(&mut self, event: &Event) -> Result<()> {
        if event.actor() != self.actor {
            return Err(Error::Denied);
        }
        let (actor, service) = principal(self.actor.id);
        let obs = event.original();
        let (keys, vals): (Vec<_>, Vec<_>) = obs.attributes().iter().unzip();
        sqlx::query("INSERT INTO core.events
            (operation_id,event_id,source_id,external_id,schema_version,kind,occurred_at,received_at,summary,keys,vals,digest,actor_id,service)
            VALUES ($1::text::uuid,$2::text::uuid,$3::text::uuid,$4,$5,$6,core.instant($7),core.instant($8),$9,$10,$11,$12,$13::text::uuid,$14)")
            .bind(self.scope(event.key().operation)?).bind(uuid(event.key().id.bits())).bind(uuid(event.source().id.bits()))
            .bind(obs.source_event_id()).bind(obs.schema() as i32).bind(obs.event_type()).bind(obs.occurred_at().unix_micros())
            .bind(event.received_at().unix_micros()).bind(obs.summary()).bind(keys).bind(vals).bind(event.digest().as_slice())
            .bind(actor).bind(service).execute(&mut *self.conn).await.map_err(db)?;
        Ok(())
    }

    async fn append_annotation(&mut self, r: &AnnotationRevision) -> Result<()> {
        self.append(r, r.key().id.bits(), r.content().body(), None)
            .await
    }
    async fn append_correction(&mut self, r: &CorrectionRevision) -> Result<()> {
        self.append(
            r,
            r.key().id.bits(),
            r.content().content(),
            Some(r.content().reason()),
        )
        .await
    }
    async fn commit(mut self) -> Result<()> {
        // PostgreSQL COMMIT on an aborted transaction can report ROLLBACK as success.
        sqlx::query("SELECT 1")
            .execute(&mut *self.conn)
            .await
            .map_err(db)?;
        self.conn.commit().await.map_err(db)
    }
    async fn rollback(self) -> Result<()> {
        self.conn.rollback().await.map_err(db)
    }
}

impl Tx {
    /// Verify the scope before reading existing originals inside a caller's transaction.
    pub async fn lookup_batch(
        conn: sqlx::Transaction<'static, Postgres>,
        actor: Actor,
        source: Scoped<SourceId>,
        ids: &[String],
    ) -> Result<(sqlx::Transaction<'static, Postgres>, Vec<Event>)> {
        let mut tx = Self { conn, actor };
        if ids.len() > 200 || ids.iter().any(|id| id.len() > 256) {
            return Err(Error::Domain(DomainError::InvalidField("batch")));
        }
        let rows = event_query!("source_id=$2::text::uuid AND external_id=ANY($3)")
            .bind(tx.scope(source.operation)?)
            .bind(uuid(source.id.bits()))
            .bind(ids)
            .fetch_all(&mut *tx.conn)
            .await
            .map_err(db)?;
        let events = rows
            .into_iter()
            .map(|row| Self::decode_event(actor.operation, row))
            .collect::<Result<Vec<_>>>()?;
        Ok((tx.conn, events))
    }
}

impl Tx {
    /// Decode an event under the same transaction as the authorization decision.
    pub async fn authorized_event(
        mut conn: sqlx::Transaction<'static, Postgres>,
        key: Scoped<EventId>,
    ) -> Result<Option<Event>> {
        let row = event_query!("event_id=$2::text::uuid")
            .bind(uuid(key.operation.bits()))
            .bind(uuid(key.id.bits()))
            .fetch_optional(&mut *conn)
            .await
            .map_err(db)?;
        let event = row
            .map(|r| Self::decode_event(key.operation, r))
            .transpose()?;
        conn.commit().await.map_err(db)?;
        Ok(event)
    }
}

impl Tx {
    /// Preserve the caller's open transaction for the change log and outbox.
    pub async fn append_authorized(
        conn: sqlx::Transaction<'static, Postgres>,
        write: muninn_application::revisions::Append,
    ) -> Result<sqlx::Transaction<'static, Postgres>> {
        let mut tx = Self {
            conn,
            actor: write.author,
        };
        write.apply(&mut tx).await?;
        Ok(tx.conn)
    }
}
