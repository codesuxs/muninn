# ADR-0005: Immutable originals and read projections

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Keep the canonical submitted observation, provenance and digest immutable during normal use. Version annotations and corrections separately with actor history. Rebuild derived views from the surviving originals and revisions. Authorized deletion follows ADR-0012.

## Alternatives
Mutable log-only table, full event sourcing.

## Consequences
Traceability with additional schemas; explicit retention/deletion.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
