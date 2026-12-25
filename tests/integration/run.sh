#!/usr/bin/env bash
set -euo pipefail
# A new, non-persistent cluster per run. No existing database URL is accepted.
export POSTGRES_PASSWORD="$(openssl rand -hex 24)"
export MUNINN_RUNTIME="$(openssl rand -hex 24)"
export MUNINN_MIGRATION="$(openssl rand -hex 24)"
export MUNINN_WORKER="$(openssl rand -hex 24)"
image=$(docker compose -f deploy/compose/compose.yaml config --images)
db=$(docker run --rm -d --tmpfs /var/lib/postgresql/data -p 127.0.0.1::5432 -e POSTGRES_PASSWORD "$image")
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
    *) exit 2 ;;
esac
