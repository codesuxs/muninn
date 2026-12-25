include!("server.rs");
use futures_util::StreamExt;
use uuid::Uuid;

#[tokio::test]
#[ignore = "via just test-revisions"]
async fn revisions() {
    let migration = pool("muninn_migration").await;
    let runtime = pool("muninn_runtime").await;
    let db = pool("postgres").await;
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(concat!(
        include_str!("../../migrations/0001_core.sql"),
        include_str!("../../migrations/0002_identity.sql"),
        include_str!("../../migrations/0003_ingestion.sql"),
        include_str!("../../migrations/0004_workers.sql"),
        include_str!("../../migrations/0005_queries.sql"),
        include_str!("../../migrations/0006_revision_index.sql")
    ))
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    offline(migration, &["bootstrap".into(), "root".into()], PASS.into())
        .await
        .unwrap();
    let app = Api(api(runtime));
    let admin = app.login("root").await;
    let (_, manager) = app.enroll(&admin, "manager").await;
    let (author, writer) = app.enroll(&admin, "writer").await;
    let first = app.create(&manager).await;
    let other = app.create(&writer).await;
    let member = format!("{first}/members/{author}");
    app.call("PUT", &member, &manager, json!({"role":"contributor"}), 200)
        .await;
    let sample =
        json!({"event_type":"note","summary":"observed","occurred_at":"2026-12-25T00:00:00Z"});
    let req = Request::post(format!("/api/v1/{first}/events:batch"))
        .header("authorization", format!("Bearer {writer}"))
        .header("idempotency-key", "init")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"schema_version":1,"events":[sample,sample]}).to_string(),
        ))
        .unwrap();
    let res = app.0.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), 201);
    let events: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), 8192).await.unwrap()).unwrap();
    let event = events["items"][0]["event_id"].as_str().unwrap();
    let different = events["items"][1]["event_id"].as_str().unwrap();
    let path = format!("{first}/events/{event}");
    let get = async |url: &str| app.call("GET", url, &writer, Value::Null, 200).await;
    let original = get(&path).await;
    let initial = get(&format!("{first}/events")).await;
    let counter = async || {
        sqlx::query_as::<_,(i64,i64,i64,i64,i64)>("SELECT checkpoint,(SELECT count(*) FROM core.revisions),
        (SELECT count(*) FROM core.jobs),(SELECT count(*) FROM core.changes),
        (SELECT count(*) FROM core.audit WHERE action IN ('annotation','correction')) FROM core.counters")
        .fetch_one(&db).await.unwrap()
    };
    let mut checkpoint = 2;
    for kind in ["annotations", "corrections"] {
        let correction = kind == "corrections";
        let id = Uuid::now_v7();
        let list = format!("{path}/{kind}");
        let stream = format!("{first}/{kind}/{id}");
        let history = format!("{stream}/history");
        let create = if correction {
            json!({"id":id,"reason":"time note","content":"first"})
        } else {
            json!({"id":id,"body":"first"})
        };
        let edit = |v, text: &str| {
            if correction {
                json!({"expected_version":v,"reason":"revised","content":text})
            } else {
                json!({"expected_version":v,"body":text})
            }
        };
        let new = app.call("POST", &list, &writer, create.clone(), 200).await;
        checkpoint += 1;
        let mut changed = create.clone();
        changed[if correction { "content" } else { "body" }] = json!("different");
        app.call("POST", &list, &writer, changed, 409).await;
        app.call("PUT", &member, &manager, json!({"role":"viewer"}), 200)
            .await;
        assert_eq!(get(&first).await["role"], "viewer");
        assert_eq!(get("operations").await[0]["role"], "viewer");
        app.call("PATCH", &stream, &writer, edit(1, "no grant"), 403)
            .await;
        app.call("PUT", &member, &manager, json!({"role":"contributor"}), 200)
            .await;
        assert_eq!(new["version"], 1);
        assert_eq!(new["author"], author);
        app.call(
            "POST",
            &format!("{first}/events/{different}/{kind}"),
            &writer,
            create.clone(),
            409,
        )
        .await;
        app.call("POST", &list, &manager, create.clone(), 403).await;
        app.call(
            "POST",
            &format!("{other}/events/{event}/{kind}"),
            &writer,
            create.clone(),
            403,
        )
        .await;
        for url in [&stream, &history, &list] {
            app.call("GET", url, &admin, Value::Null, 403).await;
        }
        app.call(
            "GET",
            &format!("{other}/{kind}/{id}"),
            &writer,
            Value::Null,
            403,
        )
        .await;
        let patch = async |text: &str| {
            let req = Request::patch(format!("/api/v1/{stream}"))
                .header("authorization", format!("Bearer {writer}"))
                .header("content-type", "application/json")
                .body(Body::from(edit(1, text).to_string()))
                .unwrap();
            app.0.clone().oneshot(req).await.unwrap().status().as_u16()
        };
        let (one, two) = tokio::join!(patch("left"), patch("right"));
        assert!(matches!((one, two), (200, 409) | (409, 200)), "{one},{two}");
        checkpoint += 1;
        let latest = get(&stream).await;
        assert_eq!(latest["version"], 2);
        assert_eq!(latest["body"], if one == 200 { "left" } else { "right" });
        assert_eq!(get(&list).await[0], latest);
        assert_eq!(get(&history).await, json!([new, latest]));
        assert_eq!(get(&format!("{history}?after=1")).await, json!([latest]));
        assert_eq!(
            app.call("POST", &list, &writer, create.clone(), 200).await,
            new
        );
        assert_eq!(
            app.call("PATCH", &stream, &writer, edit(1, "stale"), 409)
                .await["current_version"],
            2
        );
        assert!(
            app.call("PATCH", &stream, &manager, edit(1, "stale"), 403)
                .await
                .get("current_version")
                .is_none()
        );
        app.call(
            "POST",
            &format!("{first}/archive"),
            &manager,
            Value::Null,
            200,
        )
        .await;
        app.call("PATCH", &stream, &writer, edit(2, "archived"), 403)
            .await;
        app.call(
            "POST",
            &format!("{first}/reopen"),
            &manager,
            Value::Null,
            200,
        )
        .await;
        let pending: i32 =
            sqlx::query_scalar("SELECT pending FROM core.counters WHERE checkpoint>0")
                .fetch_one(&db)
                .await
                .unwrap();
        sqlx::query("UPDATE core.counters SET pending=100000 WHERE checkpoint>0")
            .execute(&db)
            .await
            .unwrap();
        app.call("PATCH", &stream, &writer, edit(2, "busy"), 429)
            .await;
        sqlx::query("UPDATE core.counters SET pending=$1 WHERE checkpoint>0")
            .bind(pending)
            .execute(&db)
            .await
            .unwrap();
        let before = counter().await;
        sqlx::raw_sql("CREATE OR REPLACE FUNCTION core.fail_revision() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN RAISE EXCEPTION USING ERRCODE='53100'; END $$;
            CREATE TRIGGER fail_revision BEFORE INSERT ON core.jobs FOR EACH ROW EXECUTE FUNCTION core.fail_revision();")
            .execute(&db).await.unwrap();
        app.call("PATCH", &stream, &writer, edit(2, "abort"), 503)
            .await;
        sqlx::query("DROP TRIGGER fail_revision ON core.jobs")
            .execute(&db)
            .await
            .unwrap();
        assert_eq!(get(&stream).await, latest);
        assert_eq!(counter().await, before);
        app.call("PATCH", &stream, &writer, edit(2, &"x".repeat(16384)), 200)
            .await;
        checkpoint += 1;
        assert_eq!(
            counter().await,
            (
                checkpoint,
                checkpoint - 2,
                checkpoint,
                checkpoint,
                checkpoint - 2
            )
        );
        assert_eq!(get(&path).await, original);
    }
    let req = Request::get(format!("/api/v1/{first}/changes"))
        .header("authorization", format!("Bearer {writer}"))
        .header("last-event-id", initial["watermark"].as_str().unwrap())
        .body(Body::empty())
        .unwrap();
    let mut stream = app
        .0
        .clone()
        .oneshot(req)
        .await
        .unwrap()
        .into_body()
        .into_data_stream();
    for n in 3..=checkpoint {
        let bytes = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(text.contains(event));
        assert!(text.contains(if n <= 5 { "annotation" } else { "correction" }));
        assert!(text.contains(&format!("\"revision\":{}", (n - 3) % 3 + 1)));
        assert!(!text.contains("time note"));
    }
    app.call("DELETE", &member, &manager, Value::Null, 200)
        .await;
    app.call(
        "GET",
        &format!("{path}/annotations"),
        &writer,
        Value::Null,
        403,
    )
    .await;
}
