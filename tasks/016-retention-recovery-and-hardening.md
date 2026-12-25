# TASK-016: Retention Recovery And Hardening

Milestone: M8 | State: NOT STARTED

## Objective
Verify deployment security, retention and restoration.

## Dependencies
TASK-012, TASK-013

Also require each enabled optional M7 task to be integrated before starting, as defined in ROADMAP.md.

## Owned scope
deploy/compose, app retention, backup scripts, docs, tests/security.

## Requirements
Extend the MVP retention workflow with derived-content purge, safe reconciliation and audit; document/verify backup restore and TLS, nonroot runtime roles, quotas, secret handling, health, multiarch build when runners available.

Repeat MVP recovery for each enabled optional feature and test disabled profiles, upgrade compatibility and residual backup policy.

## Out of scope
Kubernetes unless approved, destructive production operations. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Restore rehearsal with fixture checksums and permissions.
- [ ] deletion propagates to derived stores enabled in installation.
- [ ] secret scan/audit.
- [ ] negative authorization matrix.
- [ ] disabled optional subsystems do not block startup.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-016.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
