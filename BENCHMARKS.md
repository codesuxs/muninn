# Benchmark plan (targets, not measured results)

Reference environment proposal: 8 vCPU, 16 GiB RAM, NVMe, Linux, pinned images/versions; record actual CPU, memory, storage, DB settings, fsync/synchronous_commit, worker and client configuration. Synthetic events about 1 KiB excluding evidence. No AI in synchronous ingestion. Baseline at M2 and again before release; don't compare different durability configurations.

| Workload | Initial target | Measurement |
|---|---|---|
| Sustained batch ingestion | 5,000 events/s | committed unique events per second over 10 minutes after warmup; batch 50–200 as configured |
| Indexed scoped list | p95 <= 100 ms | mixed concurrent workload, cursor page 100 |
| Live update | p95 <= 250 ms | database commit to subscribed client receipt |
| Dataset | 10 million events | seeded multiple operations, distribution and selectivity documented |
| Concurrent clients | 100 | representative read/write mix; report failures and rate |
| Durability | 0 acknowledged losses | controlled process kill/restart with client-side ack ledger; separate disk-loss restore scenarios |

Targets provisional; report p50/p95/p99, error rate, CPU, RSS, DB waits, disk IO, queue backlog and projection lag. Use k6 or equivalent for HTTP; Criterion for isolated Rust functions. Fix seeds and record exact load scenarios. Warm and cold queries, burst overload with explicit rejection, mixed upload/search, annotation conflict, worker retry, reconnect, export, graph projection, backup/restore. Measure recall@k with operation-filtered semantic retrieval separately. Avoid tuning away durability or security.

Acceptance: runnable scripts, raw machine-readable results, reproduction instructions, interpretation, limitations, comparison to prior baseline on equivalent hardware. Missing measurements are NOT RUN, not passing. Flag regressions >10% in p95 or throughput as review candidates (not hard gates until variability is characterized). MVP may proceed with documented target misses and approved remediation, never with correctness/security failures.

## Incremental evidence

005 owns the M2 ingestion, restart and worker baseline. Compare one hot operation with distributed writes and record lock waits, audit/outbox costs and lag during outages. 006–008 measure pagination, replay and browser responsiveness. 009–010C measure streaming, import/export and recovery. 011–012 measure retrieval, projection lag and rebuilds. 015 measures optional retrieval. 017 consolidates equivalent runs. Keep seeded inputs, exact commands and raw outputs per milestone. Record disk-full and bounded rejection behavior.

At the proposed peak, ten minutes produces three million events. Ten million events cover about 33 minutes at that rate. This is workload arithmetic only. Size retained storage separately using observed daily volume, evidence, indexes, WAL, derived data and backup overhead.
