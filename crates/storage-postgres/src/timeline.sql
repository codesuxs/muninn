SELECT core.micros(occurred_at) AS occurred, event_id::text AS id
FROM core.events
WHERE operation_id = $1::text::uuid
  AND (occurred_at, event_id) < (coalesce(core.instant($2), 'infinity'::timestamptz), $3::text::uuid)
ORDER BY occurred_at DESC, event_id DESC
LIMIT $4
