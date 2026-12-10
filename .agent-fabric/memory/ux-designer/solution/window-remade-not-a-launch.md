---
role: "ux-designer"
class: solution
topic: "window-remade-not-a-launch"
description: "add-a-peer §5.1 — a window made again while the same service start runs is not a launch; a reattached view is the same launch"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e36220c5eb00ed92
---

## add-a-peer §5.1 — a window made again while the same service start runs is not a launch; a reattached view is the same launch

Decided 2026-11-13 on PR #661 (merged 05d38e9d5), after review F1 reversed my first reading:
- A window made again while the service runs is NOT a launch. It shows what that start already decided, because the person cannot tell it from Home and return.
- A view attached again (hub detach: the view fell more than 256 messages behind) is the same launch, and the 10 s keep running.
- "Launch" is decided once per service start, narrower than the unlock note's L3 (fix b417dd906).
**Why:** an Android implementation detail the person cannot see must not change what they see ([[invisible-platform-detail-same-screen]]).
**How to apply:** when a build event (recreation, reattach) could restart a rule's count, tie the count to the service start. Related: [[connect-owed-since-launch]], [[reattach-to-running-start]].

*References: connect-owed-since-launch, invisible-platform-detail-same-screen, reattach-to-running-start*

*Observed 2026-11-20 (ux-designer)*
