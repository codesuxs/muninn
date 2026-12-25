# TASK-003 · Authentication and authorization

[Assignment](../../tasks/003-authentication.md) · FR-01, FR-08 · [ADR-0006](../adr/0006-operation-isolation.md), [ADR-0009](../adr/0009-identity.md), [ADR-0011](../adr/0011-api.md) · [REST](../api/rest.md) · [capabilities](../schemas/data-model.md)

TASK-002 merged at 0b1367c. The current server exposes only two probes. The storage adapter scopes a trusted actor but cannot authenticate one. No operation membership, registration, or login routes exist.

## Approved scope

Own crates/application/src/auth.rs and module registration, apps/server, migrations/0002_identity.sql, tests/security, test wiring in tests/integration/run.sh, Justfile and .github/workflows/foundation.yml, Cargo.lock, schemas/openapi-v1.yaml, this ledger and the integration entry in STATUS.md. Leave 0001 and domain types unchanged.

- [x] Review contract, dependencies, recovery and grants before changing shared artifacts.
- [x] Add default-deny policy tests for every role, capability and archived state.
- [x] Add one-time installation bootstrap, admin enrollment and recovery, password login, bearer logout, operation creation with initial manager, membership management, service tokens and scoped audit.
- [x] Test separate operations, removal, expiry, bad credentials, body limits, final manager races, archive transitions and redaction on disposable PostgreSQL. Generate OpenAPI from the DTOs.
- [x] Run `just check test test-integration test-e2e security-audit`, `just test-db test-storage` and the security suite. Request independent review. Hosted checks must pass before integration.

Plan a single transactional migration after 0001. Keep the server in probe-only mode without configuration. Stop traffic before rollback, revert binaries, preserve identity and revocation records, and use a reviewed forward repair. Never restore a stale access grant or expose the service before reconciliation. Test only on fresh synthetic data.

Do not log request bodies or credentials. Limit password work, pool waits, query duration, input and result sizes. Use explicit role checks and operation-scoped transactions. Revoke dependent tokens and guard final-manager transitions under locks. TASK-004 owns ingestion and ordered changes. No public deployment.

## REST v1

All paths relative to /api/v1. JSON bodies capped at 8 KiB. Responses with secrets are one-time, no-store, and delivered only over protected channels. Use Authorization Bearer exclusively. Reject duplicate headers and never read credentials from cookies, query strings or URLs. Use machine-readable errors with safe messages and request IDs. List queries cap at 50 with exclusive cursors. No automatic permissions for a system administrator.

| Route family | Caller and fields |
|---|---|
| Local bootstrap and final-manager recovery | Offline operator only, no network route. Create exactly one administrator, recover only an existing verified account. Record actor, target, action, outcome and time. |
| POST /enrollments, POST /recoveries | Admin session issues single-use code for a new login with explicit creation flag or for an existing account. Rotate prior codes on recovery. |
| POST /enrollments/complete, POST /recoveries/complete | Code and new password. Consume once within 15 minutes. Invalidate old credentials after reset. |
| POST /sessions, GET and DELETE /session | Login and password for issuance, current 8-hour bearer for inspection or logout. |
| GET and POST /operations | Active memberships only. Explicit creation flag and validated name to create. Grant first manager atomically. |
| GET /operations/{op}, POST /operations/{op}/archive and /reopen | Authorized metadata readers, manager transitions only. |
| GET /operations/{op}/members, PUT and DELETE /operations/{op}/members/{target} | Manager only. Assign one of manager, contributor or viewer. Revoke dependent tokens on removal or demotion. |
| GET and POST /operations/{op}/tokens, DELETE /operations/{op}/tokens/{target} | Manager only. One operation and one of read or ingest, maximum 30 days. Never list secrets or hashes. |
| GET /audit, GET /operations/{op}/audit | Admin sees installation records only. Managers see only their operation. No raw inputs. |

A manager may administer membership, issue and revoke tokens and review audit records. Contributors may submit, annotate and correct, editing only their own revisions. Viewers may read operation metadata and observations. Ingest tokens only submit. Read tokens see metadata and observations only. No implicit evidence download, retention, export delivery or quarantine approval. Keep privileged future capabilities closed pending the owning feature's review. Archived operations permit authorized reads, revocation and manager reopen.

## Activation and recovery

On 2026-12-25 the owner approved the REST additions, auth migration, dependency families and least-privilege policy. The owner delegated subsequent technical reviews and authorized integration after independent review and green checks.

Apply [0002](../../migrations/0002_identity.sql) as muninn_migration with `psql -X -v ON_ERROR_STOP=1 --single-transaction -f migrations/0002_identity.sql` after [TASK-002 setup](TASK-002.md). Take and verify the restricted backup first. No data backfill. Keep the site offline during bootstrap or recovery. Set MUNINN_MIGRATION_URL only for the trusted local operator process. Require a verified database certificate outside numeric loopback. Use a protected input descriptor for a single-line password, never command arguments, history, terminal echo or HTTP logs.

- Run `muninn-server bootstrap LOGIN` once. Administrator creation does not grant operation creation. Use 3–64 lowercase ASCII letters, digits, dots, underscores or hyphens for logins. Passwords require 15 characters through 256 UTF-8 bytes. Use unique generated secrets. Argon2id uses a fresh 16-byte salt and the pinned library defaults of 19 MiB, two iterations and one lane.
- Verify the recipient out of band before issuing enrollment or recovery codes. Deliver the code privately. Repeat enrollment with the same creation flag to replace an unused code. A completed reset invalidates all previous sessions and issued tokens through the account generation. Administrative password recovery is privileged and can confer control of the recovered account. Review each reset in installation audit.
- After operator identity verification use `muninn-server recover-admin LOGIN` with a new protected password or `muninn-server recover-manager OPERATION_UUID USER_UUID` for an approved existing account. Check the audit, manager list and old credential rejection before reopening. Offline records identify the migration principal via the database-controlled offline flag. Correlate with host operator records. No automatic administrator content grants.
- Remove migration credentials from the runtime environment. Set MUNINN_DATABASE_URL for muninn_runtime and start `muninn-server` without arguments. Keep it loopback-only behind TLS. Clients must keep credentials in memory. No cookies are accepted. Use protected channels and suppress authorization headers, bodies and secrets from access logs. The unconfigured foundation probes remain available in development.
- Runtime limits are 12 database connections with a three-second pool wait, 64 simultaneous API requests, a 12-second request timeout and two concurrent blocking Argon2 calls. Apply deployment rate limits before any wider exposure. Token metadata remains readable to managers on archived operations to support revocation. Audit pages use descending UUIDv7 IDs to avoid global sequence disclosure, other lists ascend. Continue with the last ID in `after`.

## Local evidence

- `just test-security` passed on disposable PostgreSQL with 0001 and 0002. The Axum router exercised two operations, every operation route with an outsider and ungranted administrator, code replacement, one-use recovery, malformed and expired credentials, dependent token invalidation, audit redaction and archived revocation. Two simultaneous manager self-removals returned one success and one 409 with exactly one manager remaining. Moving outsider denials to installation audit filled its first page. The initial single-page bootstrap assertion failed, then passed with cursor traversal and strict ordering checks.
- `just check test test-integration test-e2e test-storage` passed including contract generation, formatting, Clippy, lint, typecheck, build, application permission matrix, 11 domain tests, compile-fail example, two server tests, two Vitest tests, both probes, two Chromium checks and the isolated storage suite. `just test-db` passed in a separate disposable Compose project. `just security-audit` passed for Cargo and pnpm.
- `cargo metadata --locked --format-version 1` and `cargo tree --locked -p muninn-server` reviewed. The new locked crates declare MIT or Apache-2.0 options, including ryu with an Apache-2.0 option. SQLx resolves optional MySQL and SQLite packages in Cargo.lock but neither backend appears in the server dependency tree. No distribution approval. The generated OpenAPI 3.1 document uses JSON syntax in the existing YAML path.

Independent review approved the implementation and contract after corrections to pending enrollment rotation, nonmember audit isolation, authorization before locking, archived token inventory, future capability defaults, database TLS and DTO constraints. Added the suggested duplicate Authorization header and offline administrator recovery regressions. Re-ran `just test-security` and `just check` successfully. Implementation commit 8afa421. Merge contingent on both hosted runs passing.
