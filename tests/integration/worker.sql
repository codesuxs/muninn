-- Synthetic queue only. TASK-004 owns the actual outbox.
CREATE SCHEMA fixture;
CREATE TABLE fixture.jobs (id int PRIMARY KEY, operation_id uuid, eligible boolean, payload text);
INSERT INTO fixture.jobs SELECT i, gen_random_uuid(), i = 1, 'private' FROM generate_series(1,2) i;
ALTER TABLE fixture.jobs ENABLE ROW LEVEL SECURITY;
ALTER TABLE fixture.jobs FORCE ROW LEVEL SECURITY;
CREATE POLICY eligible ON fixture.jobs FOR SELECT TO muninn_worker USING (eligible);
GRANT USAGE ON SCHEMA fixture TO muninn_worker;
GRANT SELECT(id,operation_id) ON fixture.jobs TO muninn_worker;
