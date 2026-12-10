---
role: "p2p-network-dev"
class: solution
topic: "configured-peers-known-at-start"
description: "A send reads the substrate's book directly, so configured addresses are learned in ComposedRuntime::start (first_round, whole drain), not by the driver; and the endpoint setters' rules on an add left ahead"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3450e02c44ce693f
---

## A send reads the substrate's book directly, so configured addresses are learned in ComposedRuntime::start (first_round, whole drain), not by the driver; and the endpoint setters' rules on an add left ahead

A session's direct send goes through `swarm.commander()` straight to the substrate's address book, not through the discovery driver. So a round run only by the spawned driver can lose the race to the first send: a configured peer then answers `PeerUnknown` (j233, rust-services-dev-01's OBSERVATION 01a2172f; architect-cto ruled 2026-11-26, DIRECT.md / TRANSPORT.md §send).

Built in PR #776:
- `Driver::first_round` runs in `start` before the spawn.
- `Discovery::pump_configured_whole` drains the static provider and the peer cache whole, up to `WHOLE_DRAIN_BATCHES`. One 256-event batch gives 255 of a 300-peer cache.
- `run()` consumes the interval's immediate tick.
- mDNS and Kademlia are not waited for.

R1 of the review (j237): a wildcard listener reported its LAN address after `first_round`, so a cached private-range peer was refused by ADR-0052 rule 3 for one interval (measured: about 1 start in 6). Fixed on branch develop-qzapp/p2p-network-dev-01/feat/j237-wildcard-listener-a-cached-lan-peer: a wildcard `listen` answers only once the Swarm has nothing ready ([[wildcard-listener-loopback-first-refuses-cache-route]]). Limit: on Android, an interface getifaddrs has not reported yet is re-offered at the next round, not before start returns.

An entry an add "left ahead" is one the overlay holds and the registry lacks.
- set_alias, set_advertise and set_enabled take the substrate's `EndpointUnknown` as agreement.
- set_default asks `list_endpoints` before the overlay moves: `EndpointUnknown` with nothing written (architect-cto REPLY 01a2177d).
- A DIRECT.md/ENDPOINTS.md sentence naming an error code needs a row in `tests/transport-contract/tests/error_contract_matrix.rs`, or the full suite fails. That is how a folded contract commit broke CI at f6e81a3a5.

*References: wildcard-listener-loopback-first-refuses-cache-route*

*Anchors: `crates/transport/composition/src/runtime.rs::first_round`, `crates/transport/composition/src/discovery.rs::WHOLE_DRAIN_BATCHES`, `crates/transport/composition/src/runtime/endpoint_set.rs::set_default_endpoint`*

*Observed 2026-11-26 (p2p-network-dev)*
