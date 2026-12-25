# TASK-001 · Domain model

2026-12-25 · [Task](../../tasks/001-domain-model.md) · FR-01–03 · [logical schema](../schemas/data-model.md) · [REST design](../api/rest.md). Accepted ADRs [0002](../adr/0002-modular-monolith.md), [0004](../adr/0004-transactional-outbox.md), [0005](../adr/0005-event-model.md), [0006](../adr/0006-operation-isolation.md), [0007](../adr/0007-collaboration.md), [0009](../adr/0009-identity.md) and [0011](../adr/0011-api.md).

## Plan

The owner confirmed TASK-000 integration. SSH fetch verified PR #1 at e674a0b, with the same tree as the tested foundation. Started task/001-domain-model there using existing external Git metadata because the workspace .git mount is empty. No domain or application crates existed.

- [x] Register crates/domain and crates/application in Cargo.toml and Cargo.lock. Keep runtime dependencies independent of transports and persistence.
- [x] Implement bounded domain values, scoped immutable originals, request/source identities, attribution and optimistic annotation/correction revisions. Define asynchronous repository and transaction ports.
- [x] Exercise public invariants from tests/unit, including mismatched operations and stale edits. Document decisions in docs/schemas and review the delta.
- [x] Run the TASK-000 gates and record results here. Request independent review and stop before TASK-002.

Risks include ambiguous canonicalization, timestamp rounding, accidental logging and unbounded history reads. Keep a single revision per value, reject lossy timestamps, and avoid debugging sensitive text. No migration, API change or deployment. Roll back both crates, workspace registration, tests and schema notes together. TASK-002 owns persistence after integration. STATUS.md remains with the integration owner per PLANS.md.

## REVIEW · 2026-12-25

[Domain choices and rollback](../schemas/domain.md). Internal v1 uses sorted string attributes, typed UUIDv7 IDs, exact UTC microseconds and separately scoped request/source keys. No HTTP or SQL in either crate. The single external domain dependency is the already locked sha2 0.11.3 (MIT OR Apache-2.0), now direct with default features disabled. Cargo.lock only adds local packages. The first offline resolution requested uncached const-oid through unused default features. Explicitly matching the existing feature set resolved it. The first test compile found temporary borrow lifetimes in a fixture helper. Explicit argument types fixed it.

Local verification on the TASK-000 host with the pinned tools and temporary caches. All commands below passed after those fixes.

| Command | Result |
|---|---|
| `cargo check --offline --workspace`, `cargo tree --locked -p muninn-application` | Local crate wiring and dependency direction verified. |
| `cargo test --locked -p muninn-domain`, `cargo test --locked -p muninn-domain --doc` | 11 public API tests plus one compile-fail example rejecting replacement through the original accessor. Cross-operation references, stale edits, overflow, field and timestamp bounds, attribution, identity and canonical bytes covered. SHA-256 fixture independently calculated with Python hashlib. |
| `just check test test-integration test-e2e security-audit` | Generated contract matched. rustfmt, Clippy with warnings denied, ESLint, strict TypeScript and Vite passed. Workspace passed 11 domain tests, one compile-fail example and two server tests. Two Vitest and two Chromium tests passed. Both HTTP probes returned 204. Cargo and pnpm audits passed. |
| `docker compose up -d --wait --wait-timeout 120 db`, `just test-db`, `docker compose down --volumes` | TASK-000 PostgreSQL smoke test skipped by the ordinary suite passed separately. Used deploy/compose/compose.yaml with disposable project muninn-test-001-2 and a random password. Only that project's test resources were removed. |

**Not run** on hosted CI. No database implementation, operation endpoints or membership rules exist in this slice. Persistence concurrency and policy tests belong to later tasks. The benchmark remains deferred to TASK-005.

**Independent review requested** using [03-review](../../prompts/03-review.md) against e674a0b. Review the internal field bounds and canonical representation before persistence. Reviewer disposition and integration pending. The owner authorized committing and opening a pull request. TASK-002 remains out of scope.
