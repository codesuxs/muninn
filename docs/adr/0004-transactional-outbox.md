# ADR-0004: Transactional outbox

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Commit originals, retry outcome, audit, ordered change records and outbox atomically. Allocate each operation’s checkpoint range under a transactional counter lock held to commit. Workers lease jobs for asynchronous projections. Fence projection, completion and checkpoint writes by current lease token and expiry. Retry idempotently with bounded backoff, visible dead letters and authorized replay. Measure contention and reject overload before acknowledging.

## Alternatives
Best-effort messages, immediate enrichment.

## Consequences
Eventual consistency; monitor lag; no exactly-once claims.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
