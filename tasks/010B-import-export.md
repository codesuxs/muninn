# TASK-010B: Import and Export

Milestone: M4 | State: NOT STARTED

## Objective
Use bounded versioned JSONL/CSV with provenance and scoped retry semantics.

## Dependencies
TASK-010A

## Owned scope
apps/web, packages/api-client, ingestion and reporting services, worker handlers, server routes, job migrations, contract and tests.

## Requirements
Define validation, partial-file behavior, progress, cancellation, error limits and recovery. Bind review to a filtered redacted snapshot. Audit artifact creation, expiry and download.

## Out of scope
External services, production operations and unrelated contract changes.

## Acceptance criteria
- [ ] Verify format round trips, bounded malformed input, clear errors and safe CSV formula handling.
- [ ] Test interrupted imports, duplicate retries and filter/size limits.
- [ ] Reject cross-operation export and revoked execution/download. Verify approval invalidation, cancellation and cleanup.
- [ ] Record applicable unit, integration, negative authorization and E2E results, rollback notes and independent review request.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-010B.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
