---
name: domain-language-audit
description: Audit the ubiquitous language of a product, in its code and in what users read, and keep the glossary file current. Use to create or update a glossary, or for one concept with several names, one name with several meanings, code terms that differ from the UI, API or support language, a missing glossary, or before naming a new context, schema or public function.
---

# Domain Language Audit

Read AGENTS.md, CLAUDE.md and the project's copy and naming rules. By default, write the report and the glossary file, nothing else. Rename code or change copy only on an implementation request or in audit-tree apply mode. When the user asks for a report only, or inside audit-tree, leave the glossary file alone and put the proposed changes in the report.

A term is healthy when, inside one context, it has one meaning and people who use, sell, support and build the product all say it. The same word may mean different things in two contexts: that is a boundary, not a defect. A code term in one language and its fixed translation in the UI are one term.

## Collect the terms

Start from the requested context. For an open scope only, take the contexts with the most public functions.

Search four places: the declarations (tables, models, enums), the translation catalogs for each locale (with the message id), the docs and help center, and every surface that returns the code name.

Work one concept at a time. Search the translations, not only the message ids: a catalog may use opaque keys. Copy also lives outside the catalog, in e-mails, AI tool text and label maps, and analytics properties are names too. Then make these comparisons, which find the most:

1. The same field name across transports (web, API, AI and MCP tools, exports): does it return the same figure?
2. The translations of one message: does each locale name the same concept?
3. Each screen label that the help center quotes: does the screen show that label, for that figure?
4. The same column across transports: under what name does each one return it?
5. Two functions that classify the same data: who calls each one, and can one user see both groupings?

Read the glossary, help center and product docs when they exist. For each core concept record the name used in schema, module, public function, API, UI copy, docs, and support text.

## Check how the product says it

Follow each core concept through what a user reads, in the order they meet it: landing and pricing pages, sign-up and onboarding, screens and empty states, errors, e-mails and notifications, AI replies, help center, support replies. Use the sources you can reach, and list the ones you could not read.

- Does the same concept keep one name from the promise to the invoice?
- Does the text explain a product term where the user first meets it?
- Does the text promise what the code does: the same scope, limit, period and state?
- Does an internal name, enum value or provider word reach the user?

Quote the text and its location, next to the glossary term and the code that decides the behavior. Judge the meaning, not the style.

## Judge each term

| Finding | Evidence | Repair |
|---|---|---|
| Synonyms | Two names reach the same row, state or figure in one context | Pick the word the business uses; list the others as retired |
| Homonym | One name returns different sets, units or lifecycles to callers in one context | Qualify each meaning, or show that they are two contexts |
| Code-only word | Users and support never say it, and it names a business concept | Rename toward the business word |
| Hidden concept | A condition or group of fields that people name in speech, with no name in code | Name it: a function, value object or state |
| False friend | The code name promises something else than the UI label for the same data | Fix the side that is wrong; it can mislead a support answer |
| Broken promise | The text a user reads says something else than what the code does | Ask which side is right, then fix the other |
| Technical name | `data`, `info`, `item`, `manager`, `process` stands for a business fact | Name the fact |

Prove each synonym or homonym with two call sites and what each returns. Similar words are leads. Ask who the authority is when the code and the UI disagree; do not pick a product word alone. When a recorded decision covers only part of a difference, quote it, report the part it does not cover, and ask.

Weigh the cost. A public API field, a stored enum value, an analytics event or a job name does not change for style: map it at the boundary and record the retired name. Rank by confusion that can reach a user, a figure or a wrong query, then by number of readers.

## Keep the glossary

Use the project's glossary file when it has one, in its own format. Otherwise create `docs/glossary.md`, or the equivalent in the project's docs folder. Write it in the language of those docs.

- On a later run, read the file first and check its terms against the current code and copy. Change only the entries that differ.
- Keep definitions and decisions written by people. When the code or the copy contradicts an `agreed` term, report a finding; do not rewrite the term to match.
- Add new terms as `proposed`. Only the product owner makes a term `agreed`.
- Move a replaced word to the retired synonyms. Do not delete it.

The file changes only when this skill runs or someone edits it. To keep it current between runs, propose one line for the project's agent instructions: read the glossary before naming a concept or writing copy, and update it in the same PR. Add the line only when the user agrees.

## Report

1. **Glossary**, with the path of the file and the entries added or changed: 25 to 40 terms for a whole product, about 10 per context in a smaller scope: term, one-line definition, context, UI word per locale, code name, retired synonyms, status (agreed, proposed, open).
2. **Findings** with evidence, the misunderstanding each can cause, the proposed word, the sites to change and what must stay for compatibility.
3. **Questions** only the product owner can answer.

A rename is one term per PR and changes no behavior. Hand a homonym that reveals a boundary to `context-map-audit`, repeated value lists to `magic-literal-audit`, and vague function names to `code-readability-audit`.
