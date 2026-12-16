---
role: "ux-designer"
class: solution
topic: "rtl-places-mirror-order-not"
description: InterWeave RTL rule for every screen — places mirror, Tab/reading order stays logical; overflow at end edge
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4cb8b632df850510
---

## InterWeave RTL rule for every screen — places mirror, Tab/reading order stays logical; overflow at end edge

Right to left in the InterWeave human client, where a control stands mirrors but its Tab, Shift+Tab and screen-reader order never does, on every screen and dialog. A page's app bar: back arrow at the start edge (right), title beside it, every action incl. the overflow ⋮ at the end edge (left), never beside the back arrow (contact page, identity page, conversation alike).

Written once in design/2026-10-16-android-look.md §7 RTL item + acceptance 25 (for/ branch develop-qzapp/ux-designer-01/for/rust-ui-dev-01/j309-rtl-logical-order, ebd731241, to fold into #920); identities §11 points there. The "overflow beside the back arrow" in RTL was the defect #898 r1 F3 deferred to j282 (#910), not a design choice.

**Why:** rust-ui-dev-01 (#920, j390) extended §11's order rule by analogy and kept the old overflow placement; the rule was scoped to one note, so it had to be stated app-wide. REPLY 01a27507-50ce, 2026-12-14 (job j309).
**How to apply:** an RTL question on any bar or dialog is answered from look §7; #910 and #920 overlapped on the same bars — name such overlaps as a fact, don't rule who folds.

*Anchors: `design/2026-10-16-android-look.md::What mirrors is where a control stands`*

*Observed 2026-12-14 (ux-designer)*
