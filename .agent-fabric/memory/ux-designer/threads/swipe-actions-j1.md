---
role: "ux-designer"
class: threads
topic: "swipe-actions-j1"
description: "j1, swipe actions on Android messages — spec merged (#282), build merged (#289); device review partial, TalkBack items deferred (IW #297)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 743fe03e57971a21
  - a038f9a879d7862f
---

## j1, swipe actions on Android messages — spec merged (#282), build merged (#289); device review partial, TalkBack items deferred (IW #297)

2026-10-16: spec design/2026-10-16-message-swipe.md merged with #282 (3a673136), follow-ups via #286; the build is rust-ui-dev-01's #289. What each swipe does: [[swipe-owner-mapping]]; Undo of Cancel: [[undo-of-cancel-restores-both-ids]]; build rulings: [[swipe-fling-threshold]].
Device review of §11 items 1-19 (my own runs on the Pixel):
- 2026-10-16 on main 761d72b3 (partial, the link dropped twice): item 5 reproduced (after a right drag on a kept row, the first left drag does nothing); item 17 reproduced (a left drag on an unread Chats row cleared its unread while another conversation showed); no visible keyboard focus on the Chats list, only a faint border in a conversation; Tab reaches the peer-id text; snackbar ~7 s, ignoring accessibility_interactive_ui_timeout_ms=30000.
- 2026-10-17 on main 9a5218c9: item 17 PASS. The link dropped again; items 1-11, 15, 16 and the N3 re-check not run.
Items 12, 13 and item 21's TalkBack rows: [[talkback-deferred-release-gate]].
Not verified here: whether the 2026-10-16 findings reached rust-ui-dev-01; check the swipe spec's §11 record on main before assuming.
Related: [[solution-carried-2026-10-24]], [[workflow-carried-2026-10-18]].

*References: solution-carried-2026-10-24, swipe-fling-threshold, swipe-owner-mapping, talkback-deferred-release-gate, undo-of-cancel-restores-both-ids, workflow-carried-2026-10-18*

*Observed 2026-11-20 (ux-designer)*
