---
name: disaster-recovery-audit
description: "Review backup and recovery plans against documented recovery time and data-loss objectives. Use to assess whether a workload can be restored consistently."
---

# Disaster Recovery Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Read approved architecture records, backup policies, recovery runbooks and sanitized drill results. Identify critical stores, externally managed state, dependency order and stated recovery time (RTO) and recovery point (RPO) targets. Mark missing targets unknown.
2. Trace a documented failure scenario from detection through restore, validation and return to service. Compare the latest demonstrated restorable point with the incident time. Include detection, provisioning and validation in the timeline.
3. Check consistency across databases, object storage and queued effects. Look for reconciliation of writes after the recovery point and duplicate notifications or payments on replay. A successful backup job alone cannot establish recovery.

Report evidence dates, tested scope, objective gaps and acceptance criteria for an isolated drill. Keep this review documentary. Do not access backup payloads, initiate restores, fail over systems or change retention.
