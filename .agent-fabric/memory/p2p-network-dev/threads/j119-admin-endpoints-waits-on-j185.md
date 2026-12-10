---
role: "p2p-network-dev"
class: threads
topic: "j119-admin-endpoints-waits-on-j185"
description: "j119 DONE: admin.endpoints add/remove/set_advertise/set_alias (IPC 3.0, Stage 22 s30 gate (a)) merged in #756 59477fa5b 2026-11-25"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 1f90fd0a82f7f73b
---

## j119 DONE: admin.endpoints add/remove/set_advertise/set_alias (IPC 3.0, Stage 22 s30 gate (a)) merged in #756 59477fa5b 2026-11-25

j119 (architect-cto REQUEST 01a1f33f-0894): the four IPC 3.0 endpoint-set methods and the list row's alias?/source/advertise.
DONE: BlueTeam-OU/InterWeave#756 merged 59477fa5b 2026-11-25 (22 work, 13 fix); architect told (REPLY 01a21373-9764).
Five blind reviews: F1 P2 (added endpoint inherited the operator list after an overlay-ahead remove + any trust write;
fixed by ADDED_TRUST, an empty static subset, at add/load/registered/with_added), F2-F6 P3. Risks R1 (add left ahead)
and R4 (BackendUnavailable in the error list) ruled by architect as built (8573bc216, bc800b43a).
Not proven: no phone run, no transportctl verbs, human_app suite host-blocked (AT-SPI).

*Observed 2026-11-25 (p2p-network-dev)*
