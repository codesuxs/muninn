# TASK-000: Repository Foundation

Milestone: M0 | State: NOT STARTED

## Objective
Establish approved architecture and reproducible empty application workspace.

## Dependencies
Owner approval of architecture and separate authorization to implement this task. No task dependencies.

## Owned scope
Root build configs, docs/DECISIONS.md verification, toolchain notes, apps/server, apps/web, minimal CI, deploy/compose development database profile and initial contract artifact.

## Requirements
Verify recorded owner dispositions and separate task authorization; pin compatible toolchain and dependency versions; create minimal bootable API health route and UI shell; define just dev/check/test/test-integration/test-e2e/benchmark/security-audit; create Compose DB dev profile and CI smoke checks; define migration and OpenAPI ownership.

Verify Rust MSRV, Axum/Tower/HTTP, SQLx/PostgreSQL/TLS, OpenAPI tooling, Node/pnpm/Vite, React/TanStack, browser and CI compatibility. Record direct/transitive licenses, images, assets and distribution review. Pin lockfiles and verify clean install, generated schema drift checks, runner and tool availability.

## Out of scope
Application behavior beyond health, production deployment. No unrelated refactors or unapproved contract/dependency changes.

## Acceptance criteria
- [ ] Fresh checkout builds on recorded host.
- [ ] health and UI smoke pass.
- [ ] format/lint/type checks run.
- [ ] demo startup documented.
- [ ] no secrets or unused external services.
- [ ] Relevant unit, integration and negative authorization tests executed where applicable; actual results recorded.
- [ ] Scope reviewed; documentation and migration/rollback notes updated; independent review requested.

## Validation and stopping point
Use AGENTS.md and PLANS.md; record exact commands/results in docs/plans/TASK-000.md.
Run applicable repository quality gates and targeted acceptance tests. Record failures and NOT RUN checks; do not fabricate success.
Stop at this task boundary. Report criteria, artifacts, test evidence and blockers. Do not merge without approval.
