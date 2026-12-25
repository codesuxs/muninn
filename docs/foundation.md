# TASK-000 local development

The foundation smoke command serves the sign-in page and health probes. For an authenticated disposable workspace, follow the [explorer demo](../README.md#try-the-explorer).

## Install and run

Tested on Ubuntu 22.04.5 Linux amd64 with Bash, curl, diff, Git, a C build toolchain, Rust 1.97.1 (declared floor and tested compiler), Node 24.21.0 and pnpm 12.30.1. Use the pinned installs in [foundation.yml](../.github/workflows/foundation.yml) including rustfmt, Clippy, just 1.46.0 and cargo-audit 0.22.1. The workflow targets Ubuntu 24.04. Registry access is needed for installation and audits.

From the repository root with ports 3000 and 5173 free, run

```sh
cargo fetch --locked
pnpm install --frozen-lockfile
just dev
```

Open http://127.0.0.1:5173 and run `curl -i http://127.0.0.1:3000/health/live` in another terminal. GET /health/live and /health/ready each return 204 with no body. Readiness covers the server process until runtime dependencies exist. Stop with Ctrl+C before testing.

```sh
pnpm exec playwright install --with-deps chromium
just check test test-integration test-e2e
just security-audit
```

The Playwright install may require administrator access for OS libraries. The smoke target is Chromium Headless Shell 161.0.8219.4 (revision 1260) on Linux amd64. Run `just test-explorer` for authenticated browser tests and `just benchmark` for the TASK-005 restart fixture.

## Optional development database

Docker Engine 29.10.2 and Compose 5.8.1 were tested. Use a new private password for a new volume. Reuse the original password for an existing volume. Keep it out of history, logs and version control.

```bash
export COMPOSE_FILE=deploy/compose/compose.yaml
read -rsp 'Development database password: ' POSTGRES_PASSWORD
export POSTGRES_PASSWORD
docker compose up -d --wait --wait-timeout 120 db
just test-db
docker compose down
unset POSTGRES_PASSWORD COMPOSE_FILE
```

The pinned PostgreSQL 17.12 development image binds 127.0.0.1:5432. Compose retains pgdata across shutdowns. SQLx 0.9.1 is test-only with Tokio and rustls (ring, WebPKI). The test expects verified TLS to reject the plaintext development profile and checks the major version via a separate plaintext connection. For an isolated TLS-enabled test instance at the same address, set MUNINN_TEST_CA to a trust certificate file. This requires a certificate valid for 127.0.0.1 and never falls back to plaintext. Never use the development bootstrap account for application traffic.

## Compatibility and ownership

Cargo.lock resolves Axum 0.8.9, Tokio 1.55.0, Tower 0.5.3, HTTP 1.5.0 and Hyper 1.13.1. The shell uses React 19.2.4, TypeScript 5.9.3 and Vite 8.4.5. Query, Table and Virtual are dev dependencies exercised together by a render test. See [dependency inventory](licenses.md) for exact versions and distribution limits.

TASK-000 owns the initial generated OpenAPI 3.1 artifact. The generator shares probe metadata with the router. Run `cargo run --locked -p muninn-server --example openapi > schemas/openapi-v1.yaml`, inspect the change and run `just contract`. Each subsequent route owner coordinates exclusive artifact changes and compatibility review. Derive schemas from the first structured DTO. TASK-008 owns client generation.

No migrations or tenant data exist here. TASK-002 coordinates migration ordering and separate database roles. Roll back by stopping the demo and Compose and reverting the foundation files and lockfiles together. Preserve volumes and never downgrade a database in place.
