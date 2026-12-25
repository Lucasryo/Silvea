---
name: mocking-audit
description: "Review mocks, spies, stubs and fakes for unrealistic responses and tests coupled to call sequences. Use when refactors break tests despite unchanged behavior."
---

# Mocking Audit

Read AGENTS.md, CLAUDE.md and the applicable project rules. Report by default. Edit only on an implementation request or in audit-tree apply mode.

1. Identify the subject and every replaced boundary. Compare the double's inputs, outputs, errors, timing and state transitions with the actual interface and a maintained fixture or integration test.
2. Trace a false positive. A stub may accept any tenant, skip serialization or return a success shape the real collaborator never produces. Check whether the test would still pass if the required result were discarded.
3. Trace a false negative. Would reordering independent reads or batching calls break expectations? Preserve interaction assertions when the interaction is itself the contract, such as exactly one enqueue or no charge on rejection.

Report test and collaborator locations, mismatch, observable risk, narrower double or real local implementation and a contract check. Never replace isolated doubles with live provider calls during discovery.
