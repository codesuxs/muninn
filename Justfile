set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

dev:
    #!/usr/bin/env bash
    set -eu
    cargo build --locked -p muninn-server
    ./target/debug/muninn-server &
    server=$!
    node node_modules/vite/bin/vite.js apps/web --host 127.0.0.1 --strictPort &
    web=$!
    trap 'kill "$server" "$web" 2>/dev/null || true' EXIT
    wait -n "$server" "$web"

contract:
    pnpm exec openapi-typescript schemas/openapi-v1.yaml -o packages/api-client/schema.ts --check
    node packages/api-client/generate.mjs --check
    cargo run --quiet --locked -p muninn-server --example openapi | diff -u schemas/openapi-v1.yaml -

check: contract
    cargo fmt --all -- --check
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
    pnpm lint
    pnpm typecheck
    pnpm build

test:
    cargo test --locked --workspace --all-features
    pnpm test

test-integration:
    #!/usr/bin/env bash
    set -eu
    cargo build --locked -p muninn-server
    ./target/debug/muninn-server &
    server=$!
    trap 'kill "$server" 2>/dev/null || true' EXIT
    for probe in live ready; do
        status=$(curl --retry 5 --retry-connrefused --max-time 3 --silent --show-error -o /dev/null -w '%{http_code}' "http://127.0.0.1:3000/health/$probe")
        kill -0 "$server"
        test "$status" = 204
    done

test-db:
    cargo test --locked -p muninn-server --test postgres -- --ignored

test-e2e:
    pnpm exec playwright test

benchmark:
    cargo build --release --locked -p muninn-server -p muninn-worker
    bash tests/integration/run.sh benchmark

security-audit:
    cargo audit
    pnpm audit

test-storage:
    bash tests/integration/run.sh

test-security:
    bash tests/integration/run.sh security

test-ingestion:
    bash tests/integration/run.sh ingestion

test-workers:
    bash tests/integration/run.sh workers

test-queries:
    bash tests/integration/run.sh queries

test-revisions:
    bash tests/integration/run.sh revisions

test-explorer:
    pnpm test:explorer
