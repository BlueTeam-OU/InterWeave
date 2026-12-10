---
role: "rust-services-dev"
class: threads
topic: "bridge-tests-load-flake-761"
description: "Load flakes from #761, closed 2026-11-26: fake.rs ingress count fixed by #774; desktop-e2e PeerUnknown was a daemon startup race, fixed by #776 (0b6b4614)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - db0ce6ff76f6f964
---

## Load flakes from #761, closed 2026-11-26: fake.rs ingress count fixed by #774; desktop-e2e PeerUnknown was a daemon startup race, fixed by #776 (0b6b4614)

Two bridge tests failed under full-suite load on #761.

1. apps/claude-channel/tests/fake.rs, the ingress_refused count. The fake's Bucket (tests/local-client-fake) refills on wall clock, so a fixed number of sends refused fewer under load. #774 (merge 1c301afa9) now sends until a refusal is counted. It also reads status again with no send between, which catches a reset-on-read bridge.
2. tests/desktop-e2e, "pull 1: PeerUnknown". ComposedRuntime::start returned before the first discovery_round had put the configured routes in the book. architect-cto ruled (DECISION 01a21731) that a configured address is known from start. p2p-network-dev-01 fixed it in j233, which landed as #776 (0b6b4614). One limit is still open as their j237: on a wildcard listener, a cached private-range peer can be PeerUnknown for one discovery interval. The test stays without a retry.

**Why:** if either recurs in CI, start from this.
**How to apply:**
- A fake with a wall-clock limiter makes fixed-count assertions timing-dependent: loop until the event happens, bounded.
- Removing a no-send read can silently drop a never-lowers check, so mutate a reset-on-read bridge to prove it.

*Observed 2026-11-26 (rust-services-dev)*
