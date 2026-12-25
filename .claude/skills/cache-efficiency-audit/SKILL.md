---
name: cache-efficiency-audit
description: Test cache freshness, invalidation, TTL cleanup and duplicate loads under concurrent misses. Use for cache effectiveness and isolation.
---

# Cache Efficiency Audit

Read AGENTS.md, CLAUDE.md and the applicable rules. Follow the [measurement protocol](../apoio/measurement-protocol.md). Default to a report. Edit only with implementation authority.

Locate cache clients, in-process maps, fetch wrappers, expiry settings and invalidation subscribers.

- Establish the owner, key dimensions, TTL, negative entries and invalidation path. Check tenant, currency, locale and authorization where they affect data. Do not inspect live values or clear shared caches.
- Exercise an isolated instance: a private instance or namespace, no shared invalidation subscription, an injected clock and a counted synthetic fetch, using whatever options the cache offers for these. Verify the namespace is unused and route every read to it. Clean up even on failure. Report a cache that cannot be isolated as a proof gap.
- Compare cold reads, repeated hits, reads exactly at expiry, invalidation and a sweep with a synchronous barrier. For a miss burst hold the first fetch until other clients arrive, release all with a bounded timeout, then count upstream calls. Verify that a stale in-flight read cannot restore an invalidated entry.

Report requests, upstream loads and cleanup separately. Distinguish synthetic hits from an observed hit ratio. Recommend coalescing only where concurrent identical misses and their cost are established.
