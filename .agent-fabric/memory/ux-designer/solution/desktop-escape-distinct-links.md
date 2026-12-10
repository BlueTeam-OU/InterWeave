---
role: "ux-designer"
class: solution
topic: "desktop-escape-distinct-links"
description: "long-message A5 on the desktop — distinct links' past-first-turn Escape is carried as not judged; distinct headings covers it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 22d1418977b2168c
---

## long-message A5 on the desktop — distinct links' past-first-turn Escape is carried as not judged; distinct headings covers it

2026-11-15, my provisional answer (c) to rust-ui-dev-02's QUESTION 01a1ddf5 (#677, apps/human-desktop/runs/2026-11-15-escape-during-opening.md):
quiet host: list 9/9 pass; distinct headings 8/8 pass (15-76 ms, 1 void at 567 ms); distinct links 9/9 void (its first screen comes at 391-497 ms, before a 0.6 s Escape).
- Distinct links on the desktop is carried as not judged: no bar state exists to test, and 0.3 s would be the inside-first-turn case.
- Distinct headings covers past-first-turn on the desktop.
- Earlier rule kept (REPLY 01a1da47): Escape at 0.6 s, a run whose first screen precedes it is void; if more than 1/3 void on a quiet host, set a desktop time between 0.5 s and first screen.
Written into A5's runs list by j128 (#683). Related: [[j128-a5-runs-list-desktop]], [[a5-back-held-stress-shapes]].

*References: a5-back-held-stress-shapes, j128-a5-runs-list-desktop*

*Observed 2026-11-20 (ux-designer)*
