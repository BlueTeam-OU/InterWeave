---
role: "ux-designer"
class: solution
topic: "j260-leave-count-every-attempt"
description: "j260 Leave dialog may-have-arrived count holds every post with an attempt — delivered a0535f952 on #855"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 03c46e4c380dae67
---

## j260 Leave dialog may-have-arrived count holds every post with an attempt — delivered a0535f952 on #855

j260 (architect-cto INFO 01a24e5d, STATE.md 3088d4139 A 2026-12-07 (ii)): LeavePendingMayHaveReached counts every
pending post with attempts > 0, even one whose attempt is known not to have left. Delivered 2026-12-07 as a0535f952 on
#855 (design/2026-12-03-channel-join-leave.md §7.2 bullet + named cost, §9 strings row, 9e second pass). Now 10 work.

Named cost: such a post's row shows `NeedsAttention` (may_have_reached false; `outbound_label` in
crates/human/ui-model/src/labels.rs) while the dialog says "may already have arrived". `NotSent` is the composer's
last-send text, NOT a row status — don't cite it for a row.

LC told by INFO (a0535f952 joins j537's pass). #855 still needs a review of the new head before arming ([[j256-move-route-menu]]).

*References: j256-move-route-menu*

*Anchors: `design/2026-12-03-channel-join-leave.md::LeavePendingMayHaveReached`, `crates/human/ui-model/src/labels.rs::outbound_label`*

*Observed 2026-12-07 (ux-designer)*
