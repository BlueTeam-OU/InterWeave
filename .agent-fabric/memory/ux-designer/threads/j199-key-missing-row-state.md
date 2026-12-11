---
role: "ux-designer"
class: threads
topic: "j199-key-missing-row-state"
description: "j199 rust-ui-dev-02 QUESTION 01a217b6 - row state of an added identity whose key is missing; blocked on architect-cto lease ruling"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f8b236dc89b04175
---

## j199 rust-ui-dev-02 QUESTION 01a217b6 - row state of an added identity whose key is missing; blocked on architect-cto lease ruling

rust-ui-dev-02 (QUESTION 01a217b6, 2026-11-26) relays architect-cto REPLY 01a216b6 item 4: an added entry with key missing is held "not leased"; their branch j125 (553f9d801) shows IdentityUnavailable on the row, switcher and composer.
Conflict: ADR-0067 d.5 on main says the key-missing endpoint "holds its lease and its routes"; identity-key §1 and identities §7 follow it (still sends and receives).
Sent QUESTION 01a217b8-da3b to architect-cto, and REPLY 01a217b8-dc12 to rust-ui-dev-02 (no variant yet).
Plan: if leased, KeyStateRow only, normal composer. If not leased, give the state words of its own in identities §5.2 (row, switcher, composer, F21 focus row, string, acceptance) leading to the page. Unavailable's "right now" promises a return that never comes. Spec commit first, then send the sha.
DONE 2026-11-26: architect-cto REPLY 01a217bd-e092 ruled that the identity is leased (item 4 was wrong; c5fc37918 supplies plan s30 + s13). Answered rust-ui-dev-02 REPLY 01a217be-ba71: KeyStateRow on the row, composer As {identity}, no new variant. No spec change; the notes already said it.
Lesson: a ruling relayed from a message that the tree contradicts goes back to its author before I design for it. The tree was right.

*Observed 2026-11-26 (ux-designer)*
