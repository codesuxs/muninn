# Security requirements and threat model

Scope: authorized assessment documentation and evidence. Protect sensitive records from cross-operation disclosure, malicious inputs, accidental export, tampering and resource exhaustion. No remote execution capabilities.

## Trust boundaries and threats
| Surface | Threat | Required controls |
|---|---|---|
| Identity/session | account takeover, fixation, CSRF | explicit enrollment, secure password hashing if local auth, short sessions, secure cookie flags, CSRF for cookie mutations, OIDC issuer/audience checks, revocation |
| API/DB | broken object authorization, injection | deny by default, parameterized SQL, scoped queries, role checks on every operation, restricted DB runtime role, RLS where appropriate, transaction-local context, test pooled connection reuse |
| Evidence | traversal, oversized/malicious files, disclosure | generated storage keys, quotas, streaming size cap, quarantine, no execution, safe preview/content disposition, authorization on access, hash verification |
| Imports | forged provenance, repeated events, malicious text | strict schema/size validation, scoped idempotency, preserve source identity, escape display, no active content |
| Live updates/search | leakage through filters, cache, stream or counts | scope all query results and subscriptions; re-check access on change; no shared tenant-sensitive cache keys |
| Export | overbroad disclosure, spreadsheet formula injection | explicit filters and permission check; redaction; safe CSV output; audit |
| MCP/AI | indirect prompt injection, overbroad tools | treat content as untrusted; read-only capabilities, scoped token, bounded pagination; no direct DB/network/file access; explicit opt-in for external inference |
| Admin/deploy | secrets in logs, unsafe defaults | TLS, minimal privileges, secret mounts, explicit bootstrap; do not print bootstrap secrets to logs; restrict metrics; no production secrets in repo |
| Availability | queue flooding, resource contention | limits, backpressure, timeouts, retry ceilings, quotas, worker isolation |
| Audit | mutation/deletion | append-oriented restricted role; record who/what/when/outcome, no raw secrets; backup/retention; do not claim cryptographic tamper proof without independent verification |

## Authorization model
System admin manages installation and enrollment; does not automatically read operation contents. Operation owner/manager manages membership, contributors submit/annotate, viewers read. Scoped ingest tokens submit only; model/read tokens query only authorized operations. Policy matrix in docs/schemas/data-model.md. Explicit authorization for evidence access, export, retention and membership changes. Deny by default. Revoke tokens and invalidate subscriptions upon membership removal.

## Evidence and retention
Preserve original event bytes or canonical source payload with provenance and content digest when applicable; do not silently replace original. Redactions/corrections are distinct records. Authorized retention/deletion may remove data and derived content, including search and embedding records, with audit metadata kept only as policy allows. Coordinate backups and object lifecycle; document residual retention. Avoid cross-operation deduplication. Encrypt at rest via deployment storage/key management; TLS in transit. Do not claim field-level encryption unless implemented.

## Verification
Test two operation boundaries for every API endpoint, query, evidence path, stream, export, job and MCP tool. Test revoked memberships, malformed input, session/CSRF, retries, quota, upload path handling, XSS, CSV escaping, secret leakage, projection consistency and restore. Use synthetic fixtures only. Dependency audit, lint, secret scan and security review before release. Document known vulnerabilities and remediation, not just checkmarks.

## M0 enforcement and recovery gates

Use separate migration, runtime and worker database identities. Require operation-scoped row policies on tenant data and transaction-local context. Limit cross-operation worker discovery to eligible job metadata. Establish the job's scope before reading data. Test missing context, pooled reuse, stale leases, revoked access and cross-operation references. Reauthorize queued exports on execution and download. Clear revoked subscriptions and scoped client state.

Review one-time local bootstrap, session lifetime, password reset, final-manager recovery and revocation procedures in 003. No shared default or automatic administrator access. Audit privileged decisions and failures without raw sensitive content.

### Evidence transitions

Uploading → staged → quarantined → available or rejected. Interrupted staging may fail. Failed, rejected and available objects can enter pending deletion then deleted under policy. Reserve quota before storage, reconcile reservations after crashes, and keep unavailable states inaccessible. Verify size and digest before reviewer release. A manual release carries no malware-free guarantee. Test missing objects, interrupted finalization, concurrent quota use and disk exhaustion.

### Retention and recovery matrix

| Category | Owner and required behavior |
|---|---|
| Originals, corrections and revisions | 010C applies explicit authorized policy and records completion. |
| Evidence and links | 009/010C revoke availability, reconcile objects and links and verify removal. |
| Change history, jobs and retry outcomes | 004–006/010C prevent replay or retry from restoring removed content. Expired replay requires resync. |
| Imports and exports | 010B/010C expire artifacts, remove temporary data and invalidate affected snapshots. |
| Search, graph, reports and embeddings | Each feature owner tests removal or redaction and prevents stale rebuilds. |
| Audit | 003/010C retain only permitted metadata for the configured duration. |
| Backups | 010C coordinates database and evidence snapshots, records residual retention and reapplies deletions before restored service access. |

Document each configured duration, location, authorized actor and verification method before activation. Before 010C approve a policy-permitted recovery source for changes since the backup, covering deletions, membership changes and credential revocations. Keep restored access, background work and export delivery disabled until authorized reconciliation is verified. If records are unavailable or incomplete, remain isolated pending verified recovery. Test a post-backup deletion, a revoked member and a revoked token, including missing reconciliation data. Verify checksums, permissions, missing objects and measured recovery times. Repeat with enabled subsystems in 016.
