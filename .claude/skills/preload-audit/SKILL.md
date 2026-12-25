---
name: preload-audit
description: Audit ORM association loading. Use for preload loops, missed join bindings, oversized association trees, or comparisons of batch preloads with joins. Use runtime-query-audit for general SQL counts.
---

# Preload audit

Read AGENTS.md, CLAUDE.md and the applicable data-access rules. Default to a report. Apply repairs only on an implementation request or in audit-tree apply mode.

## Inventory

Find eager loads, lazy relation access in loops and serializers, and explicit joins. Trace helpers and nested loads through the actual caller.

- Check whether relations are already loaded, forcibly refreshed or modified between reads. Measure query growth with the parent count before reporting N+1.
- Compare filters, selected columns and soft deletion. A join that filters parents may still require a separate read to load all children.
- Identify unused branches, high fan-out and per-parent limits. A batch loader may split the IDs into several chunks.

## Compare on the same inputs

Use the `runtime-query-audit` on a bounded seeded read. Compare total, caller and child query counts with one and multiple parents. Count SQL that the caller awaits, including parallel loads. Keep detached processes separate. Capture no SQL, binds or personal data in the report. For a regression test, capture the queries around the operation with the project's query-capture helper or a telemetry handler, excluding fixture setup.

1. Check which fields the caller consumes. A list view may need one association and can skip the rest of the tree. Keep its filters, ordering and page membership.
2. For a matching to-one join, compare hydration from the existing join with a separate load. Keep optional parents with a left join. For collections, compare transferred rows and decoding cost. Joining two collections can multiply rows. Apply limits to parent IDs before hydrating collections.
3. Compare output and errors, including ordering, missing relations, multiple children, tenant exclusions, soft-deleted or hidden rows, currencies, pagination and totals as applicable. Report a changed order even when sets match. Preserve the contract of shared preload helpers, including empty and multi-tenant scopes. A lower SQL count alone cannot prove faster responses.

Report each finding with caller, scope, measured growth or missing fixture, expected contract, trade-off and test. Separate confirmed N+1, fixed-cost reads and unverified candidates. Use [query-plan-audit](../query-plan-audit/SKILL.md) for database plan questions.
