# TASK-011: Search

Milestone: M5 | State: NOT STARTED

## Objective
Support structured and lexical retrieval.

## Dependencies
TASK-010C

## Owned scope
crates/search, scoped indexes and projection migrations, server routes, web search UI.

## Requirements
Allowlisted structured filters and PostgreSQL text retrieval; index scope, rank/tie ordering and query bounds; show freshness; measure selective query plans.

Test rebuild, correction and deletion propagation, stale indicators and selective retrieval latency.

## Out of scope
Vector retrieval, external search engine. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Known synthetic queries retrieve expected IDs.
- [ ] operation isolation including counts.
- [ ] query limits.
- [ ] explain on seeded data.
- [ ] no arbitrary SQL.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-011.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
