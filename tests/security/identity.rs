use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use muninn_server::{api, offline};
use serde_json::{Value, json};
use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use tower::ServiceExt;

async fn pool(name: &str) -> PgPool {
    let opts = PgConnectOptions::new_without_pgpass()
        .host("127.0.0.1")
        .port(std::env::var("MUNINN_TEST_PORT").unwrap().parse().unwrap())
        .username(name)
        .database("postgres")
        .ssl_mode(PgSslMode::Disable)
        .password(
            &std::env::var(if name == "postgres" {
                "POSTGRES_PASSWORD".to_owned()
            } else {
                name.to_uppercase()
            })
            .unwrap(),
        );
    PgPoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await
        .unwrap()
}

struct Api(Router);
impl Api {
    async fn call(&self, method: &str, path: &str, auth: &str, body: Value, status: u16) -> Value {
        let mut req = Request::builder()
            .method(method)
            .uri(format!("/api/v1/{path}"))
            .header("content-type", "application/json");
        if !auth.is_empty() {
            req = req.header("authorization", format!("Bearer {auth}"))
        }
        let res = self
            .0
            .clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status().as_u16(), status, "{method} {path}");
        assert_eq!(res.headers()["cache-control"], "no-store");
        let value: Value =
            serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap();
        if status >= 400 {
            assert_eq!(value["code"], status);
            assert!(value["request_id"].is_string());
            assert!(!value.to_string().contains(PASS));
        }
        value
    }
    async fn login(&self, login: &str) -> String {
        self.call(
            "POST",
            "sessions",
            "",
            json!({"login":login,"password":PASS}),
            200,
        )
        .await["secret"]
            .as_str()
            .unwrap()
            .into()
    }
    async fn enroll(&self, admin: &str, login: &str) -> (String, String) {
        let invite = self
            .call(
                "POST",
                "enrollments",
                admin,
                json!({"login":login,"may_create":true}),
                200,
            )
            .await;
        let body = json!({"code":invite["secret"],"password":PASS});
        self.call("POST", "enrollments/complete", "", body.clone(), 200)
            .await;
        self.call("POST", "enrollments/complete", "", body, 401)
            .await;
        (
            invite["id"].as_str().unwrap().into(),
            self.login(login).await,
        )
    }
    async fn create(&self, auth: &str) -> String {
        let op = self
            .call("POST", "operations", auth, json!({"name":"fixture"}), 200)
            .await;
        format!("operations/{}", op["id"].as_str().unwrap())
    }
}
const PASS: &str = "synthetic fixture only";
#[tokio::test]
#[ignore = "via just test-security only"]
async fn security() {
    let migration = pool("muninn_migration").await;
    let runtime = pool("muninn_runtime").await;
    let admin_db = pool("postgres").await;
    let mut tx = migration.begin().await.unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0001_core.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!("../../migrations/0002_identity.sql"))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let app = Api(api(runtime.clone()));
    let bootstrap = ["bootstrap".into(), "root".into()];
    app.call(
        "POST",
        "sessions",
        "",
        json!({"login":"root","password":PASS}),
        401,
    )
    .await;
    assert!(
        offline(runtime.clone(), &bootstrap, PASS.into())
            .await
            .is_err()
    );
    offline(migration.clone(), &bootstrap, PASS.into())
        .await
        .unwrap();
    assert!(
        offline(
            migration.clone(),
            &["bootstrap".into(), "second".into()],
            PASS.into()
        )
        .await
        .is_err()
    );
    let admin = app.login("root").await;
    let duplicated = Request::get("/api/v1/session")
        .header("authorization", format!("Bearer {admin}"))
        .header("authorization", format!("Bearer {admin}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.0.clone().oneshot(duplicated).await.unwrap().status(),
        401
    );
    let invitation = json!({"login":"pending","may_create":false});
    let old = app
        .call("POST", "enrollments", &admin, invitation.clone(), 200)
        .await;
    let replacement = app
        .call("POST", "enrollments", &admin, invitation, 200)
        .await;
    assert_eq!(old["id"], replacement["id"]);
    app.call(
        "POST",
        "enrollments/complete",
        "",
        json!({"code":old["secret"],"password":PASS}),
        401,
    )
    .await;
    app.call(
        "POST",
        "enrollments/complete",
        "",
        json!({"code":replacement["secret"],"password":PASS}),
        200,
    )
    .await;
    let pending = app.login("pending").await;
    app.call(
        "POST",
        "operations",
        &pending,
        json!({"name":"no grant"}),
        403,
    )
    .await;
    app.call(
        "POST",
        "enrollments",
        &admin,
        json!({"login":"pending","may_create":false}),
        409,
    )
    .await;

    app.call(
        "POST",
        "operations",
        &admin,
        json!({"name":"forbidden"}),
        403,
    )
    .await;
    app.call("GET", "session", "bad", Value::Null, 401).await;
    app.call("GET", "session", "", Value::Null, 401).await;
    app.call(
        "POST",
        "sessions",
        "",
        json!({"login":"a".repeat(9000),"password":PASS}),
        413,
    )
    .await;
    let (alice, a) = app.enroll(&admin, "alice").await;
    let (bob, b) = app.enroll(&admin, "bob").await;
    let first = app.create(&a).await;
    let second = app.create(&b).await;
    let grant = json!({"role":"manager"});
    let token = json!({"capability":"read","days":1});
    let none = Value::Null;
    for (path, owner, outsider) in [(&first, &a, &b), (&second, &b, &a)] {
        let listed = app
            .call("GET", "operations", owner, none.clone(), 200)
            .await;
        assert_eq!(listed.as_array().unwrap().len(), 1);
        assert!(path.ends_with(listed[0]["id"].as_str().unwrap()));
        for denied in [outsider, &admin] {
            for (method, suffix, body) in [
                ("GET", "", none.clone()),
                ("GET", "/members", none.clone()),
                ("GET", "/tokens", none.clone()),
                ("GET", "/audit", none.clone()),
                ("POST", "/tokens", token.clone()),
                ("POST", "/archive", none.clone()),
                ("POST", "/reopen", none.clone()),
                ("PUT", &format!("/members/{bob}"), grant.clone()),
                ("DELETE", &format!("/members/{alice}"), none.clone()),
                ("DELETE", &format!("/tokens/{bob}"), none.clone()),
            ] {
                app.call(method, &format!("{path}{suffix}"), denied, body, 403)
                    .await;
            }
        }
    }
    app.call("GET", "audit", &a, none.clone(), 403).await;
    app.call("POST", "recoveries", &a, json!({"user":bob}), 403)
        .await;
    app.call(
        "POST",
        "enrollments",
        &a,
        json!({"login":"new","may_create":true}),
        403,
    )
    .await;
    let members = format!("{first}/members");
    let tokens = format!("{first}/tokens");
    app.call(
        "DELETE",
        &format!("{members}/{alice}"),
        &a,
        none.clone(),
        409,
    )
    .await;
    let issued = app.call("POST", &tokens, &a, token.clone(), 200).await;
    let read = issued["secret"].as_str().unwrap();
    app.call("GET", &first, read, none.clone(), 200).await;
    app.call("GET", &second, read, none.clone(), 401).await;
    app.call("GET", &members, read, none.clone(), 403).await;
    let ingest = app
        .call(
            "POST",
            &tokens,
            &a,
            json!({"capability":"ingest","days":2}),
            200,
        )
        .await;
    app.call(
        "GET",
        &first,
        ingest["secret"].as_str().unwrap(),
        none.clone(),
        403,
    )
    .await;
    let data = app.call("GET", &tokens, &a, none.clone(), 200).await;
    assert_eq!(data.as_array().unwrap().len(), 2);
    assert!(!data.to_string().contains(read));
    app.call("POST", &format!("{first}/archive"), &a, none.clone(), 200)
        .await;
    app.call("PUT", &format!("{members}/{bob}"), &a, grant.clone(), 403)
        .await;
    app.call("POST", &tokens, &a, token.clone(), 403).await;
    assert_eq!(
        app.call("GET", &tokens, &a, none.clone(), 200)
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
    app.call(
        "DELETE",
        &format!("{tokens}/{}", issued["id"].as_str().unwrap()),
        &a,
        none.clone(),
        200,
    )
    .await;
    app.call("GET", &first, read, none.clone(), 401).await;
    app.call("POST", &format!("{first}/reopen"), &a, none.clone(), 200)
        .await;
    app.call("PUT", &format!("{members}/{bob}"), &a, grant.clone(), 200)
        .await;
    let other = app.call("POST", &tokens, &b, token.clone(), 200).await;
    let other_secret = other["secret"].as_str().unwrap();
    app.call("GET", &first, other_secret, none.clone(), 200)
        .await;
    app.call("DELETE", &format!("{members}/{bob}"), &a, none.clone(), 200)
        .await;
    app.call("GET", &first, other_secret, none.clone(), 401)
        .await;
    app.call("GET", &first, &b, none.clone(), 403).await;
    let reset = app
        .call("POST", "recoveries", &admin, json!({"user":bob}), 200)
        .await;
    let reset_body = json!({"code":reset["secret"],"password":"new synthetic fixture pass"});
    app.call("POST", "recoveries/complete", "", reset_body.clone(), 200)
        .await;
    app.call("POST", "recoveries/complete", "", reset_body, 401)
        .await;
    app.call("GET", "session", &b, none.clone(), 401).await;
    app.call(
        "POST",
        "sessions",
        "",
        json!({"login":"bob","password":PASS}),
        401,
    )
    .await;
    let op = first.strip_prefix("operations/").unwrap();
    offline(
        migration.clone(),
        &["recover-manager".into(), op.into(), bob.clone()],
        String::new(),
    )
    .await
    .unwrap();
    assert_eq!(
        app.call("GET", &members, &a, none.clone(), 200)
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let audit = app
        .call("GET", &format!("{first}/audit"), &a, none.clone(), 200)
        .await;
    assert!(audit.to_string().contains("recover_manager"));
    for secret in [read, &a, &admin, PASS, other_secret] {
        assert!(!audit.to_string().contains(secret));
    }
    let mut install = vec![];
    let mut url = "audit".to_string();
    for _ in 0..5 {
        let page = app.call("GET", &url, &admin, none.clone(), 200).await;
        let rows = page.as_array().unwrap();
        install.extend_from_slice(rows);
        if rows.len() < 50 {
            break;
        }
        url = format!(
            "audit?after={}",
            rows.last().unwrap()["id"].as_str().unwrap()
        );
    }
    assert!(install.len() > 50);
    assert!(
        install
            .windows(2)
            .all(|pair| pair[0]["id"].as_str() > pair[1]["id"].as_str())
    );
    assert!(
        install
            .iter()
            .any(|v| v["action"] == "bootstrap" && v["offline"] == true)
    );
    let install = Value::Array(install);
    assert!(install.to_string().contains("bootstrap"));
    assert!(!install.to_string().contains("issue_token"));
    let expired = app.call("POST", &tokens, &a, token, 200).await;
    sqlx::query("UPDATE core.tokens SET expires=now() WHERE id=$1::text::uuid")
        .bind(expired["id"].as_str().unwrap())
        .execute(&admin_db)
        .await
        .unwrap();
    app.call(
        "GET",
        &first,
        expired["secret"].as_str().unwrap(),
        none.clone(),
        401,
    )
    .await;
    let bob_new = app
        .call(
            "POST",
            "sessions",
            "",
            json!({"login":"bob","password":"new synthetic fixture pass"}),
            200,
        )
        .await;
    // Two managers race to remove themselves. The loser is now the final manager.
    let remove = async |id: &str, owner: &str| {
        let request = Request::delete(format!("/api/v1/{members}/{id}"))
            .header("authorization", format!("Bearer {owner}"))
            .body(Body::empty())
            .unwrap();
        app.0
            .clone()
            .oneshot(request)
            .await
            .unwrap()
            .status()
            .as_u16()
    };
    let (left, right) = tokio::join!(
        remove(&alice, &a),
        remove(&bob, bob_new["secret"].as_str().unwrap())
    );
    assert!(
        matches!((left, right), (409, 200) | (200, 409)),
        "{left} {right}"
    );
    let active:i64=sqlx::query_scalar("SELECT count(*) FROM core.members WHERE operation_id=$1::text::uuid AND role='manager' AND NOT revoked")
        .bind(op).fetch_one(&admin_db).await.unwrap();
    assert_eq!(active, 1);
    app.call("DELETE", "session", &a, none.clone(), 200).await;
    app.call("GET", "session", &a, none.clone(), 401).await;
    let new_pass = "offline recovery synthetic password";
    offline(
        migration,
        &["recover-admin".into(), "root".into()],
        new_pass.into(),
    )
    .await
    .unwrap();
    app.call("GET", "session", &admin, none.clone(), 401).await;
    app.call(
        "POST",
        "sessions",
        "",
        json!({"login":"root","password":PASS}),
        401,
    )
    .await;
    let restored = app
        .call(
            "POST",
            "sessions",
            "",
            json!({"login":"root","password":new_pass}),
            200,
        )
        .await;
    let admin = restored["secret"].as_str().unwrap().to_owned();
    app.call("GET", "session", &admin, none.clone(), 200).await;
    sqlx::query("UPDATE core.sessions SET expires=now()")
        .execute(&admin_db)
        .await
        .unwrap();
    app.call("GET", "session", &admin, none, 401).await;
}
