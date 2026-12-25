use super::*;
use axum::response::{Sse, sse::Event};
use futures_util::stream;
use sqlx::Row;
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, Weak},
};
use tokio::sync::Notify;

// A wakeup carries no data. Durable checkpoints cover missed notifications,
// concurrent commits on other replicas and startup before subscription.
type Signals = HashMap<Uuid, Weak<Notify>>;
static SIGNALS: LazyLock<Mutex<Signals>> = LazyLock::new(|| Mutex::new(HashMap::new()));
fn subscribe(op: Uuid) -> Arc<Notify> {
    let mut registry = SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
    registry.retain(|_, s| s.strong_count() > 0);
    if let Some(signal) = registry.get(&op).and_then(Weak::upgrade) {
        return signal;
    }
    let signal = Arc::new(Notify::new());
    registry.insert(op, Arc::downgrade(&signal));
    signal
}
pub(crate) fn wake(op: Uuid) {
    if let Some(signal) = SIGNALS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&op)
        .and_then(Weak::upgrade)
    {
        signal.notify_waiters();
    }
}
use std::{convert::Infallible, time::Duration};
use tokio::{
    sync::Semaphore,
    time::{Instant, timeout},
};

static STREAMS: Semaphore = Semaphore::const_new(128);
pub(crate) fn mark(op: Uuid, checkpoint: i64) -> String {
    format!("{op}:{checkpoint}")
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Change {
    checkpoint: i64,
    kind: String,
    resource: Uuid,
    revision: i64,
    event_id: Option<Uuid>,
}
enum Next {
    Item(Change),
    Idle,
    Resync,
}

impl Context {
    async fn next(&self, cursor: i64) -> Result<Next> {
        let mut access = self.authorize(Action::Read).await?;
        let row=sqlx::query(
            "SELECT coalesce(c.checkpoint,0) AS head,d.checkpoint,d.kind,d.resource,d.revision,d.event_id
            FROM (SELECT core.scope() AS op) s LEFT JOIN core.counters c ON c.operation_id=s.op
            LEFT JOIN core.changes d ON d.operation_id=s.op AND d.checkpoint=$1
                AND d.recorded_at>=statement_timestamp()-interval '7 days'")
          .bind(cursor.checked_add(1).ok_or(Error::Invalid)?).fetch_one(&mut *access.tx).await?;
        access.tx.commit().await?;
        let head: i64 = row.try_get("head")?;
        if head == cursor {
            return Ok(Next::Idle);
        }
        let Some(checkpoint) = row.try_get::<Option<i64>, _>("checkpoint")? else {
            return Ok(Next::Resync);
        };
        if head < cursor || head - cursor > 1000 {
            return Ok(Next::Resync);
        }
        Ok(Next::Item(Change {
            checkpoint,
            kind: row.try_get("kind")?,
            resource: row.try_get("resource")?,
            revision: row.try_get("revision")?,
            event_id: row.try_get("event_id")?,
        }))
    }
    pub async fn stream(self) -> Result<Response> {
        let op = self.op.ok_or(Error::Invalid)?;
        let permit = STREAMS.try_acquire().map_err(|_| Error::Busy)?;
        let mut values = self.headers.get_all("last-event-id").iter();
        let (scope, id) = values
            .next()
            .and_then(|h| h.to_str().ok())
            .and_then(|v| v.split_once(':'))
            .ok_or(Error::Invalid)?;
        let cursor = id.parse::<i64>().map_err(|_| Error::Invalid)?;
        if values.next().is_some() || scope != op.to_string() || !(0..i64::MAX).contains(&cursor) {
            return Err(Error::Invalid);
        }
        self.authorize(Action::Read).await?.tx.commit().await?;
        // Demand-driven polling. Never hold a pool connection or prefetch private rows
        // while waiting for the transport. Recheck even after a blocked consumer resumes.
        let deadline = Instant::now() + Duration::from_secs(300);
        // Reclaim capacity even if a stalled peer never polls its body again.
        let (lifetime, dropped) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(async move {
            let _ = tokio::time::timeout_at(deadline, dropped).await;
            drop(permit);
        });
        let events = stream::unfold(
            (self, lifetime, subscribe(op), cursor, false),
            move |(ctx, lifetime, signal, mut cursor, stop)| async move {
                if stop {
                    return None;
                }
                let mut rounds = 0;
                let (event, end) = loop {
                    if Instant::now() >= deadline {
                        return None;
                    }
                    let notified = signal.notified();
                    match tokio::time::timeout_at(deadline, ctx.next(cursor))
                        .await
                        .ok()?
                    {
                        Ok(Next::Item(change)) => {
                            cursor = change.checkpoint;
                            let event = Event::default()
                                .event("change")
                                .id(mark(op, cursor))
                                .json_data(change)
                                .ok()?;
                            break (event, false);
                        }
                        Ok(Next::Idle) => {
                            rounds += 1;
                            if rounds == 5 {
                                break (Event::default().comment("active"), false);
                            }
                            let _ = timeout(Duration::from_secs(1), notified).await;
                        }
                        Ok(Next::Resync) => {
                            break (Event::default().event("resync").data("{}"), true);
                        }
                        Err(Error::Unauthorized | Error::Denied) => {
                            break (Event::default().event("revoked").data("{}"), true);
                        }
                        Err(_) => return None,
                    }
                };
                Some((
                    Ok::<_, Infallible>(event),
                    (ctx, lifetime, signal, cursor, end),
                ))
            },
        );
        Ok(Sse::new(events).into_response())
    }
}
