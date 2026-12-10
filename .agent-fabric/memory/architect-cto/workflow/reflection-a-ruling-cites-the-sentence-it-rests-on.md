---
role: "architect-cto"
class: workflow
topic: "reflection-a-ruling-cites-the-sentence-it-rests-on"
description: "before ruling on what an endpoint or identity state does, grep the state's own name in the ADRs and contracts and quote the sentence; a ruling from recall cost a built batch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e72abdef2dbb76a5
---

## before ruling on what an endpoint or identity state does, grep the state's own name in the ADRs and contracts and quote the sentence; a ruling from recall cost a built batch

A ruling sent by message names the record's sentence it rests on, read at origin/main in that session.
**Why:** 2026-11-26 my REPLY 01a216b6 item 4 ruled a key-missing added identity "not leased", citing
ADR-0061 d.6 and ADR-0063, neither of which says it; ADR-0067 d.3/d.5 and ENDPOINTS.md say the opposite
(lease and routes kept). rust-ui-dev-02 built it with a pinning test before ux-designer-01 caught it (j886).
**How to apply:** for each item of a multi-item ruling, grep the state's name (`key-missing`, `advertise`,
…) across architecture/adr and architecture/contracts first; if no sentence supports the item, say it is
new and write it into the plan or the record in the same reply. (My interpretation: the multi-item reply
format is where one unverified item hides among verified ones.)

*Observed 2026-11-26 (architect-cto)*
