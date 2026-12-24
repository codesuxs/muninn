# TASK-007: Annotations

Milestone: M3 | State: NOT STARTED

## Objective
Add collaborative annotations with auditable versions.

## Dependencies
TASK-006

## Owned scope
application annotation module, scoped routes, revision migrations, tests.

## Requirements
Implement create/update with expected_version, revision history, change notification, authorization; preserve originals.

Own correction revisions, routes and history. Test expected_version conflicts, actor permissions, preservation of canonical originals and transactional replay for annotations and corrections.

## Out of scope
CRDT, report editor. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Two concurrent edits produce one successful update and explicit conflict.
- [ ] history reproducible.
- [ ] original unchanged.
- [ ] unauthorized edits rejected.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-007.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
