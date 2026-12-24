# ADR-0012: Retention and recovery

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
Evidence, database records, derived stores and backups can diverge.

## Decision
Require explicit deletion policy, audited propagation and coordinated recovery. Rehearse restoration before MVP with permissions, digests and deletion checks. Keep automatic destructive expiry off until configured.

## Alternatives
Defer restoration until final release.

## Consequences
Budget backup storage and document residual copies. Repeat rehearsal for enabled extensions and incompatible upgrades.

## Revisit when
Deployment requirements, recovery tests or threat assessments invalidate the decision. Record compatibility and migration costs before superseding.
