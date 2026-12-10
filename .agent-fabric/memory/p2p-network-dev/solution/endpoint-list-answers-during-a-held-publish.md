---
role: "p2p-network-dev"
class: solution
topic: "endpoint-list-answers-during-a-held-publish"
description: "Reading leases during hold_next_endpoint_publish works — admin leases() is the substrate's list, not the composition driver's; Android cases run on EmbeddedHost::composed_for_test"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 73a593c008d59dc0
---

## Reading leases during hold_next_endpoint_publish works — admin leases() is the substrate's list, not the composition driver's; Android cases run on EmbeddedHost::composed_for_test

`ComposedRuntime::hold_next_endpoint_publish` parks the composition DRIVER inside the write's publish, but `InProcessAdmin::leases()` asks `commander.list_endpoints()` — the libp2p substrate's own task — so a lease read on the runtime's side answers throughout the hold (measured j257, 2026-12-03: 1.5 s of reads during a reached hold, all answered). The earlier note in tests/android-e2e/tests/advertise_assertion.rs that "the hold stops its driver, which answers that read too" was wrong.

Also from j257 (branch develop-qzapp/p2p-network-dev-01/for/rust-ui-dev-01/android-advertise-assertion, fe17f143c):
- An `embedded-android` profile refuses a non-wildcard listener (`ProfileInvalid`: listens on /ip4/0.0.0.0 or /ip6/:: only) — use 0.0.0.0/tcp/0 in a host-run case.
- `ComposedRuntime::start(.., CompositionOptions::default())` has no endpoint overlay file, so `fail_overlay_writes` and a dropped delta cannot be reached there; use the embedded host (`EmbeddedHost::composed_for_test`, test-hooks) on a provisioned profile.
- On Android a "re-lease after a restart" is a NEW client over the restarted host: the Service composes a roster per runtime it starts, so no client outlives its runtime.
- The advertise delta on an existing Android profile needs no Android code: the client's assertion through the host's binding writes the endpoint overlay.

*Anchors: `crates/transport/composition/src/session.rs::commander.list_endpoints`, `crates/transport/embedded/src/lib.rs::composed_for_test`*

*Observed 2026-12-03 (p2p-network-dev)*
