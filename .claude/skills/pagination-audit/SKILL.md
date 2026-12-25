---
name: pagination-audit
description: "Audit pagination correctness and scaling for offset, cursor and keyset queries. Use when records repeat, disappear or change order across pages."
---

# Pagination Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Define the promised traversal semantics, page size, sort direction and scope. Trace filters, joins, ordering, limit, cursor encoding and next-page detection. Check that sorting defines a total order including ties and nulls.
2. Compare the seek predicate with the complete order, including mixed directions, precision and tie-breakers. Verify that filters and tenant scope are reapplied. Ensure the extra lookahead row does not become a skipped result.
3. On a bounded fixture with ties across a page boundary, compare concatenated IDs with the full ordered result. Include zero rows, exact multiples, a final short page and backward traversal if supported. Then reason about inserts, deletes and sort-key changes under the promised snapshot semantics.

Report query and caller locations, smallest failing traversal, expected and actual membership, and a regression case. Use measured plans for deep-offset cost. Avoid promising stable snapshots from a cursor alone.
