CREATE INDEX timeline_source ON core.events(operation_id,source_id,occurred_at DESC,event_id DESC);
CREATE INDEX timeline_kind ON core.events(operation_id,kind,occurred_at DESC,event_id DESC);
CREATE TABLE core.saved_views (
    operation_id uuid NOT NULL,
    owner_id uuid NOT NULL,
    id uuid NOT NULL,
    name text NOT NULL CHECK (octet_length(name) BETWEEN 1 AND 128),
    format integer NOT NULL DEFAULT 1 CHECK(format=1),
    filters jsonb NOT NULL CHECK(jsonb_typeof(filters)='object' AND octet_length(filters::text)<=4096),
    version bigint NOT NULL DEFAULT 1 CHECK(version BETWEEN 1 AND 4294967295),
    PRIMARY KEY(operation_id,owner_id,id),
    FOREIGN KEY(operation_id,owner_id) REFERENCES core.members
);
ALTER TABLE core.saved_views ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.saved_views FORCE ROW LEVEL SECURITY;
CREATE POLICY private_views ON core.saved_views TO muninn_runtime
    USING(operation_id=core.scope() AND owner_id=nullif(current_setting('muninn.user_id',true),'')::uuid)
    WITH CHECK(operation_id=core.scope() AND owner_id=nullif(current_setting('muninn.user_id',true),'')::uuid);
GRANT SELECT,INSERT,UPDATE(name,filters,version),DELETE ON core.saved_views TO muninn_runtime;
