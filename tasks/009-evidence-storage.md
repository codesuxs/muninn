# TASK-009: Evidence Storage

Milestone: M4 | State: NOT STARTED

## Objective
Implement scoped artifact lifecycle and integrity.

## Dependencies
TASK-005

## Owned scope
crates/storage-object, evidence module, migrations, worker reconciliation, server routes, storage/security integration tests.

## Requirements
Filesystem adapter with safe generated keys, staging and hash streaming, quotas, quarantine, explicit state transitions, orphan reconciliation, metadata and authorized streaming download; optional S3 deferred.

Own worker reconciliation and review routes. Test manual quarantine grants, transactional availability changes, access audit, interrupted transitions, quota races, disk exhaustion, orphan cleanup and measured streaming resource use.

## Out of scope
Remote storage provider, active file execution. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Fixture hash matches streamed download.
- [ ] size limit and traversal attempts rejected.
- [ ] staged state recovery.
- [ ] duplicate object handling scoped.
- [ ] unauthorized read denied.
- [ ] no executable previews.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-009.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
