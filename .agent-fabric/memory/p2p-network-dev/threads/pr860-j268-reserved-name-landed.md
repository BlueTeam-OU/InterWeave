---
role: "p2p-network-dev"
class: threads
topic: "pr860-j268-reserved-name-landed"
description: "#860 (j268/j269) merged 70f924ab0 2026-12-07: reserved-name frame tests + LOCAL-IPC §Framing; armed on architect-cto's below-minimum word; nothing carried by me"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 06c01ee16c19585f
---

## #860 (j268/j269) merged 70f924ab0 2026-12-07: reserved-name frame tests + LOCAL-IPC §Framing; armed on architect-cto's below-minimum word; nothing carried by me

#860 merged 70f924ab0 on 2026-12-07 (4 work, 2 fix), armed with architect-cto's AUTHORIZES word
(01a250ea) under the minimum 8: contract text and its tests as one change. Three blind rounds:
F1 P2 (escaped rows held no escape — see [[tool-input-decodes-unicode-escapes]]), F2 P3 (stale
comments), then clean. The three test names are cited by LOCAL-IPC.md §Framing: renaming one
moves the paragraph's name in the same commit (architect-cto's acceptance, 01a250da).

Carried, but architect-cto's, not mine: "keeps one member name for itself" holds only while no crate
enables serde_json/arbitrary_precision. Mechanism: [[serde-json-raw-value-feature-reads-reserved-name]].

*References: serde-json-raw-value-feature-reads-reserved-name, tool-input-decodes-unicode-escapes*

*Observed 2026-12-07 (p2p-network-dev)*
