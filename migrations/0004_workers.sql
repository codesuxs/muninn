ALTER TABLE core.jobs
    ADD COLUMN token uuid,
    ADD COLUMN lease_until timestamptz,
    ADD COLUMN attempts integer NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 3),
    ADD COLUMN cycle bigint NOT NULL DEFAULT 0,
    ADD CONSTRAINT lease_state CHECK(
        (state='leased')=(token IS NOT NULL) AND (state='leased')=(lease_until IS NOT NULL));
CREATE INDEX discovery_pending ON core.jobs(available_at,operation_id,checkpoint) WHERE state='pending';
CREATE INDEX discovery_expired ON core.jobs(lease_until,operation_id,checkpoint) WHERE state='leased';
CREATE INDEX scoped_expiry ON core.jobs(operation_id,lease_until,checkpoint) WHERE state='leased';
CREATE INDEX gaps ON core.jobs(operation_id,checkpoint) WHERE state<>'done';
CREATE INDEX dead_jobs ON core.jobs(operation_id,checkpoint) WHERE state='dead';
CREATE TABLE core.attempts (
    operation_id uuid NOT NULL,
    checkpoint bigint NOT NULL,
    cycle bigint NOT NULL,
    attempt integer NOT NULL,
    started timestamptz NOT NULL DEFAULT clock_timestamp(),
    finished timestamptz,
    outcome text CHECK(outcome IN ('done','expired','failed')),
    PRIMARY KEY(operation_id,checkpoint,cycle,attempt),
    FOREIGN KEY(operation_id,checkpoint) REFERENCES core.jobs
);
CREATE TABLE core.projected_changes (
    operation_id uuid NOT NULL,
    checkpoint bigint NOT NULL,
    kind text NOT NULL,
    resource uuid NOT NULL,
    revision bigint NOT NULL,
    projected_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY(operation_id,checkpoint),
    FOREIGN KEY(operation_id,checkpoint) REFERENCES core.changes
);
ALTER TABLE core.counters ADD COLUMN projected bigint NOT NULL DEFAULT 0 CHECK(projected BETWEEN 0 AND checkpoint);
ALTER TABLE core.attempts ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.attempts FORCE ROW LEVEL SECURITY;
ALTER TABLE core.projected_changes ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.projected_changes FORCE ROW LEVEL SECURITY;
CREATE POLICY worker_scope ON core.jobs TO muninn_worker USING(operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
CREATE POLICY worker_scope ON core.changes FOR SELECT TO muninn_worker USING(operation_id=core.scope());
CREATE POLICY worker_scope ON core.counters TO muninn_worker USING(operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
CREATE POLICY worker_scope ON core.attempts TO muninn_worker USING(operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
CREATE POLICY worker_scope ON core.projected_changes TO muninn_worker USING(operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
GRANT USAGE ON SCHEMA core TO muninn_worker;
GRANT SELECT ON core.jobs,core.changes,core.attempts,core.counters,core.projected_changes TO muninn_worker;
GRANT UPDATE(state,available_at,attempts,token,lease_until) ON core.jobs TO muninn_worker;
GRANT UPDATE(pending,projected) ON core.counters TO muninn_worker;
GRANT INSERT,UPDATE(finished,outcome) ON core.attempts TO muninn_worker;
GRANT INSERT ON core.projected_changes TO muninn_worker;
GRANT UPDATE(state,attempts,cycle,available_at) ON core.jobs TO muninn_runtime;

-- FORCE RLS also applies to the non-bypass function owner. Expose one eligible
-- operation ID only. Lease tokens and history require a scoped worker transaction.
CREATE POLICY discover_work ON core.jobs FOR SELECT TO muninn_migration USING(
    (state='pending' AND available_at<=statement_timestamp()) OR
    (state='leased' AND lease_until<=statement_timestamp()));
CREATE FUNCTION core.discover() RETURNS uuid LANGUAGE sql SECURITY DEFINER
SET search_path=pg_catalog AS $$
    SELECT operation_id FROM (
        (SELECT operation_id,available_at AS due FROM core.jobs
         WHERE state='pending' AND available_at<=statement_timestamp()
         ORDER BY available_at,operation_id,checkpoint LIMIT 1)
        UNION ALL
        (SELECT operation_id,lease_until AS due FROM core.jobs
         WHERE state='leased' AND lease_until<=statement_timestamp()
         ORDER BY lease_until,operation_id,checkpoint LIMIT 1)
    ) candidates ORDER BY due LIMIT 1
$$;
REVOKE ALL ON FUNCTION core.discover() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION core.discover() TO muninn_worker;
