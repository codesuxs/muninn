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
