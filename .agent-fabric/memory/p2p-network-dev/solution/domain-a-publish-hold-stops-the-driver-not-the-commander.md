---
role: "p2p-network-dev"
class: solution
topic: "domain-a-publish-hold-stops-the-driver-not-the-commander"
description: "hold_next_endpoint_publish blocks the composition driver only; admin leases() (substrate commander) and a data-socket lease still answer during it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 214e26db25edad23
---

## hold_next_endpoint_publish blocks the composition driver only; admin leases() (substrate commander) and a data-socket lease still answer during it

`ComposedRuntime::hold_next_endpoint_publish` parks the composition
driver inside the held write. `InProcessAdmin::leases()` goes to the
substrate's `SwarmCommander::list_endpoints`, not the driver, so it
answers during the hold; so does a lease opened over the data socket.
Measured 2026-11-29 on j143: `tests/support/tests/served_runtime.rs`
`a_held_publish_holds_the_answer_and_the_lease_is_read_during_it` (5 s
bound; a `health()` driver ask in front of the read fails it). The
comment in `tests/android-e2e/tests/advertise_assertion.rs` saying the
hold stops that read is wrong (rust-ui-dev's file, told to rust-ui-dev-02).

**How to apply:** a "no lease while held" case may read the runtime's
leases during the hold; a read through any driver request (health,
diagnostics) will not answer. See [[j143-served-runtime-state]].

*References: j143-served-runtime-state*

*Anchors: `crates/transport/composition/src/session.rs::list_endpoints`, `crates/transport/composition/src/runtime.rs::hold_next_endpoint_publish`*

*Observed 2026-11-29 (p2p-network-dev)*
