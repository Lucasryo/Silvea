---
name: documentation-drift-audit
description: "Audit README files, setup guides, architecture notes and runbooks for stale claims. Use when commands, defaults, paths or ownership changed."
---

# Documentation Drift Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Start from a changed file, setting or command. Search documentation for the current spelling, previous names and copied examples. Identify audience, release version and whether the document describes current behavior, history or a proposal.
2. Trace each actionable claim to the command parser, build manifest, configuration loader or code path that implements it. Compare prerequisites, working directory, defaults, expected output and failure recovery. Read scripts before considering execution.
3. Use safe offline examples or existing CI evidence. Do not execute deployment or destructive instructions to prove drift. Preserve historical design decisions and edit the source of generated documents when authorized.

Report document and implementation locations, reproducible contradiction, corrected wording and a lightweight guard. Route API reference material to `api-documentation-audit` and agent instruction usefulness to `agent-text-audit`.
