use muninn_server::health;
use sqlx::postgres::PgPoolOptions;
use std::{
    io::{Error, Read},
    time::Duration,
};

use axum::{Router, http::StatusCode, routing::get};
use tokio::net::TcpListener;

fn app() -> Router {
    debug_assert_eq!(StatusCode::NO_CONTENT.as_u16(), health::NO_CONTENT);
    let mut router = Router::new();
    for (path, _) in health::PROBES {
        router = router.route(path, get(|| async { StatusCode::NO_CONTENT }));
    }
    router
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let mut router = app();
    if !args.is_empty() || std::env::var_os("MUNINN_DATABASE_URL").is_some() {
        let offline = !args.is_empty();
        let url = std::env::var(if offline {
            "MUNINN_MIGRATION_URL"
        } else {
            "MUNINN_DATABASE_URL"
        })
        .map_err(|_| Error::other("missing database configuration"))?;
        let options = url
            .parse::<sqlx::postgres::PgConnectOptions>()
            .map_err(|_| Error::other("invalid database configuration"))?;
        if !matches!(options.get_host(), "127.0.0.1" | "::1")
            && !matches!(
                options.get_ssl_mode(),
                sqlx::postgres::PgSslMode::VerifyFull
            )
        {
            return Err(Error::other("database requires verify-full"));
        }
        let db = PgPoolOptions::new()
            .max_connections(12)
            .acquire_timeout(Duration::from_secs(3))
            .connect_with(options)
            .await
            .map_err(|_| Error::other("database unavailable"))?;
        if offline {
            let mut input = String::new();
            if args[0] != "recover-manager" {
                input = tokio::task::spawn_blocking(|| {
                    let mut data = String::new();
                    std::io::stdin().take(259).read_to_string(&mut data)?;
                    Ok::<_, Error>(data.trim_end_matches(['\n', '\r']).to_owned())
                })
                .await
                .map_err(Error::other)??;
            }
            return muninn_server::offline(db, &args, input)
                .await
                .map_err(|_| Error::other("offline action rejected"));
        }
        let ready = sqlx::query_scalar::<_, bool>(
            "SELECT current_user='muninn_runtime' AND to_regclass('core.accounts') IS NOT NULL AND to_regclass('core.saved_views') IS NOT NULL AND to_regclass('core.revision_streams') IS NOT NULL",
        )
        .fetch_one(&db)
        .await
        .unwrap_or(false);
        if !ready {
            return Err(Error::other("runtime identity or schema unavailable"));
        }
        if let Some(value) = std::env::var_os("MUNINN_WORKER_URL") {
            let url = value
                .into_string()
                .map_err(|_| Error::other("invalid worker configuration"))?;
            let worker = muninn_event_processing::Worker::connect(&url)
                .await
                .map_err(|_| Error::other("worker database unavailable"))?;
            tokio::spawn(worker.run());
        }
        let probe = db.clone();
        router = Router::new()
            .route("/health/live", get(|| async { StatusCode::NO_CONTENT }))
            .route(
                "/health/ready",
                get(move || async move {
                    if tokio::time::timeout(
                        Duration::from_secs(2),
                        sqlx::query("SELECT 1").execute(&probe),
                    )
                    .await
                    .is_ok_and(|r| r.is_ok())
                    {
                        StatusCode::NO_CONTENT
                    } else {
                        StatusCode::SERVICE_UNAVAILABLE
                    }
                }),
            )
            .merge(muninn_server::api(db));
    }
    let port = match std::env::var_os("MUNINN_PORT") {
        None => 3000,
        Some(value) => value
            .to_str()
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|p| *p > 0)
            .ok_or(Error::other("invalid port"))?,
    };
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, router).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn probes_are_empty_and_read_only() {
        for path in ["/health/live", "/health/ready"] {
            for (method, expected) in [("GET", 204), ("POST", 405)] {
                let request = Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap();
                let response = app().oneshot(request).await.unwrap();
                assert_eq!(response.status().as_u16(), expected);
                assert!(to_bytes(response.into_body(), 0).await.unwrap().is_empty());
            }
        }
    }

    #[tokio::test]
    async fn no_operation_routes() {
        let request = Request::get("/api/v1/operations")
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            app().oneshot(request).await.unwrap().status(),
            StatusCode::NOT_FOUND
        );
    }
}
