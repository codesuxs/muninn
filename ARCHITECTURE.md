# Architecture · M0 baseline

## System overview

```mermaid
flowchart TD
 UI[React UI] --> API[Rust Axum API]
 Imports[Authorized imports] --> API
 MCP[Read-only MCP adapter] --> APP
 API --> APP[Authorization and domain application services]
 APP --> PG[(PostgreSQL)]
 APP --> OBJ[(Evidence storage)]
 PG --> W[Outbox worker]
 W --> PG
 W --> OBJ
 PG --> NOTIFY[Committed changes]
 NOTIFY --> API
 API -->|SSE| UI
 W -. optional .-> EMB[Local embedding service]
```

Standalone runs bounded processing inside the server. Team mode uses the same handlers in a separate worker process. PostgreSQL holds canonical records, annotations, permissions, audit, durable jobs and read projections. Filesystem or S3-compatible evidence storage via a narrow adapter. Optional components only after measurements/ADR.

## Module boundaries
| Module | Responsibility | Dependencies |
|---|---|---|
| domain | IDs, timestamps, events, operations, versioned annotations, invariants | std, approved value types |
| application | use cases, transaction boundary, authorization, ports | domain |
| storage-postgres | SQLx repositories, transactions, migrations, outbox | application, domain |
| storage-object | safe filesystem / optional S3 implementation | application |
| ingestion | validation, normalization, batch semantics | application, domain |
| event-processing | leasing, retry and durable projection runners | application |
| entity-graph | deterministic evidence-backed extraction and bounded read graph | domain, application |
| search | structured/full-text query and optional vector adapter | application |
| authorization / audit | policy evaluation and audit use cases | domain, application |
| evidence / reporting | evidence lifecycle and reviewed reporting | application |
| mcp | typed read-only application adapter | application |
| observability | tracing, metrics, health | infrastructure |
| apps/server, worker | shared composition and process entry points | relevant modules |
| apps/web, packages/api-client, ui | typed client and React UI | generated API contracts |

Do not create a crate for every row prematurely: modules may start within one crate and split when ownership warrants it. Dependency arrows point inward; transport DTOs are not domain types. One composition root owns configuration and wiring. Separate binary workers use a narrow shared interface.

## Data paths
1. Ingest: authenticate, scope, validate bounded batch; transaction writes immutable originals, dedupe state, audit, change records and outbox; reply only after commit.
2. Workers lease eligible jobs transactionally, process outside lease transaction, renew leases where necessary, fence final writes by current unexpired lease token, advance only contiguous completed checkpoints and apply projections idempotently, retry with bounded backoff, dead-letter after policy limit. No external side effect assumed exactly once. Report queue lag and replay failures.
3. Query: authorize, typed filters and cursor, indexed query to scoped read model; return stable event references. Expose eventual projection freshness.
4. Upload: authorize; stage object with size limit, calculate SHA-256; quarantine; finalize metadata and object with recoverable state machine; reconcile orphan objects; secure download only for available authorized evidence.
5. Live updates: commit ordered durable per-operation changes; cursor-based replay on reconnect. SSE is notification transport, not source of truth. Lock a per-operation counter until commit and allocate a contiguous checkpoint range for each visible mutation, including corrections and evidence availability. Test concurrent commits. On expired cursor send resync instruction.
6. AI: optional read-only tools call the same application services. Semantic retrieval and local drafts can operate independently of MCP. Model never directly queries database or accesses raw secrets. Return bounded results and citations; generated drafts require manual review.

## Storage strategy
Typed relational fields plus limited JSONB. Composite scoped indexes, native inet for addresses, GIN for text; cursor (occurred_at, id) and deterministic ordering. Add partitioning only when fixture measurements and retention justify it; maintain composite constraints. Use connection pooling with transaction-scoped authorization context. Separate read projections from originals. See [data model](docs/schemas/data-model.md).

## Toolchain and deployment
Rust stable/Axum/Tokio/Tower/SQLx; supported PostgreSQL release pinned in TASK-000; React/TypeScript/Vite/TanStack Query/Table/Virtual; OpenAPI generated with Utoipa or equivalent; local explicit enrollment, OIDC deferred; OpenTelemetry tracing and metrics; Compose, OCI amd64 first, arm64 subject to verification. Choose dependency versions and record licenses during TASK-000. Local file adapter default; optional S3; no mandatory cache or message broker. Reverse proxy/TLS configured for deployment. Team profile separate workers/replicas; enterprise extras only by ADR and load tests.

## Repository target
apps/{server,worker,web}; crates/{domain,application,storage-postgres,storage-object,event-processing,...}; packages/{api-client,ui}; migrations/; schemas/; tests/{integration,security,e2e}; benchmarks/; deploy/{compose,helm optional}; docs/; tasks/. Create directories as tasks require, not empty scaffolding.
