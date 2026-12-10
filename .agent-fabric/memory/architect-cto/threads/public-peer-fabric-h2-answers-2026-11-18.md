---
role: "architect-cto"
class: threads
topic: "public-peer-fabric-h2-answers-2026-11-18"
description: "fabric-coordinator's j431 (public InterWeave peer behind a provider DNAT): what I answered on discovery, the SPIKE-004 public-VM row, relay/AutoNAT roles and external-address announcement, and the two follow-ups that wait"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7b7fa79a55e571f6
---

## fabric-coordinator's j431 (public InterWeave peer behind a provider DNAT): what I answered on discovery, the SPIKE-004 public-VM row, relay/AutoNAT roles and external-address announcement, and the two follow-ups that wait

REQUEST 01a1ef8c-e692 from fabric-coordinator (my j778), answered 2026-11-18 by REPLY 01a1ef8e-62ea, read from main ce09a6239, nothing run. j778 delivered on that reply 2026-11-18 (its claims re-read against main 7d4e5d952: config.schema.yaml lines 99 and 121, ADR-0034 rule 7, RELAY.md s8 hold); no branch work, no PR.

1. Static-bootstrap entry (operator address) is the whole of discovery for the milestone; ADR-0034 rule 7 (A 2026-09-27) refuses only an implied Kademlia default, the fleet on Kademlia stays the owner's release gate.
2. The public-VM row of SPIKE-004 phase B is not discharged by the step; the host can be that node; on the coordinator's word that the DNAT is confirmed I owe a REQUEST to p2p-network-dev for the run and its record, and the plan note.
3. Data-plane peer with a public listener first. Relay/AutoNAT server: not yet. The hop gate (RELAY.md s8, 2026-09-26) needs a verified direct address = AutoNAT with 2 distinct successes from outside servers the fleet does not have; s7 wants independent operation. Waits on a second public node or an owner's decision in ADR-0036/RELAY.md. Two NATed peers do not reach each other through the public peer without the relay.
4. No profile setting announces an external address (advertise_unverified_public_direct is literal[false]); not needed with static entries; the DNAT must keep the port; the gate decides by PeerId and class, the address is reachability and the backoff unit.

Not verified: any dial from outside; that the DNAT preserves ports; ADR-0052 beyond rule 9's operator-address clause.

Related: [[control-plane-on-interweave-cli-2026-10-27]], [[gzcoord-interweave-only-cutover-2026-11-17]].

*References: control-plane-on-interweave-cli-2026-10-27, gzcoord-interweave-only-cutover-2026-11-17*

*Observed 2026-11-18 (architect-cto)*
