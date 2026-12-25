---
name: ci-efficiency-audit
description: "Review continuous integration workflows for redundant jobs, cache effectiveness and scheduling delays. Use when builds cost too much or feedback arrives late."
---

# CI Efficiency Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Map triggers, path filters, matrix expansion, dependency edges, required checks and runner limits. Compare actual workflow runs for one change, including push and pull request events. Check whether apparently duplicate jobs test different commits or environments.
2. Build a timeline from existing CI records. Separate queue wait, provisioning, install, execution, artifact transfer and retries. Calculate critical path elapsed time separately from total runner minutes. Avoid double-counting overlapping waits.
3. Inspect cache key inputs and invalidation against toolchain, platform and lockfiles. Compare warm and cold restores including upload cost. Verify any proposed job consolidation preserves coverage, required check names and release gates.

Report workflow locations, run references, observed cost, proposed schedule and an event matrix covering source-only, test-only and deleted files. Never disable checks, cancel runs or purge caches during discovery.
