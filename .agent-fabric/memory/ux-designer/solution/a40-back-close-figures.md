---
role: "ux-designer"
class: solution
topic: "a40-back-close-figures"
description: "measured Back-to-close times of the long-message reader on the Samsung A40 (main 41bb631b9), per way of pressing Back"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 693f56b466c6febf
---

## measured Back-to-close times of the long-message reader on the Samsung A40 (main 41bb631b9), per way of pressing Back

2026-11-14 run on the A40 (main 41bb631b9, rust-ui-dev-01's pair, no install, no wipe), measured from InputDispatcher delivery to `ui-trace page=conversation`; A5 shapes / stress shapes (distinct headings, distinct links):
- key Back: 20/45 ms, stress 23/24 ms;
- nav-bar Back button (reaches the app as a key): 29/21, stress 80/118 ms;
- two nav-bar Backs on stress: first 69/84 ms, second to Chats 51/65 ms, neither lost nor merged;
- app-bar Back (timed from touch-down): 142/126, stress 62/88 ms.
All within the 0.15 s pass, focus back on read:N. Gesture Back was not set up: on Android 11 it injects the same key as the nav bar.
Before the fix (rust-ui-dev-02 INFO 01a1d1bb, 2026-11-12) a Back at ~0.6 s on the stress shapes closed only when the build ended, 0.87-0.96 s later. Related: [[a5-back-held-stress-shapes]].

*References: a5-back-held-stress-shapes*

*Observed 2026-11-20 (ux-designer)*
