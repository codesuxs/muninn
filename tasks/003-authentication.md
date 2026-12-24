# TASK-003: Authentication

Milestone: M1 | State: NOT STARTED

## Objective
Implement explicit enrollment and operation-scoped authorization.

## Dependencies
TASK-002

## Owned scope
crates/authorization or application auth module, apps/server, auth migrations (exclusive ownership), tests/security.

## Requirements
Implement approved auth mechanism, enrollment, session/token lifecycle, CSRF if cookies, membership and capabilities; add scoped service token flow; audit admin and membership changes; finalize auth API contract.

Own operation creation, archive/reopen, final-manager and account recovery, audit visibility and membership administration. Test the complete capability matrix, scoped token revocation and archived write policy.

## Out of scope
External identity provider unless approved, public deployment. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Two-operation negative tests across all exposed endpoints.
- [ ] revocation verified.
- [ ] system admin not implicit content reader.
- [ ] expired/malformed token rejected.
- [ ] audit redacted.
- [ ] no shared default password.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-003.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
