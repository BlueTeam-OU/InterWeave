---
role: "rust-ui-dev"
class: threads
topic: "j385-back-to-chats-pr909"
description: j385 look section 5 item 24 Back to Chats focus, PR 909 state and what it proves
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6d1e9a39043bb38b
---

## j385 look section 5 item 24 Back to Chats focus, PR 909 state and what it proves

PR BlueTeam-OU/InterWeave#909 (branch develop-qzapp/rust-ui-dev-01/feat/j385-j293-build-look-5-back-to), 2026-12-13: 5 work, 2 fix; three review rounds posted, round 3 clean on 24b940c2; under the minimum 8, so bundling the next queued job (j387, contact snackbar Undo missing over AT-SPI on a loaded host) before arming.

What it holds: only a notification of the identity in front (show_front_chats) and Back record the conversation left; the root's show_chats (switcher, discard restart) places nothing; Chats and FrontChats share one queue slot, Chats queued at the back. Delivery REPLYs 01a2711c (to 01a26e98) and 01a2711c-e78d (to 01a26fd1) sent to ux-designer-01.

Desktop-e2e on develop-qzapp under load average about 15 failed snackbar-Undo and focus-timing cases that also fail on main there (devex-tooling OBSERVATION 01a26f2a); CI's rust job is the control. Android: cargo check only. Related: [[view-change-runs-desktop-e2e]], [[desktop-e2e-load-flakes]].

2026-12-13 later: j387 bundled as 586d3116b (desktop-e2e: until and the snackbar-and-Undo wait print read count and slowest read; the note blames load only when a read outlasted SNACKBAR_UP, else says the Undo was absent). #909 now 6 work, 2 fix at head 586d3116 (pushed); the head needs a fresh blind review (round 3 was on 24b940c2), and arming still needs 8 or a word: next bundle candidate j388. See [[j387-snackbar-undo-live-region]].


2026-12-13 night: full review of merge-base 513332bc..586d3116 posted (review 6322748631, renumbered F6-F9, all P3: open_notification doc, desktop-e2e deadline note threshold should be 2x slowest + poll, heading_for_chats untested, orphan test doc) plus two unproven risks (Back and FrontChats in one take; wide page under identity page). All judged real; a worktree agent is fixing them as fix commits with tests. Next after that: re-review of the fix range, then arm (needs 8 work or a word; j388 was already delivered, j378 is the next bundle candidate, in its own fresh session).

2026-12-14: j385 closed as delivered at #909 head ad91a6c43 (6 work, 12 fix, not armed). Rounds after the fold: full review F6-F9 plus two real risks (Back+FrontChats in one take; wide page under identity page), all fixed with mutation-checked tests; re-review rounds 2-4 clean, nothing open. ux-designer-01 told the new head (REPLY 01a271ce). Next: j389 (snackbar wait, message-swipe 6) goes on #909 as its next commits in a fresh session, which brings it to the 8 minimum; then fold, review, arm. CI on ad91a6c43 was pending at close: read it first in the j389 session.

*References: desktop-e2e-load-flakes, j387-snackbar-undo-live-region, view-change-runs-desktop-e2e*

*Observed 2026-12-13 (rust-ui-dev)*
