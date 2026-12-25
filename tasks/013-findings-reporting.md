# TASK-013: Findings Reporting

Milestone: M6 | State: NOT STARTED

## Objective
Create reviewed findings and exports grounded in evidence.

## Dependencies
TASK-010C

## Owned scope
application reporting module, server, migrations, apps/web, e2e tests.

## Requirements
Implement versioned draft/review states, evidence/event links, reviewed export with redaction, streaming output and audit; no automated publication.

Own versioned report drafts and review transitions independent of graph. Test stale approvals, revisions, redacted snapshots and deleted support.

## Out of scope
AI generation, external publishing. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Scoped finding lifecycle E2E.
- [ ] missing/deleted reference handled.
- [ ] authorized review required.
- [ ] export traceable.
- [ ] unauthorized access rejected.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-013.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
