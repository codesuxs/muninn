# TASK-010C: MVP Deployment and Recovery

Milestone: M4 | State: NOT STARTED

## Objective
Deliver offline-capable standalone Compose with embedded processing, persistent database and evidence, least privilege, secret handling and TLS guidance.

## Dependencies
TASK-010B

## Owned scope
deploy/compose, application retention, storage adapters, worker reconciliation, backup scripts, docs, integration and security tests.

## Requirements
Implement the core retention matrix in SECURITY.md. Coordinate backup and isolated restoration. Document upgrade, rollback, residual retention, recovery objectives and policy inputs.

## Out of scope
External services, production operations and unrelated contract changes.

## Acceptance criteria
- [ ] Fresh standalone installation and two-operation MVP scenario succeed without external services.
- [ ] Restore synthetic database and evidence with checksums, access controls, interrupted upload recovery and deleted-content reconciliation.
- [ ] Verify authorized purge, denied deletion, disabled expiry, job/retry cleanup and artifact invalidation.
- [ ] Test post-backup deletion and membership/token revocation. Verify the restored service stays isolated if the reconciliation source is unavailable or incomplete.
- [ ] Measure recovery point and time against provisional objectives and record limitations.
- [ ] Record applicable unit, integration, negative authorization and E2E results, rollback notes and independent review request.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-010C.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
