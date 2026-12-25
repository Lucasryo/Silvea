---
name: post-commit-effects-audit
description: Trace effects that run before commit, survive rollback or get lost after a database write. Use for notifications, cache invalidation, background jobs and provider calls.
---

# Audit side effects around a transaction

Read AGENTS.md, CLAUDE.md, and the applicable rules of the requested
area. Report first. Apply only on an implementation request or in audit-tree apply mode.

An effect is anything a rollback cannot undo or another process can observe:
a broadcast, a cache invalidation, an email or push, an analytics event, a
provider call, a job published to a separate queue.

## Find candidates

Search transaction wrappers, hooks, event dispatch and queue writes. Identify which connection and transaction each write uses.

A function called from inside another module's transaction hides the effect:
trace each caller of a function that broadcasts or invalidates, up to the
outermost commit, including nested savepoints.

## Order each effect against its commit

Write one row per effect: the transaction that owns the write, where the
effect runs, and who observes it.

| Finding | Evidence | Repair |
|---|---|---|
| Effect before commit | A subscriber or the next request reads through the effect and finds the old row | Return the facts from the transaction; run the effect after confirmed commit |
| Effect survives a rollback | A later step can fail after the email, event or provider call | Move the effect after the commit, or make it a job inserted in the same transaction |
| Effect lost after commit | The process can die between the commit and the effect, and nothing retries | Write an outbox record or transactional job alongside the change and make delivery idempotent |
| Provider call inside a transaction | A connection is held for the request time, and a retry repeats the call | Call first, then write, with an idempotency key for the call |
| Nested ownership | A service broadcasts and a caller wraps it in a transaction | The outermost owner runs the effects; the inner function returns them as data |

Verify that the job or outbox row commits and rolls back with the data. A cache invalidation
that runs before the commit lets a concurrent reader refill the cache with
the old value.

Prove one finding with a test that subscribes or reads through the cache at
the effect and asserts the committed value. Rank money, access and
notification effects first.

Report the owner of each transaction, each effect with its position, the
observer that sees the wrong state, the repair, and the guard that stops a
new one. Hand lock and interleaving questions to
`concurrency-audit` and retry safety of the
provider call to
`external-call-resilience-audit`.
