---
role: "rust-ui-dev"
class: solution
topic: "edge-in-view-asks-page"
description: "An EarlierUnread line's page is asked for when its edge row comes into VIEW, not on focus; e2e walks stop keying at the line and assert §7's landing row only"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9b3810e9544fa8bc
---

## An EarlierUnread line's page is asked for when its edge row comes into VIEW, not on focus; e2e walks stop keying at the line and assert §7's landing row only

In the desktop client, the page above an `EarlierUnread` line is requested when a row at the top edge comes into view (`crates/human/ui-slint/src/window_marks.rs`, "each edge reached"). Focus does not have to reach the line. When Shift+Tab steps back, the line enters the tree with the key that puts focus on the oldest row or on the line itself. The page can then remove the line before the next key, and a key pressed after that moves focus off the row §7 puts it on (seen: to "More options").

AT-SPI focus reads on a node that just appeared answered false for about 3 s on one local run (2026-12-14). So "focus was on the line when the page came" cannot be established in an e2e case.

What to assert instead: stop pressing keys at the first read that shows the line, then check the final focus on the row §7 names. Design 13b (a) says "focus as §7's row", and §7 lands focus on `text 100` from either place: the line reaching zero, or the oldest row at the very top. The fix that does this is #910 commit 2ab607eba (`damaged.rs` `step_to_line`). CI's `rust` job failed on the stronger assertion at 6da9abb54.

Related: [[atspi-action-interface-registers-late]], [[atspi-read-cost-vs-snackbar]].

*References: atspi-action-interface-registers-late, atspi-read-cost-vs-snackbar*

*Anchors: `crates/human/ui-slint/src/window_marks.rs::edge_handles`, `tests/desktop-e2e/tests/human_app/damaged.rs::step_to_line`*

*Observed 2026-12-14 (rust-ui-dev)*
