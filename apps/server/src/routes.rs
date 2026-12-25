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
use query::*;
use revisions::*;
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
            get "/operations/{op}/events/{target}" event () => Detail;
            post "/operations/{op}/events/{target}/annotations" add_note NewNote => Snapshot;
            get "/operations/{op}/events/{target}/annotations" notes () => Vec<Snapshot>;
            get "/operations/{op}/annotations/{target}" note () => Snapshot;
            patch "/operations/{op}/annotations/{target}" edit_note EditNote => Snapshot;
            get "/operations/{op}/annotations/{target}/history" note_history () => Vec<Snapshot>;
            post "/operations/{op}/events/{target}/corrections" add_correction NewCorrection => Snapshot;
            get "/operations/{op}/events/{target}/corrections" corrections () => Vec<Snapshot>;
            get "/operations/{op}/corrections/{target}" correction () => Snapshot;
            patch "/operations/{op}/corrections/{target}" edit_correction EditCorrection => Snapshot;
            get "/operations/{op}/corrections/{target}/history" correction_history () => Vec<Snapshot>;
            get "/operations/{op}/views" views () => Vec<View>;
            post "/operations/{op}/views" save Save => View;
            patch "/operations/{op}/views/{target}" update_view Update => View;
            delete "/operations/{op}/views/{target}" remove_view Remove => Id;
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
                current_version: response.extensions().get::<CurrentVersion>().map(|v| v.0),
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
                let limit=match stringify!($input){
                    "NewNote"|"EditNote"|"NewCorrection"|"EditCorrection"=>128*1024,
                    _=>8192
                };
                let router=router.route(concat!("/api/v1",$path),routing::$method(move |Path(ids):Path<HashMap<String,Uuid>>,Query(page):Query<Page>,req:Request|async move{
                    let ctx=Context{pool:db,headers:req.headers().clone(),request:req.extensions().get::<Uuid>().copied().unwrap_or_else(Uuid::now_v7),
                    op:ids.get("op").copied(),target:ids.get("target").copied(),after:page.after};
                    let result:Result<$out>=ctx.$name(body!($input,req)).await;
                    result.map(Json).into_response()
                }).layer(DefaultBodyLimit::max(limit)));
            )*
            router
        }}
    }
    let query_pool = pool.clone();
    let live_pool = pool.clone();
    let batch_pool = pool.clone();
    endpoints!(mount)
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
        .route(
            TIMELINE,
            routing::get(
                move |Path(op): Path<Uuid>, Query(params): Query<Browse>, req: Request| async move {
                    context(query_pool, op, req)
                        .timeline(params)
                        .await
                        .map(Json)
                },
            ),
        )
        .route(
            LIVE,
            routing::get(move |Path(op): Path<Uuid>, req: Request| async move {
                context(live_pool, op, req).stream().await
            }),
        )
        .layer(middleware::from_fn(envelope))
}

fn context(pool: PgPool, op: Uuid, req: Request) -> Context {
    Context {
        pool,
        request: req
            .extensions()
            .get::<Uuid>()
            .copied()
            .unwrap_or_else(Uuid::now_v7),
        headers: req.into_parts().0.headers,
        op: Some(op),
        target: None,
        after: None,
    }
}
const TIMELINE: &str = "/api/v1/operations/{op}/events";
const LIVE: &str = "/api/v1/operations/{op}/changes";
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
        Invite,
        Complete,
        Reset,
        Login,
        Session,
        Secret,
        Id,
        Create,
        Operation,
        CallerRole,
        Member,
        Assign,
        Issue,
        Token,
        Entry,
        Failure,
        Progress,
        Replay,
        Input,
        Batch,
        Receipt,
        Item,
        Timeline,
        Snapshot,
        NewNote,
        EditNote,
        NewCorrection,
        EditCorrection,
        Summary,
        Detail,
        Filters,
        Save,
        Update,
        Remove,
        View
    );
    schemas["Input"]["properties"]["attributes"]["maxProperties"] = json!(64);
    schemas["Input"]["properties"]["attributes"]["description"] =
        json!("UTF-8 bytes: 128 per key, 4096 per value, 32768 total. No duplicate keys.");
    macro_rules! describe {
        ($($method:ident $path:literal $name:ident $input:tt => $out:ty;)*)=>{{
            $(add(&mut spec,stringify!($method),concat!("/api/v1",$path),stringify!($name),stringify!($input),json!(<$out>::schema()));)*
        }}
    }
    schemas["Change"] = json!(live::Change::schema());
    endpoints!(describe);
    add(
        &mut spec,
        "get",
        TIMELINE,
        "timeline",
        "()",
        json!(Timeline::schema()),
    );
    add(&mut spec, "get", LIVE, "changes", "()", json!({}));
    spec["paths"][LIVE]["get"]["responses"]["200"] = json!({
        "description":"Resume after the scoped watermark. Each change has a scoped ID. On resync reload the snapshot. On revoked discard local data.",
        "content":{"text/event-stream":{"schema":{"type":"string"},"x-change-schema":{"$ref":"#/components/schemas/Change"}}}
    });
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
    if path == TIMELINE {
        for (key, schema) in [
            ("event_type", json!({"type":"string","maxLength":128})),
            ("source_id", json!({"type":"string","format":"uuid"})),
            ("from", json!({"type":"string","format":"date-time"})),
            ("until", json!({"type":"string","format":"date-time"})),
            (
                "limit",
                json!({"type":"integer","minimum":1,"maximum":100,"default":50}),
            ),
            ("cursor", json!({"type":"string","maxLength":112})),
            ("oldest_first", json!({"type":"boolean","default":false})),
        ] {
            parameters.push(json!({"name":key,"in":"query","schema":schema}));
        }
    }
    if path == LIVE {
        parameters.push(json!({"name":"Last-Event-ID","in":"header","required":true,"schema":{"type":"string"}}));
    }
    if path == BATCH_PATH {
        parameters.push(json!({"name":"Idempotency-Key","in":"header","required":true,"schema":{"type":"string","pattern":"^[!-~]{1,128}$"}}));
    }
    if matches!(name, "note_history" | "correction_history") {
        parameters.push(json!({"name":"after","in":"query","description":"Exclusive last version of the previous page, maximum 50 results per page","schema":{"type":"integer","minimum":0,"maximum":4294967295_u64}}));
    } else if matches!(
        name,
        "notes" | "corrections" | "views" | "jobs" | "members" | "list" | "tokens" | "history"
    ) {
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
