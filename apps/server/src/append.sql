WITH input AS (
    SELECT * FROM jsonb_to_recordset($1::text::jsonb) AS x(
        id uuid, external text, kind text, occurred bigint, summary text,
        keys text[], vals text[], digest text, ordinal bigint)
), originals AS (
    INSERT INTO core.events(operation_id,event_id,source_id,external_id,schema_version,kind,
        occurred_at,received_at,summary,keys,vals,digest,actor_id,service)
    SELECT core.scope(),id,$2,external,1,kind,core.instant(occurred),core.instant($6),
        summary,keys,vals,decode(digest,'hex'),$3,$4
    FROM input
    RETURNING operation_id,event_id
), changes AS (
    INSERT INTO core.changes(operation_id,checkpoint,kind,resource,revision,event_id)
    SELECT operation_id,$5::bigint+ordinal,'event',event_id,1,event_id
    FROM originals JOIN input ON id=event_id
    RETURNING operation_id,checkpoint
)
INSERT INTO core.jobs(operation_id,checkpoint) SELECT operation_id,checkpoint FROM changes
