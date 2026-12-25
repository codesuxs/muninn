# TASK-002 · Storage layer

2026-12-25 · [Assignment](../../tasks/002-storage-layer.md) · FR-01–03 · [Domain contract](../schemas/domain.md) · [logical schema](../schemas/data-model.md) · accepted ADRs 0003–0007, 0012.

The owner authorized the continuing PR workflow. PR #2 passed both checks and independent review before integration at fb44979. No prior migrations. This task owns the initial migration sequence. Scope includes crates/storage-postgres, migrations, tests/integration, workspace registration and test wiring, this ledger and the preceding integration entries in STATUS.md.

- [x] Implement the core record and transaction ports, composite references, append checks, forced operation policies, keyset reads and limited roles.
- [x] Test with separate logins on disposable PostgreSQL, synthetic records, worker discovery fixture, missing scope, pool reuse, rollback, digest checks, conflicts, page order and EXPLAIN.
- [x] Document bootstrap, backup, forward migration ownership and rollback. Run foundation checks locally.

Keep credentials out of logs. Bind operation context transaction-locally. Limit grants, payloads, pages and pool waits. No auth grants, ingestion/outbox behavior or revision routes. Those owners extend the base tables later. Stop at the review boundary.

## Database setup and recovery

Use an empty UTF-8 PostgreSQL 17 database. A separate administrator provisions three unrelated logins with private credentials, no superuser, role creation, database creation, inherited privileged memberships or RLS bypass. Follow the grants in [the disposable harness](../../tests/integration/run.sh) on the dedicated database. Revoke public database privileges and public schema creation, give each login CONNECT and only muninn_migration database CREATE. Use verified TLS outside the loopback fixture. As muninn_migration apply once with `psql -X -v ON_ERROR_STOP=1 --single-transaction -f migrations/0001_core.sql` using protected connection settings. Check the owner, forced policies and grants before enabling application access.

Use a dedicated bounded muninn_runtime pool with finite acquisition timeout. Pass only authorized actors to Store. The transaction sets the operation locally, limits statements to five seconds and idle transactions to fifteen seconds. Roll back or drop after any failure. A caller with arbitrary SQL access could set its own context. Never expose database credentials or SQL to clients. TASK-003 owns membership enforcement. The worker has no core access. The test-only queue models eligible metadata visibility until TASK-004/005 implement the outbox and worker policies.

Reserve the next migration number with the integration owner on current main. TASK-003 owns identity changes, 004 owns atomic ingestion and 005 owns leasing. Keep integrated SQL immutable. Review upgrades, backward compatibility, data validation and rollback with each addition. Failure before commit rolls back all DDL. After commit downgrade the application with the unused schema intact or apply a reviewed forward fix. Do not drop populated tables.

Before upgrades take an encrypted, access-controlled custom-format pg_dump with a dedicated trusted backup identity able to read every forced-RLS table. Preserve role definitions separately without passwords. Verify the backup checksum and rehearse pg_restore into an isolated empty database with roles provisioned first. Verify ownership, grants, counts, scoped reads, digests, and deletion and revocation reconciliation before reconnecting. Keep it isolated if reconciliation is incomplete. Coordinate evidence snapshots and residual backup retention under ADR-0012. Full restore rehearsal and recovery measurements belong to TASK-010C.

## Verification on 2026-12-25

- `just test-storage` passed on disposable PostgreSQL 17.12. DDL rollback and fresh apply, distinct identities, worker metadata restrictions, missing scope, cross-operation FK, same-session reuse after commit/rollback/drop, aborted commit, source uniqueness, digest corruption, wrong parent, competing append, oversized attribute and keyset assertions passed.
- Runtime `EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF, SUMMARY OFF)` on 4,098 scoped events plus one other operation returned Limit → Result → Index Only Scan using events_timeline, 20 rows, one loop, 20 heap fetches. The index condition covered operation and the time/ID pair. The adapter also loaded the page and verified the first digest. No throughput claim.
- `just check test test-integration test-e2e` passed including contract, formatting, strict Clippy, lint, typecheck, build, 11 domain tests, compile-fail example, two server tests, two Vitest tests, both probes and two Chromium tests. The initial read-only Cargo cache and just runtime directory errors were resolved using a populated cache and temporary runtime directory. Used temporary Chromium libraries verified against Ubuntu package hashes.
- `docker compose up -d --wait --wait-timeout 120 db`, `just test-db`, `docker compose down --volumes` passed in a dedicated disposable Compose project. Both ignored database tests ran separately. `just security-audit` passed for Cargo and pnpm.
- Independent review under [03-review](../../prompts/03-review.md) prompted database attribute bounds, valid deterministic UUIDv7 fixture rows with matching digests and a wrong-parent regression test. Independent review agent approved the revised implementation, tests and recovery notes at 59e295f. [PR #3](https://github.com/codesuxs/muninn/pull/3) tracks hosted checks. Merge requires both checks to pass.
