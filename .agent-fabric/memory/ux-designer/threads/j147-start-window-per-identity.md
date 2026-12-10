---
role: "ux-designer"
class: threads
topic: "j147-start-window-per-identity"
description: "j147 — start-window note's 64-per-peer endpoint count made per identity from the Stage 22 release; on #728"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9720bd2280bd43d3
---

## j147 — start-window note's 64-per-peer endpoint count made per identity from the Stage 22 release; on #728

j147 (architect-cto OBSERVATION 01a1f387, ruling 2026-11-19, HUMAN-CHAT.md §Consumers): commit c94aa227c on #728 rewrites design/2026-10-27-start-window.md §3, the §9 `NotSentEndpointLimit` row (release words proposed, built words kept until the release) and §10 item 11b (two paragraphs, never checked on one build). Sweep 2026-11-19: no other design note counts the 64 node-wide.

Owed: LC words + English pass asked as REQUEST 01a1f3bf (also covers 83beecb98); then a blind review of the new range on #728 before arm. labels.rs:1679 changes only with the Stage 22 store (rust-ui-dev's). Migration notice is j148. Related: [[j145-pr728]], [[stage22-followups-j146-148]].

*References: j145-pr728, stage22-followups-j146-148*

*Observed 2026-11-19 (ux-designer)*
