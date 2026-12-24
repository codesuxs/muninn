# Execution plan convention

For each nontrivial task create docs/plans/TASK-NNN.md (create directory on first use). Include:
- objective and linked requirement/task/accepted ADRs;
- current state and evidence from repository inspection;
- dependencies and exact owned paths;
- steps and expected artifacts;
- migration/compatibility and rollback strategy;
- security and performance risks;
- acceptance tests and exact commands;
- stopping point, assumptions, open choices and approvals;
- progress checklist, actual command outputs summarized, deviations and decisions.

A plan is a living record, not permission to expand scope. Coordinate shared schema and migration ownership before branching; run latest main in integration. When a requirement conflicts or tool is unavailable, record BLOCKED and stop or propose an approved fallback. No destructive commands or external deployments on assumptions. Independent reviewer uses the task criteria and actual diff. Update STATUS.md on integration, not concurrently in multiple branches; keep branch-specific results in task plan.
