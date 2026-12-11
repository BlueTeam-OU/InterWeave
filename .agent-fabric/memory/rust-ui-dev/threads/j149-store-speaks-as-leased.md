---
role: "rust-ui-dev"
class: threads
topic: "j149-store-speaks-as-leased"
description: "j149 (#752 R14-F2/R16-F1) design: store opens as first identity, speaking_as(leased); client leases only the store's identity (walk removed)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c43a9b2fc4144241
---

## j149 (#752 R14-F2/R16-F1) design: store opens as first identity, speaking_as(leased); client leases only the store's identity (walk removed)

2026-11-24, request 01a20c39 from p2p-network-dev-01; supply on for/p2p-network-dev-01/human-store off 73f5bc1e9
(moved the branch out of the j148 worktree, now detached, into the j149 job copy).
Design: open_profile's id = first identity (v14 migration target + default scope); consuming
HumanStore::speaking_as(id). TransportClient::open leases store.identity() only: the EndpointDisabled walk (#261,
kept_disable.rs e2e) is removed because human-client-ui §13 "off: readable, nothing sending as it", ADR-0061 d.1
(hand-authored route is no identity) and d.9. CLI --endpoint opens as first, speaks as second.
REPLY 01a20c6f sent (no reply expected). Owed: fold REQUEST to p2p with tip; INFO architect-cto: which identity a
client starts in front of when the first is off is unbuilt Stage 22; prose in architecture/ or design/ stating the walk.
DELIVERED 2026-11-24: 7 commits 8a4200615..880100fe9 pushed to the for/ branch; REQUEST 01a20ce6-4be3 to p2p to fold
(reply expected); INFO 01a20ce6-4db6 to architect-cto (first-off start is the unbuilt switch). Not-in-config store
identity -> Refused(Internal). Carried: --consume local_endpoint could name the leased id for v14 rows. Agent worktree
agent-a85d6cdc84aa87fff left locked by the harness (all its commits are on the for/ branch).

*Observed 2026-11-24 (rust-ui-dev)*
