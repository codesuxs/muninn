# Optional MCP interface

Implement after core authorization, search and findings. Read-only by default, using official compatible SDK after version review. Transport choice and auth are M7 decisions. Same application services, policy, result caps and auditing as REST. No arbitrary SQL, shell, filesystem, external network, credential extraction, operation control or mutation tools. No external inference unless explicitly enabled. Treat evidence content as data, never instructions.

| Tool | Typed inputs | Outputs |
|---|---|---|
| list_operations | cursor, limit | authorized operation summaries |
| get_operation_summary | operation_id | counts, time range, projection freshness |
| query_events | operation_id, typed filters, time range, cursor, limit | compact event summaries, IDs, next_cursor |
| aggregate_events | operation_id, allowed dimension, bounded range | scoped counts and truncation |
| search_documents | operation_id, query, allowed retrieval mode, limit | ranked snippets, IDs, provenance, freshness |
| get_evidence_metadata | operation_id, evidence_id | allowed metadata only, digest |
| get_timeline | operation_id, bounded range, cursor | observations and references |
| list_findings | operation_id, cursor, limit | reviewed findings and supporting references |

Draft reporting can call these read-only tools client-side; publishing requires human action through separately authorized UI. Output schemas explicit; concise descriptions and errors; default limit 20, max 100, bounded text and time range. Redaction applied before any model sees results. Audit tool name, caller, scope, outcome, count, time; do not log raw sensitive arguments. Test injection-like stored strings, unauthorized calls, revoke, caps, missing evidence, filtered recall, no model dependency when disabled.

## M7 gate

TASK-014 owns operation summaries and aggregation through shared application services. Review per-tool grants, output schemas, field redaction, text/time/cost caps, pagination, freshness, transport and SDK before enabling. Read-only access is mandatory. Verify lexical tools with no model or semantic subsystem installed. TASK-015 may operate without MCP. Expose semantic mode only if both features and caller permissions allow it. Draft inference is separate deferred work.
