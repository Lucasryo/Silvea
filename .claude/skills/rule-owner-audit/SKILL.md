---
name: rule-owner-audit
description: Find business rules decided in more than one place. Use for repeated plan, status or type lists, inline predicates on deleted, hidden, paid or overdue state, a figure recomputed in the web layer, or a suspected drift between two copies of one rule.
---

# Audit rule owners

Read AGENTS.md, CLAUDE.md, and the rules of the requested area. Report first.
Apply only on an implementation request or in audit-tree apply mode.

A rule is a product decision with one right answer: which plans are paid,
which record is visible, which row counts in a total, when an invoice is overdue.

## Find candidates

Start from the project's list of rule owners, when it has one. Otherwise name
the owner as you find each rule. For each rule, search for sites that answer
the same question without calling the owner.

- comparisons of a plan, status, type, source or role with a literal list;
- constants that hold such lists;
- predicates on deleted, archived, hidden or cancelled state outside the query layer;
- arithmetic and sums in the web layer;
- date comparisons that decide due, expired or today.

Also search for a concept with no owner: the same condition written three
times is a rule waiting for a name.

## Compare each copy with the owner

Write one row per site: file and line, the exact set or condition, the layer
(query, model predicate, template), tenant scope, and what the site decides.

| Verdict | Evidence | Repair |
|---|---|---|
| Same rule | Same set and meaning | Call the owner; add the query step or model predicate it lacks |
| Drift | Same intent, different result on a reachable input | A test that fails first, then call the owner. Report the user-visible effect |
| Another concept | A different set on purpose (docs, tests, history) | Keep it; give it an honest name at the site |
| Web recomputation | A figure the domain or another transport already returns | Read the domain value; delete the web formula |

Prove drift with one input both sites can receive. A site with an injected
clock, a different tenant scope, or a compile-time need may have to stay; say why.

Reject an owner that takes a caller flag to serve two concepts, and a
"shared constants" module with no behavior.

Rank money figures and access decisions first. Report the owner, each site
with its verdict, the reachable counterexample, the migration unit, the tests
to keep, and the entry to add to the owner list. Hand transport copies of a
whole workflow to `entrypoint-centralization-audit` and
matching code blocks with no rule behind them to `duplication-audit`.

When a repair moves, merges, splits or rewrites code, follow [safe-refactor.md](../apoio/safe-refactor.md): check the tests of each function it changes, and report what is wrong today separately from what the refactor helps.
