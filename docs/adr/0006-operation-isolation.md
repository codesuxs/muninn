# ADR-0006: Operation isolation

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Use shared deny-by-default capabilities, operation-scoped keys and row policies with transaction-local context. Separate migration, runtime and worker identities. Allow workers narrowly scoped job discovery and require operation context for processing. Apply policy to evidence, subscriptions, counts, projections and exports. See SECURITY.md and the data model.

## Alternatives
UI-only or middleware-only filtering.

## Consequences
Defense in depth; test pooled context and all surfaces.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
