---
name: test-performance-audit
description: "Audit slow test feedback using suite timing reports. Use to distinguish expensive setup, slow cases, serial bottlenecks and uneven shards."
---

# Test Performance Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Choose comparable runs with matching revisions or known diffs, runner class, worker count, cache state, selected tests and retries. Separate elapsed time from summed worker time. Identify the slowest shard and idle capacity.
2. Break down startup, discovery, per-suite setup, per-case fixtures, test body, cleanup and waiting. Rank repeated costs by time per invocation times frequency. Check whether the timing format includes setup before attributing it.
3. Compare sparse and full fixtures for the same assertion where measurements are authorized. Preserve necessary persistence and isolation. Check whether reuse shifts cost into cleanup, and whether faster cases shorten the critical path.

Report timing sources, file or fixture owner, sample count, variability, estimated versus measured impact and a same-selection verification plan. Route workflow scheduling to `ci-efficiency-audit`.
