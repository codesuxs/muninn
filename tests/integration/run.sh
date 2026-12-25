#!/usr/bin/env bash
set -euo pipefail
# A new, non-persistent cluster per run. No existing database URL is accepted.
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
export MUNINN_RUNTIME="$(openssl rand -hex 24)"
export MUNINN_MIGRATION="$(openssl rand -hex 24)"
export MUNINN_WORKER="$(openssl rand -hex 24)"
image=$(docker compose -f deploy/compose/compose.yaml config --images)
storage=(--tmpfs /var/lib/postgresql/data)
if [[ ${1:-} == benchmark ]]; then storage=(); fi
db=$(docker run --rm -d "${storage[@]}" -p 127.0.0.1::5432 -e POSTGRES_PASSWORD "$image")
trap 'docker stop "$db" >/dev/null' EXIT
for attempt in {1..60}; do
    if docker exec "$db" pg_isready -h 127.0.0.1 -U postgres >/dev/null; then break; fi
    sleep 1
done
docker exec -i -e MUNINN_RUNTIME -e MUNINN_MIGRATION -e MUNINN_WORKER "$db" psql -X -v ON_ERROR_STOP=1 -U postgres <<'SQL'
\getenv runtime MUNINN_RUNTIME
\getenv migration MUNINN_MIGRATION
\getenv worker MUNINN_WORKER
CREATE ROLE muninn_runtime LOGIN PASSWORD :'runtime';
CREATE ROLE muninn_worker LOGIN PASSWORD :'worker';
CREATE ROLE muninn_migration LOGIN PASSWORD :'migration';
REVOKE ALL ON DATABASE postgres FROM PUBLIC;
GRANT CONNECT ON DATABASE postgres TO muninn_runtime, muninn_worker, muninn_migration;
GRANT CREATE ON DATABASE postgres TO muninn_migration;
SQL
port=$(docker port "$db" 5432/tcp)
export MUNINN_TEST_PORT="${port##*:}"
case "${1:-storage}" in
    storage) cargo test --locked -p muninn-storage-postgres --test isolation -- --ignored --nocapture ;;
    security) cargo test --locked -p muninn-server --test security -- --ignored ;;
    ingestion) cargo test --locked -p muninn-server --test ingestion -- --ignored ;;
    workers) cargo test --locked -p muninn-server --test workers -- --ignored ;;
    queries) cargo test --locked -p muninn-server --test queries -- --ignored --nocapture ;;
    revisions) cargo test --locked -p muninn-server --test revisions -- --ignored ;;
    benchmark|demo|explorer)
        for file in migrations/000{1_core,2_identity,3_ingestion,4_workers,5_queries,6_revision_index}.sql; do
            docker exec -i "$db" psql -X -q -1 -v ON_ERROR_STOP=1 -U muninn_migration -d postgres < "$file"
        done
        if [[ $1 == benchmark ]]; then
            python3 benchmarks/m2.py "$db"
        else
            cargo build --locked -p muninn-server
            python3 tests/integration/explorer.py "$1"
        fi
        ;;
    *) exit 2 ;;
esac
