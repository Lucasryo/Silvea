---
name: concurrency-audit
description: Find race conditions between concurrent actors. Use for read-decide-write without a lock, a lost update between two tabs, jobs or a job and a request, a double submit, a get-or-create without a unique index, a counter or limit checked before the insert, or a duplicate row that appears only in production.
---

# Audit concurrent writers

Read AGENTS.md, CLAUDE.md, and the project's rules for atomic writes, tests and
queue concurrency, then the rules of the requested area.
Report first. Apply only on an implementation request or in audit-tree apply mode.

Every finding names two actors that can run at the same time: two tabs, a
double click, the web and a mobile or API client, a webhook and a sync job, two
retries of one job, two nodes of the same cron.

## Find candidates

- a read followed by a write of the same row;
- a count, limit or existence check followed by an insert;
- functions named get-or-create, find-or-create or ensure;
- existing locks, upserts, version columns and bulk conditional updates;
- unique indexes and unique job keys.

Also read every record that a long-lived page or process loads once and writes later: the
row can change between the two.

## Interleave the two actors

For each candidate write the steps of actor A and actor B, then the order
that breaks the result.

| Race | Evidence | Repair |
|---|---|---|
| Check then act | A count, a limit or an existence check, then an insert | One atomic statement: a unique index with an upsert, or an update with the condition in its `WHERE` |
| Lost update | Two writers load the row and each writes every field | Write only the changed fields, or lock the row in the transaction that decides |
| Stale record | A write built from a record loaded earlier | Load the stored row inside the writer |
| Duplicate work | Two jobs or nodes process the same entity | A unique job key, or a claim with a conditional update that one actor wins |
| Lock order | Two transactions lock the same rows in a different order | One documented order, usually by id |
| Read during a write | A read between two writes of one step sees half of it | One transaction for the step |

Prefer a constraint to a lock and a lock to a process. Do not serialize
through a single process or an advisory lock what one statement can decide.

Prove each race on one connection: run both branches of the atomic
statement (the winner, then the loser), never a second PostgreSQL connection
or a sleep, unless the project has its own harness for real concurrency.

Rank charges, limits, balances and invites first. Report the two actors, the
breaking order, the user-visible result, the atomic statement that fixes it,
and its test. Hand aggregate rules to
`aggregate-invariants-audit`. Hand effects
around the commit to `post-commit-effects-audit`.
