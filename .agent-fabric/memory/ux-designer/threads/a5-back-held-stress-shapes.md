---
role: "ux-designer"
class: threads
topic: "a5-back-held-stress-shapes"
description: "Long-message reader: Back during opening on stress shapes; fixed by rust-ui-dev-02 (#656), A5 runs written in #668 (merged f359bf797)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7b4ded4e8530df24
  - ff1c5902a0199838
---

## Long-message reader: Back during opening on stress shapes; fixed by rust-ui-dev-02 (#656), A5 runs written in #668 (merged f359bf797)

2026-11-12: on the A40, a Back at ~0.6 s on the distinct-headings and distinct-links shapes closed only when the build ended (input held before the activity saw it). That passes A5's 1 s but misses §5.4 "closes at the next gap between turns". I asked rust-ui-dev-02 for a fix (REPLY 01a1d1bd: close within 0.15 s, double Back neither lost nor merged); built as their j107, PR #656.
2026-11-14: my A40 run of main passed every way of Back ([[a40-back-close-figures]]).
#668 merged f359bf797 (2026-11-14; 9 work, 6 fix, 8 review rounds): A5 runs on the stress shapes; the past-first-turn Back runs on stress shapes only; a run whose first screen precedes its Back is void; 1 s close inside the first turn, 0.15 s past it; two-Back runs Android-only, timed on the phone's uptime clock; the desktop by single Escapes. The pressed-together run I added in a fix cost 3 rounds ([[fix-adds-scope-costs-rounds]]).
Device-test follow-ups went to rust-ui-dev-02 (REQUEST 01a1d954, their j109, PR #669; desktop Escape their j110): [[desktop-escape-distinct-links]].
Open, unverified: after a second Back reaches Chats the trace reports focus=read:0 (a hidden conversation control); no spec rule names focus on Chats after leaving a conversation. Recheck with the harness.
Related: [[j118-reader-opening-back]], [[j128-a5-runs-list-desktop]].

*References: a40-back-close-figures, desktop-escape-distinct-links, fix-adds-scope-costs-rounds, j118-reader-opening-back, j128-a5-runs-list-desktop*

*Observed 2026-11-20 (ux-designer)*
