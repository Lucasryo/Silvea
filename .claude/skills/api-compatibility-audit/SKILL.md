---
name: api-compatibility-audit
description: "Compare API revisions for source, wire and behavioral compatibility. Use before publishing schema changes, deprecations or new defaults to existing clients."
---

# API Compatibility Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Choose the supported baseline from the released schema, SDK or documented version policy. Record the target revision, actual consumer versions and deprecation window. Do not assume the current branch represents production.
2. Compare requests and responses separately. Check new mandatory inputs, removed fields, type ranges, nullability, enum expansion, unknown-field handling, defaults, error codes and ordering. An additive enum value can break an exhaustive reader.
3. Trace a previously valid request through the new contract and decode a new response with an old client or recorded contract fixture. Include an omitted optional field and a rejection. Use local examples without contacting live clients.

Report the exact operation and diff, affected version, failure example, compatibility bridge and policy for retiring it. Separate confirmed breaks from possible strict-client failures. Use `deploy-compatibility-audit` for temporary mixed servers.
