---
name: external-call-resilience-audit
description: Audit how an app calls and receives external providers. Use for a missing timeout, a retry that repeats a charge or message, a webhook processed twice or out of order, an unhandled provider error or rate limit, a page that hangs or crashes when a payment, data, LLM or other provider is down, or to review a new integration.
---

# Audit external call resilience

Read AGENTS.md, CLAUDE.md, and the applicable rules, especially any on
anti-corruption layers, atomic writes, thin workers and charge idempotency, then
the rules of the requested area. Report first. Apply only on an implementation
request or in audit-tree apply mode.

## Inventory the calls

Search for HTTP clients and provider SDKs, timeout and retry options, provider interfaces, job retry settings and webhook handlers.

List each adapter with its port, its callers (request, job, page task)
and whether the call reads or writes at the provider.

## Check each call

| Lens | Question | Repair |
|---|---|---|
| Timeout | Is there an explicit limit shorter than the caller's own (request, job, page task)? | Set it at the adapter; a request-path call gets the shortest |
| Retry | Who retries: the HTTP client, the job, the user? Do two layers multiply? | One retry owner per call; no retry of a non-idempotent write without a key |
| Idempotency | Does a repeat create a second charge, message or item? | Send the provider's idempotency key, or look up by the app's own reference before creating |
| Error shape | Does every provider failure reach the domain as a kind (rate limited, unavailable, rejected)? | Translate in the adapter, with a catch-all for unknown failures |
| Rate limit | Is a 429 or `Retry-After` honored, and does a fan-out respect the provider quota? | Delay the job; one job per external call |
| Webhook | Is the signature checked, the event deduplicated, and an older event unable to overwrite a newer state? | Store the event id or compare the provider timestamp before writing |
| Degradation | What does the user see while the provider is down? | Show stored data with its age and a retry; never a blank page or a crash |
| Transaction | Is the call outside the database transaction? | Call outside it, then commit the result; reconcile the gap |

Trace one failure per call: timeout, 5xx, 429, malformed body, and a success
whose response is lost. The last one is the idempotency test.

Prove with the HTTP client's test stub or the port's mock: one case per translated failure and
one repeat of a write. Do not call a real provider.

Rank money movement and message sending first, then request-path reads.
Report each call with its timeout, retry owner, idempotency key, failure
kinds, user-visible result and the missing test. Hand repeated writes to
[idempotency-audit](../idempotency-audit/SKILL.md). Hand adapter contract differences to
`behavioral-contract-audit` and error handling to `error-contract-audit`.
