# TASK-015: Optional Semantic Retrieval

Milestone: M7 | State: NOT STARTED

## Objective
Evaluate optional local semantic retrieval for approved text.

## Dependencies
TASK-011

## Owned scope
search adapters, embedding worker, optional pgvector migration, benchmarks.

## Requirements
Provider interface, explicit opt-in, versioned embeddings of approved/redacted content, scoped retrieval and deletion propagation; compare lexical baseline with hybrid rank fusion on synthetic corpus; report filtered recall and model resource usage.

Integrate with MVP retention. Verify independent enablement without MCP and deletion during rebuild.

## Out of scope
Fine tuning, mandatory GPU, external vector database. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] No external calls by default.
- [ ] model outage leaves core functional.
- [ ] recall@k and latency recorded.
- [ ] no cross-operation snippets.
- [ ] retention deletes derived embeddings.
- [ ] source citation IDs preserved.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-015.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
