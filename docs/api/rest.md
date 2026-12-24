# REST v1 design contract

OpenAPI is generated from implemented DTOs and checked into a versioned contract artifact incrementally, starting with health in M0. Routes below describe planned scope. Review exact DTOs, limits and compatibility before implementing each family. Cookie mutations require CSRF; service tokens narrowly scoped. Every resource route explicitly checks operation authorization; do not trust caller-supplied operation membership.

| Method/path | Purpose |
|---|---|
| GET /health/live | process health, no sensitive info |
| GET /health/ready | dependency readiness, bounded output |
| GET /api/v1/operations | listed authorized operations |
| POST /api/v1/operations | create by approved policy |
| GET /api/v1/operations/{op}/events | structured filters, cursor, limit |
| POST /api/v1/operations/{op}/events:batch | atomic validated batch with idempotency |
| GET /api/v1/operations/{op}/events/{id} | observation and allowed references |
| POST /api/v1/operations/{op}/events/{id}/annotations | add annotation |
| PATCH /api/v1/operations/{op}/annotations/{id} | version-conditional update |
| GET /api/v1/operations/{op}/changes | SSE with resumable cursor |
| POST /api/v1/operations/{op}/evidence | bounded staged upload |
| GET /api/v1/operations/{op}/evidence/{id} | metadata |
| GET /api/v1/operations/{op}/evidence/{id}/content | authorized streaming download |
| GET /api/v1/operations/{op}/search | bounded structured/full-text search |
| GET /api/v1/operations/{op}/graph | bounded evidence relationship view |
| GET/POST /api/v1/operations/{op}/findings | findings list/create, scoped role |
| POST /api/v1/operations/{op}/exports | authorize and schedule reviewed export |

Additional auth/membership endpoints decided in TASK-003; contracts reviewed before parallel clients.

## Ingestion example (synthetic)
```json
{"schema_version":1,"events":[{"source_event_id":"fixture-001","event_type":"assessment.observation","occurred_at":"2026-12-24T12:00:00Z","summary":"Reviewed configuration baseline","attributes":{"asset_ref":"demo-001","result":"documented"}}]}
```
Batch limit initially 200, payload bytes and per-event bytes configurable and bounded. All-or-nothing validation/commit for MVP. Return event IDs, outcomes and request correlation ID using the creation and retry rules below. Reusing same key with different content returns 409. The identity rules below apply to source-generated duplicates.

Query response: items, next_cursor (opaque, scope/filter-bound), optional projection freshness. Stable sort; no unbounded page sizes. Query filters allowlisted typed fields and operators; no arbitrary SQL. Do not disclose unauthorized object existence. Use consistent errors (400 invalid input, 401 unauthenticated, 403/404 per disclosure policy, 409 conflict, 413 size, 429 limits, 503 overload). Error envelope: code, safe message, request_id, optional field errors. Never raw DB errors or secrets.

Use required expected_version on versioned edits. Return 409 on a stale version. Return conflict plus authorized current revision metadata. SSE uses the operation change checkpoint as its SSE id and bounded replay; expired cursor requires full resync. No streaming unredacted entire event payload by default.

## Request and observation identity · 004

Require Idempotency-Key for batch writes. Authenticate and authorize the operation and source before every attempt. Bind the request key to the operation and stable caller identity. Bind the digest to the effective source, schema and ordered submitted batch. Persist the outcome in the same transaction as new observations. Never disclose previous outcomes after access loss. A retry receives its own request correlation ID.

| Input | Atomic result |
|---|---|
| Same key, same digest inside retry window | 200 with prior IDs and per-item outcomes |
| Same key, changed digest | 409 with no new writes |
| New key, same operation/source/source_event_id and identical original | Reuse ID, report duplicate, no duplicate job or change |
| Same source identity, different original | 409 for the whole batch |
| New and identical existing records mixed | 201 if any created, otherwise 200. Preserve input order |
| No source_event_id | Only request retry protection applies |

After key expiry treat a request as new subject to remaining source constraints. Never deduplicate summary text. Before 004 freeze digest serialization, source binding for manual/API submissions, repeated identities within a batch, retry duration, byte limits and deletion interaction. Test concurrent identical and conflicting attempts. UTC RFC 3339 observed time is distinct from server receipt. Specify precision and admissible timestamp range in 001.

## Browsing and replay · 006

Historical cursors are opaque, bound to operation, filters and ordering by occurred_at then id. A live cursor represents committed changes independently of observation time. Include a consistent change watermark with the initial snapshot. Replay strictly after that watermark or the last processed SSE id, including late observations and non-event changes. Hand off to live delivery without gaps. Deduplicate by checkpoint. On expired history require a fresh snapshot. Reject invalid scope. Recheck authorization on delivery and revocation. Bound slow clients and replay. Use minimal resource references and refetch under current policy.

## Contract backlog and compatibility

| Owner | Required families beyond inventory |
|---|---|
| 003 | Bootstrap, enrollment, login/logout, session and recovery, operation detail/archive/reopen, membership, service-token lifecycle and audit access |
| 006–007 | Private saved views, timeline, revision history and correction create/read/update |
| 009–010A | Quarantine decisions, lifecycle status and scoped evidence links |
| 010B | Versioned JSONL/CSV import validation, progress, bounded errors and retry. Export review, status, expiry, cancellation and download |
| 013 | Versioned findings and report drafts, supporting links and review transitions |

Approve an export snapshot including scope, filters, versions and redaction settings. Invalidate affected artifacts on deletion or policy change. Reauthorize execution and download. Freeze exact paths and error envelopes with each owner. Require a compatibility review and migration/deprecation plan for breaking changes. Check generated OpenAPI drift in CI and regenerate clients only from the integrated artifact.
