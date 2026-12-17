---
role: "ux-designer"
class: workflow
topic: "uniqueness-proof-per-title"
description: "a \"no two titles are one line\" argument is proved title by title, not contact by contact"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fb4854fb3918acab
---

## a "no two titles are one line" argument is proved title by title, not contact by contact

Prove a "no two titles collide" claim title by title, never contact by contact. A per-contact argument breaks once a contact holds several routes. In j279 (#865), the draft said a twin titled "{name} ({peer})" holds no route of this contact's PeerIds. That is false when the twin has two routes.
**Why:** blind reviews test every "no two ..." claim, and a false proof costs a round even when the conclusion is true.
**How to apply:** state the condition under which each title takes its form, and derive uniqueness from that condition.

*Observed 2026-12-08 (ux-designer)*
