use super::*;
use ingestion::instant;
use muninn_domain::{EventId, OperationId, Principal, Scoped};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::collections::BTreeMap;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Filters {
    event_type: Option<String>,
    source_id: Option<Uuid>,
    from: Option<String>,
    until: Option<String>,
    #[serde(default)]
    oldest_first: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Browse {
    event_type: Option<String>,
    source_id: Option<Uuid>,
    from: Option<String>,
    until: Option<String>,
    #[serde(default)]
    oldest_first: bool,
    cursor: Option<String>,
    limit: Option<u16>,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Summary {
    id: Uuid,
    source_id: Uuid,
    event_type: String,
    occurred_at: String,
    summary: String,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Timeline {
    items: Vec<Summary>,
    next_cursor: Option<String>,
    watermark: String,
    projected: i64,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Detail {
    id: Uuid,
    source_id: Uuid,
    source_event_id: Option<String>,
    schema_version: u32,
    event_type: String,
    occurred_at: String,
    received_at: String,
    summary: String,
    attributes: BTreeMap<String, String>,
    actor_id: Uuid,
    service: bool,
    digest: String,
}

pub(crate) fn iso(us: i64) -> Result<String> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(us) * 1000)
        .map_err(|_| Error::Unavailable)?
        .format(&Rfc3339)
        .map_err(|_| Error::Unavailable)
}
impl Filters {
    fn bounds(&self) -> Result<(Option<i64>, Option<i64>)> {
        if self
            .event_type
            .as_ref()
            .is_some_and(|v| v.trim().is_empty() || v.len() > 128 || v.contains('\0'))
        {
            return Err(Error::Invalid);
        }
        let from = self
            .from
            .as_deref()
            .map(instant)
            .transpose()?
            .map(|t| t.unix_micros());
        let until = self
            .until
            .as_deref()
            .map(instant)
            .transpose()?
            .map(|t| t.unix_micros());
        if matches!((from,until),(Some(a),Some(b)) if a>=b) {
            return Err(Error::Invalid);
        }
        Ok((from, until))
    }
    // Detect scope/filter mistakes. The cursor never grants access.
    fn cursor(&self, op: Uuid, us: i64, id: Uuid) -> Result<String> {
        let mut hasher = Sha256::new();
        hasher.update(b"timeline-v1");
        hasher.update(op.as_bytes());
        hasher.update(serde_json::to_vec(self).map_err(|_| Error::Invalid)?);
        hasher.update(us.to_be_bytes());
        hasher.update(id.as_bytes());
        Ok(format!(
            "{us:016x}{}{}",
            id.simple(),
            hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .concat()
        ))
    }
    fn decode(&self, op: Uuid, cursor: &str) -> Result<(i64, Uuid)> {
        if cursor.len() != 112 || !cursor.is_ascii() {
            return Err(Error::Invalid);
        }
        let us = u64::from_str_radix(&cursor[..16], 16).map_err(|_| Error::Invalid)? as i64;
        let id = Uuid::parse_str(&cursor[16..48]).map_err(|_| Error::Invalid)?;
        if !(-62_135_596_800_000_000..=253_402_300_799_999_999).contains(&us)
            || EventId::try_from(id.as_u128()).is_err()
            || self.cursor(op, us, id)? != cursor
        {
            return Err(Error::Invalid);
        }
        Ok((us, id))
    }
}

impl Context {
    pub async fn timeline(self, q: Browse) -> Result<Timeline> {
        let op = self.op.ok_or(Error::Invalid)?;
        let mut access = self.authorize(Action::Read).await?;
        let limit = q.limit.unwrap_or(50);
        if !(1..=100).contains(&limit) {
            return Err(Error::Invalid);
        }
        let filter = Filters {
            event_type: q.event_type,
            source_id: q.source_id,
            from: q.from,
            until: q.until,
            oldest_first: q.oldest_first,
        };
        let (from, until) = filter.bounds()?;
        let after = q
            .cursor
            .as_deref()
            .map(|s| filter.decode(op, s))
            .transpose()?;
        // One snapshot, including the empty operation before its first counter row.
        macro_rules! page {
            ($op:literal,$order:literal,$edge:literal)=>{concat!(
              "SELECT coalesce(c.checkpoint,0) AS head,coalesce(c.projected,0) AS projected,
                p.event_id,p.source_id,p.kind,core.micros(p.occurred_at) AS occurred,p.summary
               FROM (SELECT core.scope() AS op) s LEFT JOIN core.counters c ON c.operation_id=s.op
               LEFT JOIN LATERAL (
                   SELECT event_id,source_id,kind,occurred_at,summary FROM core.events
                   WHERE operation_id=s.op AND ($1::text IS NULL OR kind=$1)
                   AND ($2::uuid IS NULL OR source_id=$2)
                   AND occurred_at>=coalesce(core.instant($3),'-infinity')
                   AND occurred_at<coalesce(core.instant($4),'infinity')
                   AND (occurred_at,event_id) ",$op," (coalesce(core.instant($5),",$edge,"),$6::uuid)
                   ORDER BY occurred_at ",$order,",event_id ",$order," LIMIT $7
               ) p ON true ORDER BY p.occurred_at ",$order,",p.event_id ",$order)}
        }
        let statement = if filter.oldest_first {
            page!(">", "ASC", "'-infinity'")
        } else {
            page!("<", "DESC", "'infinity'")
        };
        let rows = sqlx::query(statement)
            .bind(&filter.event_type)
            .bind(filter.source_id)
            .bind(from)
            .bind(until)
            .bind(after.map(|p| p.0))
            .bind(after.map(|p| p.1))
            .bind(i64::from(limit) + 1)
            .fetch_all(&mut *access.tx)
            .await?;
        access.tx.commit().await?;
        let first = rows.first().ok_or(Error::Unavailable)?;
        let watermark = live::mark(op, first.try_get("head")?);
        let projected = first.try_get("projected")?;
        let mut items = vec![];
        let mut next_cursor = None;
        for row in &rows {
            let Some(id) = row.try_get::<Option<Uuid>, _>("event_id")? else {
                continue;
            };
            let us = row.try_get("occurred")?;
            items.push(Summary {
                id,
                source_id: row.try_get("source_id")?,
                event_type: row.try_get("kind")?,
                occurred_at: iso(us)?,
                summary: row.try_get("summary")?,
            });
            if items.len() == usize::from(limit) {
                if rows.len() > items.len() {
                    next_cursor = Some(filter.cursor(op, us, id)?)
                }
                break;
            }
        }
        Ok(Timeline {
            items,
            next_cursor,
            watermark,
            projected,
        })
    }

    pub async fn event(self, _: ()) -> Result<Detail> {
        let access = self.authorize(Action::Read).await?;
        let operation = OperationId::try_from(self.op.ok_or(Error::Invalid)?.as_u128())
            .map_err(|_| Error::Invalid)?;
        let target = self.target.ok_or(Error::Invalid)?;
        let id = EventId::try_from(target.as_u128()).map_err(|_| Error::Invalid)?;
        let e = muninn_storage_postgres::Tx::authorized_event(access.tx, Scoped { operation, id })
            .await
            .map_err(|_| Error::Unavailable)?
            .ok_or(Error::Denied)?;
        let o = e.original();
        let (actor_id, service) = match e.actor().id {
            Principal::User(id) => (id.bits(), false),
            Principal::Service(id) => (id.bits(), true),
        };
        Ok(Detail {
            id: target,
            source_id: Uuid::from_u128(e.source().id.bits()),
            source_event_id: o.source_event_id().map(String::from),
            schema_version: o.schema() as u32,
            event_type: o.event_type().to_owned(),
            occurred_at: iso(o.occurred_at().unix_micros())?,
            received_at: iso(e.received_at().unix_micros())?,
            summary: o.summary().to_owned(),
            attributes: o.attributes().clone(),
            actor_id: Uuid::from_u128(actor_id),
            service,
            digest: e
                .digest()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .concat(),
        })
    }
}

#[derive(Serialize, ToSchema)]
pub(crate) struct View {
    id: Uuid,
    name: String,
    version: i64,
    format: i32,
    filters: Filters,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Save {
    name: String,
    filters: Filters,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Update {
    name: String,
    filters: Filters,
    expected_version: i64,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Remove {
    expected_version: i64,
}

impl Context {
    async fn private(&self, write: bool) -> Result<Tx> {
        let mut access = self.authorize(Action::Read).await?;
        if access.role == Role::Read || (write && access.operation.archived) {
            return Err(Error::Denied);
        }
        sqlx::query("SELECT set_config('muninn.user_id',$1,true)")
            .bind(access.actor.to_string())
            .execute(&mut *access.tx)
            .await?;
        Ok(access.tx)
    }
    pub async fn views(self, _: ()) -> Result<Vec<View>> {
        let mut tx = self.private(false).await?;
        let after = self
            .after
            .as_deref()
            .map(Uuid::parse_str)
            .transpose()
            .map_err(|_| Error::Invalid)?
            .unwrap_or_default();
        let rows=sqlx::query_as::<_,(Uuid,String,i64,i32,String)>("SELECT id,name,version,format,filters::text
            FROM core.saved_views WHERE operation_id=core.scope() AND owner_id=current_setting('muninn.user_id')::uuid
            AND id>$1 ORDER BY id LIMIT 50").bind(after).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        rows.into_iter()
            .map(|(id, name, version, format, data)| {
                Ok(View {
                    id,
                    name,
                    version,
                    format,
                    filters: serde_json::from_str(&data).map_err(|_| Error::Unavailable)?,
                })
            })
            .collect()
    }
    pub async fn save(self, body: Save) -> Result<View> {
        self.write_view(body, None).await
    }
    pub async fn update_view(self, body: Update) -> Result<View> {
        self.write_view(
            Save {
                name: body.name,
                filters: body.filters,
            },
            Some(body.expected_version),
        )
        .await
    }
    async fn stale(tx: &mut Tx, id: Uuid) -> Result<Error> {
        let current = sqlx::query_scalar(
            "SELECT version FROM core.saved_views WHERE operation_id=core.scope()
          AND owner_id=current_setting('muninn.user_id')::uuid AND id=$1",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
        Ok(current.map(Error::Stale).unwrap_or(Error::Conflict))
    }
    async fn write_view(self, body: Save, expected: Option<i64>) -> Result<View> {
        let mut tx = self.private(true).await?;
        body.filters.bounds()?;
        if body.name.trim().is_empty() || body.name.len() > 128 || body.name.contains('\0') {
            return Err(Error::Invalid);
        }
        let data = serde_json::to_string(&body.filters).map_err(|_| Error::Invalid)?;
        let id = self.target.unwrap_or_else(Uuid::now_v7);
        let version = if let Some(v) = expected {
            if v < 1 {
                return Err(Error::Invalid);
            }
            let Some(version) = sqlx::query_scalar(
                "UPDATE core.saved_views SET name=$2,filters=$3::text::jsonb,version=version+1
             WHERE operation_id=core.scope() AND owner_id=current_setting('muninn.user_id')::uuid
             AND id=$1 AND version=$4 RETURNING version",
            )
            .bind(id)
            .bind(&body.name)
            .bind(data)
            .bind(v)
            .fetch_optional(&mut *tx)
            .await?
            else {
                return Err(Self::stale(&mut tx, id).await?);
            };
            version
        } else {
            sqlx::query(
                "INSERT INTO core.saved_views(operation_id,owner_id,id,name,filters)
             VALUES(core.scope(),current_setting('muninn.user_id')::uuid,$1,$2,$3::text::jsonb)",
            )
            .bind(id)
            .bind(&body.name)
            .bind(data)
            .execute(&mut *tx)
            .await?;
            1
        };
        tx.commit().await?;
        Ok(View {
            id,
            name: body.name,
            version,
            format: 1,
            filters: body.filters,
        })
    }
    pub async fn remove_view(self, body: Remove) -> Result<identity::Id> {
        let id = self.target.ok_or(Error::Invalid)?;
        let mut tx = self.private(true).await?;
        if body.expected_version < 1 {
            return Err(Error::Invalid);
        }
        let result = sqlx::query(
            "DELETE FROM core.saved_views WHERE operation_id=core.scope()
          AND owner_id=current_setting('muninn.user_id')::uuid AND id=$1 AND version=$2",
        )
        .bind(id)
        .bind(body.expected_version)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(Self::stale(&mut tx, id).await?);
        }
        tx.commit().await?;
        Ok(identity::Id { id })
    }
}
