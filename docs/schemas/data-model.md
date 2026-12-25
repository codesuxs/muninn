# M0 logical data model

IDs primarily UUIDv7, timestamps UTC timestamptz. Every operation-scoped resource carries operation_id; use composite FK/unique constraints to prevent cross-operation references. Schema is conceptual until M0/M1 migration review.

| Table | Key fields and invariants |
|---|---|
| users | id, explicit identity, status; no shared bootstrap |
| operations | id, name, status, retention policy, timestamps |
| operation_members | (operation_id,user_id), role, revoked_at |
| service_tokens | id, scoped operation, hashed token, capability, expiry/revocation |
| events | (operation_id,id), source_id, source_event_id, schema_version, event_type, occurred_at, received_at, typed summary, bounded payload, provenance; original immutable in normal usage |
| event_annotations | (operation_id,id), event_id, version, body, author, timestamps |
| annotation_revisions | (operation_id,annotation_id,version), prior content, actor, time |
| evidence | (operation_id,id), object_key, sha256, bytes, media_type, status, uploader, provenance |
| event_evidence | (operation_id,event_id,evidence_id) |
| entities | (operation_id,id), entity_type, normalized_value, extraction_version |
| relationships | (operation_id,id), from_id,to_id,type,first_seen,last_seen, confidence |
| relationship_support | (operation_id,relationship_id,event_id), provenance |
| findings | (operation_id,id), version, state, title, summary, reviewer |
| finding_evidence | (operation_id,finding_id,evidence_id); equivalent event links |
| audit_events | scoped actor, action, resource reference, outcome, time, correlation_id; redact secrets |
| outbox_jobs | id, operation_id, kind, internal resource type/id and revision, state, attempts, available_at, lease_token, lease_until, last_error_class |
| change_stream | operation_id, commit-ordered checkpoint, scoped resource type/id and revision, type |
| projection_checkpoint | operation_id, projector, checkpoint, version |
| idempotency | operation_id, stable principal, request key, request digest, original outcome; retention policy |

Index event timeline on (operation_id, occurred_at DESC, id DESC); source dedupe unique by operation/source/source_event_id if supplied. Define exact semantics for missing source IDs; never dedupe based solely on text. Scope request idempotency by operation+caller+key; mismatched digest returns conflict. Avoid returning previous results without current authorization. Store original observed time separately from server received time. Normalize graph entities conservatively and preserve evidence links. Treat derived edges as observations, not certainty. Search indexes and caches are projections, not independent authorization authorities.

## Role baseline
| Capability | Sys admin | Op manager | Contributor | Viewer | Ingest token | Read token |
|---|---|---|---|---|---|---|
| Enrollment/config | yes | no | no | no | no | no |
| Membership | no* | yes | no | no | no | no |
| Read scoped records | no* | yes | yes | yes | no | yes |
| Submit event | no* | yes | yes | no | yes | no |
| Annotate/upload | no* | yes | yes | no | no | no |
| Approve findings/export | no* | yes | no | no | no | no |
| Retention/delete | explicit policy and separately authorized | policy-dependent | no | no | no | no |

*Admin must be granted operation privileges separately. Emergency access is deferred pending explicit policy. Implement tests before claiming isolation. Schema and policy decisions approved before shared migrations.

## Additional logical records by owner

| Task | Required state and invariants |
|---|---|
| 001–003 | Enrollment, revocable sessions, recovery audit and capability grants. Explicit creator grant makes creator initial manager on creation. |
| 004 | Authorized source namespace, canonical original and digest. Operation counter locked through commit. Unique (operation_id, checkpoint) for change records. |
| 005 | Lease ownership, attempt history, projector deduplication and contiguous completion tracking. A failed gap cannot be skipped silently. |
| 006–007 | Principal-owned scoped saved views with filter version. Separate event corrections with author, revision, reason, content and immutable history. |
| 009 | Evidence transition record, reserved quota, reconciliation state and access audit. |
| 010A–B | Scoped links, import job and source provenance, bounded failure details, reviewed export snapshot and artifact expiry. |
| 010C | Authorized deletion request, per-store completion, recovery reconciliation and policy-limited audit. |
| 011–013 | Search freshness and graph support tied to source revisions. Versioned report drafts, review transitions and event/evidence references. |
| 015 | Optional scoped derived records with model version, citation IDs and deletion tracking. |

## Capability decisions

Deny ungranted actions. System configuration alone never grants operation access. Creation requires explicit permission. Retain a final active manager unless an approved recovery procedure applies. Distinguish metadata read from original download, contribution from token issuance, and export request from approval and download. Read tokens receive no implicit original-file or export permission. Membership removal invalidates dependent credentials and subscriptions.

Before 003 review the exact mapping for archive/reopen, editing another author's annotations or corrections, quarantine release, evidence download, token issuance, review separation, export request/download, audit visibility, retention and recovery. Define archived-operation write behavior. Test the policy matrix in 003 and add endpoint tests as each feature lands. Review later additions before their migrations.
