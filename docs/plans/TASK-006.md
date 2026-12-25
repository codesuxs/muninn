# TASK-006 · Scoped queries and live replay

[Assignment](../../tasks/006-event-query-and-live-api.md) · FR-04 · [REST](../api/rest.md) · ADRs 0004–0007 and 0011. TASK-005 integrated at 2fb096f. Counters and durable changes are available. No existing browse, stream or private view API.

The owner delegated technical review. Before implementation the independent reviewer approved the following design including futures-util 0.3.34 and time formatting. Owned paths are apps/server, crates/storage-postgres, migrations/0005_queries.sql, schemas/openapi-v1.yaml, tests/integration, Justfile, CI, Cargo.lock and the plan and integration ledgers.

- [x] Select a scoped timeline with typed filters, stable ordering, 1–100 results and an operation/filter/order-bound keyset cursor. Include head and projected checkpoint in one snapshot. Verify originals on detail reads.
- [x] Scope saved views by operation and user, with versioned filters and conditional mutations. No cross-user broadcast.
- [x] Stream minimal scoped references using authenticated GET with Last-Event-ID. Reauthorize on each item and idle poll. Bound live streams, lifetime, seven-day replay and 1,000-change backlog. Require a fresh snapshot on gaps, expired changes or future IDs.
- [x] Exercise two operations, private views, concurrent writes, late records, reconnect, revoked and stalled consumers, resync and timing. Run TASK-000 commands plus all database targets, request re-review and green CI.

Apply migration 0005 transactionally after 0004 during a maintenance window after a verified backup. Index construction may block writers. Roll back binaries with views preserved. Review any later cleanup explicitly. No web UI or annotation routes in this task.

## API and isolation

Use `psql -X -v ON_ERROR_STOP=1 --single-transaction -f migrations/0005_queries.sql` as the migration identity. Configured startup now requires core.saved_views. The benchmark setup also applies 0005. Existing records are unchanged. Compatible downgrade leaves new indexes and views intact. No cleanup or retention action.

- GET /api/v1/operations/{op}/events returns items, exclusive next_cursor, watermark and projected checkpoint from a single snapshot. Default 50, maximum 100. Order by occurrence then UUID descending, or ascending with oldest_first. Exact event_type, source_id, inclusive from and exclusive until filters are optional. Repeat the filters and ordering with each cursor. The 112-character position includes a checksum of scope, filters, time and ID for mismatch detection. Reauthorize every page independently. Each page is a new snapshot. Use the initial watermark for replay.
- GET /events/{target} under the same operation returns the verified canonical observation plus provenance. POST and GET /views and PATCH and DELETE /views/{target} use session-only operation and owner policies. Private filters use format 1. Update and delete require expected_version. A stale owner gets 409 and current_version where available. Views create no shared changes.
- Open GET /changes with Authorization and Last-Event-ID set to the initial watermark or last applied change ID. Use authenticated streaming fetch. IDs contain the operation UUID and decimal checkpoint separated by a colon. Ignore comments. Process change references in order and refetch authorized resources. On resync discard positions and request a fresh initial page. On revoked clear scoped state, stop polling and reauthorize. On EOF reconnect with bounded backoff from the last applied ID.
- A scoped in-process signal wakes readers after commit. Database polling at one-second intervals covers missed signals and other replicas. Each delivery rechecks current privileges. Heartbeat comments follow five idle checks. A fresh snapshot remains usable when an operation is idle for longer than seven days. Expiry concerns the next unseen change. No persistent client buffers, 128 stream permits per process and a five-minute lifetime. Disconnected consumers release permits, with a separate deadline even if a body is never polled. Data already delivered to the network cannot be recalled.

## Verification on 2026-12-25

- `just check test test-integration test-e2e test-storage test-security test-ingestion test-workers test-queries`, `just test-db` and `just security-audit` passed. Regenerated the OpenAPI document and verified exact contract agreement. No new lockfile package.
- Query checks include a first-write race, tied timestamps, old and new ordering, invalid and cross-filter cursors, verified detail, operation and user isolation, blocked and idle revocation, revoked read token, gap and expiry resync, non-event replay, 128 simultaneous stream bodies, rejection of one more and capacity recovery. The private-view SQL checks ran while the view still existed. These are Axum router tests with disposable PostgreSQL, not browser or proxy timing.
- In the final suite a late synthetic submission through an in-process live reader took 12.455 ms. Twenty 100-row pages over 1,003 events measured 3447, 3454, 3567, 3585, 3600, 3697, 3728, 3731, 3895, 3934, 3947, 3948, 3950, 4018, 4126, 4215, 4439, 4508, 4571 and 4693 microseconds sorted. These small debug fixture results do not measure the release workload or cross-replica delivery.
- Repeated `just benchmark` with 0005 in the migration sequence. The restart ledger matched and 5,000 projections completed.

Independent reviewer approved f80d88c after re-review. Hosted checks required before integration.
