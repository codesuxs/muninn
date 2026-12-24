mod health;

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
    let listener = TcpListener::bind(("127.0.0.1", 3000)).await?;
    axum::serve(listener, app()).await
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
