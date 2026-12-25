-- Each index scan locks at most one eligible candidate in this operation.
WITH pending AS (
    SELECT checkpoint,false AS expired,available_at AS due FROM core.jobs
    WHERE operation_id=core.scope() AND state='pending' AND available_at<=statement_timestamp()
    ORDER BY available_at,checkpoint LIMIT 1 FOR UPDATE SKIP LOCKED
), expired AS (
    SELECT checkpoint,true AS expired,lease_until AS due FROM core.jobs
    WHERE operation_id=core.scope() AND state='leased' AND lease_until<=statement_timestamp()
    ORDER BY lease_until,checkpoint LIMIT 1 FOR UPDATE SKIP LOCKED
)
SELECT checkpoint,expired FROM (
    SELECT * FROM pending UNION ALL SELECT * FROM expired
) candidates ORDER BY due,checkpoint LIMIT 1
