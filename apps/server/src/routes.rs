use super::*;
use axum::{
    Router,
    extract::{DefaultBodyLimit, FromRequest, Path, Query, Request},
    middleware::{self, Next},
    routing,
};
use identity::*;
use ingestion::*;
use jobs::*;
use operations::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use utoipa::PartialSchema;

// One route inventory for Axum and the OpenAPI generator.
macro_rules! endpoints {
    ($register:ident) => {
        $register! {
            post "/enrollments" invite Invite => Secret;
            post "/enrollments/complete" enroll Complete => Id;
            post "/recoveries" reset Reset => Secret;
            post "/recoveries/complete" recover Complete => Id;
            post "/sessions" login Login => Secret;
            get "/session" session () => Session;
            delete "/session" logout () => Id;
            get "/operations" list () => Vec<Operation>;
            post "/operations" create Create => Operation;
            get "/operations/{op}" detail () => Operation;
            post "/operations/{op}/archive" archive () => Id;
            post "/operations/{op}/reopen" reopen () => Id;
            get "/operations/{op}/members" members () => Vec<Member>;
            put "/operations/{op}/members/{target}" assign Assign => Id;
            delete "/operations/{op}/members/{target}" remove () => Id;
            get "/operations/{op}/tokens" tokens () => Vec<Token>;
            post "/operations/{op}/tokens" mint Issue => Secret;
            post "/operations/{op}/tokens/{target}/rotate" rotate () => Secret;
            delete "/operations/{op}/tokens/{target}" revoke () => Id;
            get "/operations/{op}/jobs" jobs () => Progress;
            post "/operations/{op}/jobs/replay" replay Replay => Replay;
            get "/operations/{op}/audit" history () => Vec<Entry>;
            get "/audit" history () => Vec<Entry>;
        }
    };
}

async fn envelope(mut request: Request, next: Next) -> Response {
    let request_id = Uuid::now_v7();
    request.extensions_mut().insert(request_id);
    static REQUESTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(64);
    let mut response = match REQUESTS.try_acquire() {
        Ok(_slot) => tokio::time::timeout(std::time::Duration::from_secs(12), next.run(request))
            .await
            .unwrap_or_else(|_| Error::Unavailable.into_response()),
        Err(_) => Error::Busy.into_response(),
    };
    let status = response.status();
    if status.is_client_error() || status.is_server_error() {
        response = (
            status,
            Json(Failure {
                code: status.as_u16(),
                message: status.canonical_reason().unwrap_or("Error").into(),
                request_id,
            }),
        )
            .into_response();
    }
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    after: Option<String>,
}

pub fn api(pool: PgPool) -> Router {
    macro_rules! body {
        ((), $request:ident) => {
            ()
        };
        ($ty:ident,$request:ident) => {
            match Json::<$ty>::from_request($request, &()).await {
                Ok(Json(value)) => value,
                Err(e) => {
                    return if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
                        e.status()
                    } else {
                        StatusCode::BAD_REQUEST
                    }
                    .into_response()
                }
            }
        };
    }
    macro_rules! mount {
        ($($method:ident $path:literal $name:ident $input:tt => $out:ty;)*)=>{{
            let router=Router::new();
            $(
                let db=pool.clone();
                let router=router.route(concat!("/api/v1",$path),routing::$method(move |Path(ids):Path<HashMap<String,Uuid>>,Query(page):Query<Page>,req:Request|async move{
                    let ctx=Context{pool:db,headers:req.headers().clone(),request:req.extensions().get::<Uuid>().copied().unwrap_or_else(Uuid::now_v7),
                    op:ids.get("op").copied(),target:ids.get("target").copied(),after:page.after};
                    let result:Result<$out>=ctx.$name(body!($input,req)).await;
                    result.map(Json).into_response()
                }));
            )*
            router
        }}
    }
    let batch_pool = pool.clone();
    endpoints!(mount)
        .layer(DefaultBodyLimit::max(8192))
        .route(
            BATCH_PATH,
            routing::post(move |Path(op): Path<Uuid>, req: Request| async move {
                let ctx = Context {
                    pool: batch_pool,
                    request: req
                        .extensions()
                        .get::<Uuid>()
                        .copied()
                        .unwrap_or_else(Uuid::now_v7),
                    headers: req.headers().clone(),
                    op: Some(op),
                    target: None,
                    after: None,
                };
                ctx.ingest(body!(Batch, req)).await.into_response()
            })
            .layer(DefaultBodyLimit::max(1024 * 1024)),
        )
        .layer(middleware::from_fn(envelope))
}

const BATCH_PATH: &str = "/api/v1/operations/{op}/events:batch";
pub fn contract() -> Value {
    let mut spec = json!({"openapi":"3.1.0","info":{"title":"Muninn","version":"1.0.0"},
        "paths":{},"components":{"securitySchemes":{"bearer":{"type":"http","scheme":"bearer"}},"schemas":{}}});
    for (path, name) in health::PROBES {
        spec["paths"][path] =
            json!({"get":{"operationId":name,"responses":{"204":{"description":"No content"}}}});
    }
    spec["paths"]["/health/ready"]["get"]["responses"]["503"] =
        json!({"description":"Configured database unavailable"});
    let schemas = &mut spec["components"]["schemas"];
    macro_rules! schemas {
        ($($ty:ident),*)=>{$(schemas[stringify!($ty)]=json!(<$ty>::schema());)*}
    }
    schemas!(
        Invite, Complete, Reset, Login, Session, Secret, Id, Create, Operation, Member, Assign,
        Issue, Token, Entry, Failure, Progress, Replay, Input, Batch, Receipt, Item
    );
    schemas["Input"]["properties"]["attributes"]["maxProperties"] = json!(64);
    schemas["Input"]["properties"]["attributes"]["description"] =
        json!("UTF-8 bytes: 128 per key, 4096 per value, 32768 total. No duplicate keys.");
    macro_rules! describe {
        ($($method:ident $path:literal $name:ident $input:tt => $out:ty;)*)=>{{
            $(add(&mut spec,stringify!($method),concat!("/api/v1",$path),stringify!($name),stringify!($input),json!(<$out>::schema()));)*
        }}
    }
    endpoints!(describe);
    add(
        &mut spec,
        "post",
        BATCH_PATH,
        "ingest",
        "Batch",
        json!(Receipt::schema()),
    );
    let batch = &mut spec["paths"][BATCH_PATH]["post"];

    batch["responses"]["201"] = batch["responses"]["200"].clone();
    batch["responses"]["201"]["description"] = json!("One or more new events committed");
    batch["responses"]["200"]["description"] = json!("Replayed request or duplicate observations");
    batch["description"] =
        json!("Atomic JSON request up to 1 MiB. Retry outcomes retained for 24 hours.");
    spec
}
fn add(spec: &mut Value, method: &str, path: &str, name: &str, input: &str, output: Value) {
    let mut parameters = vec![];
    for id in ["op", "target"] {
        if path.contains(&format!("{{{id}}}")) {
            parameters.push(json!({"name":id,"in":"path","required":true,"schema":{"type":"string","format":"uuid"}}));
        }
    }
    if path == BATCH_PATH {
        parameters.push(json!({"name":"Idempotency-Key","in":"header","required":true,"schema":{"type":"string","pattern":"^[!-~]{1,128}$"}}));
    }
    if matches!(name, "jobs" | "members" | "list" | "tokens" | "history") {
        parameters.push(json!({"name":"after","in":"query","description":"Exclusive last ID of the previous page, maximum 50 results per page","schema":{"type":"string"}}));
    }
    let id = if path == "/api/v1/audit" {
        "installationAudit"
    } else {
        name
    };
    let mut op = json!({"operationId":id,"parameters":parameters,"responses":{
        "200":{"description":"Success","content":{"application/json":{"schema":output}}},
        "default":{"description":"Request failed","content":{"application/json":{"schema":{"$ref":"#/components/schemas/Failure"}}}}
    }});
    if input != "()" {
        op["requestBody"] = json!({"required":true,"content":{"application/json":{"schema":{"$ref":format!("#/components/schemas/{input}")}}}});
    }
    if !matches!(name, "login" | "enroll" | "recover") {
        op["security"] = json!([{"bearer":[]}])
    }
    spec["paths"][path][method] = op;
}
