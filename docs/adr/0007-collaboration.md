# ADR-0007: Optimistic concurrency and resumable notifications

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Require expected_version on edits and return 409 on stale writes. Replay committed operation changes via SSE using ADR-0004 checkpoints. Keep timeline pagination independent. Reauthorize subscriptions, bound replay and require resync after expiry.

## Alternatives
Mandatory row locks, CRDT for all fields.

## Consequences
Fewer application locks; conflicts require UX and tests.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
