# TASK-008: Web Event Explorer

Milestone: M3 | State: NOT STARTED

## Objective
Deliver usable collaborative event browser and operations UI.

## Dependencies
TASK-007

## Owned scope
apps/web, packages/api-client, packages/ui, e2e tests.

## Requirements
Generate typed REST client; implement enrollment/login flow, operation picker, virtualized event table, filters, pagination, event details, annotation editing and live incremental updates; distinct accessible design.

Require independent wireframe approval and documented browser/accessibility targets. Test manual entry, manager operations and membership UI, saved views, chronological navigation, correction history, focus and recovery on revocation.

## Out of scope
Graph, report editor, model UI. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] E2E create/view/annotate within authorized operation.
- [ ] other operation invisible.
- [ ] conflicts and disconnect handled.
- [ ] keyboard navigation and visible rendering tested.
- [ ] build/typecheck pass.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-008.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
