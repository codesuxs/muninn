# Implementation roadmap

See task files and branch plans for current status. A dependency must be integrated and accepted before dependent implementation begins. Approve M0 decisions and ADRs before TASK-000. M1–M2 are sequential shared-contract work; after that parallelize only nonoverlapping owned paths. Shared migrations and API schema require one owner at a time. Evidence TASK-009 can overlap with M3 only after contract ownership is coordinated. 014, 015 and 015A are independently optional. 015A requires separate approval. Add each enabled task as an integrated dependency of 016 and include it in 017. M7 can be skipped entirely.

| Task | Milestone | Dependencies | Work package |
|---|---|---|---|
| 000 | M0 | Owner approval | [Repository Foundation](tasks/000-repository-foundation.md) |
| 001 | M1 | 000 | [Domain Model](tasks/001-domain-model.md) |
| 002 | M1 | 001 | [Storage Layer](tasks/002-storage-layer.md) |
| 003 | M1 | 002 | [Authentication](tasks/003-authentication.md) |
| 004 | M2 | 003 | [Event Ingestion](tasks/004-event-ingestion.md) |
| 005 | M2 | 004 | [Durable Workers](tasks/005-durable-workers.md) |
| 006 | M3 | 005 | [Event Query And Live Api](tasks/006-event-query-and-live-api.md) |
| 007 | M3 | 006 | [Annotations](tasks/007-annotations.md) |
| 008 | M3 | 007 | [Web Event Explorer](tasks/008-web-event-explorer.md) |
| 009 | M4 | 005 | [Evidence Storage](tasks/009-evidence-storage.md) |
| 010A | M4 | 008, 009 | [Evidence UI](tasks/010A-evidence-ui.md) |
| 010B | M4 | 010A | [Import and Export](tasks/010B-import-export.md) |
| 010C | M4 | 010B | [MVP Deployment and Recovery](tasks/010C-mvp-recovery.md) |
| 011 | M5 | 010C | [Search](tasks/011-search.md) |
| 012 | M5 | 011 | [Entity Graph](tasks/012-entity-graph.md) |
| 013 | M6 | 010C | [Findings Reporting](tasks/013-findings-reporting.md) |
| 014 | M7 | 011, 013 | [Mcp Read Only](tasks/014-mcp-read-only.md) |
| 015 | M7 | 011 | [Optional Semantic Retrieval](tasks/015-optional-semantic-retrieval.md) |
| 015A | M7 | 013 | [Optional Cited Local Drafts](tasks/015A-optional-cited-drafts.md) |
| 016 | M8 | 012, 013 | [Retention Recovery And Hardening](tasks/016-retention-recovery-and-hardening.md) |
| 017 | M8 | 016 | [Benchmark And Release](tasks/017-benchmark-and-release.md) |

## Milestone gates
- M0: approved ADRs, versioned contracts and reproducible build/CI commands; health and UI smoke.
- M1: domain/DB/auth integration, negative operation isolation, explicit enrollment.
- M2: atomic ingestion, idempotency, crash recovery, bounded workers, baseline metrics.
- M3: usable authorized browser, annotations/conflicts, scoped cursor replay and E2E.
- M4: evidence integrity, safe lifecycle, basic scoped import/export; standalone MVP demo, authorized retention and verified database plus evidence restore.
- M5: search and evidence-backed graph accuracy, bounded queries, freshness and access tests.
- M6 may proceed alongside M5 after 010C. Require reviewed findings/report exports reproducibly linked to source records.
- M7: verify each enabled feature independently, including scoped read-only MCP, measured semantic retrieval or separately approved cited drafts.
- M8: restore rehearsal, retention, security tests, release and repeatable benchmark results.

## Integration
Use separate worktrees after shared contracts settle. One migration owner per overlapping area; workers and frontend use committed contracts. Do not edit STATUS.md concurrently; record branch-local results in plans and consolidate on integration. Independent reviewer checks actual diff and test evidence; owner approves merge. Feature flags isolate optional subsystems. Document deferred work rather than implementing it out of scope.

## Requirement owners

| Requirement | Tasks accountable for acceptance |
|---|---|
| FR-01 | 001–003, 008 |
| FR-02 | 004–005, 008 |
| FR-03 | 001, 007–008 |
| FR-04 | 006–008 |
| FR-05 | 009, 010A |
| FR-06 | 005, 011–012 |
| FR-07 | 013 |
| FR-08 | 000, 003–005, 010C, 016 |
| FR-09 | 014 if enabled |
| FR-10 | 015 and separately deferred 015A |
| FR-11 | 000, 005, 010C, 016 |
| FR-12 | 010B |

## Shared ownership

000 establishes OpenAPI generation. Each route owner updates its DTOs, versioned artifact and negative tests under one API owner at a time. 008 establishes client generation. Subsequent client changes regenerate from integrated contracts. 001 owns domain and logical schema, 002 coordinates migration sequence, 003 owns policy. 004 owns ordered writes, 005 consumes them and 006 owns replay. 009 owns evidence lifecycle. 010B owns exchange formats. 014 owns MCP. 005 establishes benchmark fixtures and 017 consolidates results.

Task-specific acceptance additions include ownership of the listed tests, contracts and migrations. Identify exact paths and reserve shared changes before branching. Never rewrite integrated migrations. Review compatibility, upgrade sequencing and rollback before changing a shared artifact. Rehearse restoration for irreversible transformations. Integration owner alone updates STATUS.md after independent review and owner authorization.
