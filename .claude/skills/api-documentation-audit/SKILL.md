---
name: api-documentation-audit
description: "Audit API reference material, generated schemas, SDK snippets and examples against the implementation. Use when documented requests or responses may be stale."
---

# API Documentation Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Match documentation and implementation by published version. Locate the route or operation, schema source, generator, validators, serializers and consumer example. Identify which artifact is authoritative for each promise.
2. Walk a documented request through parsing, defaults and validation. Compare the returned fields, units, nullability, pagination, asynchronous states and documented errors against real serializers and operation tests.
3. Check example payloads against the versioned schema using synthetic data and existing offline tooling. Verify at least one failure example. A schema-valid example may still promise an unsupported state transition. Do not send sample mutations to live services.

Report document and code locations, exact contradiction, corrected example, owner of the generated source and a repeatable check. Escalate possible behavior changes to `api-compatibility-audit` before rewriting the promise.
