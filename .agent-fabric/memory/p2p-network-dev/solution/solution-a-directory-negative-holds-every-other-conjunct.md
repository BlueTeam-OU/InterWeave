---
role: "p2p-network-dev"
class: solution
topic: "solution-a-directory-negative-holds-every-other-conjunct"
description: "A test that an identity is NOT listed in the endpoint directory proves advertise only if the identity is enabled, leased (on both sides of any restart) and inbound-trusted for the querier, with an advertised control listed beside it…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - eff1ca06b27ea8b4
---

## A test that an identity is NOT listed in the endpoint directory proves advertise only if the identity is enabled, leased (on both sides of any restart) and inbound-trusted for the querier, with an advertised control listed beside it; otherwise it passes for the wrong reason

EndpointRegistry::advertised_for
(crates/transport/runtime/src/endpoint_registry.rs) lists an endpoint to a
peer only when all four conditions hold: it is enabled, it has
`advertise: true`, it holds a live lease, and its inbound set admits the
peer. A negative ("the querier lists neither identity") is meant to test
one of these. Any other condition left false makes it pass vacuously:
- **Lease:** lease every identity under test. After a restart, lease them
  again on BOTH sides of it. In #818's first restart case the
  before-restart negative was excluded by a missing lease, not by advertise.
- **Inbound trust:** an added endpoint's own inbound set starts EMPTY, so it
  is listed to no peer until admin.trust.set writes the querier into it. Do
  that write first, so that the negative proves advertise, not trust.
- **Enabled:** cannot be isolated on any reachable state. A claim refuses a
  disabled endpoint, and set_enabled(false) revokes the lease, so `leased`
  already covers it. A test pins the implication instead
  (a_disabled_endpoint_is_not_listed, j152).
- **Advertise:** EndpointOverlay::add writes an added identity with
  advertise false. That is why its negative does not depend on the
  desktop's hide step, and why only the first identity's negative tests
  that step.

Always list an advertised, leased control on the same home in the same
query. rust-ui-dev-02's #827 (hiding_directory.rs) followed all of this, and
the case failed with the hide step removed: that is the evidence that the
negative was live.

**How to apply:** before writing or reviewing a listing negative, go through
the four conditions and name the line of the test that makes each one true,
except the one under test.
Related: [[solution-served-runtime-drives-runtime-seams-over-ipc]].

*References: solution-served-runtime-drives-runtime-seams-over-ipc*

*Anchors: `crates/transport/runtime/src/endpoint_registry.rs::advertised_for`*

*Observed 2026-12-07 (p2p-network-dev)*
