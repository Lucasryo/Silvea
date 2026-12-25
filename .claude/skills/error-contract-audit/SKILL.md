---
name: error-contract-audit
description: Review error contracts across application boundaries. Trace returned errors, rollback reasons, exceptions, retries and translation to GraphQL, web and tools.
---

# Error Contracts Audit

Read AGENTS.md, CLAUDE.md and the applicable rules. Report by default. Edit only on an implementation request or in audit-tree apply mode. Narrow these starting points to the selected scope.

Find return codes, result variants, thrown exceptions, rollback paths and error handlers. Compare declared contracts to every caller.

1. Identify local errors in each branch including implicit fallthrough, invalid casts, stale records and repository failures. Follow transaction results through the facade and every surface that translates them. Verify authorization and idempotent replay.
2. Name closed error unions at their owner. Keep arbitrary external failures open only at pass-through boundaries and document why. Avoid redundant unions that collapse to an arbitrary value. Keep unexpected faults observable and raw provider messages private.
3. Exercise one representative success, one refusal without writes and a retry or partial failure. Compare result tags and units with the declared contract. Report unreachable branches separately and require production evidence before removal.

Report the owner, caller, evidence, impact, smallest justified change and regression proof. Separate verified findings from candidates and name any checks left to CI.
