---
name: yagni-audit
description: "Audit speculative abstractions, optional modes, hooks and configuration built for future requirements. Use when deciding what can be deferred."
---

# YAGNI Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Inventory optional parameters, extension registries, strategy interfaces and configuration switches. For each, trace the alternatives actually selected by callers, deployed settings, tests and documented consumers.
2. Find a requirement, rollout, compatibility window or external integration that needs the extra path today. Distinguish an unobserved client from a proven unused option. Preserve public commitments, recovery modes and isolation boundaries even with a single implementation.
3. Compare the ongoing cost of carrying the option with adding it at the first concrete use. For example, trace how many layers forward a mode that every caller fixes to the same value. Test whether removing it would change defaults or serialized data.

Report each candidate's location, active options, evidence searched, remaining uncertainty, smallest deferral and a test for the supported path. Route wholly unreachable symbols to `dead-code-audit`.
