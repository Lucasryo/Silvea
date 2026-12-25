---
name: duplication-audit
description: Locate and prioritize repeated code and template blocks across files. Use for DRY, duplicated code, copied business rules, duplicate delegates or parallel implementations that can drift.
---

# Audit duplication

Read AGENTS.md, CLAUDE.md, the project's rule for shared helpers when it has
one, and the rules for the requested area. Report first. Apply only on an implementation request or
in audit-tree apply mode.

## Locate the copies

Run from the repository root; `<skill-dir>` is this skill's directory. Pass
focused directories or files.

```sh
python3 -B <skill-dir>/scripts/blocks.py --lines 8 --limit 20 src/billing
```

Directory scans use the common extensions listed in [blocks.py](scripts/blocks.py).
Pass `--ext ts --ext tsx` to select extensions, including ones outside that list.
Explicit file paths work with any extension.

Each row shows matching line count and the two starting locations. The
scanner compares stripped nonblank lines across files. Only Elixir sources
get extra filtering for comments, imports and documentation. It groups
adjacent windows against the first occurrence. It cannot infer semantics,
detect every renamed copy or distinguish every string from code. Inspect
the original ranges. Search by field names, error codes, predicates and
called operations for near matches and same-file copies. Exclude generated
code, migrations and intentional fixtures.

For delegates compare resolved module, function and arity within each
facade; reuse the project's duplicate-delegate test when it has one. For
repeated work during one execution use repeated-read-audit. For a
missing concept across dissimilar implementations use abstraction-audit.

## Decide what to share

Group findings by the decision that must change together. List callers,
source locations, differing inputs and outcomes, proposed owner, regression
tests and priority. Compare null and missing values, authorization, currency,
time precision, side effects, retry behavior and UI bindings. Record why
similar code that changes independently should remain separate.

When applying, test both consumers and a distinguishing counterexample
before extracting. Keep provider policy at each adapter, use the narrowest
existing owner, migrate callers and remove obsolete paths. Recheck callers,
architecture boundaries and the affected workflows. Report remaining
differences and unverified paths. Line savings alone do not justify a helper.

When a repair moves, merges, splits or rewrites code, follow [safe-refactor.md](../apoio/safe-refactor.md): check the tests of each function it changes, and report what is wrong today separately from what the refactor helps.
