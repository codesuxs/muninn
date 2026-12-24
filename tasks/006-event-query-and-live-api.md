# TASK-006: Event Query And Live Api

Milestone: M3 | State: NOT STARTED

## Objective
Expose scoped event query and resumable live updates.

## Dependencies
TASK-005

## Owned scope
apps/server, application query module, storage-postgres, saved-view migration, contract artifact, tests.

## Requirements
Implement typed filters, cursor pagination, stable sort, page limits, projection freshness, SSE replay/resync and revoked membership behavior; finish event query contracts for clients.

Own private saved-view migration and timeline contract. Test scoped views, initial watermark, concurrent replay handoff, late observations, non-event mutations and bounded slow subscribers. Record page and live latency.

## Out of scope
Browser UI, graph traversal. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Two-operation list/detail/stream tests.
- [ ] invalid cursor rejected.
- [ ] deterministic pages.
- [ ] reconnect catch-up.
- [ ] cursor expiry resync.
- [ ] no leaked counts.
- [ ] query fixture timing recorded.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-006.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
