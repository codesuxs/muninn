# TASK-000 · Foundation

2026-12-24 · [Assignment](../../tasks/000-repository-foundation.md) · FR-08/11 · ADRs 0001–0003, 0011. Owner authorized proceeding after M0. Branch task/000-foundation from planning main. The supplied .git is read-only and empty. Portable history includes this working tree only.

## Plan

- [x] Establish a loopback health service, versioned health contract and tests in Cargo.toml, Cargo.lock, apps/server and schemas.
- [x] Add an accessible shell and smoke tests in apps/web, package.json, pnpm-workspace.yaml, pnpm-lock.yaml and playwright.config.ts.
- [x] Wire Justfile, deploy/compose, CI and toolchain notes. Run frozen installs, formatting, lint, tests, audits and browser checks.
- [x] Record actual results, review the changes and stop before 001.

No data migration or operation endpoints. Revert the task branch changes together to roll back. Preserve local database volumes. Avoid network exposure and default passwords. Keep health responses bounded and free of configuration. No production or external service changes. Resolve lockfiles and verify versions before acceptance. Missing tools block the affected checks.

## Previous attempt · BLOCKED · 2026-12-24

Portable commit groups cover health/Compose, Cargo.lock, browser shell and CI. Additional owned files are eslint.config.js, tests/e2e/foundation.spec.ts, Justfile, .github/workflows/foundation.yml, docs/foundation.md and task status notes. The working repository mount has no writable Git metadata. The bundle starts from the visible planning snapshot and has no verified relationship to GitHub history. No push or merge.

### Checks completed

- Clean clone of both bundle refs, `git fsck --full` and `git diff --check main...HEAD` succeeded.
- `cargo fmt --all -- --check` and `cargo metadata --locked --offline --no-deps --format-version 1` succeeded with Rust 1.97.1. An isolated copy of the cached Cargo index allowed offline lock generation with Tokio 1.50.0. The newer candidate needed unavailable mio metadata. This is resolution evidence only.
- `rustc --edition 2024 apps/server/examples/openapi.rs -o /tmp/muninn-openapi` and `/tmp/muninn-openapi | diff -u schemas/openapi-v1.yaml -` matched. YAML parsing found both probes and CI triggers. `POSTGRES_PASSWORD=synthetic docker compose -f deploy/compose/compose.yaml config --quiet` succeeded with Compose 5.8.1.

### Checks blocked

- `cargo test --locked --workspace --all-features` failed downloading atomic-waker because registry DNS was unavailable. Offline test and `cargo clippy --locked --workspace --all-targets --all-features --offline -- -D warnings` also lacked crates.
- Node 24.21.0 and pnpm 12.4.2 were present. Online lock generation could not complete. Offline resolution lacked Playwright metadata. Removed the incomplete package-manager-only lock. `pnpm install --frozen-lockfile` and `pnpm audit` require the application lock. The CI frozen install will fail until resolved.
- `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm build` and `pnpm exec playwright test` lacked ESLint, vite/client types, Vitest, Vite and Playwright respectively. Revisit the deprecated ESLint candidate during resolution.
- `just --list` and `cargo audit` were unavailable. Docker daemon access was denied. No runtime health, browser, database startup, audit, license inventory, CI runner or performance verification. No operation authorization surface yet.

Next resolve the dependency and toolchain blockers in this branch, finish compatibility and license verification, run the full gates and obtain independent review. No acceptance, integration or start of 001.

## Resumed implementation · 2026-12-24

D01–D20 and accepted ADRs verified in [DECISIONS](../DECISIONS.md). The new owner request authorizes TASK-000. Tracked files matched portable task tip 1c69764 against main dc99952 using a temporary bare index. No active branch metadata. Keep STATUS.md for integration per ROADMAP and PLANS. Retain the paths and rollback above plus docs/licenses.md, a server compatibility test and web peer check. Resolve advisory findings in candidate pins, exercise SQLx on a disposable local DB, verify locked installs on a clean copy, run the Justfile gates, inspect the full delta and request independent review. Keep database tooling out of normal startup and limit extra dependencies to checks.

## REVIEW · local validation 2026-12-24

[Host, pins, startup, ownership and rollback](../foundation.md) · [License inventory](../licenses.md). Historical blockers above are superseded for local builds. Ubuntu 22.04.5 x86_64, Rust 1.97.1, Node 24.21.0. Used writable temporary Cargo, npm, pnpm and Playwright caches and temporary tool installs because home directories were read-only. No system installation required.

| Commands | Observed result |
|---|---|
| `git bundle list-heads muninn.bundle`, `git clone --bare muninn.bundle /tmp/m0-base`, `git --git-dir=/tmp/m0-base fsck --full` | Both refs present, objects verified. Bare HEAD defaults to unborn master. Used explicit task ref and temporary index only. |
| `cargo install --root /tmp/m0tools --locked just --version 1.46.0`, `cargo install --root /tmp/m0tools --locked cargo-audit --version 0.22.1`, `npm install --prefix /tmp/m0tools --global pnpm@12.30.1`, `just --list` | Installed and ran locally. npm skipped optional pnpm install scripts. No package-provided skills enabled. |
| `git --git-dir=/tmp/m0-base --work-tree=. checkout-index --all --prefix=/tmp/m0-export/` then `cargo build --locked --workspace && pnpm install --frozen-lockfile && pnpm build` | Passed on fresh export of the candidate index without target or node_modules. No new Git commit. |
| `cargo fetch --locked && pnpm install --frozen-lockfile && just check test test-integration test-e2e && just security-audit` | Passed on a separate clean source copy with an empty pnpm store. Details below. |
| `cargo run --quiet --locked -p muninn-server --example openapi \| diff -u schemas/openapi-v1.yaml -` | Exact match. Appending a comment in the temporary copy made `just contract` exit 1. Restored and passed. |
| `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `pnpm lint`, `pnpm typecheck`, `pnpm build` | Passed after correcting a Table options field found by TypeScript. |
| `cargo test --locked --workspace --all-features`, `pnpm test` | Two Rust tests passed (empty probes, POST rejected, operation route absent), one explicit DB test run separately. Two Vitest tests passed including combined TanStack render. Tenant authorization tests N/A until resource routes exist. |
| `just dev`, `just test-integration`, `pnpm exec playwright install chromium`, `pnpm exec playwright test` | Demo HTML and live 204 verified, interrupted demo. Both HTTP probes passed. Browser initially lacked libnspr4, libnss3 and libasound2. Extracted Ubuntu packages locally after checking APT SHA512 values. Both Chromium tests passed including 320px width. |
| `docker compose config --quiet`, `docker compose up -d --wait --wait-timeout 120 db`, `just test-db`, `docker compose down --volumes` | COMPOSE_FILE=deploy/compose/compose.yaml, isolated project muninn-check-000, random password. Missing password rejected. Fresh PostgreSQL 17.12 became healthy, verified TLS rejected plaintext, version query passed. Removed only disposable test resources. |
| `MUNINN_TEST_CA=/tmp/m0home/server.crt just test-db` | Passed separately on disposable DB with SSL enabled and a one-day self-signed server certificate for IP 127.0.0.1. No certificate or key in repo. |
| `cargo audit`, `pnpm audit` | Final scans clean. Initial web advisories included Tinypool, Vite, Vitest and pnpm. Replaced candidate pins. Resolved yanked pin-project-lite and unmaintained pin-utils via `cargo update -p pin-project-lite` and `cargo update -p hyper`. |
| `cargo metadata --locked --format-version 1`, `pnpm licenses list --json` | 175 external Rust and 144 installed web package versions reviewed. Clean web inventory matched. |
| `just benchmark` | Exit 1 as designed. No benchmark run before TASK-005. |

Inspected the candidate against portable main and the resumed delta against task/000-foundation. Checked for secrets, loopback bindings, generated files and dependency scope. SQLx and TanStack stay test-only. No migrations, operation behavior or external services added. Workflow YAML parsed, action v6 refs checked and local gates exercised. **NOT RUN** on GitHub-hosted ubuntu-24.04, so runner availability and timings remain unverified. No distribution clearance.

## Branch preparation

The owner authorized organizing and pushing the current work. SSH verified that GitHub main at ed80e79 contains only LICENSE and shares no ancestor with the portable bundle. The review branch starts at that upstream commit and carries the planning snapshot from portable main dc99952, followed by the completed TASK-000 changes. Earlier commit IDs in the planning evidence refer to the original bundle. The upstream MIT license is preserved unchanged. Resolve the difference from D02 before distribution.

**Independent review requested** under [03-review](../../prompts/03-review.md) for the full branch against GitHub main. The first commit imports planning. Review subsequent commits for TASK-000. Reviewer disposition pending. No integration, STATUS.md integration entry or TASK-001 work.
