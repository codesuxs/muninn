# ADR-0010: Evidence lifecycle

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
Database transactions cannot commit filesystem changes atomically.

## Decision
Use generated operation-scoped storage keys, reserved quota, staged streamed hashing, quarantine and explicit reviewer release. Reconcile interrupted transitions. Serve only authorized available objects.

## Alternatives
Automatic release or mandatory external scanner.

## Consequences
Reviewers may delay availability. Release is no guarantee of safety. Test every interruption boundary.

## Revisit when
Deployment requirements, recovery tests or threat assessments invalidate the decision. Record compatibility and migration costs before superseding.
