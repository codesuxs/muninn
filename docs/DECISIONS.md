# M0 decision register · 2026-12-24

The owner approved the architecture review recommendations as a group. The following records the scope of that approval. [M0 ledger](plans/M0.md) tracks reconciliation separately from implementation.

| ID | Disposition and scope |
|---|---|
| D01 | Use Muninn provisionally pending naming review before publication. |
| D02 | Apache-2.0 selected for project planning. Confirm distribution notices and actual dependency licenses before publishing. |
| D03 | Standalone local-first Compose. No public exposure by default. |
| D04 | Linux amd64 first. Claim arm64 support only after build and smoke verification. |
| D05 | Stable Rust, Axum, Tokio, Tower, SQLx. |
| D06 | Strict TypeScript, React, Vite, TanStack Query/Table/Virtual. |
| D07 | PostgreSQL first. Verify and pin supported major in TASK-000. |
| D08 | Local filesystem evidence with manual authorized quarantine release. Defer S3 and scanners. |
| D09 | Explicit local enrollment and revocable sessions. Defer OIDC. |
| D10 | Capability matrix, shared application policy and scoped database enforcement. |
| D11 | Transactional per-operation checkpoints and resumable SSE. |
| D12 | Separate request retries from source deduplication. |
| D13 | Preserve originals with separately versioned corrections. |
| D14 | Explicit retention policy. Automatic destructive expiry disabled until configured. |
| D15 | Demonstrate restoration before MVP acceptance. |
| D16 | Independent REST v1 with generated OpenAPI and TypeScript client. No legacy API compatibility assumed. |
| D17 | Use expected_version and 409 for optimistic edit conflicts. |
| D18 | Independent opt-in MCP, semantic retrieval and future cited inference. No external inference by default. |
| D19 | Adopt revised roadmap including 010A–C and deferred 015A. |
| D20 | Original UI with separate owner wireframe review before 008. |

## Individual ADR dispositions

Accepted as proposed on 2026-12-24: 0001, 0003 and 0008 (boundary only).
Accepted with the reviewed revisions: 0002 (execution profiles), 0004 (ordering and leases), 0005 (corrections and retention), 0006 (isolation), 0007 (replay and conflicts).
Accepted architectural directions for new records: 0009 (identity), 0010 (evidence), 0011 (compatibility), 0012 (recovery). Implementation details outside the approved recommendations require review at the indicated task.

## Provisional inputs and remaining decisions

Plan for 5–20 active users, a 100-client benchmark, a 100 MiB starting attachment cap, 24-hour recovery point and 4-hour recovery time objectives. These are sizing assumptions pending measurements. Expected daily volume, retention durations, backup location/residency and per-operation quotas are unset. Obtain deployment values before enabling deletion or accepting operational recovery objectives in 010C. Specify a finite quota for the 009 test profile.

TASK-000 verifies versions, licenses, CI runner and supported platform. Confirm reference hardware before 005. Review bootstrap recovery and granular grants in 003, request byte limits and retry window in 004, stream replay window in 006, and format limits in 010B. No external provider, interoperability beyond authorized JSONL/CSV, model, optional extension or deployment is selected.
