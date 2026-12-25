-- Apply as muninn_migration in one transaction, never as the application.
CREATE SCHEMA core;
REVOKE ALL ON SCHEMA core FROM PUBLIC;
GRANT USAGE ON SCHEMA core TO muninn_runtime;

CREATE FUNCTION core.scope() RETURNS uuid LANGUAGE sql STABLE
  RETURN nullif(current_setting('muninn.operation_id', true), '')::uuid;

-- Split at whole days to keep all microseconds exact across the domain range.
CREATE FUNCTION core.instant(us bigint) RETURNS timestamptz LANGUAGE sql IMMUTABLE STRICT
  RETURN (timestamp 'epoch' + (us / 86400000000)::integer * interval '1 day'
      + (us % 86400000000) * interval '1 microsecond') AT TIME ZONE 'UTC';

CREATE FUNCTION core.micros(t timestamptz) RETURNS bigint LANGUAGE sql IMMUTABLE STRICT
  RETURN (extract(epoch FROM t) * 1000000)::bigint;

CREATE TABLE core.operations (
    operation_id uuid PRIMARY KEY,
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 128),
    creator uuid NOT NULL,
    created_at timestamptz NOT NULL,
    archived boolean NOT NULL DEFAULT false
);

-- Bound the arrays before SQLx materializes them. Empty attributes are valid.
CREATE FUNCTION core.valid_attributes(keys text[], vals text[]) RETURNS boolean
LANGUAGE sql IMMUTABLE STRICT AS $$
    SELECT CASE
        WHEN cardinality(keys) <> cardinality(vals) OR cardinality(keys) > 64 THEN false
        WHEN cardinality(keys) = 0 THEN true
        WHEN array_ndims(keys) <> 1 OR array_ndims(vals) <> 1
          OR array_lower(keys, 1) <> 1 OR array_lower(vals, 1) <> 1 THEN false
        ELSE (
            SELECT count(DISTINCT k COLLATE "C") = cardinality(keys)
               AND count(v) = cardinality(vals)
               AND bool_and(octet_length(k) BETWEEN 1 AND 128 AND octet_length(v) <= 4096)
               AND sum(octet_length(k) + octet_length(v)) <= 32768
            FROM unnest(keys, vals) AS attrs(k, v)
        )
    END
$$;

CREATE TABLE core.events (
    operation_id uuid NOT NULL REFERENCES core.operations,
    event_id uuid NOT NULL,
    source_id uuid NOT NULL,
    external_id text CHECK (octet_length(external_id) BETWEEN 1 AND 256),
    schema_version integer NOT NULL CHECK (schema_version = 1),
    kind text NOT NULL CHECK (octet_length(kind) BETWEEN 1 AND 128),
    occurred_at timestamptz NOT NULL,
    received_at timestamptz NOT NULL,
    summary text NOT NULL CHECK (octet_length(summary) BETWEEN 1 AND 4096),
    keys text[] NOT NULL,
    vals text[] NOT NULL,
    CHECK (core.valid_attributes(keys, vals)),
    digest bytea NOT NULL CHECK (octet_length(digest) = 32),
    actor_id uuid NOT NULL,
    service boolean NOT NULL,
    PRIMARY KEY (operation_id, event_id)
);
CREATE INDEX events_timeline ON core.events (operation_id, occurred_at DESC, event_id DESC);
CREATE UNIQUE INDEX events_source ON core.events (operation_id, source_id, external_id)
    WHERE external_id IS NOT NULL;

-- A successor must reference its own stream's preceding version on the same event.
CREATE TABLE core.revisions (
    operation_id uuid NOT NULL,
    stream_id uuid NOT NULL,
    correction boolean NOT NULL,
    event_id uuid NOT NULL,
    version bigint NOT NULL CHECK (version BETWEEN 1 AND 4294967295),
    previous bigint GENERATED ALWAYS AS (nullif(version - 1, 0)) STORED,
    actor_id uuid NOT NULL,
    service boolean NOT NULL,
    recorded_at timestamptz NOT NULL,
    body text NOT NULL CHECK (octet_length(body) BETWEEN 1 AND 16384),
    reason text CHECK (octet_length(reason) BETWEEN 1 AND 1024),
    CHECK (correction = (reason IS NOT NULL)),
    PRIMARY KEY (operation_id, correction, stream_id, version),
    UNIQUE (operation_id, correction, stream_id, event_id, version),
    FOREIGN KEY (operation_id, event_id) REFERENCES core.events,
    FOREIGN KEY (operation_id, correction, stream_id, event_id, previous)
        REFERENCES core.revisions (operation_id, correction, stream_id, event_id, version)
);
CREATE INDEX revisions_event ON core.revisions (operation_id, event_id);

ALTER TABLE core.operations ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.operations FORCE ROW LEVEL SECURITY;
ALTER TABLE core.events ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.events FORCE ROW LEVEL SECURITY;
ALTER TABLE core.revisions ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.revisions FORCE ROW LEVEL SECURITY;

CREATE POLICY scoped_operations ON core.operations TO muninn_runtime
    USING (operation_id = core.scope()) WITH CHECK (operation_id = core.scope());
CREATE POLICY scoped_events ON core.events TO muninn_runtime
    USING (operation_id = core.scope()) WITH CHECK (operation_id = core.scope());
CREATE POLICY scoped_revisions ON core.revisions TO muninn_runtime
    USING (operation_id = core.scope()) WITH CHECK (operation_id = core.scope());
GRANT SELECT, INSERT ON core.operations, core.events, core.revisions TO muninn_runtime;
