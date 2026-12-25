# Safe refactor

Use this for every finding that proposes to move, merge, split or rewrite code.
It answers three questions: which tests protect the behavior today, what is
already wrong, and what one owner would make easier to fix.

## 1. Check the tests of each function

List every function the proposal changes, every copy it replaces and the public
callers whose results can change. Give each function one row:

| Function | Behavior callers rely on | Test that observes it | Status | Test to add first |
|---|---|---|---|---|

Use one status, with the test's file and line as evidence:

- **Protected:** a test reaches the function and would fail if the behavior changed.
- **Partial:** a test reaches it, but a branch, refusal, error or side effect the refactor touches has no assertion.
- **Unprotected:** no test observes the behavior.
- **Unknown:** you could not trace it. Say what is missing.

A private function counts as protected when a test of its public caller observes
the result. Do not make it public, or test its internals, to fill the table. A
test that only executes the line, or that mocks the function, does not protect
it. Line coverage finds untested code; it does not prove protection.

A refactor is not ready while a function it changes is partial, unprotected or
unknown. The missing tests are its first step, not a follow-up.

## 2. Separate what is wrong from what is only repeated

Report these in separate sections. Never mix a defect into a refactor finding:

1. **Wrong today:** a reachable input gives a wrong result. Give the input, the
   actual and expected results, the source of the expected result (requirement,
   documentation, owner decision), who it affects and every copy with the defect.
2. **Refactor, same behavior:** the code is correct, but its structure has a
   cost you can name. No result changes.
3. **Needs a decision:** copies disagree and nothing establishes which is right.
   Show the input and each result. Do not pick the most common copy.

For each proposal to centralize, show how it helps with what is wrong today:

| Defect or rule | Places to fix today | Places after centralizing | Copies that stay separate, and why | Order |
|---|---|---|---|---|

Count the real sites. One owner helps only when the copies answer the same
question and must change together. It also spreads a mistake to every caller, so
the owner needs the tests of all of them. If no known defect or expected change
gets cheaper, say so: the proposal then rests on its other benefits.

Choose the order for each defect:

- **Fix first** when it causes harm now, or when the refactor is large or
  uncertain. Fix every affected copy; do not make an urgent fix wait.
- **Centralize first, then fix once** when the harm can wait and the move is
  small and protected. Name the copies that keep the defect until then.

## 3. Change the code in this order

In audit-only mode, propose the tests and this order. Do not write them.

1. **Lock the behavior.** Write the missing tests against the current code,
   through the public interface, named after the behavior ("refuses a refund
   after 30 days"). They must pass before the refactor. Check that each can fail:
   break the behavior briefly, or cite a mutation result, then restore the code.
2. **Refactor.** Keep results, errors, effects and their order. Do not edit an
   assertion to make the refactor pass. If one fails, the behavior changed:
   restore it, or treat the change as a correction in step 3.
3. **Correct each defect test-first.** Write a regression test with the expected
   result, run it on the code before the fix and see it fail for the expected
   reason. Then fix it and see it pass. Test the owner's rule once, and check
   that each affected caller reaches the owner.

Do not lock a known defect as if it were correct. Leave that case out of step 1,
report it, and give it a regression test in step 3. Moving a copy that gives a
different result to the shared owner is a correction for that caller, even when
the owner's code does not change.

Keep refactors and corrections in separate commits when the project's workflow
allows it. After the move, remove tests that only compared the old copies. Keep
the owner's tests, the regression tests and one check per caller.

## 4. Explain every behavior change

Report each correction, in the PR description too when there is one:

| Behavior | Before | After | Why it was wrong | What was fixed, and where | Regression test | Failed before, passes after |
|---|---|---|---|---|---|---|

For the rest, write "no intended behavior change" and name the tests that ran
before and after. Say which behavior stayed untested. A passing suite proves only
what its tests observe. If a test was not seen failing, say so.
