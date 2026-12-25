# TASK-015A: Optional Cited Local Drafts

Milestone: M7 | State: NOT STARTED

## Objective
Evaluate local generation of cited report drafts after separate owner approval of model, licensing and resource policy.

## Dependencies
TASK-013

## Owned scope
approved local inference adapter, application draft service, reporting UI and tests.

## Requirements
Use approved redacted inputs and scoped citations. Require human review. Enable independently of MCP and semantic retrieval.

## Out of scope
External services, production operations and unrelated contract changes.

## Acceptance criteria
- [ ] Test citation scope, deleted references and untrusted stored content.
- [ ] Verify no automatic publication or external calls.
- [ ] Verify core operation with model absent, disabled or failing.
- [ ] Record applicable unit, integration, negative authorization and E2E results, rollback notes and independent review request.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-015A.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
