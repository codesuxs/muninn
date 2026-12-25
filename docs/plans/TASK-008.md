# TASK-008 · Web event explorer

[Assignment](../../tasks/008-web-event-explorer.md) · FR-01–04 · ADRs 0006, 0007, 0009, 0011. TASK-007 integrated at a58c251. Existing Vite shell has no authenticated API. Rust provides enrollment, session, timeline, replay, revisions, membership and private views.

The owner and independent reviewer approved D20. Use cream and teal with a keyboard accessible operation picker, live status and account in the header. Timeline, saved views, management and manual entry sit above filters. Show time, type and summary beside original details, annotations and correction history. At narrow widths, switch to details with focus and scroll restoration. Target WCAG 2.2 AA and current desktop Chromium, Firefox and Safari, including 320 CSS pixel layouts. Automate Chromium, keyboard, live feedback, focus and overflow tests. Manual assistive technology and other browser checks remain separate from automated coverage.

Independent technical review approved the additive caller role in operations, pinned openapi-typescript 7.13.0 for local generation, loopback port override and disposable demo and browser fixtures. Own apps/web, packages/api-client, apps/server operation DTO and port, schemas/openapi-v1.yaml, tests, root pnpm and Playwright config, Justfile, CI, README, docs/foundation.md and ledgers. No migration. Ship server first. Roll back web then API. Never persist bearer tokens or ingest data from external systems.

- [x] Generate the client and check drift. Verify demotion and token roles.
- [x] Implement authentication, membership, virtualized timeline, event entry, filters, saved views and revision histories. Bound requests and disconnect on scope loss.
- [x] Test real browser sessions on isolated fixtures including competing edits, live reconnect, keyboard and revocation. Run all prior gates plus explorer tests.
- [x] Record results, limitations, independent review and require hosted checks before merge.

Local results on 2026-12-25

- Passed `just check test test-integration test-e2e test-storage test-security test-ingestion test-workers test-queries test-revisions`, `just test-db`, `just security-audit` and `just test-explorer`. The generated Rust schema, TypeScript declarations and operation map are checked for drift. The security suites exercised service read access and role demotion.
- Six Chromium scenarios passed against an isolated API, worker and PostgreSQL. Verified virtual rendering, filters and views, operation isolation, keyboard and mobile focus at 320px, two-session optimistic edits and explicit draft rebase, corrections and history, reconnect with the same checkpoint, enrollment, membership revocation, archive/reopen, creation, draft preservation during insertion and local logout on network failure.
- Verified `pnpm demo` with the pinned package manager and inspected a 1200×850 Chromium capture. The default package manager in this sandbox could not populate its read-only home cache. The standalone Bash launcher avoids that step after installation. The demo prints its random password only to an interactive terminal. The smoke server has no database by default. No real accounts or production deployment.
- Reviewed `pnpm licenses list --json` for 172 installed package versions. The build generator and TanStack runtime packages declare MIT. Distribution approval remains separate. No new Rust dependencies.
- Early browser runs exposed a stale archive cache, textarea matching against existing text, connection setup latency through the proxy and a port reuse failure. Fixed invalidation, used accessible role locators, accounted for backoff plus the first heartbeat and verified rapid restarts. Review also required anchoring replay across refetches, cancelling old operation requests, bounding sign-out, keeping active drafts, separate membership cursors and explicit fixture interruption failures. Independent reviewer approved the revised implementation. Preserve the editor on transient background refresh failure.
- WCAG 2.2 AA is a target. Manual screen reader, Firefox and Safari checks were not run. The timeline refreshes active pages in coalesced batches from change references. A disconnected browser can retain its last authorized data until the server is reachable. Local sign-out clears the UI immediately but an unreachable server cannot confirm revocation.

Independent reviewer approved d11a0fc after re-review. Hosted checks required before integration.
