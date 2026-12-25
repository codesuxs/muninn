# TASK-007 · Collaborative annotations and corrections

[Assignment](../../tasks/007-annotations.md) · FR-03 · [REST](../api/rest.md) · [revision contract](../schemas/domain.md) · ADRs 0004–0007 and 0011.

TASK-006 integrated at 2292fd6. Existing core.revisions enforces version predecessors, parent and operation. Existing storage ports can append inside a transaction. Read and live APIs exist, with event_id on revision change references. The independent technical reviewer approved the following plan before implementation.

Own crates/application revision service, crates/storage-postgres transaction adapter, apps/server handlers and DTOs, migrations/0006_revision_index.sql, tests/integration and test wiring, generated schema, task and integration ledgers.

- [x] Add scoped latest, history and event stream lists for annotations and corrections.
- [x] Create with client UUIDv7 for exact retries. Allow only the original author with active contribution permission to update. Check ownership before expected_version conflicts. Never mutate the original event.
- [x] Lock the counter, enforce capacity, append via the existing transaction port, persist change, job and audit together, then signal after commit.
- [x] Test competing edits, stale and foreign authors, retry, wrong parent, rollback, archived denial, revocation, audit and replay. Run all prior gates plus just test-revisions. Require independent re-review and CI before merge.

Back up first. Apply the additive index as muninn_migration in one transaction after 0005 during a maintenance window. Roll back the server with writers stopped and preserve the index and all historical changes. No destructive rollback or change to the original schema.

Local validation on 2026-12-25 passed with `just check test test-integration test-e2e test-storage test-security test-ingestion test-workers test-queries test-revisions`, `just test-db` and `just security-audit`. Separate disposable PostgreSQL clusters exercise each integration suite. Both revision kinds returned one 200 and one 409 for simultaneous changes. Tests covered unchanged originals, version pagination, exact retries, changed payload and parent, viewer, cross-operation and cross-author denial, revocation, archive, full queue, simulated disk failure and six ordered replay references without revision text.

Review identified a session expiry window during lock acquisition and an ambiguous history cursor. Rechecked identity and role after acquiring the lock and documented the numeric version cursor in the generated contract. The reviewer approved the fixes.

`just benchmark` also passed after applying migration 0006. All 5,000 records projected in the local restart fixture.

Independent reviewer approved 4fdc412 after re-review. Hosted checks required before integration.
