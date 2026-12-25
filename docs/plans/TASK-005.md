# TASK-005 · Durable workers

[Assignment](../../tasks/005-durable-workers.md) · FR-02, FR-08, FR-11 · [benchmarks](../../BENCHMARKS.md) · ADRs 0002–0006, 0012.

TASK-004 integrated at a8c41f7. It records one pending job per checkpoint in the writer transaction and enforces capacity. No consumer exists. The owner approved this workspace for the M2 synthetic baseline. The independent reviewer approved the technical proposal subject to restricted discovery, fencing and test conditions below.

Scope includes crates/event-processing, apps/worker, server composition and scoped job administration, migrations/0004_workers.sql, tests/integration, benchmarks, workspace manifests and lockfile, Justfile, CI, generated REST v1, plan and integration status.

- [x] Add indexed eligible operation discovery and operation-local claims, lease renewal, attempt history, bounded retries, dead letters and manager-only audited replay. No new dependency families.
- [x] Project immutable change metadata idempotently. Serialize per-operation completion and fence writes by token and database expiry before commit. Keep dead jobs pending. Never advance over a gap.
- [x] Run the same bounded handler in a separate process or embedded with its own worker identity. Test stale leases, crash recovery, retries, gaps, duplicate completion, authorization and overload.
- [x] Benchmark hot and distributed batches with PostgreSQL durability enabled. Record client acknowledgements before forced process restart, recovery and worker lag, actual hardware, raw timing and limitations.
- [x] Run just check, test, test-integration, test-e2e, security-audit, test-db, test-storage, test-security, test-ingestion, test-workers and benchmark. Require approval and green checks before integration.

Stop consumers and writers and take a verified restricted backup before applying 0004 as the migration role in one transaction after 0003. Revert binaries with processing stopped and preserve job, attempt and projection state. Use forward repair and drain or expire outstanding leases before resuming. No destructive rollback. No live stream or external side effects.

## Operation and retry policy

Apply `psql -X -v ON_ERROR_STOP=1 --single-transaction -f migrations/0004_workers.sql` under muninn_migration. Require the new schema before starting the API. Keep migration credentials out of both running processes. The worker login may discover only one eligible operation ID at a time through a fixed-search-path function. Queue, attempt and change metadata require transaction-local scope. No event payload privileges.

Standalone mode supplies MUNINN_DATABASE_URL and MUNINN_WORKER_URL to muninn-server. In separate mode give only MUNINN_DATABASE_URL to muninn-server and only MUNINN_WORKER_URL to muninn-worker. Require verified TLS outside numeric loopback. Each worker polls serially with two pooled connections at most and sleeps 100 ms when idle. Scale by adding independent workers. Lease for 15 seconds. The metadata projection runs in a short transaction and rechecks token and expiry after writes. Renew before expiry for longer handlers. Expired or failed attempts retry after one then two seconds. The third failure enters dead state and keeps its place in the pending count. No external side effects.

Managers GET /api/v1/operations/{op}/jobs to inspect head, projected checkpoint, pending total and up to 50 dead checkpoints after the supplied numeric cursor. Investigate the failure before POST to /api/v1/operations/{op}/jobs/replay with the checkpoint. Only a dead job in an active operation can be replayed. Replay increments the cycle and retains the previous attempt records. Operation audit records the decision.

## Measurement method

Run `just benchmark` with port 3000 unused. The harness builds release binaries and provisions a disposable PostgreSQL volume using the pinned development image. It never takes an existing database URL. Four Python clients submit fixed synthetic batches of 50 over local HTTP. Each successful response goes to a temporary fsynced ledger. The measured interval includes JSON encoding, loopback HTTP and ledger work. Hot and distributed scenarios run without a worker. A concurrent sampler takes 200 observations nominally 5 ms apart, counting runtime sessions waiting for locks in counter queries. A count is a sampled session observation, not a wait duration.

Kill the API after recording all acknowledgements and compare every scoped ID to the database after restart. Hold a projection lock and kill the separate worker after a lease is visible. Start a replacement, verify expiry and successful completion and wait for contiguous progress. Test embedded processing with another distributed run. Lag spans the intentional outage. Table sizes include indexes, WAL is cluster-wide, CPU and peak RSS cover helper and application child processes, excluding database container resources. This is a short M2 baseline. Sustained 10-minute release throughput, 100-client load, physical storage loss and the full 10-million-event fixture remain unmeasured.

## M2 baseline on 2026-12-25

[Raw samples](../../benchmarks/m2-local.json) · [script](../../benchmarks/m2.py). The owner accepted local hardware for this baseline. Intel i7-13700H, 20 logical CPUs, 16,215,920 KiB RAM and a virtual disk differ from the proposed 8 vCPU, 16 GiB NVMe target. PostgreSQL 17.12 had fsync and synchronous_commit on and 128 MB shared buffers. Each request was 49,183 bytes. Four warmup batches preceded 32 measured batches per scenario.

| Scenario | Events/s | Batch p50 / p95 / p99 ms | Counter lock samples | Failures |
|---|---:|---|---:|---:|
| Single operation | 7,428.47 | 22.246 / 31.776 / 41.170 | 86 | 0 |
| Four operations | 14,679.96 | 8.758 / 14.680 / 15.450 | 0 | 0 |
| Four operations with embedded worker | 12,529.71 | 10.079 / 30.716 / 31.207 | 0 | 0 |

All 3,400 acknowledgements survived the server kill and restart with the worker offline. After killing a worker with a committed lease, exactly one expired attempt was followed by successful completion. A separate replacement drained the queue in 16.436 s. Embedded processing needed 5.882 s of additional drain time after the lock sampler finished. All 5,000 projections existed. Projection lag including outage was 6.697 / 15.645 / 16.551 seconds at p50 / p95 / p99.

The hot operation exhibited more lock contention. One serial worker drained much more slowly than these short bursts arrived. Sustained operation needs capacity measurement with additional consumers and a review of bounded batch processing before any throughput claim. The 100,000 pending limit remains enforced. See the raw output for table, WAL and process measurements. Physical host disk traffic and database CPU/RSS were not measured.

Local `just check test test-integration test-e2e test-storage test-security test-ingestion test-workers`, `just test-db`, `just security-audit` and `just benchmark` passed. The worker suite exercised two operations, denied unscoped access, exclusive claims, lease renewal, stale writes, duplicate completion, a blocked checkpoint, three exhausted attempts, archived denial and simultaneous replay with one 409. The ingestion suite rechecked the full-queue limit. The independent review requested explicit timeouts, retry fencing, second-operation denials and a worker kill while leased. All four were implemented and exercised in the final verification.

Independent reviewer approved 1efa311 after re-review. Hosted checks required before integration.
