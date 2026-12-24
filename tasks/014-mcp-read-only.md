# TASK-014: Mcp Read Only

Milestone: M7 | State: NOT STARTED

## Objective
Expose compact permission-aware analytical tools.

## Dependencies
TASK-011, TASK-013

## Owned scope
crates/mcp, server composition, docs/api/mcp.md, tests/security.

## Requirements
Verify compatible SDK and transport; implement typed read-only operations sharing policy; default limits, output schemas and redaction; audit usage; feature flag disabled by default.

Own shared operation summary and aggregation services. Test lexical tools with no model and enforce field redaction and aggregate budgets.

## Out of scope
Autonomous agents, external model calls. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Tool schemas validated.
- [ ] all tools reject cross-operation and revoked access.
- [ ] bounded outputs.
- [ ] injection-like text treated as data.
- [ ] no direct SQL or mutations.
- [ ] core works with MCP off.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-014.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
