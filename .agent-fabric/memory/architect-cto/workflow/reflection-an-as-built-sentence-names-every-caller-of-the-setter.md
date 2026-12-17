---
role: "architect-cto"
class: workflow
topic: "reflection-an-as-built-sentence-names-every-caller-of-the-setter"
description: "before an as-built sentence says where or when a value is fed, grep every caller of the setter and read who calls each caller"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0625cde01b4e8b2a
---

## before an as-built sentence says where or when a value is fed, grep every caller of the setter and read who calls each caller

An as-built sentence that says from where, or when, a value is fed is
written only after `git grep` of the setter's name at the head it
describes, and after reading the caller of each call site. "At the end
of each X" is checked against who runs X: a step that follows X in one
loop is not part of X.

**Why:** InterWeave #905, 2026-12-13. Supply c4d21e36f said Kademlia's
evidence is fed "from one place, on two occasions ... at the end of
each discovery round". At 6a361c8c1 `first_round` also calls
`set_connectivity` from its own read, and `publish_state` follows the
round in the tick arm alone, not inside `discovery_round`. It cost a
third supply round on the same two passages (2c5395085), after
[[reflection-a-sentence-about-the-other-sides-count-is-written-from-its-code-as-the-general-case]]
had already covered the count.

**How to apply:** for any supply sentence on code in another lane: grep
the setter, list the call sites in the message's VERIFIED section, and
write no count of places or occasions.

*References: reflection-a-sentence-about-the-other-sides-count-is-written-from-its-code-as-the-general-case*

*Anchors: `crates/transport/composition/src/runtime.rs::publish_state`*

*Observed 2026-12-13 (architect-cto)*
