include!("server.rs");
use futures_util::{StreamExt, stream::BoxStream};
use std::time::{Duration, Instant};
type Events = BoxStream<'static, std::result::Result<axum::body::Bytes, axum::Error>>;

impl Api {
    async fn subscribe(&self, op: &str, user: &str, after: &str, status: u16) -> Events {
        let req = Request::get(format!("/api/v1/{op}/changes"))
            .header("authorization", format!("Bearer {user}"))
            .header("last-event-id", after)
            .body(Body::empty())
            .unwrap();
        let res = self.0.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status().as_u16(), status);
        if status == 200 {
            assert_eq!(res.headers()["content-type"], "text/event-stream")
        }
        res.into_body().into_data_stream().boxed()
    }
    async fn submit(&self, op: &str, user: &str, key: &str, events: Vec<Value>) {
        let req = Request::post(format!("/api/v1/{op}/events:batch"))
            .header("authorization", format!("Bearer {user}"))
            .header("idempotency-key", key)
            .header("content-type", "application/json")
            .body(Body::from(
                json!({"schema_version":1,"events":events}).to_string(),
            ))
            .unwrap();
        assert_eq!(self.0.clone().oneshot(req).await.unwrap().status(), 201);
    }
}
async fn next(stream: &mut Events) -> String {
    let bytes = tokio::time::timeout(Duration::from_secs(3), stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}
#[tokio::test]
#[ignore = "via just test-queries"]
async fn queries() {
    let migration = pool("muninn_migration").await;
    let runtime = pool("muninn_runtime").await;
    let db = pool("postgres").await;
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(concat!(
        include_str!("../../migrations/0001_core.sql"),
        include_str!("../../migrations/0002_identity.sql"),
        include_str!("../../migrations/0003_ingestion.sql"),
        include_str!("../../migrations/0004_workers.sql"),
        include_str!("../../migrations/0005_queries.sql")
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
    let (bob, b) = app.enroll(&admin, "bob").await;
    let first = app.create(&a).await;
    let second = app.create(&b).await;
    let timeline = format!("{first}/events");
    let views = format!("{first}/views");
    let op = first.strip_prefix("operations/").unwrap();
    let zero = format!("{op}:0");
    let none = Value::Null;
    let get = async |path: &str| app.call("GET", path, &a, Value::Null, 200).await;
    let empty = get(&timeline).await;
    assert_eq!(empty["watermark"], zero);
    assert_eq!(empty["items"], json!([]));
    app.call("GET", &timeline, &b, none.clone(), 403).await;
    app.call("GET", &views, &b, none.clone(), 403).await;
    drop(app.subscribe(&first, &b, &zero, 403).await);
    drop(app.subscribe(&second, &b, &zero, 400).await);
    let sample = json!({"event_type":"test","occurred_at":"2026-12-25T00:00:00Z","summary":"private","attributes":{"k":"v"}});
    let (snapshot, ()) = tokio::join!(
        get(&timeline),
        app.submit(&first, &a, "init", vec![sample.clone(), sample.clone()])
    );
    let seen = snapshot["items"].as_array().unwrap().len();
    assert!(matches!(seen, 0 | 2));
    assert_eq!(snapshot["watermark"], format!("{op}:{seen}"));
    let page = get(&format!("{timeline}?limit=1")).await;
    let cursor = page["next_cursor"].as_str().unwrap();
    let id = page["items"][0]["id"].as_str().unwrap();
    let next_page = get(&format!("{timeline}?limit=1&cursor={cursor}")).await;
    assert!(next_page["items"][0]["id"].as_str().unwrap() < id);
    assert_eq!(next_page["next_cursor"], none);
    let detail = get(&format!("{timeline}/{id}")).await;
    assert_eq!(detail["attributes"]["k"], "v");
    assert_eq!(detail["digest"].as_str().unwrap().len(), 64);
    app.call("GET", &format!("{timeline}/{id}"), &b, none.clone(), 403)
        .await;
    app.call(
        "GET",
        &format!("{second}/events/{id}"),
        &b,
        none.clone(),
        403,
    )
    .await;
    app.call(
        "GET",
        &format!("{second}/events?cursor={cursor}"),
        &b,
        none.clone(),
        400,
    )
    .await;
    for suffix in [
        "cursor=invalid",
        "limit=101",
        "limit=0",
        "unknown=raw",
        &format!("cursor={cursor}&event_type=test"),
        &format!("cursor={cursor}&oldest_first=true"),
    ] {
        app.call(
            "GET",
            &format!("{timeline}?{suffix}"),
            &a,
            none.clone(),
            400,
        )
        .await;
    }
    let mut stream = app.subscribe(&first, &a, &zero, 200).await;
    let change = next(&mut stream).await;
    assert!(change.contains(&format!("id: {op}:1")));
    assert!(!change.contains("private"));
    drop(stream);
    let mut resumed = app.subscribe(&first, &a, &format!("{op}:1"), 200).await;
    assert!(next(&mut resumed).await.contains(&format!("id: {op}:2")));
    let mut late = sample.clone();
    late["occurred_at"] = json!("2020-01-01T00:00:00Z");
    late["event_type"] = json!("late");
    let started = Instant::now();
    let (notification, ()) = tokio::join!(
        next(&mut resumed),
        app.submit(&first, &a, "late", vec![late])
    );
    println!(
        "Late submission through SSE delivery {:?}",
        started.elapsed()
    );
    assert!(notification.contains(&format!("id: {op}:3")));
    let oldest = get(&format!("{timeline}?oldest_first=true&limit=1")).await;
    assert_eq!(oldest["items"][0]["event_type"], "late");
    let source = detail["source_id"].as_str().unwrap();
    let filtered = get(&format!(
        "{timeline}?source_id={source}&event_type=test&from=2026-01-01T00:00:00Z"
    ))
    .await;
    assert_eq!(filtered["items"].as_array().unwrap().len(), 2);
    let saved = app
        .call(
            "POST",
            &views,
            &a,
            json!({"name":"mine","filters":{"event_type":"test"}}),
            200,
        )
        .await;
    let target = format!("{views}/{}", saved["id"].as_str().unwrap());
    let member = format!("{first}/members/{bob}");
    app.call("PUT", &member, &a, json!({"role":"viewer"}), 200)
        .await;
    assert_eq!(
        app.call("GET", &views, &b, none.clone(), 200).await,
        json!([])
    );
    let edit = json!({"name":"modified","filters":{"event_type":"late"},"expected_version":1});
    assert!(
        app.call("PATCH", &target, &b, edit.clone(), 409)
            .await
            .get("current_version")
            .is_none()
    );
    app.call("DELETE", &target, &b, json!({"expected_version":1}), 409)
        .await;
    assert_eq!(
        app.call("PATCH", &target, &a, edit.clone(), 200).await["version"],
        2
    );
    assert_eq!(
        app.call("PATCH", &target, &a, edit, 409).await["current_version"],
        2
    );
    assert_eq!(get(&views).await[0]["name"], "modified");
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.saved_views")
            .fetch_one(&runtime)
            .await
            .unwrap(),
        0
    );

    let mut foreign = runtime.begin().await.unwrap();
    sqlx::query(
        "SELECT set_config('muninn.operation_id',$1,true),set_config('muninn.user_id',$2,true)",
    )
    .bind(op)
    .bind(&bob)
    .execute(&mut *foreign)
    .await
    .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.saved_views")
            .fetch_one(&mut *foreign)
            .await
            .unwrap(),
        0
    );
    foreign.rollback().await.unwrap();
    app.call("DELETE", &target, &a, json!({"expected_version":2}), 200)
        .await;
    assert_eq!(get(&views).await, json!([]));
    assert_eq!(get(&timeline).await["watermark"], format!("{op}:3"));
    let token = app
        .call(
            "POST",
            &format!("{first}/tokens"),
            &a,
            json!({"capability":"read","days":1}),
            200,
        )
        .await;
    let reader = token["secret"].as_str().unwrap();
    app.call("GET", &timeline, reader, Value::Null, 200).await;
    app.call("GET", &format!("{timeline}/{id}"), reader, Value::Null, 200)
        .await;
    app.call(
        "POST",
        &views,
        reader,
        json!({"name":"bad","filters":{}}),
        403,
    )
    .await;
    let mut read_stream = app.subscribe(&first, reader, &zero, 200).await;
    assert!(next(&mut read_stream).await.contains("event: change"));
    app.call(
        "DELETE",
        &format!("{first}/tokens/{}", token["id"].as_str().unwrap()),
        &a,
        Value::Null,
        200,
    )
    .await;
    assert!(next(&mut read_stream).await.contains("event: revoked"));
    drop(read_stream);
    let mut blocked = app.subscribe(&first, &b, &zero, 200).await;
    let mut idle = app.subscribe(&first, &b, &format!("{op}:3"), 200).await;
    let revoke = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        app.call("DELETE", &member, &a, Value::Null, 200).await;
    };
    let (notice, ()) = tokio::join!(next(&mut idle), revoke);
    assert!(notice.contains("event: revoked"));
    assert!(next(&mut blocked).await.contains("event: revoked"));

    // Synthetic non-event mutation on the same durable change log.
    let mut writer = db.begin().await.unwrap();
    sqlx::query("WITH head AS (UPDATE core.counters SET checkpoint=checkpoint+1 WHERE operation_id=$1::text::uuid
        RETURNING operation_id,checkpoint) INSERT INTO core.changes(operation_id,checkpoint,kind,resource,revision)
        SELECT operation_id,checkpoint,'correction',gen_random_uuid(),2 FROM head").bind(op).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    assert!(next(&mut resumed).await.contains("correction"));
    sqlx::query("UPDATE core.changes SET recorded_at=now()-interval '8 days' WHERE checkpoint=1")
        .execute(&db)
        .await
        .unwrap();
    for cursor in [&zero, &format!("{op}:100")] {
        let mut stale = app.subscribe(&first, &a, cursor, 200).await;
        assert!(next(&mut stale).await.contains("event: resync"));
    }
    sqlx::query("DELETE FROM core.changes WHERE checkpoint=4")
        .execute(&db)
        .await
        .unwrap();
    let mut gap = app.subscribe(&first, &a, &format!("{op}:3"), 200).await;
    assert!(next(&mut gap).await.contains("event: resync"));
    for i in 0..5 {
        app.submit(&first, &a, &format!("load{i}"), vec![sample.clone(); 200])
            .await;
    }
    let mut slow = app.subscribe(&first, &a, &format!("{op}:2"), 200).await;
    assert!(next(&mut slow).await.contains("event: resync"));
    let mut times = vec![];
    for _ in 0..20 {
        let start = Instant::now();
        let page = get(&format!("{timeline}?limit=100")).await;
        times.push(start.elapsed().as_micros());
        assert_eq!(page["items"].as_array().unwrap().len(), 100);
        assert_eq!(page["watermark"], format!("{op}:1004"));
    }
    times.sort();
    println!("100-row page microseconds {times:?}");
    drop((gap, slow, resumed, blocked, idle));
    tokio::task::yield_now().await;
    let mut streams = vec![];
    for _ in 0..128 {
        streams.push(app.subscribe(&first, &a, &zero, 200).await);
    }
    drop(app.subscribe(&first, &a, &zero, 429).await);
    drop(streams);
    tokio::task::yield_now().await;
    drop(app.subscribe(&first, &a, &zero, 200).await);
}
