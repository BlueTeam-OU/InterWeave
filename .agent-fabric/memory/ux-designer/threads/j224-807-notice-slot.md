---
role: "ux-designer"
class: threads
topic: "j224-807-notice-slot"
description: "j224 — migration notice spec fix for #807 (rust-ui-dev-02): wide-window slot and focus after OK under a notice with no action"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - be77d72d2a831aef
---

## j224 — migration notice spec fix for #807 (rust-ui-dev-02): wide-window slot and focus after OK under a notice with no action

2026-12-01: rust-ui-dev-02 REPLY 01a232f4 (reply expected) about #807, which holds j136, j178 and j174 (the migration notice).
Their question: §3 of design/2026-11-19-stage22-migration-notice.md puts the banner in "the Chats pane's" slot on a wide window.
The discard's notice draws in the right-hand pane's slot instead (pane-notice; app.slint `has-notice && !notice-aside`).
Answered provisionally in REPLY 01a232f5: keep the build. The spec's description was wrong.
Edits owed, as a for/ branch onto #807 (head 7874994ee at the time), one file:
1. §3: on a wide window, the slot is the right-hand pane's, the one every session notice uses, as for the discard's notice.
2. §6: add OK under a session notice raised while the dialog was open, when that notice has no action (offline, no daemon).
   Focus goes to the Chats list heading, as for plain OK.
Then dispatch the review class, and REPLY naming the branch to rust-ui-dev-02.
The fresh session's switch picked #805's branch as the job branch, which is wrong for a for/ supply.
Make a for/ branch off #807's head instead: develop-qzapp/ux-designer-01/for/rust-ui-dev-02/j224-notice-slot.
Not a finding on #807: on a wide window, Details stretches wide next to the short banner. That is the existing NoticeCard layout.

Delivered 2026-12-01: for/ 56869e3dd (branch develop-qzapp/ux-designer-01/for/rust-ui-dev-02/j224-notice-slot), REQUEST 01a232fa to rust-ui-dev-02 to fold; no own review (supplier). Offered: acceptance 9's 'no hook exists' sentence is stale (#807 adds hooks fe7503134, be603687c), fix only if they ask.

rust-ui-dev-02 REPLY 01a232fb: folding 56869e3dd into #807; asked for the acceptance 9 hook sentence as a second commit on the same for/ branch -> queued as j225 (commit refused in this session, ADR-037 rule 3).

j225 delivered 2026-12-01: for/ 94b58c405 (acceptance 9 names SIGUSR1 test-hooks build and REFUSE_WRITES; revision note), REPLY 01a232ff to rust-ui-dev-02. Their 01a232fb: fold both, or 94b58c405 as a later fold before the review.

*Observed 2026-12-01 (ux-designer)*
