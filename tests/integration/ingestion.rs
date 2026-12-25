include!("server.rs");

async fn counts(db: &PgPool) -> (i64, i64, i64, i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM core.events),(SELECT count(*) FROM core.changes),
        (SELECT count(*) FROM core.jobs),(SELECT count(*) FROM core.retries),
        (SELECT count(*) FROM core.audit WHERE action='batch'),(SELECT coalesce(max(checkpoint),0) FROM core.counters)")
        .fetch_one(db).await.unwrap()
}
impl Api {
    async fn send(&self, path: &str, auth: &str, keys: &[&str], body: String) -> (u16, Value) {
        let mut req = Request::post(format!("/api/v1/{path}/events:batch"))
            .header("authorization", format!("Bearer {auth}"))
            .header("content-type", "application/json");
        for key in keys {
            req = req.header("idempotency-key", *key)
        }
        let response = self
            .0
            .clone()
            .oneshot(req.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let status = response.status().as_u16();
        let json =
            serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
        (status, json)
    }
}
#[tokio::test]
#[ignore = "via just test-ingestion"]
async fn ingestion() {
    let migration = pool("muninn_migration").await;
    let runtime = pool("muninn_runtime").await;
    let db = pool("postgres").await;
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(concat!(
        include_str!("../../migrations/0001_core.sql"),
        include_str!("../../migrations/0002_identity.sql"),
        include_str!("../../migrations/0003_ingestion.sql")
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
    let first = app.create(&a).await;
    let second = app.create(&a).await;
    let sample = json!({"event_type":"observation","occurred_at":"2026-12-24T12:00:00.123456Z","summary":"synthetic","attributes":{"note":"δοκιμή"}});
    let mut named = sample.clone();
    named["source_event_id"] = json!("external");
    let body = json!({"schema_version":1,"events":[named,named,sample,sample]});
    let post = async |key: &str, body: &Value| app.send(&first, &a, &[key], body.to_string()).await;
    assert_eq!(
        app.send(&first, &admin, &["k"], body.to_string()).await.0,
        403
    );
    for keys in [&[][..], &["one", "two"], &["with space"]] {
        assert_eq!(app.send(&first, &a, keys, body.to_string()).await.0, 400);
    }
    for date in [
        "2026-12-24T12:00:00.0000001Z",
        "2016-12-31T23:59:60Z",
        "bad",
    ] {
        let mut bad = body.clone();
        bad["events"][0]["occurred_at"] = json!(date);
        assert_eq!(post("k", &bad).await.0, 400);
    }
    let repeated = body
        .to_string()
        .replace("\"note\":", "\"note\":\"duplicate\",\"note\":");
    assert_eq!(app.send(&first, &a, &["k"], repeated).await.0, 400);
    assert_eq!(
        post("k", &json!({"schema_version":1,"events":vec![&sample;201]}))
            .await
            .0,
        400
    );
    assert_eq!(
        app.send(&first, &a, &["k"], " ".repeat(1048577)).await.0,
        413
    );
    assert_eq!(counts(&db).await, (0, 0, 0, 0, 0, 0));

    // Raise PostgreSQL disk_full at the final write after the event and audit inserts.
    sqlx::raw_sql("CREATE SEQUENCE core.witness; CREATE FUNCTION core.simulate_full() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF EXISTS(SELECT FROM core.audit WHERE action='batch' AND operation_id=NEW.operation_id)
                AND (SELECT count(*) FROM core.jobs WHERE operation_id=NEW.operation_id)=3 THEN
                PERFORM nextval('core.witness');
            END IF;
            RAISE EXCEPTION USING ERRCODE='53100'; END $$;
        GRANT USAGE ON core.witness TO muninn_runtime; CREATE TRIGGER full_disk BEFORE INSERT ON core.retries FOR EACH ROW EXECUTE FUNCTION core.simulate_full();")
        .execute(&db).await.unwrap();
    assert_eq!(post("k", &body).await.0, 503);
    assert_eq!(counts(&db).await, (0, 0, 0, 0, 0, 0));
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT is_called FROM core.witness")
            .fetch_one(&db)
            .await
            .unwrap()
    );
    sqlx::query("DROP TRIGGER full_disk ON core.retries")
        .execute(&db)
        .await
        .unwrap();
    let ((x, one), (y, two)) = tokio::join!(post("k", &body), post("k", &body));
    assert!(matches!((x, y), (200, 201) | (201, 200)), "{x} {y}");
    assert_eq!(one["items"], two["items"]);
    assert_ne!(one["request_id"], two["request_id"]);
    let rows = &one["items"];
    assert_eq!(rows[0]["event_id"], rows[1]["event_id"]);
    assert_eq!(rows[1]["duplicate"], true);
    assert_ne!(rows[2]["event_id"], rows[3]["event_id"]);
    assert_eq!(counts(&db).await, (3, 3, 3, 1, 1, 3));
    let ids: Vec<i64> = sqlx::query_scalar("SELECT checkpoint FROM core.jobs ORDER BY checkpoint")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(ids, vec![1, 2, 3]);
    let mut scoped = runtime.begin().await.unwrap();
    sqlx::query("SELECT set_config('muninn.operation_id',$1,true)")
        .bind(first.strip_prefix("operations/").unwrap())
        .execute(&mut *scoped)
        .await
        .unwrap();
    let err=sqlx::query("INSERT INTO core.events SELECT operation_id,gen_random_uuid(),source_id,NULL,1,kind,occurred_at,
        received_at,summary,keys,vals,digest,gen_random_uuid(),service FROM core.events WHERE operation_id=core.scope() LIMIT 1")
        .execute(&mut *scoped).await.unwrap_err();
    assert_eq!(err.as_database_error().unwrap().code().unwrap(), "23503");
    scoped.rollback().await.unwrap();
    let mut changed = body.clone();
    changed["events"][0]["summary"] = json!("different");
    assert_eq!(post("k", &changed).await.0, 409);
    assert_eq!(post("new", &changed).await.0, 409);
    assert_eq!(counts(&db).await, (3, 3, 3, 1, 1, 3));
    let only = json!({"schema_version":1,"events":[named]});
    let (code, reused) = post("other", &only).await;
    assert_eq!(code, 200);
    assert_eq!(reused["items"][0]["event_id"], rows[0]["event_id"]);
    assert_eq!(reused["items"][0]["duplicate"], true);
    let (code, mixed) = post("mixed", &body).await;
    assert_eq!(code, 201);
    assert_eq!(mixed["items"][0]["duplicate"], true);
    assert_eq!(counts(&db).await, (5, 5, 5, 3, 3, 5));
    sqlx::query("UPDATE core.counters SET pending=100000")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(post("k", &body).await.0, 200);
    assert_eq!(post("busy", &body).await.0, 429);
    assert_eq!(counts(&db).await, (5, 5, 5, 3, 3, 5));
    sqlx::query("UPDATE core.counters SET pending=5")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE core.retries SET expires=now() WHERE request_key='k'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(post("k", &body).await.0, 201);
    let tokens = format!("{first}/tokens");
    let mint = async || {
        app.call(
            "POST",
            &tokens,
            &a,
            json!({"capability":"ingest","days":1}),
            200,
        )
        .await
    };
    let client = mint().await;
    let independent = mint().await;
    let key = client["secret"].as_str().unwrap();
    let service = async |auth: &str| app.send(&first, auth, &["k"], only.to_string()).await;
    assert_eq!(
        app.send(&second, key, &["k"], only.to_string()).await.0,
        401
    );
    let (code, submitted) = service(key).await;
    assert_eq!(code, 201);
    let (code, unrelated) = service(independent["secret"].as_str().unwrap()).await;
    assert_eq!(code, 201);
    assert_ne!(submitted["items"], unrelated["items"]);
    let path = format!("{tokens}/{}", client["id"].as_str().unwrap());
    app.call("POST", &format!("{path}/rotate"), &admin, Value::Null, 403)
        .await;
    let rotated = app
        .call("POST", &format!("{path}/rotate"), &a, Value::Null, 200)
        .await;
    assert_eq!(service(key).await.0, 401);
    let replacement = rotated["secret"].as_str().unwrap();
    let (code, retry) = service(replacement).await;
    assert_eq!(code, 200);
    assert_eq!(retry["items"], submitted["items"]);
    app.call("DELETE", &path, &a, Value::Null, 200).await;
    assert_eq!(service(replacement).await.0, 401);
    let invisible: i64 = sqlx::query_scalar("SELECT count(*) FROM core.changes")
        .fetch_one(&runtime)
        .await
        .unwrap();
    assert_eq!(invisible, 0);
    assert_eq!(muninn_server::ingestion_metrics()[0], 9);
    let left = json!({"schema_version":1,"events":[sample]});
    let mut right = left.clone();
    right["events"][0]["summary"] = json!("concurrent change");
    let ((x, _), (y, _)) = tokio::join!(post("race", &left), post("race", &right));
    assert!(matches!((x, y), (201, 409) | (409, 201)));
    assert_eq!(counts(&db).await.0, 10);
    let full = json!({"schema_version":1,"events":vec![&sample;200]});
    assert_eq!(post("full", &full).await.0, 201);
    let total = counts(&db).await;
    assert_eq!((total.0, total.1, total.2, total.5), (210, 210, 210, 210));
    let mut conflict = body.clone();
    conflict["events"][0]["source_event_id"] = json!("new");
    conflict["events"][1]["source_event_id"] = json!("new");
    conflict["events"][1]["summary"] = json!("conflict");
    assert_eq!(post("repeat-conflict", &conflict).await.0, 409);
    assert_eq!(counts(&db).await, total);
}
