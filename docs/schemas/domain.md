# TASK-001 domain decisions

[Logical model](data-model.md) · [task evidence](../plans/TASK-001.md)

These choices describe Rust values before persistence and transport. Review them with TASK-002 before migrations and TASK-004 before freezing wire limits and retry digests.

## Scope and attribution

Identifiers take decoded UUIDv7 bits in network order. Reject nil, other versions and other variants. A resource key pairs its typed ID with an operation. Users and services have distinct stable principal identities. An actor pairs one principal with the operation of the action. Credentials, sessions and tokens never serve as principal IDs.

An operation starts active and records its creator and creation time. Restore may also load an archived operation. TASK-003 owns creator grants, membership checks and archive transitions. Scope matching protects consistency. It cannot establish authentication or authorization.

UTC timestamps accept floor Unix seconds and a nonnegative fractional nanosecond component below one second. Require exact microseconds and years 0001 through 9999 inclusive. For example, (-1, 999999000) is one microsecond before the epoch. Reject lost precision. Future adapters validate RFC 3339 calendar syntax and normalize offsets before constructing the value. Preserve occurrence and server receipt independently, even with source clock skew.

## Observation v1

Only schema version 1 is accepted. These are internal bounds in UTF-8 bytes. Reject NUL and blank required fields. Preserve spelling, case and whitespace without normalization.

| Value | Limit |
|---|---|
| Operation name, event type | 128 each |
| Optional source event ID | 256 when present, reject blank |
| Summary | 4,096 |
| String attributes | 64 distinct keys, 32,768 combined key and value bytes |
| Attribute key and value | 128 and 4,096 respectively, allow empty values |
| Annotation or correction content | 16,384 |
| Correction reason | 1,024 |
| Request key | 1–128 visible ASCII bytes, no spaces |

The canonical record starts with a single version byte. Append the source event ID (empty for absent), event type, signed 64-bit occurrence time in Unix microseconds, summary, then attribute key/value pairs sorted by UTF-8 key until end of record. Prefix every string with its unsigned 32-bit byte length. All integers are big-endian. Duplicate keys are rejected before sorting. Ingestion must preserve duplicate detection during decoding. Future schema versions need their own encoding and compatibility tests.

The immutable event holds the SHA-256 of these canonical bytes alongside its scoped ID, scoped source, submitting actor and receipt time. Persisted reads must compare the stored digest with the recomputed value before accepting the original. The digest alone cannot detect malicious replacement of both values.

- A source identity requires the operation, authorized source and source event ID. Omission disables source deduplication. Never infer identity from summary or digest.
- A request identity pairs operation and stable caller with a request key. TASK-004 binds the effective source, schema and ordered batch to the request digest and defines expiry and conflict behavior. Reauthorize each attempt.

## Revisions and transactions

An annotation or correction begins at version one. Each successor retains the same scoped parent and revision stream, records its own actor and time, and increments a nonzero u32 version. Reject cross-operation references before disclosing version conflicts. Reject stale edits and overflow. Version orders history independently of clock skew. Corrections require a reason. A single snapshot can be loaded without reading its predecessors.

The application ports require one actor and operation per transaction. Implementations must check every lookup and write against that context, reject mismatches, and abort abandoned transactions. Append revision n only if the persisted version is n−1, treating absence as zero. Verify that the parent is unchanged. Two writers can compute candidates locally, so the database must enforce this check atomically. Persist original, attribution and associated durable side effects together as required by ADR-0004. No original-update method exists.

No migrations or API changes in TASK-001. TASK-002 owns the first physical schema. Review version range, timestamp round trips, composite references and digest verification before persistence. To roll back before integration, remove the workspace members and their lock entries together with the new crates, tests and documentation.
