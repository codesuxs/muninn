# TASK-017: Benchmark And Release

Milestone: M8 | State: NOT STARTED

## Objective
Execute release acceptance and benchmark plan.

## Dependencies
TASK-016

## Owned scope
benchmarks, tests, CI, release docs, STATUS.md.

## Requirements
Run reproducible full suite; report ingestion/query/live/load, worker failures and recovery; compare approved baseline; review usability/accessibility; document measured targets and misses; release checklist with required approval.

Compare actual M2–M7 evidence on equivalent hardware and record enabled features and unresolved checks.

## Out of scope
Unapproved release/push, additional services. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Actual evidence for security, restore, benchmark and E2E.
- [ ] unresolved blockers clearly marked.
- [ ] all applicable checks pass or explicit target exception approved.
- [ ] no performance claims without data.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-017.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
