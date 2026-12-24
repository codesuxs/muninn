# ADR-0002: Modular monolith

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A greenfield, local-first, collaborative assessment logging platform requires secure and efficient operation with low deployment burden.

## Decision
One shared composition layer wires inward-facing application ports. Standalone runs bounded workers in the server. Team mode runs the same handlers in a separate worker process. Both use durable leases. Keep modules together until ownership or measurements justify extraction.

## Alternatives
Microservices from day one.

## Consequences
Simpler transactions and deployment; extract only when scaling or ownership evidence warrants.

## Revisit when
Measurements, changed requirements or security evidence justify a different decision. Document alternatives and migration cost before changing.
