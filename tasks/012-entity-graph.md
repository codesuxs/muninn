# TASK-012: Entity Graph

Milestone: M5 | State: NOT STARTED

## Objective
Maintain incremental evidence-backed association views.

## Dependencies
TASK-011

## Owned scope
crates/entity-graph, projection migrations, worker, graph API, web graph UI.

## Requirements
Extract conservative asset/service/document associations from authorized structured observations; normalize with versioned rules; retain supporting references; incremental updates and bounded traversal; WebGL/lazy UI when justified.

Measure incremental projection lag and verify rebuild from surviving support records.

## Out of scope
Operational targeting, external graph database. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Repeated processing idempotent.
- [ ] supporting events visible.
- [ ] operation-scoped nodes/edges.
- [ ] bounded query and UI.
- [ ] correction/deletion projection behavior tested.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-012.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
