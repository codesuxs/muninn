# Muninn · assessment logging platform

Muninn is the working name for a self-hosted platform for authorized assessment documentation, evidence and reporting. The event explorer supports scoped operations, collaborative notes, corrections, saved views and live replay.

## Try the explorer

With the [development tools](docs/foundation.md), Docker Compose, Python 3.10+ and OpenSSL installed, run the following in an interactive terminal from the repository root.

```sh
pnpm install --frozen-lockfile
pnpm demo
```

Open http://127.0.0.1:5188 and sign in as `demo` using the random password shown in the terminal. Select a row or use the arrow keys and Enter. Escape returns to the list. Try adding an event, saving a filter or opening the same operation in another tab to watch edits.

The launcher uses a temporary local PostgreSQL container and loopback API on port 3018. Ctrl+C discards the sample workspace. Use synthetic data only. For an existing install, `bash tests/integration/run.sh demo` starts the same demo directly. The browser tests use separate ports 3019 and 5189.

## Start here

1. Read [the M0 planning ledger](docs/plans/M0.md) and [decision register](docs/DECISIONS.md) for the owner-approved architecture and remaining verification. STATUS.md records the last integrated baseline.
2. Follow the [development guide](docs/foundation.md) to run the demo and checks. See the [TASK-000 ledger](docs/plans/TASK-000.md) for local results and pending review.
3. Follow ROADMAP.md in dependency order. Use prompts/03-review.md in a separate session and require owner approval before integration.
4. Record task evidence in the task plan and consolidate STATUS.md at integration.

## Guide

| File | Role |
|---|---|
| AGENTS.md | Standing agent rules |
| SPEC.md | Product requirements and non-goals |
| ARCHITECTURE.md | M0 architecture, stack, boundaries |
| ROADMAP.md | Milestones and task dependencies |
| PLANS.md | Execution plan format |
| SECURITY.md | Security policy and threat model |
| BENCHMARKS.md | Proposed performance budgets and methodology |
| STATUS.md | Current implementation ledger |
| docs/ | Contracts, schemas, ADRs and decisions |
| tasks/ | Bounded implementation assignments |
| prompts/ | Reusable Codex workflows |

TASK-000 verifies exact toolchain versions, compatibility and licenses. No vendor account or secret is required for planning.
