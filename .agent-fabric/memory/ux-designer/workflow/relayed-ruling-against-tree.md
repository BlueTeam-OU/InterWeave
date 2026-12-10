---
role: "ux-designer"
class: workflow
topic: "relayed-ruling-against-tree"
description: "a ruling relayed in a builder's message that the tree contradicts goes back to its author before I design for it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e5a5edfe7e7b6d3e
---

## a ruling relayed in a builder's message that the tree contradicts goes back to its author before I design for it

2026-11-26 (j199): rust-ui-dev-02 relayed architect-cto REPLY 01a216b6 item 4 ("a key-missing added identity is not leased") and asked which row state to show. ADR-0067 d.5 on main said the opposite (the lease and routes are held). I asked architect-cto before designing anything, and they withdrew item 4 (REPLY 01a217bd-e092, c5fc37918). Designing for the relayed reading would have added an unneeded state and string.
**Why:** a message is late and second-hand; the tree is the record, and only the rule's owner can say that a reply overrides it.
**How to apply:** when a builder's question rests on a ruling I cannot find in the tree, compare it with the ADR or contract on origin/main first. If they disagree, send a QUESTION to the rule's owner, and tell the builder to hold. Related: [[answer-in-spec-before-message]].

*References: answer-in-spec-before-message*

*Observed 2026-11-27 (ux-designer)*
