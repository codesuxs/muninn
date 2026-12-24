# Product specification

## Objective
A minimal-dependency, self-hosted platform for authorized assessment teams and researchers to record, organize, search, review and report observations and evidence. Optimize interactive responsiveness, durable ingestion and reproducible evidence provenance. AI is optional, not a prerequisite.

## Personas
Administrator (configuration and enrollment); operation manager (membership, reviewed findings and exports); contributor (record observations and annotations); viewer (authorized reads); scoped ingestion service (submit only); scoped read-only analytical client.

## Functional requirements
| ID | Requirement |
|---|---|
| FR-01 | Explicit enrollment, operation creation, archival, membership and scoped role checks. |
| FR-02 | Manual/API observations: durable batched submission, validation and documented idempotency; source, observed and received times. |
| FR-03 | Original observations preserved; versioned annotations and corrections, with conflict detection and auditable history. |
| FR-04 | Virtualized event explorer with cursor pagination, typed filters, saved views, event details, chronological timeline and accessible live updates. |
| FR-05 | Evidence upload/download with streamed size limits, checksums, quarantine, provenance, scoped authorization and access audit. |
| FR-06 | Structured query and full-text search; incremental, evidence-backed entity/relationship projections; bounded graph traversal. |
| FR-07 | Findings and report drafts linked to evidence and event IDs; reviewed exports with redaction controls. |
| FR-08 | Administrative audit records, retention, backup and restoration, diagnostic health and telemetry. |
| FR-09 | Optional MCP tools with read-only bounded outputs and the same authorization layer; no arbitrary query execution. |
| FR-10 | Optional authorized semantic search and local inference, independently enabled; model output is a draft with citations. |
| FR-11 | Standalone Compose profile using application, PostgreSQL and local evidence storage; optional separate workers, object store and scalable profiles. |
| FR-12 | Import/export versioned JSONL and CSV with size limits, provenance and validation; migration/import only for authorized user-supplied records. |

## Non-functional requirements
- Correctness and durability first; no acknowledged event loss in controlled process-failure tests. Recovery from full storage loss requires restore, with documented RPO/RTO.
- Enforce operation isolation at application, DB policy, evidence, search, subscription and export boundaries; default deny; test negative cases.
- No dependency on public internet or AI for core logging after installation.
- Accessible keyboard navigation, responsive layout, understandable status/error feedback.
- Schema migrations, API versioning, deterministic synthetic fixtures, observable failures, reproducible build and benchmark instructions.
- Performance targets in BENCHMARKS.md are proposals, not measured guarantees.

## MVP
FR-01 through FR-05 and core FR-08, FR-11, FR-12 (basic import/export). FR-06 through FR-07 and FR-09 through FR-10 follow once core is stable. Production hardening spans all stages.

## Non-goals
Not a SIEM replacement, remote execution system, offensive automation, credential manager or unrestricted intelligence agent. No mandatory Kafka, Kubernetes, Redis, graph DB, vector DB, hosted model or search cluster. No exact reproduction of Clio UI or assets. No automated destructive actions or arbitrary SQL via model/API.

## Success
Fresh local installation; two isolated operations; contributor creates a record and annotation; viewer sees allowed data only; attachment hash verified; reconnect catches up; export matches filters and permissions; benchmark report and restore rehearsal documented. Expanded milestones add search, findings and AI with source references.

## M0 acceptance clarifications

- FR-01–04 include operation administration, manual entry, correction history, private saved views and keyboard-accessible timeline navigation. Define supported browsers and accessibility checks before 008.
- FR-05 requires a reviewer decision before release and access auditing. FR-08 and FR-11 require a working standalone installation and a demonstrated database plus evidence restore at MVP. Verify operation isolation and retained deletion policy after restore.
- FR-12 uses authorized user-supplied records. Bound import errors, preserve source identity and version formats. Tie export approval to a reproducible snapshot and redaction policy.
- FR-06–07 require stale projection indicators, deletion propagation and versioned report drafts. FR-09 and FR-10 have independent enablement and failure tests.
- Document limits, overload and disk-full behavior, offline prerequisites, upgrade compatibility and recovery procedures before the affected milestone. See [roadmap](ROADMAP.md) for ownership.
