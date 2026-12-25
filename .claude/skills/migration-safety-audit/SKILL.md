---
name: migration-safety-audit
description: "Review database migrations for blocking DDL, long transactions, rewrites and unsafe backfills. Use before schema changes on populated tables."
---

# Migration Safety Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Identify the engine and version, migration runner, transaction mode and affected tables. Read generated SQL where available. Use existing size and traffic evidence. Do not run migrations or take locks during discovery.
2. For each statement determine lock mode, acquisition wait, conflicting workload, duration until release and whether it scans or rewrites existing rows. Include foreign key validation, index creation and implicit commits. Check the engine's version-specific behavior.
3. For data moves inspect batch key stability, progress checkpoints, retries and concurrent writers. Trace interruption after a partial batch and what a rerun would overwrite. Check the behavior of empty, large and partially migrated tables.
4. Compare staged alternatives such as building an index online where supported or validating a constraint separately. Check runner restrictions, partial failures, timeout handling and recovery. Send mixed application versions to `deploy-compatibility-audit`.

Report migration and statement locations, lock evidence, affected operations, unknown scale, safer order and an isolated rehearsal plan. Distinguish reversible DDL from recoverable data.
