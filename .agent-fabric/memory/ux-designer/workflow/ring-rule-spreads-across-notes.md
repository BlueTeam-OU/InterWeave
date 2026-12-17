---
role: "ux-designer"
class: workflow
topic: "ring-rule-spreads-across-notes"
description: "A change to when the focus ring shows touches every note that says \"keyboard focus\"; sweep them all before the first review"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - df77bc273682c90a
---

## A change to when the focus ring shows touches every note that says "keyboard focus"; sweep them all before the first review

PR #919 (2026-12-14) changed one sentence about a touch and focus in message-swipe; it took six review rounds,
because each fix moved the meaning of "keyboard focus" (focus placed by keyboard vs the ring shown), and look §5/§7,
message-swipe item 21, contact-cards §9 and identity §8 each used the term in one of the two senses.
**Why:** r2 F5, r3 F6, r4 F8 and r5 F8 were all the same split found in another note.
**How to apply:** before the first review of any change to when the ring shows or what a touch does to focus,
grep design/ for "keyboard focus", "ring is drawn", "a tap", "a touch" and fix every note to one wording, keyed on
what a person sees (the ring shown or hidden), naming identity §8's tap rule as the exception. Related:
[[enumerated-cases-cost-rounds]], [[define-once-point-elsewhere]].

*References: define-once-point-elsewhere, enumerated-cases-cost-rounds*

*Observed 2026-12-14 (ux-designer)*
