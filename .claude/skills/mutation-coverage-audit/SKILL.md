---
name: mutation-coverage-audit
description: Audit surviving mutants and test mapping gaps from mutation testing. Use to tell missing regression assertions from equivalent mutations and from a test excluded by the CI selection.
---

# Mutation Coverage Audit

Read AGENTS.md, CLAUDE.md and the applicable rules. Report by default. Edit only on an implementation request or in audit-tree apply mode. Narrow these starting points to the selected scope.

Find the mutation tool, its configuration and the CI job that runs it:

Search the dependency file, the CI workflows, the scripts and the config files for the name of a mutation tool.

If the project has none, report that and stop: adding a tool is a separate decision.

1. Read the actual report and log for each run. Record scope, timeout, selected tests and the mutant change. A zero-mutant or truncated run says little about coverage. A green advisory workflow can still contain survivors.
2. Locate the smallest existing test of the observable effect. Compare the selected test paths and workflow triggers with the code they claim to cover. Reproduce a plausible survivor against the real assertion and a passing control with an authorized focused test run or in an isolated copy. Use [test-audit](../test-audit/SKILL.md) to map gaps to observable behavior. Leave shared files untouched.
3. Repair selection before adding duplicate tests. If the selected test still passes, strengthen the assertion. Verify source-only, test-only and deletion cases. Record equivalent mutants separately. Respect the configured exclusions and CI worker limits.

With custom mutators, preview the actual substitutions on one file (dry run, when the tool has it) and check the report for each owner. A change in AST shape can remove a mutation site while the other owners still pass. Only a completed run establishes which mutants the tests kill.

Report the owner, caller, evidence, impact, smallest justified change and regression proof. Separate verified findings from candidates and name any checks left to CI.
