# TASK-004: Event Ingestion

Milestone: M2 | State: NOT STARTED

## Objective
Commit validated observations and outbox records durably.

## Dependencies
TASK-003

## Owned scope
crates/ingestion, application, storage-postgres, server routes, ingestion and ordered change migrations, tests/integration.

## Requirements
Implement atomic batch semantics, scoped caller/source idempotency, digest mismatch conflict, bounds, backpressure and metrics; no synchronous enrichment.

Own source, retry, checkpoint, change-log and outbox migrations. Freeze digest inputs, limits and expiry. Test mixed source duplicates, missing IDs, revoked retries, disk-full rollback and atomic audit/change/outbox visibility.

## Out of scope
Worker processing, AI, UI. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Authorized batch persists and acknowledges after commit.
- [ ] unauthorized rejected.
- [ ] duplicate retry returns same IDs.
- [ ] changed digest conflict.
- [ ] failure rollback no orphan jobs.
- [ ] concurrent submissions and oversized batches tested.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-004.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
