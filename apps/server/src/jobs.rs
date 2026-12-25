use super::*;
#[derive(Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Replay {
    #[schema(minimum = 1)]
    checkpoint: i64,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Progress {
    checkpoint: i64,
    projected: i64,
    pending: i32,
    dead: Vec<i64>,
}
impl Context {
    pub async fn jobs(self, _: ()) -> Result<Progress> {
        let mut access = self.authorize(Action::Audit).await?;
        let after = self
            .after
            .as_deref()
            .unwrap_or("0")
            .parse::<i64>()
            .map_err(|_| Error::Invalid)?;
        if after < 0 {
            return Err(Error::Invalid);
        }
        let (checkpoint,projected,pending,dead)=sqlx::query_as::<_,(i64,i64,i32,Vec<i64>)>(
            "SELECT checkpoint,projected,pending,ARRAY(SELECT checkpoint FROM core.jobs
             WHERE operation_id=core.scope() AND state='dead' AND checkpoint>$1 ORDER BY checkpoint LIMIT 50)
             FROM core.counters WHERE operation_id=core.scope()")
            .bind(after).fetch_optional(&mut *access.tx).await?.unwrap_or_default();
        access.tx.commit().await?;
        Ok(Progress {
            checkpoint,
            projected,
            pending,
            dead,
        })
    }
    pub async fn replay(self, body: Replay) -> Result<Replay> {
        let mut access = self.authorize(Action::Manage).await?;
        if body.checkpoint < 1 {
            return Err(Error::Invalid);
        }
        let target = sqlx::query_scalar::<_, Uuid>(
            "UPDATE core.jobs j SET state='pending',cycle=cycle+1,
            attempts=0,available_at=clock_timestamp() FROM core.changes c
            WHERE j.operation_id=core.scope() AND j.checkpoint=$1 AND j.state='dead'
            AND (j.operation_id,j.checkpoint)=(c.operation_id,c.checkpoint) RETURNING c.resource",
        )
        .bind(body.checkpoint)
        .fetch_optional(&mut *access.tx)
        .await?;
        let Some(target) = target else {
            return self
                .reject(access.tx, Some(access.actor), "replay", Error::Conflict)
                .await;
        };
        self.audit(
            &mut access.tx,
            Some(access.actor),
            Some(target),
            "replay",
            true,
        )
        .await?;
        access.tx.commit().await?;
        Ok(body)
    }
}
