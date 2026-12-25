use super::*;
use muninn_domain::{
    Actor, Event, EventId, IdempotencyKey, Observation, OperationId, Principal, SchemaVersion,
    Scoped, ServiceId, SourceId, Timestamp, UserId,
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Batch {
    #[schema(minimum = 1, maximum = 1)]
    schema_version: u32,
    #[schema(min_items = 1, max_items = 200)]
    #[serde(deserialize_with = "limited_events")]
    events: Vec<Input>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    #[schema(max_length = 256)]
    source_event_id: Option<String>,
    #[schema(min_length = 1, max_length = 128)]
    event_type: String,
    /// RFC 3339, at most six fractional digits, no leap seconds.
    occurred_at: String,
    #[schema(min_length = 1, max_length = 4096)]
    summary: String,
    #[serde(default, deserialize_with = "attributes")]
    #[schema(value_type=HashMap<String,String>)]
    attributes: Vec<(String, String)>,
}

fn limited_events<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<Input>, D::Error> {
    struct Events;
    impl<'de> serde::de::Visitor<'de> for Events {
        type Value = Vec<Input>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("1 to 200 events")
        }
        fn visit_seq<M: serde::de::SeqAccess<'de>>(
            self,
            mut seq: M,
        ) -> std::result::Result<Self::Value, M::Error> {
            let mut events = vec![];
            while let Some(event) = seq.next_element()? {
                if events.len() == 200 {
                    return Err(serde::de::Error::custom("event limit"));
                }
                events.push(event);
            }
            Ok(events)
        }
    }
    d.deserialize_seq(Events)
}

fn attributes<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<(String, String)>, D::Error> {
    struct Fields;
    impl<'de> serde::de::Visitor<'de> for Fields {
        type Value = Vec<(String, String)>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("string attributes")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> std::result::Result<Self::Value, M::Error> {
            let mut pairs = vec![];
            while let Some(pair) = map.next_entry()? {
                if pairs.len() == 64 {
                    return Err(serde::de::Error::custom("attribute limit"));
                }
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }
    d.deserialize_map(Fields)
}

pub(crate) fn instant(s: &str) -> Result<Timestamp> {
    let bytes = s.as_bytes();
    if !s.is_ascii()
        || !matches!(bytes.get(10), Some(b'T' | b't'))
        || bytes.get(17..19) == Some(b"60")
        || (bytes.get(19) == Some(&b'.')
            && bytes[20..]
                .iter()
                .take_while(|c| c.is_ascii_digit())
                .count()
                > 6)
    {
        return Err(Error::Invalid);
    }
    let t = OffsetDateTime::parse(s, &Rfc3339).map_err(|_| Error::Invalid)?;
    Timestamp::new(t.unix_timestamp(), t.nanosecond()).map_err(|_| Error::Invalid)
}

impl Batch {
    fn validate(self) -> Result<Vec<Observation>> {
        if !(1..=200).contains(&self.events.len()) {
            return Err(Error::Invalid);
        }
        let schema = SchemaVersion::try_from(self.schema_version).map_err(|_| Error::Invalid)?;
        self.events
            .into_iter()
            .map(|item| {
                let attrs: Vec<_> = item
                    .attributes
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_str()))
                    .collect();
                Observation::new(
                    schema,
                    item.source_event_id.as_deref(),
                    &item.event_type,
                    instant(&item.occurred_at)?,
                    &item.summary,
                    &attrs,
                )
                .map_err(|_| Error::Invalid)
            })
            .collect()
    }
}

#[derive(Serialize, Deserialize, ToSchema)]
pub(crate) struct Item {
    event_id: Uuid,
    duplicate: bool,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Receipt {
    request_id: Uuid,
    items: Vec<Item>,
}

static CREATED: AtomicU64 = AtomicU64::new(0);
static REPLAYED: AtomicU64 = AtomicU64::new(0);
static REJECTED: AtomicU64 = AtomicU64::new(0);
/// Process-local counters for the monitoring adapter. No tenant labels.
pub fn ingestion_metrics() -> [u64; 3] {
    [
        CREATED.load(Relaxed),
        REPLAYED.load(Relaxed),
        REJECTED.load(Relaxed),
    ]
}

fn request_digest(source: Uuid, events: &[Observation]) -> Vec<u8> {
    let mut hash = Sha256::new();
    hash.update(b"muninn-batch-v1");
    hash.update(source.as_bytes());
    hash.update((events.len() as u32).to_be_bytes());
    for event in events {
        let bytes = event.canonical_bytes();
        hash.update((bytes.len() as u32).to_be_bytes());
        hash.update(bytes);
    }
    hash.finalize().to_vec()
}

fn plan(
    events: Vec<Observation>,
    existing: Vec<Event>,
    actor: Actor,
    source: Scoped<SourceId>,
    received: Timestamp,
) -> Result<(Vec<Item>, Vec<Event>)> {
    let mut known = HashMap::new();
    for e in existing {
        let key = e.original().source_event_id().ok_or(Error::Unavailable)?;
        known.insert(
            key.to_owned(),
            (Uuid::from_u128(e.key().id.bits()), *e.digest()),
        );
    }
    let mut items = Vec::new();
    let mut fresh = Vec::new();
    for obs in events {
        let event_id = Uuid::now_v7();
        let key = Scoped {
            operation: actor.operation,
            id: EventId::try_from(event_id.as_u128()).map_err(|_| Error::Unavailable)?,
        };
        let event = Event::new(key, source, actor, received, obs).map_err(|_| Error::Invalid)?;
        if let Some(external) = event.original().source_event_id() {
            if let Some((id, digest)) = known.get(external) {
                if digest != event.digest() {
                    return Err(Error::Conflict);
                }
                items.push(Item {
                    event_id: *id,
                    duplicate: true,
                });
                continue;
            }
            known.insert(external.to_owned(), (event_id, *event.digest()));
        }
        items.push(Item {
            event_id,
            duplicate: false,
        });
        fresh.push(event);
    }
    Ok((items, fresh))
}

// Send one parameterized record set, including the attribute arrays, per batch.
#[derive(Serialize)]
struct Record<'a> {
    id: Uuid,
    external: Option<&'a str>,
    kind: &'a str,
    occurred: i64,
    summary: &'a str,
    keys: Vec<&'a String>,
    vals: Vec<&'a String>,
    digest: String,
    ordinal: i64,
}
async fn persist(
    tx: &mut Tx,
    fresh: &[Event],
    principal: Uuid,
    service: bool,
    source: Uuid,
    start: i64,
    received: Timestamp,
) -> Result<()> {
    let records: Vec<_> = fresh
        .iter()
        .enumerate()
        .map(|(index, e)| {
            let o = e.original();
            let (keys, vals) = o.attributes().iter().unzip();
            Record {
                id: Uuid::from_u128(e.key().id.bits()),
                external: o.source_event_id(),
                kind: o.event_type(),
                occurred: o.occurred_at().unix_micros(),
                summary: o.summary(),
                keys,
                vals,
                digest: e
                    .digest()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<Vec<_>>()
                    .concat(),
                ordinal: index as i64 + 1,
            }
        })
        .collect();
    let data = serde_json::to_string(&records).map_err(|_| Error::Unavailable)?;
    let inserted = sqlx::query(include_str!("append.sql"))
        .bind(data)
        .bind(source)
        .bind(principal)
        .bind(service)
        .bind(start)
        .bind(received.unix_micros())
        .execute(&mut **tx)
        .await?;
    if inserted.rows_affected() != fresh.len() as u64 {
        return Err(Error::Unavailable);
    }
    Ok(())
}

impl Context {
    pub async fn ingest(self, batch: Batch) -> Result<(StatusCode, Json<Receipt>)> {
        let result = self.submit(batch).await;
        if result.is_err() {
            REJECTED.fetch_add(1, Relaxed);
        }
        result
    }
    async fn submit(&self, batch: Batch) -> Result<(StatusCode, Json<Receipt>)> {
        let mut keys = self.headers.get_all("idempotency-key").iter();
        let key = IdempotencyKey::new(
            keys.next()
                .and_then(|h| h.to_str().ok())
                .ok_or(Error::Invalid)?,
        )
        .map_err(|_| Error::Invalid)?;
        if keys.next().is_some() {
            return Err(Error::Invalid);
        }
        let observations = batch.validate()?;
        let access = self.authorize(Action::Submit).await?;
        let mut tx = access.tx;
        sqlx::query(
            "INSERT INTO core.counters(operation_id) VALUES(core.scope()) ON CONFLICT DO NOTHING",
        )
        .execute(&mut *tx)
        .await?;
        let (checkpoint, pending) = sqlx::query_as::<_, (i64, i32)>(
            "SELECT checkpoint,pending FROM core.counters
            WHERE operation_id=core.scope() FOR UPDATE",
        )
        .fetch_one(&mut *tx)
        .await?;
        let (owner, role) = self.principal(&mut tx, &bearer(&self.headers)?).await?;
        if owner != access.actor || role != Some(access.role) {
            return Err(Error::Denied);
        }
        let service = access.role == Role::Ingest;
        sqlx::query(
            "INSERT INTO core.sources(operation_id,service,owner_id,principal,source_id)
            VALUES(core.scope(),$1,$2,$3,$4) ON CONFLICT DO NOTHING",
        )
        .bind(service)
        .bind(owner)
        .bind(if service { Uuid::now_v7() } else { owner })
        .bind(Uuid::now_v7())
        .execute(&mut *tx)
        .await?;
        let (principal, source) = sqlx::query_as::<_, (Uuid, Uuid)>(
            "SELECT principal,source_id FROM core.sources
            WHERE operation_id=core.scope() AND service=$1 AND owner_id=$2",
        )
        .bind(service)
        .bind(owner)
        .fetch_one(&mut *tx)
        .await?;
        let digest = request_digest(source, &observations);
        if let Some((old,data))=sqlx::query_as::<_,(Vec<u8>,Vec<u8>)>("SELECT digest,outcome FROM core.retries
            WHERE operation_id=core.scope() AND service=$1 AND principal=$2 AND request_key=$3 AND expires>clock_timestamp()")
            .bind(service).bind(principal).bind(key.as_str()).fetch_optional(&mut *tx).await? {
            if old!=digest{return Err(Error::Conflict)}
            let items=serde_json::from_slice(&data).map_err(|_|Error::Unavailable)?;
            self.audit(&mut tx,Some(principal),None,"batch_retry",true).await?;
            tx.commit().await?;
            REPLAYED.fetch_add(1,Relaxed);
            return Ok((StatusCode::OK,Json(Receipt{request_id:self.request,items})))
        }
        let operation = OperationId::try_from(self.op.ok_or(Error::Invalid)?.as_u128())
            .map_err(|_| Error::Invalid)?;
        let user = if service {
            ServiceId::try_from(principal.as_u128()).map(Principal::Service)
        } else {
            UserId::try_from(principal.as_u128()).map(Principal::User)
        }
        .map_err(|_| Error::Unavailable)?;
        let actor = Scoped {
            operation,
            id: user,
        };
        let scoped = Scoped {
            operation,
            id: SourceId::try_from(source.as_u128()).map_err(|_| Error::Unavailable)?,
        };
        let external: Vec<_> = observations
            .iter()
            .filter_map(|o| o.source_event_id().map(String::from))
            .collect();
        let (mut tx, existing) =
            muninn_storage_postgres::Tx::lookup_batch(tx, actor, scoped, &external)
                .await
                .map_err(|_| Error::Unavailable)?;
        let now = OffsetDateTime::now_utc();
        let received = Timestamp::new(now.unix_timestamp(), now.microsecond() * 1000)
            .map_err(|_| Error::Unavailable)?;
        let (items, fresh) = plan(observations, existing, actor, scoped, received)?;
        let n = fresh.len() as i32;
        if pending + n > 100000 {
            return Err(Error::Busy);
        }
        if n > 0 {
            persist(
                &mut tx, &fresh, principal, service, source, checkpoint, received,
            )
            .await?;
            sqlx::query("UPDATE core.counters SET checkpoint=checkpoint+$1::integer,pending=pending+$1 WHERE operation_id=core.scope()")
                .bind(n).execute(&mut *tx).await?;
        }
        self.audit(&mut tx, Some(principal), None, "batch", true)
            .await?;
        sqlx::query("INSERT INTO core.retries(operation_id,service,principal,request_key,digest,outcome,expires)
          VALUES(core.scope(),$1,$2,$3,$4,$5,clock_timestamp()+interval '24 hours')
          ON CONFLICT(operation_id,service,principal,request_key) DO UPDATE SET digest=EXCLUDED.digest,
            outcome=EXCLUDED.outcome,expires=EXCLUDED.expires")
            .bind(service).bind(principal).bind(key.as_str()).bind(digest).bind(serde_json::to_vec(&items).map_err(|_|Error::Unavailable)?)
            .execute(&mut *tx).await?;
        tx.commit().await?;
        if n > 0 {
            live::wake(Uuid::from_u128(operation.bits()));
        }
        CREATED.fetch_add(n as u64, Relaxed);
        Ok((
            if n > 0 {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            },
            Json(Receipt {
                request_id: self.request,
                items,
            }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digest_binds_source_order_and_canonical_time() {
        let a = instant("2026-12-25T01:23:45.000001+01:00").unwrap();
        let b = instant("2026-12-25T00:23:45.000001Z").unwrap();
        assert_eq!(a, b);
        let observation = |time, text| {
            Observation::new(SchemaVersion::V1, None, "test", time, text, &[]).unwrap()
        };
        let source = Uuid::now_v7();
        let digest = request_digest(source, &[observation(a, "A"), observation(a, "B")]);
        assert_eq!(
            digest,
            request_digest(source, &[observation(b, "A"), observation(b, "B")])
        );
        assert_ne!(
            digest,
            request_digest(source, &[observation(a, "B"), observation(a, "A")])
        );
        assert_ne!(
            digest,
            request_digest(Uuid::now_v7(), &[observation(a, "A"), observation(a, "B")])
        );
    }
}
