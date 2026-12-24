# ADR-0009: Enrollment and recovery

Status: Accepted · 2026-12-24 · owner approval of M0 recommendations

## Context
A standalone installation must work without a hosted identity provider.

## Decision
Explicitly bootstrap one administrator without shared defaults or logged secrets. Use local enrollment, revocable sessions and scoped tokens. Grant operation creation explicitly. The creator becomes manager. Prevent final-manager removal without approved recovery. Review recovery procedures in 003.

## Alternatives
Mandatory OIDC or implicit administrator content access.

## Consequences
Local account lifecycle and recovery tests are required. Defer OIDC.

## Revisit when
Deployment requirements, recovery tests or threat assessments invalidate the decision. Record compatibility and migration costs before superseding.
