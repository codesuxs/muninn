include!("server.rs");
use muninn_event_processing::Worker;
async fn state(db: &PgPool) -> (i64, i32, i64) {
    sqlx::query_as(
        "SELECT projected,pending,(SELECT count(*) FROM core.projected_changes) FROM core.counters",
    )
    .fetch_one(db)
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "via just test-workers"]
async fn workers() {
    let migration = pool("muninn_migration").await;
    let runtime = pool("muninn_runtime").await;
    let db = pool("postgres").await;
    let worker = pool("muninn_worker").await;
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(concat!(
        include_str!("../../migrations/0001_core.sql"),
        include_str!("../../migrations/0002_identity.sql"),
        include_str!("../../migrations/0003_ingestion.sql"),
        include_str!("../../migrations/0004_workers.sql")
    ))
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    offline(migration, &["bootstrap".into(), "root".into()], PASS.into())
        .await
        .unwrap();
    let app = Api(api(runtime.clone()));
    let admin = app.login("root").await;
    let (_, a) = app.enroll(&admin, "alice").await;
    let op = app.create(&a).await;
    let (_, b) = app.enroll(&admin, "bob").await;
    let second = app.create(&b).await;
    let jobs = format!("{op}/jobs");
    let replay = format!("{jobs}/replay");
    let body = json!({"checkpoint":1});
    app.call("GET", &jobs, &admin, Value::Null, 403).await;
    app.call("POST", &replay, &admin, body.clone(), 403).await;
    assert_eq!(
        app.call("GET", &jobs, &a, Value::Null, 200).await["checkpoint"],
        0
    );
    let url = format!(
        "postgres://muninn_worker:{}@127.0.0.1:{}/postgres?sslmode=disable",
        std::env::var("MUNINN_WORKER").unwrap(),
        std::env::var("MUNINN_TEST_PORT").unwrap()
    );
    let runner = Worker::connect(&url).await.unwrap();
    assert!(runner.claim().await.unwrap().is_none());
    let event =
        json!({"event_type":"record","summary":"synthetic","occurred_at":"2026-12-25T12:00:00Z"});
    let req = Request::post(format!("/api/v1/{op}/events:batch"))
        .header("authorization", format!("Bearer {a}"))
        .header("content-type", "application/json")
        .header("idempotency-key", "batch")
        .body(Body::from(
            json!({"schema_version":1,"events":[event,event,event]}).to_string(),
        ))
        .unwrap();
    assert_eq!(app.0.clone().oneshot(req).await.unwrap().status(), 201);
    assert!(
        sqlx::query("SELECT core.discover()")
            .execute(&runtime)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("SELECT summary FROM core.events")
            .execute(&worker)
            .await
            .is_err()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.jobs")
            .fetch_one(&worker)
            .await
            .unwrap(),
        0
    );
    let mut scoped = worker.begin().await.unwrap();
    sqlx::query("SELECT set_config('muninn.operation_id',$1,true)")
        .bind(second.strip_prefix("operations/").unwrap())
        .execute(&mut *scoped)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.jobs")
            .fetch_one(&mut *scoped)
            .await
            .unwrap(),
        0
    );
    scoped.rollback().await.unwrap();
    let first = runner.claim().await.unwrap().unwrap();
    assert_eq!(first.checkpoint, 1);
    assert!(runner.renew(first).await.unwrap());
    let (two, three) = tokio::join!(runner.claim(), runner.claim());
    let two = two.unwrap().unwrap();
    let three = three.unwrap().unwrap();
    assert_ne!(two.checkpoint, three.checkpoint);
    assert!(runner.claim().await.unwrap().is_none());
    assert!(runner.complete(three).await.unwrap());
    assert!(!runner.complete(three).await.unwrap());
    assert!(runner.complete(two).await.unwrap());
    assert_eq!(state(&db).await, (0, 1, 2));
    let expire = async || {
        sqlx::query(
            "UPDATE core.jobs SET lease_until=now()-interval '1 second' WHERE checkpoint=1",
        )
        .execute(&db)
        .await
        .unwrap();
    };
    let ready = async || {
        sqlx::query("UPDATE core.jobs SET available_at=now() WHERE checkpoint=1")
            .execute(&db)
            .await
            .unwrap();
    };
    expire().await;
    assert!(!runner.renew(first).await.unwrap());
    assert!(!runner.complete(first).await.unwrap());
    assert!(runner.claim().await.unwrap().is_none());
    assert!(runner.claim().await.unwrap().is_none());
    ready().await;
    let replacement = runner.claim().await.unwrap().unwrap();
    assert!(!runner.fail(first).await.unwrap());
    assert!(runner.fail(replacement).await.unwrap());
    ready().await;
    let last = runner.claim().await.unwrap().unwrap();
    expire().await;
    assert!(runner.claim().await.unwrap().is_none());
    assert!(!runner.complete(last).await.unwrap());
    assert_eq!(state(&db).await, (0, 1, 2));
    app.call("GET", &jobs, &b, Value::Null, 403).await;
    app.call("POST", &replay, &b, body.clone(), 403).await;
    assert_eq!(
        app.call("GET", &format!("{second}/jobs"), &b, Value::Null, 200)
            .await["dead"],
        json!([])
    );
    let status = app.call("GET", &jobs, &a, Value::Null, 200).await;
    assert_eq!(status["dead"], json!([1]));
    app.call("POST", &format!("{op}/archive"), &a, Value::Null, 200)
        .await;
    app.call("POST", &replay, &a, body.clone(), 403).await;
    app.call("POST", &format!("{op}/reopen"), &a, Value::Null, 200)
        .await;
    let retry = async || {
        let req = Request::post(format!("/api/v1/{replay}"))
            .header("authorization", format!("Bearer {a}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        app.0.clone().oneshot(req).await.unwrap().status().as_u16()
    };
    let statuses = tokio::join!(retry(), retry());
    assert!(matches!(statuses, (200, 409) | (409, 200)));
    let final_lease = runner.claim().await.unwrap().unwrap();
    assert!(runner.complete(final_lease).await.unwrap());
    assert_eq!(state(&db).await, (3, 0, 3));
    assert!(runner.claim().await.unwrap().is_none());
    let outcomes: Vec<String> = sqlx::query_scalar(
        "SELECT outcome FROM core.attempts WHERE checkpoint=1 ORDER BY cycle,attempt",
    )
    .fetch_all(&db)
    .await
    .unwrap();
    assert_eq!(outcomes, ["expired", "failed", "expired", "done"]);
}
