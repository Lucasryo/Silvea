---
name: authorization-scope-audit
description: Audit tenant isolation and operation permissions across web, GraphQL, API, AI/MCP, and background jobs. Use for a requested authorization sweep, cross-tenant access investigation, or review of delegated access, client-supplied IDs, foreign keys, or batch permissions. Produces an evidence-based report, not an extraction plan.
---

# Authorization Scope Audit

Trace who can perform an operation on which data, through every reachable
surface in the requested scope. Shared rules own authorization policy; this
skill owns the inventory, caller trace, and coverage report.

## Scope and authority

An audit request authorizes inspection and a report, not permission changes,
production probes with another user's identity, new issues, or external messages.
Use code and existing tests first. Keep local reports in an ignored scratch
directory (for example `.context/`) unless another destination is requested. Do
not copy credentials or customer data into reports. A request to fix findings
authorizes scoped code and tests; existing production and external-action
authorization still applies.

Read AGENTS.md, CLAUDE.md, and the project's rules for tenant scoping, record
visibility, boundaries and, when in scope, MCP. Use the project's
test-design skill, when installed, for proof design. Find the tenant key (organization, account,
workspace, or the user itself) before judging any query.

Define the capability, read/write operations, surfaces, and principal types
before searching. Mark uninspected surfaces explicitly. Do not turn a focused
audit into a repository-wide security certification.
When supplied artifacts omit a surface or registration, mark it unknown;
do not infer a GraphQL, web, or worker path from the operation name.

## Inventory the authorization paths

Start with the owning context module and its callers, then inspect registrations
as well as implementation files. Include routes, GraphQL roots and nested fields,
web UI events, personal API endpoints, AI/MCP tool registries, and jobs that
execute the capability. Check operator callers when the requested scope includes
them. AI and MCP can share a domain operation while retaining different
transport permission gates.

Collect candidates from the repository root:

- routes and their middleware;
- UI event handlers, GraphQL resolvers and jobs;
- data access by id, and the names that carry identity (current user, scope, tenant id);
- scope, policy, authorization and permission modules.

These searches find leads, not every authorization path. Trace aliases,
delegated calls, middleware, policy helpers, and registry dispatch. A clean
inventory or a data-access call does not establish authorization.

For each operation record:

| Surface / operation | Principal and subject | Scope source | Permission and entity/FK checks | Stored or external effects | Existing proof / gap |
| --- | --- | --- | --- | --- | --- |

Follow the path from authentication through the context/service and data access
to returned data or side effects. Separate authentication, tenant access,
operation permissions, paid entitlement, and record visibility. Passing one
gate does not prove the others.

## Inspect the decisions

- Compare collection/create scope with single-entity access. Apply the project's
  scoping rule; do not reject an owned entity only because its tenant is not the
  one currently selected. Validate destination tenants and attached foreign keys too.
- For batch inputs, trace every ID and the stored result when one is forbidden.
  Verify the operation's documented atomic or partial-result contract; do not
  invent a new batch policy during the audit.
- Inspect GraphQL middleware, nested resolver scope, tenant IDs inside input
  objects, multi-root operations, and justified exceptions. Read a scope guard's
  actual inventory before assuming roots without an explicit tenant argument are covered.
- Inspect the scope a page keeps after a tenant switch and the scope passed to its
  components. Trace event execution even when a button is hidden or a view is read-only.
- Preserve the distinction between authenticated principal and data subject
  where they differ (impersonation, support or delegated access). Trace shared
  membership, consent, admin permissions, and delegated write exceptions through
  their actual policies. Do not replace these policies with an owner-only check.
- Inspect AI/MCP capability and token scopes separately from entity access.
  Check direct invocation, not only tool listing or confirmation presentation.
- For delayed work, identify which authorization decision is durable and
  which must be checked again after revocation, tenant changes, or deletion.
  Follow the operation's contract; a job carrying an ID proves neither.
- Confirm each global or unscoped exception against its callers and data.
  A temporarily unscoped entity fetch is not a leak when authorization occurs
  before any response or effect. Retain legacy cases only when reachable.

A scope module or policy that exists does not prove each caller uses it correctly.

## Establish proof and report

Map each claim to an existing test or a missing scenario. Use an allowed
companion and a two-actor denied case at the same operation. Where relevant,
include an owned but unselected tenant, an accessible shared tenant, a mixed
foreign-key batch, a read-only principal, and revoked access. A denied case
must reach the intended guard and assert no unauthorized data or side effect.

Find architecture or schema guard tests (search the tests for authorization,
permission, tenant and scope) and read their exclusions
before reusing their evidence. Do not duplicate their coverage mechanically. A
static registration guard does not replace a result-level authorization test.
For a needed local reproduction, follow the project's instructions and use
isolated test fixtures; never exercise mutations against a shared development
database or production to prove a denied case.

Report the bounded inventory and each finding's operation, file/line evidence,
expected policy source, observed path, impact, retained proof, and smallest
repair or next verification step. Distinguish a confirmed violation, missing
proof, an unresolved policy, and a justified exception. State what ran and
what remains unverified; missing tests alone do not establish a vulnerability.

If fixes are requested, preserve public contracts, add the owning regression proof, and follow the
project's instructions for runtime verification and delivery. Use
[data-lifecycle-audit](../data-lifecycle-audit/SKILL.md) for what survives
deletion or reset, rather than expanding this report into an erasure audit.
