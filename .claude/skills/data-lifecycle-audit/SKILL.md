---
name: data-lifecycle-audit
description: Audit data reset, account erasure, retention, anonymization, and cleanup across database rows, object storage, providers, caches, and queued work. Use for a requested lifecycle audit, a deletion/reset coverage review, or an investigation of data that survives or returns after cleanup. Produces a report; authorization-scope-audit owns who may access or mutate data.
---

# Data Lifecycle Audit

Trace what happens to each data asset when its owner or lifecycle changes.
Shared rules and approved product policies own the required behavior; this
skill owns the asset inventory, transition trace, and evidence report.

## Scope and authority

An audit request authorizes inspection and a report. It does not authorize
account deletion, provider revocation, subscription cancellation, job replay,
backfills, or changes to retention periods. A request to implement findings
authorizes scoped code and tests, not those production operations. Apply any
existing explicit authorization without requesting it again.

Use code, migrations, schema dumps, and existing tests first. Put local reports
in an ignored scratch directory (for example `.context/`) unless another
destination is requested. Record asset types, policy references, and anonymized
evidence rather than customer identifiers, credentials, raw payloads, or stored
objects. Use runtime tools only when runtime inspection is needed and within the
authorized scope.

Read AGENTS.md, CLAUDE.md, and the project's rules for record visibility, atomic
writes and tenant scoping. Read its migration rules for schema changes and its
worker rules for asynchronous cleanup. Use the project's
test-design skill, when installed, for proof design.

## Define the transition

Identify the requested trigger and its expected end state before inventorying:
data reset, scheduled account erasure, cancellation of that schedule, tenant
deletion, provider disconnect, soft deletion, hiding, or restoration. These are
distinct contracts. For example, a reset may preserve account and billing state;
hiding a linked record does not revoke its provider connection.

Read the real call chain and existing policies. Find the entry points by
searching for delete user or account, erase, anonymize, purge, reset, retention and `deleted_at`, and follow their worker callers. Record the policy source for retained data and
unresolved decisions. Do not invent retention periods or treat a comment
claiming compliance as proof.

## Build the asset and ownership inventory

Follow ownership transitively, not just columns named `user_id`. Inspect the
schema dump if present, migrations, models, and the cleanup code.
Resolve disagreement with runtime schema evidence only when needed; record
which schema version the report covers.

For each asset capture:

| Asset / owner path | Trigger | Expected disposition and policy | Actual cleanup owner | Timing / retry | Proof / gap |
| --- | --- | --- | --- | --- | --- |

Include these classes where reachable from the selected workflow:

- Direct user references and indirect tenant, account, integration, and parent
  ownership, including memberships in another person's tenant.
- Cascading, nullable, restrictive, or missing foreign keys; join tables;
  identifiers in JSON, job arguments, and provider webhook payloads.
- Retained billing and audit records, identity snapshots, encrypted fields,
  and tokens. Nulling an FK or encrypting an identifier is not by itself
  anonymization; inspect the remaining fields and access paths.
- Object-storage bytes and their pointers, including attachments, avatars,
  other uploaded images, pending uploads, and orphan-cleanup paths.
- Provider items, tokens, marketing contacts, subscriptions, and identity
  mappings actually used by the workflow. Inspect each provider's adapter;
  do not assume one provider's cleanup semantics apply to its siblings.
- Caches, search or derived records, live sessions, scheduled jobs, retained
  job arguments, and delayed provider events that can repopulate data.

Classify each asset for the specific trigger as deleted, anonymized, retained,
recreated intentionally, or unresolved. Preserve other owners' data and global
catalogs. A missing explicit delete can be correct when a verified cascade
covers the complete ownership path.

## Trace completion, interruption, and late work

For every cleanup step, record its prerequisite identifiers, transaction
boundary, external effect, enqueue result, and observable completion signal.
Check whether IDs or blob keys disappear before the cleanup job can use them.
An enqueued provider or storage operation is pending cleanup, not confirmed
remote erasure. Distinguish request acceptance, local commit, and each external
completion state in the report.

Follow a failure before and after each irreversible boundary. Inspect committed
chunks, rollback behavior, retries, exhausted jobs, and restart after the user
row is gone. Reuse the atomic-write rules; do not demand one large transaction
across network calls or an entire chunked deletion.

Inspect concurrent creation, late sync/webhooks, and queued sends against the
post-transition state. Check stale deletion jobs after cancellation or a new
schedule. Identify the current guard or deduplication owner; report missing
proof without adding speculative tombstones or infrastructure.

Retained records and cleanup jobs can intentionally outlive the user. Verify
their minimal stored identity, permitted access, cleanup policy, and continued
execution. Do not propose blanket job cancellation that also stops provider
revocation, blob deletion, reconciliation, or a required confirmation.
Retention can legitimately preserve identity. Assess each retained field
against its purpose and approved policy; do not impose blanket anonymization
on retained billing records or an arbitrary recipient-only job payload.

## Establish proof and report

Inspect any deletion or reset coverage test before using its claim. A guard that
classifies direct foreign keys to `users` does not inventory indirect
tenant-owned assets, external systems, or every erasure step. Verify each cascade
and intentional retention separately. Reset coverage is not proof of complete
account deletion.

Find the executable owners by searching the tests for the same words.
Map the affected assets to their existing tests. Identify missing proof for
interrupted cleanup, a late job/event, preserved billing/auth state on reset,
retained records after erasure, and another owner's unaffected data when those
states are reachable. Follow the project's instructions for a needed focused
reproduction. Use isolated test fixtures and provider mocks; do not execute the
lifecycle against real users or a shared development database for an audit.

Return the asset matrix, traced transition, and findings ordered by impact.
Each finding names the policy source, code/schema/test evidence, observed or
unverified outcome, affected assets, and smallest repair or next check. Separate
confirmed defects, missing proof, justified retention, and open policy decisions.
State local and external verification separately. Do not certify legal
compliance or complete erasure from source inspection or a passing FK guard.

For authorized fixes, preserve distinct reset and erasure contracts, add the
owning regression proof, update the project's flow diagrams if it keeps them,
and follow its instructions for verification and delivery. Use
[authorization-scope-audit](../authorization-scope-audit/SKILL.md) when the finding
concerns who can trigger cleanup or read retained data.
