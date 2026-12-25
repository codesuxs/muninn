# TASK-002: Storage Layer

Milestone: M1 | State: NOT STARTED

## Objective
Persist core records and transaction boundaries.

## Dependencies
TASK-001

## Owned scope
crates/storage-postgres, migrations, tests/integration.

## Requirements
Review logical schema; implement scoped composite keys/indexes, restricted runtime role and RLS strategy, repository transactions and test DB setup; document migrations and backup strategy.

Test distinct migration/runtime/worker identities, missing scope denial and restricted job discovery. Document ownership of future incremental migrations.

## Out of scope
Search, evidence objects, caching. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Clean migration succeeds.
- [ ] cross-operation FK rejected.
- [ ] pooled context cannot leak.
- [ ] rollback test.
- [ ] scoped list query deterministic.
- [ ] EXPLAIN recorded on fixture.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-002.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
