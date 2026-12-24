# ADR-0001: Rust backend

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
Rust/Axum/Tokio and SQLx; TypeScript frontend.

## Alternatives
Node/EffectTS, Go.

## Consequences
Potential resource efficiency and type safety; longer development effort; verify via benchmarks.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
