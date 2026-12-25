use super::*;
use muninn_application::{
    RepositoryError,
    revisions::{Append, RevisionChange},
};
use muninn_domain::{
    Annotation, AnnotationId, Correction, CorrectionId, DomainError, EventId, OperationId,
    Principal, Scoped, Timestamp, UserId,
};
use time::OffsetDateTime;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewNote {
    /// Stable client-generated UUIDv7. Reuse only for an exact creation retry.
    id: Uuid,
    /// Nonblank, at most 16384 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 16384)]
    body: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditNote {
    #[schema(minimum = 1)]
    expected_version: u32,
    /// Nonblank, at most 16384 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 16384)]
    body: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewCorrection {
    /// Stable client-generated UUIDv7. Reuse only for an exact creation retry.
    id: Uuid,
    /// Nonblank, at most 1024 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 1024)]
    reason: String,
    /// Nonblank, at most 16384 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 16384)]
    content: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditCorrection {
    #[schema(minimum = 1)]
    expected_version: u32,
    /// Nonblank, at most 1024 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 1024)]
    reason: String,
    /// Nonblank, at most 16384 UTF-8 bytes.
    #[schema(min_length = 1, max_length = 16384)]
    content: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Snapshot {
    id: Uuid,
    event_id: Uuid,
    version: i64,
    author: Uuid,
    service: bool,
    recorded_at: String,
    body: String,
    reason: Option<String>,
}
type Row = (Uuid, Uuid, i64, Uuid, bool, i64, String, Option<String>);
fn snapshot((id, event_id, version, author, service, us, body, reason): Row) -> Result<Snapshot> {
    Ok(Snapshot {
        id,
        event_id,
        version,
        author,
        service,
        recorded_at: query::iso(us)?,
        body,
        reason,
    })
}
async fn tip(tx: &mut Tx, id: Uuid, correction: bool, first: bool) -> Result<Option<Snapshot>> {
    sqlx::query_as::<_, Row>(
        "SELECT stream_id,event_id,version,actor_id,service,core.micros(recorded_at),body,reason
       FROM core.revisions WHERE operation_id=core.scope() AND stream_id=$1 AND correction=$2
       AND (NOT $3 OR version=1) ORDER BY version DESC LIMIT 1",
    )
    .bind(id)
    .bind(correction)
    .bind(first)
    .fetch_optional(&mut **tx)
    .await?
    .map(snapshot)
    .transpose()
}

impl Context {
    pub async fn add_note(self, b: NewNote) -> Result<Snapshot> {
        self.save_revision(b.id, None, b.body, None).await
    }
    pub async fn edit_note(self, b: EditNote) -> Result<Snapshot> {
        self.save_revision(
            self.target.ok_or(Error::Invalid)?,
            Some(b.expected_version),
            b.body,
            None,
        )
        .await
    }
    pub async fn add_correction(self, b: NewCorrection) -> Result<Snapshot> {
        self.save_revision(b.id, None, b.content, Some(b.reason))
            .await
    }
    pub async fn edit_correction(self, b: EditCorrection) -> Result<Snapshot> {
        self.save_revision(
            self.target.ok_or(Error::Invalid)?,
            Some(b.expected_version),
            b.content,
            Some(b.reason),
        )
        .await
    }
    async fn save_revision(
        &self,
        id: Uuid,
        expected: Option<u32>,
        body: String,
        reason: Option<String>,
    ) -> Result<Snapshot> {
        if expected == Some(0) {
            return Err(Error::Invalid);
        }
        let correcting = reason.is_some();
        let kind = if correcting {
            "correction"
        } else {
            "annotation"
        };
        let change = if let Some(why) = &reason {
            RevisionChange::Correction(
                CorrectionId::try_from(id.as_u128()).map_err(|_| Error::Invalid)?,
                Correction::new(why, &body).map_err(|_| Error::Invalid)?,
            )
        } else {
            RevisionChange::Annotation(
                AnnotationId::try_from(id.as_u128()).map_err(|_| Error::Invalid)?,
                Annotation::new(&body).map_err(|_| Error::Invalid)?,
            )
        };
        let op = self.op.ok_or(Error::Invalid)?;
        let access = self
            .authorize(if expected.is_some() {
                Action::EditOwn
            } else {
                Action::Annotate
            })
            .await?;
        let author = access.actor;
        let mut tx = access.tx;
        let pending = sqlx::query_scalar::<_, i32>(
            "SELECT pending FROM core.counters WHERE operation_id=core.scope() FOR UPDATE",
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Denied)?;
        let (owner, role) = self.principal(&mut tx, &bearer(&self.headers)?).await?;
        if owner != author || role != Some(access.role) {
            return Err(Error::Denied);
        }
        let first = tip(&mut tx, id, correcting, true).await?;
        let event_id = match (expected, first) {
            (_, Some(row)) if row.service || row.author != author => return Err(Error::Denied),
            (None, Some(row)) => {
                if Some(row.event_id) != self.target || row.body != body || row.reason != reason {
                    return Err(Error::Conflict);
                }
                tx.commit().await?;
                return Ok(row);
            }
            (None, None) => self.target.ok_or(Error::Invalid)?,
            (Some(_), None) => return Err(Error::Denied),
            (Some(_), Some(row)) => row.event_id,
        };
        if pending >= 100000 {
            return Err(Error::Busy);
        }
        let now = OffsetDateTime::now_utc();
        let at = Timestamp::new(now.unix_timestamp(), now.microsecond() * 1000)
            .map_err(|_| Error::Unavailable)?;
        let operation = OperationId::try_from(op.as_u128()).map_err(|_| Error::Invalid)?;
        let write = Append {
            author: Scoped {
                operation,
                id: Principal::User(
                    UserId::try_from(author.as_u128()).map_err(|_| Error::Invalid)?,
                ),
            },
            event: Scoped {
                operation,
                id: EventId::try_from(event_id.as_u128()).map_err(|_| Error::Invalid)?,
            },
            expected: expected.unwrap_or(0),
            at,
            change,
        };
        let mut tx = muninn_storage_postgres::Tx::append_authorized(tx, write)
            .await
            .map_err(|e| match e {
                RepositoryError::Denied => Error::Denied,
                RepositoryError::Domain(DomainError::VersionConflict { actual, .. }) => {
                    Error::Stale(actual.into())
                }
                RepositoryError::Domain(DomainError::VersionExhausted)
                | RepositoryError::AlreadyExists => Error::Conflict,
                _ => Error::Unavailable,
            })?;
        let version = i64::from(expected.unwrap_or(0)) + 1;
        sqlx::query("WITH allocated AS (
            UPDATE core.counters SET pending=pending+1,checkpoint=checkpoint+1 WHERE operation_id=core.scope()
            RETURNING operation_id,checkpoint), changed AS (
            INSERT INTO core.changes(operation_id,checkpoint,kind,resource,revision,event_id)
            SELECT operation_id,checkpoint,$1,$2,$3,$4 FROM allocated RETURNING operation_id,checkpoint)
            INSERT INTO core.jobs(operation_id,checkpoint) SELECT operation_id,checkpoint FROM changed RETURNING checkpoint")
            .bind(kind).bind(id).bind(version).bind(event_id).fetch_one(&mut *tx).await?;
        self.audit(&mut tx, Some(author), Some(id), kind, true)
            .await?;
        let recorded_at = query::iso(at.unix_micros())?;
        tx.commit().await?;
        live::wake(op);
        Ok(Snapshot {
            id,
            event_id,
            version,
            author,
            service: false,
            recorded_at,
            body,
            reason,
        })
    }

    pub async fn note(self, _: ()) -> Result<Snapshot> {
        self.latest(false).await
    }
    pub async fn correction(self, _: ()) -> Result<Snapshot> {
        self.latest(true).await
    }
    async fn latest(&self, correction: bool) -> Result<Snapshot> {
        let mut access = self.authorize(Action::Read).await?;
        let row = tip(
            &mut access.tx,
            self.target.ok_or(Error::Invalid)?,
            correction,
            false,
        )
        .await?
        .ok_or(Error::Denied)?;
        access.tx.commit().await?;
        Ok(row)
    }
    pub async fn note_history(self, _: ()) -> Result<Vec<Snapshot>> {
        self.revisions(false).await
    }
    pub async fn correction_history(self, _: ()) -> Result<Vec<Snapshot>> {
        self.revisions(true).await
    }
    async fn revisions(&self, correction: bool) -> Result<Vec<Snapshot>> {
        let mut access = self.authorize(Action::Read).await?;
        let after = self
            .after
            .as_deref()
            .unwrap_or("0")
            .parse::<u32>()
            .map_err(|_| Error::Invalid)?;
        let rows=sqlx::query_as::<_,Row>("SELECT stream_id,event_id,version,actor_id,service,core.micros(recorded_at),body,reason
            FROM core.revisions WHERE operation_id=core.scope() AND stream_id=$1 AND correction=$2 AND version>$3
            ORDER BY version LIMIT 50").bind(self.target.ok_or(Error::Invalid)?).bind(correction).bind(i64::from(after))
            .fetch_all(&mut *access.tx).await?;
        access.tx.commit().await?;
        rows.into_iter().map(snapshot).collect()
    }
    pub async fn notes(self, _: ()) -> Result<Vec<Snapshot>> {
        self.streams(false).await
    }
    pub async fn corrections(self, _: ()) -> Result<Vec<Snapshot>> {
        self.streams(true).await
    }
    async fn streams(&self, correction: bool) -> Result<Vec<Snapshot>> {
        let mut access = self.authorize(Action::Read).await?;
        let after = self
            .after
            .as_deref()
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| Error::Invalid)?
            .unwrap_or_default();
        let rows=sqlx::query_as::<_,Row>("SELECT r.stream_id,r.event_id,r.version,r.actor_id,r.service,core.micros(r.recorded_at),r.body,r.reason
            FROM core.revisions f JOIN LATERAL (
                SELECT * FROM core.revisions v WHERE v.operation_id=f.operation_id AND v.correction=f.correction
                  AND v.stream_id=f.stream_id ORDER BY v.version DESC LIMIT 1
            ) r ON true WHERE f.operation_id=core.scope() AND f.event_id=$1 AND f.correction=$2
            AND f.version=1 AND f.stream_id>$3 ORDER BY f.stream_id LIMIT 50")
            .bind(self.target.ok_or(Error::Invalid)?).bind(correction).bind(after)
            .fetch_all(&mut *access.tx).await?;
        access.tx.commit().await?;
        rows.into_iter().map(snapshot).collect()
    }
}
