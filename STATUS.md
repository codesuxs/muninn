# Implementation status

Integrated through TASK-008. Branch-specific work is tracked in docs/plans.

States: NOT STARTED / PLANNED / IN PROGRESS / BLOCKED / REVIEW / DONE. DONE requires evidence and integrated review.

| Milestone | State | Evidence |
|---|---|---|
| M0 | DONE | [Planning](docs/plans/M0.md) and [foundation](docs/plans/TASK-000.md) integrated. |
| M1 | DONE | [Domain model](docs/plans/TASK-001.md), [storage](docs/plans/TASK-002.md) and [authentication](docs/plans/TASK-003.md) integrated. |
| M2 | DONE | [Ingestion](docs/plans/TASK-004.md) and [durable workers](docs/plans/TASK-005.md) integrated. |
| M3 | DONE | [Queries and live replay](docs/plans/TASK-006.md) and [revisions](docs/plans/TASK-007.md) and [web explorer](docs/plans/TASK-008.md) integrated. |
| M4 | NOT STARTED | — |
| M5 | NOT STARTED | — |
| M6 | NOT STARTED | — |
| M7 | NOT STARTED | — |
| M8 | NOT STARTED | — |

Next is TASK-009, scoped evidence storage.

## Integration ledger
Add date, task ID, commit/PR ref, accepted criteria, test commands/results, known limitations, reviewer, and next task for each integration. Do not mark unavailable tests passed.

2026-12-24 · M0 planning · c9862bd · Owner approved the architecture and independent planning re-review passed. The temporary Python document check recorded in docs/plans/M0.md validated 21 tasks, eight profiles, 12 FR mappings, 12 ADRs and 29 links. Git metadata in the supplied workspace was unavailable, so this history begins with a portable planning snapshot. No application checks at this stage. Next task is 000.

2026-12-25 · TASK-000 · PR #1 e674a0b · Owner merged the foundation after both CI checks passed. No formal GitHub review recorded. Local and hosted foundation checks including PostgreSQL passed. See the task ledger for commands and distribution limits. Next was TASK-001.

2026-12-25 · TASK-001 · PR #2 fb44979 · Independent review agent approved e0e71c6. Both CI checks passed. Local `just check test test-integration test-e2e security-audit` and `just test-db` passed including 11 domain tests and the immutability compile test. TASK-002 must enforce atomic appends, verify stored digests and test transaction-local isolation.

2026-12-25 · TASK-002 · [PR #3](https://github.com/codesuxs/muninn/pull/3) · Independent review agent approved 59e295f after fixes. Local `just check test test-integration test-e2e security-audit`, `just test-db` and `just test-storage` passed. Verified transactional migration, forced row policies, pool reuse, rollback, scoped references, concurrent revisions, digest checks and indexed pagination. Worker discovery used a synthetic queue. TASK-003 must authorize actors before opening scoped transactions.

2026-12-25 · TASK-003 · 8afa421 · Independent agent approved the implementation and contract after re-review. Local `just check test test-integration test-e2e test-storage`, `just test-security`, `just test-db` and `just security-audit` passed. Verified explicit enrollment, session and token revocation, cross-operation denials, concurrent final-manager protection, archived permissions, redaction and offline recovery. Keep deployment private. TASK-004 owns stable source binding, batch writes and ordered changes.

2026-12-25 · TASK-004 · fe14a52 · Independent review approved after source, rotation and startup fixes. Local just check, test, test-integration, test-e2e, test-db, test-storage, test-security, test-ingestion and security-audit passed. Verified ordered transactional batches, idempotent retries, revocation, overload and injected disk-full rollback. TASK-005 owns queue consumption and crash recovery.

2026-12-25 · TASK-005 · 1efa311 · Independent review approved. All local checks including just test-workers and just benchmark passed. The M2 fixture preserved 3,400 acknowledged events across API restart and recovered a killed lease. Single worker drain throughput remains a scaling risk. TASK-006 owns live replay and scoped queries.

2026-12-25 · TASK-006 · f80d88c · Independent review approved. All local gates including just test-queries and the restart benchmark passed. Verified scoped cursors, snapshot watermark, expired and gapped replay, stream limits and revocation, and private views. Other replicas use a one-second poll fallback. TASK-007 owns annotation and correction writes.

2026-12-25 · TASK-007 · 4fdc412 · Independent review approved. Local gates including just test-revisions and just benchmark passed. Verified conflict handling, ownership, idempotent creation, transactional rollback, replay and immutable originals. TASK-008 owns explorer integration.

2026-12-25 · TASK-008 · d11a0fc · Independent review approved. Local gates including six authenticated Chromium scenarios passed. Verified operation isolation, keyboard and narrow layouts, live edit conflicts, membership changes, revocation and reconnects. Firefox, Safari and manual assistive technology remain unverified. TASK-009 owns evidence storage.
