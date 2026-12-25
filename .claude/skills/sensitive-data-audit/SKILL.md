---
name: sensitive-data-audit
description: Audit sensitive data handling in records, debug output, database fields, log metadata, exceptions, serialization and analytics. Use for credentials, contact data and financial identifiers.
---

# Sensitive Data Audit

Read AGENTS.md, CLAUDE.md and the applicable rules. Report by default. Edit only on an implementation request or in audit-tree apply mode. Narrow these starting points to the selected scope.

Identify sensitive fields and the project’s redaction settings, log formatters and serialization allowlists.

1. Trace a field from parsing through validation, nested containers, exceptions, telemetry and persistence. Record each intended recipient and the minimum fields needed. Use synthetic markers and local sinks only. Keep raw values out of evidence.
2. Inspect the value, its parent and the error path. Prefer a debug allowlist for input records and persistence-layer redaction for sensitive fields. Test that diagnostic fields remain readable. Check explicit map conversions, JSON and log metadata separately because they can bypass debug formatting.
3. Inspect asynchronous boundaries for retained credentials or arguments. Verify decoded output or captured metadata for the exact sink and include a positive control proving the sink ran. Avoid globally muting logs or hiding unrelated failures.

Report the owner, caller, evidence, impact, smallest justified change and regression proof. Separate verified findings from candidates and name any checks left to CI.
