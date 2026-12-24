# TASK-001: Domain Model

Milestone: M1 | State: NOT STARTED

## Objective
Implement typed operation, event, annotation, actor and identity domain models.

## Dependencies
TASK-000

## Owned scope
crates/domain, crates/application, tests/unit, docs/schemas.

## Requirements
Define invariants, typed errors, repository and transaction ports; distinguish originals from annotations; decide schema versioning, timestamps and idempotency value types.

Test canonical observation representation, source identity, timestamp precision, correction revisions, actor attribution and immutable history.

## Out of scope
Database, user interface. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Unit tests for invalid timestamps/IDs, bounded event fields, immutable originals and annotation version conflict.
- [ ] domain independent of HTTP/DB.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-001.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
