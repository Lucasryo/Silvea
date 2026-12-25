---
name: flaky-test-audit
description: "Investigate intermittent pass and fail results under apparently identical conditions. Use for CI flakes, timing failures and reruns that go green."
---

# Flaky Test Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Pair a failing run with a passing run at the same revision. Record selection, seed, worker count, timezone, toolchain, retry count and failure signature. Separate infrastructure failures and actual product races from harness faults.
2. Trace time reads, waits, random data, iteration order and external dependencies to the failing assertion. Identify the event that should signal readiness. A fixed sleep can conceal a missing completion guarantee.
3. Use existing artifacts first. If focused reproduction is authorized, vary one factor at a time in isolation with a bounded run count. Record failures over attempts, including retries. Route reproducible test order effects to `test-isolation-audit`.

Report run references, source lines, suspected cause, confidence and a deterministic control such as a clock or completion signal. A passing rerun, longer timeout or quarantine alone does not establish a fix.
