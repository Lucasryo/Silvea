---
name: index-efficiency-audit
description: "Review an index portfolio for overlap, disuse and write amplification. Use to evaluate retention or consolidation across a representative workload."
---

# Index Efficiency Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Inventory definitions on one table including key order, direction, expressions, predicates, uniqueness, included columns, collation and index method. Map constraints and known query families to each definition.
2. Compare exact duplicates and leading prefixes. A shorter index may still be cheaper. Partial predicates, sort direction, covering columns and uniqueness can change semantics. Identify a use case the proposed survivor cannot serve.
3. Read existing usage and size statistics with the observation window, resets, replica coverage and uncommon reporting jobs. Relate reads to write frequency and maintenance cost. Zero recorded scans alone cannot justify removal.

Report table and index names, defining files, protected contracts, workload evidence, trade-offs and the validation needed before any change. Never drop or disable indexes during an audit. Route individual plan analysis to `query-plan-audit`.
