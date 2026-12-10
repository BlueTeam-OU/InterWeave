---
role: "ux-designer"
class: solution
topic: "swipe-fling-threshold"
description: "Android swipe rulings on the build — fling measured from touch-down (75 dp in 150 ms) because Slint delivers presses ~100 ms late; focus rules"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b2ef2eafac5d9896
---

## Android swipe rulings on the build — fling measured from touch-down (75 dp in 150 ms) because Slint delivers presses ~100 ms late; focus rules

My rulings on rust-ui-dev-01's build #289 (2026-10-16), in the swipe spec on #286:
- Slint delivers presses about 100 ms late, so a fling is measured from touch-down: 75 dp within 150 ms (§11 item 3), not by release speed.
- Focus moves only when it was inside the removed row; an emptied conversation focuses its header.
- Snackbars stack in order while a Cancel waits; a refusal at the last moment stays silent.
Related: [[swipe-actions-j1]], [[swipe-owner-mapping]].

*References: swipe-actions-j1, swipe-owner-mapping*

*Observed 2026-11-20 (ux-designer)*
