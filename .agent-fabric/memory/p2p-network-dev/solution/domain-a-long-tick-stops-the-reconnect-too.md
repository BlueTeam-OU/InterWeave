---
role: "p2p-network-dev"
class: solution
topic: "domain-a-long-tick-stops-the-reconnect-too"
description: "composition test under a long discovery_interval: no round means no dial of an added address either; drive rounds; bring the far end back before the round"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - b0f970e782255b37
---

## composition test under a long discovery_interval: no round means no dial of an added address either; drive rounds; bring the far end back before the round

In crates/transport/composition, the discovery round does more than retry held removals. Its reconnect
(`reconnect_targets`) is also what dials an added bootstrap address. A test that sets a long
`discovery_interval` so that it controls when a retry runs gets no connect at all. It must drive
rounds itself: the `discovery_round` test hook, called each 250 ms while waiting (b63c287c3).
Bring the far end back BEFORE the round the case is about. A round's reconnect that meets a peer
that is down puts the peer in backoff, and the redial then took about 25 s rather than 31 ms.
Within one round the held-removal retry runs before the reconnect, so a test can rely on that order.

*Observed 2026-11-21 (p2p-network-dev)*
