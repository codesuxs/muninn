use muninn_application::{Repository, RepositoryError as Error, Transaction, TransactionManager};
use muninn_domain::*;
use muninn_storage_postgres::Store;
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::time::Duration;

const BASE: u128 = 0x0194_8db0_0000_7000_8000_0000_0000_0000;

async fn pool(user: &str, password: &str) -> PgPool {
    let opts = PgConnectOptions::new_without_pgpass()
        .host("127.0.0.1")
        .port(std::env::var("MUNINN_TEST_PORT").unwrap().parse().unwrap())
        .database("postgres")
        .username(user)
        .password(&std::env::var(password).unwrap())
        .ssl_mode(PgSslMode::Disable);
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(opts)
        .await
        .unwrap();
    let role: String = sqlx::query_scalar("SELECT current_user::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(role, user);
    pool
}

fn actor(n: u128) -> Actor {
    Scoped {
        operation: OperationId::try_from(BASE + n).unwrap(),
        id: Principal::User(UserId::try_from(BASE + 3).unwrap()),
    }
}

fn event(a: Actor, n: u128, external: Option<&str>) -> Event {
    let observed = Timestamp::new(-1, 999_999_000).unwrap();
    let received = Timestamp::new(253_402_300_799, 999_999_000).unwrap();
    let original = Observation::new(
        SchemaVersion::V1,
        external,
        "fixture",
        observed,
        "synthetic",
        &[("note", "'quoted'"), ("key", "value")],
    )
    .unwrap();
    Event::new(
        Scoped {
            operation: a.operation,
            id: EventId::try_from(BASE + n).unwrap(),
        },
        Scoped {
            operation: a.operation,
            id: SourceId::try_from(BASE + 4).unwrap(),
        },
        a,
        received,
        original,
    )
    .unwrap()
}

async fn denied(pool: &PgPool, statement: &'static str) {
    let err = sqlx::query(statement).execute(pool).await.unwrap_err();
    assert_eq!(err.as_database_error().unwrap().code().unwrap(), "42501");
}

async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.events")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn migrate(migration: &PgPool) {
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0001_core.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    let absent: bool = sqlx::query_scalar("SELECT to_regnamespace('core') IS NULL")
        .fetch_one(migration)
        .await
        .unwrap();
    assert!(absent);
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0001_core.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    sqlx::raw_sql(include_str!("worker.sql"))
        .execute(migration)
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires a fresh, disposable cluster via just test-storage"]
async fn storage() {
    let migration = pool("muninn_migration", "MUNINN_MIGRATION").await;
    let runtime = pool("muninn_runtime", "MUNINN_RUNTIME").await;
    let worker = pool("muninn_worker", "MUNINN_WORKER").await;
    migrate(&migration).await;
    for role in [&runtime, &migration, &worker] {
        let restricted:bool=sqlx::query_scalar("SELECT NOT (rolsuper OR rolbypassrls OR rolcreaterole OR rolcreatedb) FROM pg_roles WHERE rolname=current_user")
            .fetch_one(role).await.unwrap();
        assert!(restricted);
    }
    denied(&worker, "SELECT * FROM core.events").await;
    denied(&worker, "SELECT payload FROM fixture.jobs").await;
    denied(&runtime, "SELECT id FROM fixture.jobs").await;
    denied(&runtime, "CREATE TABLE core.unwanted(id integer)").await;
    denied(&runtime, "UPDATE core.events SET summary='changed'").await;
    denied(&runtime, "DELETE FROM core.events").await;
    denied(
        &runtime,
        "INSERT INTO core.operations VALUES(gen_random_uuid(),'bad',gen_random_uuid(),now(),false)",
    )
    .await;
    let ids: Vec<i32> = sqlx::query_scalar("SELECT id FROM fixture.jobs")
        .fetch_all(&worker)
        .await
        .unwrap();
    assert_eq!(ids, vec![1]);
    let store = Store::new(runtime.clone());
    let a = actor(1);
    let b = actor(2);
    let t = Timestamp::new(0, 0).unwrap();
    let first = event(a, 10, Some("external"));
    let other = event(b, 11, Some("external"));
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&runtime)
        .await
        .unwrap();
    for record in [&first, &other] {
        let mut tx = store.begin(record.actor()).await.unwrap();
        let op = Operation::new(
            record.key().operation,
            "test",
            UserId::try_from(BASE + 3).unwrap(),
            t,
        )
        .unwrap();
        tx.insert_operation(&op).await.unwrap();
        tx.insert_event(record).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(count(&runtime).await, 0);
    }
    assert_eq!(count(&migration).await, 0);
    let mut tx = store.begin(a).await.unwrap();
    assert_eq!(tx.event(other.key()).await.err(), Some(Error::Denied));
    assert_eq!(tx.insert_event(&other).await, Err(Error::Denied));
    assert_eq!(
        tx.operation(a.operation).await.unwrap().unwrap().name(),
        "test"
    );
    let read = tx
        .by_source(first.source_identity().unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.key(), first.key());
    assert_eq!(read.digest(), first.digest());
    assert_eq!(read.received_at(), first.received_at());
    assert_eq!(read.original().occurred_at().unix_micros(), -1);
    assert_eq!(read.actor(), a);
    let second = event(a, 12, None);
    tx.insert_event(&second).await.unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(count(&runtime).await, 0);
    let mut tx = store.begin(a).await.unwrap();
    assert!(tx.event(second.key()).await.unwrap().is_none());
    tx.insert_event(&second).await.unwrap();
    drop(tx);
    assert_eq!(count(&runtime).await, 0);
    let reused: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&runtime)
        .await
        .unwrap();
    assert_eq!(pid, reused);
    let mut tx = store.begin(a).await.unwrap();
    tx.insert_event(&second).await.unwrap();
    let same = event(a, 13, Some("external"));
    assert_eq!(tx.insert_event(&same).await, Err(Error::AlreadyExists));
    assert!(tx.commit().await.is_err());
    let mut tx = store.begin(a).await.unwrap();
    tx.insert_event(&second).await.unwrap();
    let page = tx.timeline(None, 1).await.unwrap();
    assert_eq!(page[0].event, second.key());
    let next = tx.timeline(Some(page[0]), 1).await.unwrap();
    assert_eq!(next[0].event, first.key());
    assert!(tx.timeline(Some(next[0]), 1).await.unwrap().is_empty());
    assert!(tx.timeline(None, 201).await.is_err());
    tx.commit().await.unwrap();
    let mut tx = store.begin(b).await.unwrap();
    assert_eq!(tx.timeline(Some(page[0]), 1).await, Err(Error::Denied));
    assert_eq!(tx.timeline(None, 10).await.unwrap().len(), 1);
    tx.commit().await.unwrap();

    let mut raw = runtime.begin().await.unwrap();
    let scope = format!("{:032x}", a.operation.bits());
    sqlx::query("SELECT set_config('muninn.operation_id',$1,true)")
        .bind(&scope)
        .execute(&mut *raw)
        .await
        .unwrap();
    let visible: i64 = sqlx::query_scalar("SELECT count(*) FROM core.events")
        .fetch_one(&mut *raw)
        .await
        .unwrap();
    assert_eq!(visible, 2);
    let err=sqlx::query("INSERT INTO core.revisions(operation_id,stream_id,correction,event_id,version,actor_id,service,recorded_at,body)
        VALUES(core.scope(),gen_random_uuid(),false,$1::text::uuid,1,gen_random_uuid(),false,now(),'bad')")
        .bind(format!("{:032x}",other.key().id.bits())).execute(&mut *raw).await.unwrap_err();
    assert_eq!(err.as_database_error().unwrap().code().unwrap(), "23503");
    raw.rollback().await.unwrap();

    let id = Scoped {
        operation: a.operation,
        id: AnnotationId::try_from(BASE + 20).unwrap(),
    };
    let note =
        AnnotationRevision::first(id, first.key(), a, t, Annotation::new("initial").unwrap())
            .unwrap();
    let correction = CorrectionRevision::first(
        Scoped {
            operation: a.operation,
            id: CorrectionId::try_from(BASE + 20).unwrap(),
        },
        first.key(),
        a,
        t,
        Correction::new("typo", "replacement").unwrap(),
    )
    .unwrap();
    let mut tx = store.begin(a).await.unwrap();
    tx.append_annotation(&note).await.unwrap();
    tx.append_correction(&correction).await.unwrap();
    tx.commit().await.unwrap();
    // Both events exist locally, but an established stream cannot change parents.
    let moved =
        AnnotationRevision::first(id, second.key(), a, t, Annotation::new("other").unwrap())
            .unwrap()
            .revise(1, a, t, Annotation::new("moved").unwrap())
            .unwrap();
    let mut tx = store.begin(a).await.unwrap();
    assert_eq!(tx.append_annotation(&moved).await, Err(Error::Denied));
    tx.rollback().await.unwrap();
    let mut tx = store.begin(b).await.unwrap();
    assert_eq!(tx.annotation(id).await.err(), Some(Error::Denied));
    assert_eq!(tx.append_annotation(&note).await, Err(Error::Denied));
    tx.rollback().await.unwrap();
    let update = note
        .revise(1, a, t, Annotation::new("next").unwrap())
        .unwrap();
    let rival = Store::new(pool("muninn_runtime", "MUNINN_RUNTIME").await);
    let save = async |store: &Store| {
        let mut tx = store.begin(a).await.unwrap();
        tx.append_annotation(&update).await?;
        tx.commit().await
    };
    let (one, two) = tokio::join!(save(&store), save(&rival));
    let conflict = Err(Error::Domain(DomainError::VersionConflict {
        expected: 1,
        actual: 2,
    }));
    assert!((one.is_ok() && two == conflict) || (two.is_ok() && one == conflict));
    let mut tx = store.begin(a).await.unwrap();
    assert_eq!(
        tx.annotation(id).await.unwrap().unwrap().content().body(),
        "next"
    );
    assert_eq!(
        tx.correction(correction.key())
            .await
            .unwrap()
            .unwrap()
            .content()
            .reason(),
        "typo"
    );
    assert_eq!(
        tx.event(first.key()).await.unwrap().unwrap().digest(),
        first.digest()
    );
    tx.commit().await.unwrap();

    // Only the disposable setup identity can inject a corrupt record and bulk fixture.
    let admin = pool("postgres", "POSTGRES_PASSWORD").await;
    let mut raw = runtime.begin().await.unwrap();
    sqlx::query("SELECT set_config('muninn.operation_id',$1,true)")
        .bind(&scope)
        .execute(&mut *raw)
        .await
        .unwrap();
    let err = sqlx::query("INSERT INTO core.events
        SELECT operation_id, gen_random_uuid(), source_id, NULL, 1, kind, occurred_at,
               received_at, summary, ARRAY['key'], ARRAY[repeat('x',4097)], digest, actor_id, service
        FROM core.events WHERE operation_id=core.scope() AND external_id IS NULL")
        .execute(&mut *raw).await.unwrap_err();
    assert_eq!(err.as_database_error().unwrap().code().unwrap(), "23514");
    raw.rollback().await.unwrap();

    // Duplicate only the observation without a source identity. Preserve its digest.
    sqlx::query(
        "INSERT INTO core.events
        SELECT operation_id, ('01948db0-0000-7000-8001-' || lpad(to_hex(i),12,'0'))::uuid,
               source_id, NULL, 1, kind, occurred_at, received_at, summary, keys, vals,
               digest, actor_id, service
        FROM core.events CROSS JOIN generate_series(1,4096) i
        WHERE operation_id=$1::text::uuid AND external_id IS NULL",
    )
    .bind(&scope)
    .execute(&admin)
    .await
    .unwrap();
    let mut tx = store.begin(a).await.unwrap();
    let page = tx.timeline(None, 20).await.unwrap();
    assert_eq!(page.len(), 20);
    assert_eq!(
        tx.event(page[0].event).await.unwrap().unwrap().digest(),
        second.digest()
    );
    tx.rollback().await.unwrap();
    sqlx::query("ANALYZE core.events")
        .execute(&admin)
        .await
        .unwrap();
    let mut raw = runtime.begin().await.unwrap();
    sqlx::query("SELECT set_config('muninn.operation_id',$1,true)")
        .bind(&scope)
        .execute(&mut *raw)
        .await
        .unwrap();
    let plan: Vec<String> = sqlx::query_scalar(concat!(
        "EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF, SUMMARY OFF) ",
        include_str!("../../crates/storage-postgres/src/timeline.sql")
    ))
    .bind(&scope)
    .bind(None::<i64>)
    .bind(None::<String>)
    .bind(20i64)
    .fetch_all(&mut *raw)
    .await
    .unwrap();
    println!("{}", plan.join("\n"));
    assert!(plan.iter().any(|line| line.contains("events_timeline")));
    raw.rollback().await.unwrap();

    sqlx::query("UPDATE core.events SET summary='corrupt' WHERE operation_id=$1::text::uuid AND external_id IS NOT NULL")
        .bind(&scope)
        .execute(&admin)
        .await
        .unwrap();
    let mut tx = store.begin(a).await.unwrap();
    assert_eq!(tx.event(first.key()).await.err(), Some(Error::Unavailable));
    tx.rollback().await.unwrap();
}
