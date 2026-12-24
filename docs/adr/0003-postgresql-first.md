# ADR-0003: PostgreSQL-first

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Primary relational source, FTS, outbox; filesystem evidence baseline.

## Alternatives
Mandatory search, graph or queue clusters.

## Consequences
Lower operating cost; benchmark before adding services.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
