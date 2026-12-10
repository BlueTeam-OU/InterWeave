---
role: "ux-designer"
class: workflow
topic: "owner-arm-overrides-lc-wait"
description: "when the owner says \"arm N\" while language-culture's pass is still missing, arm and move the pass to the follow-up branch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b2586fa7ba32abab
---

## when the owner says "arm N" while language-culture's pass is still missing, arm and move the pass to the follow-up branch

On #723 (2026-11-19) language-culture-en had not picked up five REQUESTs in ~14 h; after I reported the missing pass every turn, the owner said "arm 723". I armed at the clean head with the basis naming the missing pass, and re-asked LC for the same range on a for/ branch off main after the merge, folded into the follow-up PR (j145).

**Why:** the owner had read that the pass was missing; "arm N" after that is their call to stop waiting, not only a lift of the count rule.
**How to apply:** if the owner's "arm N" comes after I have stated the missing LC pass, arm with the basis saying so and move the pass to the follow-up job; if I have not stated it, say so first. Related: [[lc-pass-before-arm]], [[arming-on-owner-word-mid-review]].

*References: arming-on-owner-word-mid-review, lc-pass-before-arm*

*Observed 2026-11-19 (ux-designer)*
