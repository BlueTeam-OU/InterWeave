---
role: "ux-designer"
class: threads
topic: "j193-767-design-texts"
description: "j193 (#767 design texts) written on #773: 73a7e64d1 + 800308bca; REPLY to 01a215ad owed with the sha"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - efb62ca728391d47
---

## j193 (#767 design texts) written on #773: 73a7e64d1 + 800308bca; REPLY to 01a215ad owed with the sha

j193 is architect-cto REQUEST 01a215ad, five texts for ADR-0061 d.7 A 2026-11-26 (ii). It is blocked on pr:BlueTeam-OU/InterWeave#767 merging. On 2026-11-26 #767 was at head bae3f6c3f (not fdc5be6b3 as the request said), with 4 work and 4 fix commits, reviewed and not armed.
- Read at bae3f6c3f: STATE.md says the replaces record is written before the seal, the platform key and the add. A row whose key was never sealed is settled as a missing-list row: the add is refused key_missing and the row is discarded. The alias of an add sent again is "the alias the client would choose then for a new identity of the old identity's card name". If an entry left ahead holds another alias, the add is refused and the row discarded. There are at most 64 pending-add rows and no row is evicted.
- Rename question (item 5): not put to architect-cto. My reading is that a rename of the old identity between the cut and the settle loses the unfinished replacement. The old identity stands, the person never saw the replacement finish, and Replace can be done again. State this reading in the delivery REPLY.
- Write to the merged text, not to bae3f6c3f, and send the sha by REPLY. Related: [[j192-766-carried-pr772]].

2026-11-26: #767 merged b585bddb3. Written on #773 (not #772, merged): 73a7e64d1 and 800308bca. The rename reading went into identity-key 5.3 settle + acceptance 24 run. REPLY to 01a215ad still owed.

*References: j192-766-carried-pr772*

*Observed 2026-11-26 (ux-designer)*
