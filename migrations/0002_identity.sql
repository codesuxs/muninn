-- Run as muninn_migration after 0001. No default users or secrets.
CREATE TABLE core.accounts (
    id uuid PRIMARY KEY,
    login text COLLATE "C" UNIQUE NOT NULL CHECK (login ~ '^[a-z0-9_.-]{3,64}$'),
    password_hash text,
    administrator boolean NOT NULL DEFAULT false,
    may_create boolean NOT NULL DEFAULT false,
    generation bigint NOT NULL DEFAULT 0,
    code_hash bytea UNIQUE,
    code_until timestamptz,
    CHECK ((code_hash IS NULL) = (code_until IS NULL))
);
CREATE UNIQUE INDEX one_bootstrap ON core.accounts (administrator) WHERE administrator;
CREATE TABLE core.sessions (
    digest bytea PRIMARY KEY CHECK (octet_length(digest)=32),
    account uuid NOT NULL REFERENCES core.accounts,
    generation bigint NOT NULL,
    expires timestamptz NOT NULL
);
CREATE INDEX sessions_account ON core.sessions(account,expires);
CREATE TABLE core.members (
    operation_id uuid NOT NULL REFERENCES core.operations,
    account uuid NOT NULL REFERENCES core.accounts,
    role text NOT NULL CHECK(role IN ('manager','contributor','viewer')),
    revoked boolean NOT NULL DEFAULT false,
    PRIMARY KEY(operation_id,account)
);
CREATE INDEX memberships ON core.members(account,operation_id) WHERE NOT revoked;
CREATE TABLE core.tokens (
    operation_id uuid NOT NULL,
    id uuid NOT NULL,
    issuer uuid NOT NULL,
    generation bigint NOT NULL,
    capability text NOT NULL CHECK(capability IN ('read','ingest')),
    digest bytea NOT NULL CHECK(octet_length(digest)=32),
    expires timestamptz NOT NULL,
    revoked boolean NOT NULL DEFAULT false,
    PRIMARY KEY(operation_id,id),
    UNIQUE(operation_id,digest),
    FOREIGN KEY(operation_id,issuer) REFERENCES core.members
);
CREATE INDEX tokens_issuer ON core.tokens(operation_id,issuer) WHERE NOT revoked;
CREATE TABLE core.audit (
    id uuid PRIMARY KEY,
    offline boolean NOT NULL DEFAULT (current_user='muninn_migration'),
    operation_id uuid REFERENCES core.operations,
    actor uuid,
    target uuid,
    action text NOT NULL CHECK(action ~ '^[a-z_]{1,48}$'),
    success boolean NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    request_id uuid NOT NULL
);
CREATE INDEX audit_page ON core.audit(operation_id,id DESC);

ALTER TABLE core.members ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.members FORCE ROW LEVEL SECURITY;
ALTER TABLE core.tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.tokens FORCE ROW LEVEL SECURITY;
ALTER TABLE core.audit ENABLE ROW LEVEL SECURITY;
ALTER TABLE core.audit FORCE ROW LEVEL SECURITY;
CREATE POLICY membership_scope ON core.members TO muninn_runtime,muninn_migration
    USING (operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
-- Discovery may return only the authenticated user's own active memberships.
CREATE POLICY discover ON core.members FOR SELECT TO muninn_runtime
    USING (core.scope() IS NULL AND NOT revoked AND account=nullif(current_setting('muninn.user_id',true),'')::uuid);
CREATE POLICY discover ON core.operations FOR SELECT TO muninn_runtime
    USING (core.scope() IS NULL AND operation_id IN (SELECT operation_id FROM core.members WHERE NOT revoked));
CREATE POLICY recovery ON core.operations TO muninn_migration USING(operation_id=core.scope());
CREATE POLICY token_scope ON core.tokens TO muninn_runtime,muninn_migration
    USING (operation_id=core.scope()) WITH CHECK(operation_id=core.scope());
CREATE POLICY audit_scope ON core.audit TO muninn_runtime,muninn_migration
    USING (operation_id IS NOT DISTINCT FROM core.scope())
    WITH CHECK(operation_id IS NOT DISTINCT FROM core.scope());

GRANT SELECT, INSERT(id,login,may_create,code_hash,code_until),
    UPDATE(password_hash,generation,code_hash,code_until) ON core.accounts TO muninn_runtime;
GRANT SELECT,INSERT,DELETE ON core.sessions TO muninn_runtime;
GRANT UPDATE(archived) ON core.operations TO muninn_runtime;
GRANT SELECT,INSERT,UPDATE(role,revoked) ON core.members TO muninn_runtime;
GRANT SELECT,INSERT,UPDATE(revoked) ON core.tokens TO muninn_runtime;
GRANT SELECT,INSERT(id,operation_id,actor,target,action,success,request_id) ON core.audit TO muninn_runtime;
