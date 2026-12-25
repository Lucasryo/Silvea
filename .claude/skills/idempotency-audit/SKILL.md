---
name: idempotency-audit
description: Audit writes for duplicate effects when the same intent is submitted twice, retried after a lost response, or redelivered. Use for idempotency keys, repeated creates, increments, toggles, job retries and replay across the web UI, GraphQL, chat, MCP, APIs and webhooks.
---

# Audit one intent across retries

Read AGENTS.md, CLAUDE.md, the project's rules for atomic writes and
idempotency when it has them, and the scoped rules for the selected flows. Report first. Apply repairs only on an explicit
implementation request or in audit-tree apply mode.

## Inventory writes from both ends

Start with the reported operation. For an open scope, inventory entry points
and sample across domains, prioritizing money, access and irreversible sends.
Record the scope, revision, coverage and omissions. Use these as starting points.

- entry points that create, add, apply, toggle, publish, send or import;
- database writes, increments and job inserts;
- existing protection: idempotency keys, replay handling, upserts and unique indexes, in source, migrations and tests.

Group callers by the service that owns the effect. Trace each public path
through middleware, authorization and transaction boundaries to the rows,
jobs, analytics, messages and provider operations it can produce. Check the
actual unique index columns and predicates, including nulls and soft deletes.
A missing key in one module is a lead. A caller can already protect it.

## Follow the identity

Apply the project's write-idempotency rule, when it has one.
Record the entity that owns the ID or unique combination for each write.
Flag a generic receipt table, a server-generated trace ID, and a payload-only
key for repeatable actions. Check for client-supplied IDs in the request,
separately from IDs generated for the response.

- State what counts as one command, who can retry it, and how long it lives.
  Follow the identifier from the original action through reconnect, retry
  and worker restart. Check owner, tenant/account, operation and payload binding.
  Prefer a durable domain ID or scoped unique value. For each case, record the
  identity, its scope and lifetime, where it is enforced, and a similar-looking
  action that must still succeed. For example, one open invoice per order
  per account blocks a double submit, preserves other orders and allows a new
  invoice after cancellation.
  Test across callers with missing and different request keys. When identical
  actions are legitimate (two debits of the same amount), replay the ID of
  the original intent. A fresh server UUID per attempt cannot identify it.
- Check GraphQL inputs and resolver mapping separately from web form
  state. For AI and MCP tools, trace the tool registry and execution path
  for auto-approval and confirmation. Compare a replay with the same key to a new tool call.
  For jobs, distinguish enqueue uniqueness from retrying the job body. For
  webhooks, distinguish delivery IDs from the business event.
- Locate the atomic decision that prevents a second effect. Compare the
  persisted result and the caller's response. A lock can serialize two inserts.
  A disabled button, a transaction alone or a pre-insert lookup cannot prove
  replay safety. A set-to-value update can still emit a second event.
- For external effects, check the gap between remote success and local
  persistence. Look for a stable provider reference and reconciliation.
  Use [external-call-resilience-audit](../external-call-resilience-audit/SKILL.md) for adapter
  behavior and [concurrency-audit](../concurrency-audit/SKILL.md) for races between distinct commands.

## Challenge the contract

| Scenario | Evidence to collect |
|---|---|
| First commit succeeds, response lost, same command arrives again | Row IDs, counts, totals, response and downstream effect counts after each attempt |
| Two attempts overlap, or a job crashes mid-step | Deciding statement, loser outcome, rollback, pending claim recovery and remaining effects |
| A arrives again after B, a date boundary or job pruning | Whether A reverses newer state, moves an expiry or consumes a new delivery window |
| Same key with changed input or another tenant | Contractual conflict or isolation, no leaked result or new effect in the original scope |
| Fresh intent with identical data | Independent success where allowed, or the documented business uniqueness rule |

Use existing tests and canonical GraphQL documents. Where runtime evidence
is needed, use synthetic fixtures in the local test sandbox and mocked ports.
Read back the state. Never replay a live payment, send or customer request.
When a test
harness makes concurrent tasks share one connection, it cannot show a real race. Label interleavings inferred from
code separately from observed sequential replays.

Report by effect and surface, with evidence paths and lines, reproduction,
impact, confidence, existing protection, compatible repair and a regression
test. Separate reproduced failures, code-only risks, protected paths and
unknowns. A repeated create without a request identity demonstrates exposure
to retries, not that any two production rows represent the same intent.
