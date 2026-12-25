---
name: deploy-compatibility-audit
description: Check that a change is safe while old and new code run together. Use before a change to job arguments, a worker or queue name, a cached value, a published message, a column, an enum value, an API field, a session or token payload, long-lived process state or a feature flag payload, and to judge whether a release can be rolled back.
---

# Audit deploy compatibility

Read AGENTS.md, CLAUDE.md, and the project's rules for migrations, processes,
workers and feature flags, then the rules of the requested area. Report first.
Apply only on an implementation request or in audit-tree apply mode.

Find the deploy strategy (`fly.toml`, Kubernetes manifests, release scripts).
With a rolling or blue-green deploy, for some minutes old and new nodes serve
requests, run jobs and share the database, the cache and the message bus. With a
stop-and-start deploy, queued jobs, stored data and tokens still cross releases. Installed clients (mobile, desktop, API consumers) can stay on
an old build for months.

## Find what crosses a release

Start from `git diff <target branch>...` or the requested area.

Look for migrations, job classes and their argument parsing, published messages and their handlers, cache reads and writes, and changed types or enums that are stored or sent.

## Check each crossing

| Crossing | Old code meets new data, or new code meets old data | Safe order |
|---|---|---|
| Column | Old code inserts without the new column or reads the removed one | Add nullable or with a default, deploy, backfill, then enforce; remove in a later release after the code stops reading |
| Enum or status value | Old code crashes on a value it cannot load | Release the reader first, the writer after |
| Job arguments | A job enqueued by one version runs on the other | Add keys as optional; accept the old shape until the queue drains |
| Worker or queue name | A queued job names a class or module that no longer exists | Keep the old name delegating for one release |
| Cached value | A value cached by one version is read by the other | Version the key, or tolerate both shapes for one release |
| Published message | A node receives a shape that only the other version handles | Add the new shape; accept the old one for one release |
| Process state | A long-lived process or open connection keeps the old state after the code changes | Rebuild from the source; never assume the new shape |
| Session, token, signed payload | A token issued before the deploy is verified after it | Accept both until the old one expires |
| GraphQL or public API | An old client build sends the old request | Additive only; gate new behavior on client capabilities |
| Flag payload | The code reads a payload key before the flag provider has it | Default in code |

Then answer the rollback question: after this release writes data, can the
previous release still read it? If not, say that the change is one-way and
split it.

Prove a job or message crossing with a test that passes the old shape to the
new code. Report each crossing, the unsafe interleaving, the release order
(one PR per step), and what must wait for a later release. Hand lock and
timeout risk of the migration itself to [migration-safety-audit](../migration-safety-audit/SKILL.md).
