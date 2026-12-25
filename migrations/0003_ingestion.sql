-- Apply once as muninn_migration. All checkpoint allocation is transactional.
CREATE TABLE core.sources (
    operation_id uuid NOT NULL REFERENCES core.operations,
    service boolean NOT NULL,
    owner_id uuid NOT NULL,
    account uuid GENERATED ALWAYS AS (CASE WHEN NOT service THEN owner_id END) STORED,
    token uuid GENERATED ALWAYS AS (CASE WHEN service THEN owner_id END) STORED,
    principal uuid NOT NULL,
    source_id uuid NOT NULL,
    PRIMARY KEY (operation_id,service,owner_id),
    UNIQUE (operation_id,service,principal),
    UNIQUE (operation_id,source_id),
    UNIQUE (operation_id,source_id,service,principal),
    CHECK (service = (principal <> owner_id)),
    FOREIGN KEY (operation_id,account) REFERENCES core.members,
    FOREIGN KEY (operation_id,token) REFERENCES core.tokens
);
-- No public ingestion existed before 0003. Fail the migration on unattributed fixtures.
ALTER TABLE core.events ADD FOREIGN KEY(operation_id,source_id,service,actor_id)
    REFERENCES core.sources(operation_id,source_id,service,principal);
CREATE TABLE core.counters (
    operation_id uuid PRIMARY KEY REFERENCES core.operations,
    checkpoint bigint NOT NULL DEFAULT 0 CHECK (checkpoint >= 0),
    pending integer NOT NULL DEFAULT 0 CHECK (pending BETWEEN 0 AND 100000)
);
CREATE TABLE core.retries (
    operation_id uuid NOT NULL,
    service boolean NOT NULL,
    principal uuid NOT NULL,
    request_key text COLLATE "C" NOT NULL CHECK (octet_length(request_key) BETWEEN 1 AND 128),
    digest bytea NOT NULL CHECK(octet_length(digest)=32),
    outcome bytea NOT NULL CHECK(octet_length(outcome) BETWEEN 1 AND 65536),
    expires timestamptz NOT NULL,
    PRIMARY KEY(operation_id,service,principal,request_key),
    FOREIGN KEY(operation_id,service,principal) REFERENCES core.sources(operation_id,service,principal)
);
CREATE INDEX retry_expiry ON core.retries(operation_id,expires);
CREATE TABLE core.changes (
    operation_id uuid NOT NULL REFERENCES core.operations,
    checkpoint bigint NOT NULL CHECK(checkpoint>0),
    kind text NOT NULL CHECK(octet_length(kind) BETWEEN 1 AND 48),
    resource uuid NOT NULL,
    revision bigint NOT NULL CHECK(revision>0),
    event_id uuid,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY(operation_id,checkpoint),
    FOREIGN KEY(operation_id,event_id) REFERENCES core.events
);
CREATE TABLE core.jobs (
    operation_id uuid NOT NULL,
    checkpoint bigint NOT NULL,
    state text NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','leased','done','dead')),
    available_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY(operation_id,checkpoint),
    FOREIGN KEY(operation_id,checkpoint) REFERENCES core.changes
);
CREATE INDEX pending_jobs ON core.jobs(operation_id,available_at,checkpoint) WHERE state='pending';

DO $$
DECLARE tab text;
BEGIN
    FOREACH tab IN ARRAY ARRAY['sources','counters','retries','changes','jobs'] LOOP
        EXECUTE format('ALTER TABLE core.%I ENABLE ROW LEVEL SECURITY',tab);
        EXECUTE format('ALTER TABLE core.%I FORCE ROW LEVEL SECURITY',tab);
        EXECUTE format('CREATE POLICY scoped ON core.%I TO muninn_runtime
            USING (operation_id=core.scope()) WITH CHECK (operation_id=core.scope())',tab);
    END LOOP;
END
$$;
GRANT SELECT,INSERT ON core.sources,core.counters,core.retries,core.changes,core.jobs TO muninn_runtime;
GRANT UPDATE(checkpoint,pending) ON core.counters TO muninn_runtime;
GRANT UPDATE(digest,outcome,expires) ON core.retries TO muninn_runtime;
GRANT UPDATE(digest) ON core.tokens TO muninn_runtime;
