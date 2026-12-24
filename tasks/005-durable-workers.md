# TASK-005: Durable Workers

Milestone: M2 | State: NOT STARTED

## Objective
Process queued projections safely with retries and visibility.

## Dependencies
TASK-004

## Owned scope
apps/worker, apps/server embedded worker wiring, crates/event-processing, worker migrations, benchmarks, tests/integration.

## Requirements
Implement transactional leases, expiration/retry, idempotent projection writes, bounded concurrency, dead-letter and replay controls; consume the committed change log from 004 without assigning replay order in workers.

Own M2 benchmark fixtures and scripts. Fence stale lease writes, test gaps and record restart acknowledgement ledger, hot-operation checkpoint contention, throughput and worker lag.

## Out of scope
External brokers, semantic search. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Crash after lease recoverable.
- [ ] duplicate processing no duplicate projection.
- [ ] retry ceiling visible.
- [ ] overload bounded.
- [ ] storage-level checkpoint resume cannot miss concurrent commits. Verify standalone and separate worker modes. SSE reconnect belongs to 006.
- [ ] ingestion durable during worker outage within capacity, with explicit overload rejection at limits.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-005.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
