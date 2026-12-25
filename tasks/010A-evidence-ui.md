# TASK-010A: Evidence UI

Milestone: M4 | State: NOT STARTED

## Objective
Show quarantine state, review controls and safe authorized download.

## Dependencies
TASK-008, TASK-009

## Owned scope
apps/web, packages/api-client, evidence link service and routes, scoped link migration, e2e tests.

## Requirements
Link evidence to events under shared policy.

## Out of scope
External services, production operations and unrelated contract changes.

## Acceptance criteria
- [ ] E2E attach and download with verified hash.
- [ ] Reject cross-operation links and unavailable downloads.
- [ ] Test reviewer permissions, accessible status and access audit.
- [ ] Record applicable unit, integration, negative authorization and E2E results, rollback notes and independent review request.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-010A.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
