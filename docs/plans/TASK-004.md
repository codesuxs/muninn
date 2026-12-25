# TASK-004 · Atomic event ingestion

[Assignment](../../tasks/004-event-ingestion.md) · FR-02 and FR-08 · [REST v1](../api/rest.md) · [domain](../schemas/domain.md) · ADRs 0003–0006 and 0011.

TASK-003 integrated at 2e7c245 after both PR checks. No event route, source binding, retry state, ordered changes or durable jobs exist. The owner delegated technical review. The independent reviewer accepted this design before implementation.

Own apps/server, crates/storage-postgres, migrations/0003_ingestion.sql, tests/integration, server test wiring, Cargo.lock, schemas/openapi-v1.yaml and the task and integration ledgers. Use the approved time crate for strict RFC 3339 parsing. No changes to 0001 or 0002.

- [x] Bound requests to 1 MiB and 1–200 observations, preserve the 8 KiB limit elsewhere. Require exactly one Idempotency-Key and unique attribute names. Reject leap seconds and fractional precision beyond six places.
- [x] Scope sources to each user or separate ingest service. Rotate active service credentials in place under manager control. Keep service principal IDs independent of credential IDs. Never accept a client-supplied source.
- [x] Lock the operation counter, revalidate permission, then check a 24-hour retry outcome keyed by operation, principal kind, principal ID and request key. Hash a versioned source and ordered, length-prefixed canonical observations. Identical repeats reuse the first ID, conflicting repeats abort, absent external IDs remain independent.
- [x] Commit originals, ordered changes, jobs, audit and ordered outcome together. Bound outstanding work to 100,000 jobs per operation, allow retries at capacity, and report aggregate counters without identifiers. TASK-005 must decrement the pending count once per completed job.
- [x] Test malformed input, concurrency, revocation, rotation, late disk-full rollback, checkpoint reuse and capacity. Run `just check test test-integration test-e2e security-audit test-storage test-security test-ingestion` and `just test-db` on disposable fixtures. Require independent review and green checks before merge.

Apply 0003 transactionally after 0002 on a verified backup with writers stopped. Failed DDL rolls back. On application rollback stop writers and preserve all state for forward repair. Never resume older writers against a populated change stream. TASK-010C must invalidate replay outcomes when deleting referenced records. No worker or query implementation in this task.

## Contract and migration review

Use `psql -X -v ON_ERROR_STOP=1 --single-transaction -f migrations/0003_ingestion.sql` as the migration identity. There was no supported public ingestion before 0003. The new validated source FK intentionally aborts if unattributed data exists. Keep any such database offline and obtain an explicit data mapping and reviewed backfill before upgrading. Never silently discard or reassign originals. Recreate only disposable synthetic fixtures. Configured startup checks for core.jobs.

The caller cannot choose the source. Each operation and user has one source. Each independent ingest grant gets a distinct service principal and source at first use. Manager POST to /api/v1/operations/{op}/tokens/{target}/rotate replaces the secret of a live grant without extending expiry or changing its service namespace. A fresh grant cannot read another grant's retries. Rotation, revocation and archive take the exclusive operation lock. Authorization is repeated under the checkpoint lock before lookup.

SHA-256 input is ASCII `muninn-batch-v1`, source UUID bytes in network order, big-endian u32 item count, then each canonical observation including its schema byte prefixed by a big-endian u32 length. Occurrence timestamps normalize to UTC. Each retry gets a new request ID. New writes return 201, identical retries and all-duplicate batches 200, mismatches 409, excess bytes 413, queue capacity 429 and database failures 503. Expiry stops replay but does not delete stored outcomes. Key reuse overwrites expired state. TASK-010C owns deletion and retention cleanup. Process-local counters report new events, replayed batches and rejected submissions reaching the service. No unscoped metrics endpoint.

## Evidence on 2026-12-25

- `just test-ingestion` passed against all three migrations in one disposable PostgreSQL cluster. A test-only trigger raised SQLSTATE 53100 on the final retry write. A nontransactional sequence verified prior audit and job inserts were visible inside the transaction. After rollback there were zero events, changes, jobs, retries and successful batch audit rows. The next batch used checkpoints 1–3. This is fault injection, not physical disk exhaustion.
- Concurrent same-key identical submissions returned 201 and 200 with identical outcomes and distinct request IDs. Conflicting concurrent requests returned 201 and 409. Tests included mixed duplicates, missing IDs, repeated and malformed keys, 200 and 201 items, 1 MiB overflow, duplicate attributes, timestamp precision, stale credentials, separate clients, retry expiry, capacity and missing context. An unrelated principal failed the source FK with 23503.
- Initial OpenAPI generation failed on an array index. Changed the generator to append the header alongside path parameters and regenerated. The DTO tool did not support the map bound attribute so the generator sets maxProperties explicitly. `just check test` passed including the new source/order/offset digest unit test and generated contract match.
- `just test-db` passed on the separate disposable Compose database. `just security-audit` passed. `cargo metadata --offline --locked --format-version 1` shows all six new time-related packages under MIT OR Apache-2.0.
- The shared synthetic API fixture moved from tests/security/identity.rs to tests/integration/server.rs. Both test targets use it. No real accounts, service deployment or worker processing.
- `just check test test-integration test-e2e test-storage test-security` passed including both probes, two Chromium tests, storage and authentication suites. Hosted checks required before merge.
Independent reviewer approved fe14a52 after verifying the fixes and local evidence. Integrate only after both hosted checks pass.
