---
name: feature-flag-audit
description: "Review feature flag lifecycle, targeting, fallbacks and stale branches. Use for rollout cleanup or conflicting flag decisions across a workflow."
---

# Feature Flag Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Find definitions, evaluation sites, owners, intended lifetime and release history. Classify release flags, experiments, entitlements and operational kill switches separately. Read existing rollout evidence without changing live targeting.
2. Trace a single subject through request, queued job and follow-up read. Compare on, off, unavailable provider and a value changing halfway through. For interacting flags, identify reachable combinations and invalid dependencies.
3. Check that disabling a feature after new data was written still yields coherent behavior. Before proposing deletion verify every environment, active client version, queued payload and rollback window. A default or age alone cannot prove retirement.

Report the flag and locations, lifecycle evidence, affected cohort, failing combination or cleanup order and the cases that must keep working. Use `deploy-compatibility-audit` for mixed releases.
