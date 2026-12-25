---
name: dead-code-audit
description: Audit code for unused exports, obsolete delegates, test-only APIs and unreachable helpers. Use for dead code or visibility reviews. Distinguish indirect runtime contracts from genuine removal candidates.
---

# Audit unused code

Read AGENTS.md, CLAUDE.md and the applicable domain and test rules. Report
findings by default. Edit only under an implementation request or audit-tree
apply mode.

## Collect evidence

Start with the compiler, linter or language server’s unused-symbol results and the project’s public API list. Check generated callers and other packages in the workspace. Use only current artifacts and report any missing callers or stale indexes.

For each candidate, search the exact symbol including function references, strings,
delegates and aliases with `git grep -n -F 'function_name'`. Inspect the
signature, overloads, defaults and conditional builds. Trace wrappers to the last
live target. Review compiler warnings for private helpers. Check history
with `git log -S'function_name' -- path` to find the displaced consumer.

## Classify before removing

- Local callers only may justify private visibility. Test callers only may
  protect a real contract. Keep the assertion against the live operation.
- Check interface callbacks, generated code, reflection, routes, GraphQL, tool
  registries, background jobs including queued names, configuration, scripts,
  release tasks, operational docs and external clients. Record any unresolved
  dispatch or compatibility constraint. Keep those operations.
- For each proposed removal give the file, line, module, name, arity,
  evidence, scope searched, replacement and verification plan. Separate
  uncertain candidates and intentional public APIs from safe removals.

When applying, protect the surviving behavior and authorization first,
remove the smallest unused chain, check public schemas and rerun the
applicable architecture and focused checks. Never infer production inactivity
from a compiled import count.
