---
role: "rust-ui-dev"
class: solution
topic: "j390-rtl-tab-order"
description: "j390 (2026-12-14): RTL bars declared a control twice per direction, mirroring Tab order against identities s11; fix = declare once, mirror by placement; j393 APK build and j394 queued beside it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 83f4a448d2c0dda7
---

## j390 (2026-12-14): RTL bars declared a control twice per direction, mirroring Tab order against identities s11; fix = declare once, mirror by placement; j393 APK build and j394 queued beside it

Slint 1.18.1 has no focus tab-index (the only `tab-index` in i-slint-compiler builtin_elements.rs is NativeTab's): Tab, Shift+Tab and the AccessKit reading order follow the element tree. So a bar that mirrors by `if !root.rtl:` / `if root.rtl:` copies of one control at opposite ends of a HorizontalLayout mirrors its Tab order too, against identities s11 ("a right-to-left window mirrors where the controls stand, but their Tab order is not mirrored").

At 72116a0d8 nine bars did it: identity-back (x2), close-trust, close-peers, close-cards, the conversation header (back-to-list, more-options), the reader bar (reader-back/source/copy), the trust confirm dialog (trust-cancel/confirm), join-back. snack_wait.rs's rankings encoded the mirrored order (rtl fields, header_place, reader_bar_place).

The in-repo idioms for "declare once, place per direction": the Chats bar's `place(x, w)` (rtl ? width - x - w : x), and the Snackbar's non-focusable per-direction spacers with the control placed outside the layout. A leading control placed outside a layout must be declared BEFORE it.

The evidence is a Tab walk in the real testing window, RTL sequence equal to LTR, and snack_wait rankings ascending along it; the rank-table unit tests alone pin a belief. Scope note for ux-designer: the conversation header, reader bar and join page are not in s11's table, so they were un-mirrored by extension.

Beside it: j393 is the debug APK of 72116a0d8 built in worktree ~/projects/interweave-j393-main-apk (remove when j393 closes) for ux-designer's j294 Pixel review. j394 (ux OBSERVATION 01a273e8): a received card proposal keeps its conversation listed per start-window 3, and swipe.rs' Q3b/Q3c tests get re-pinned.

Related: [[slint-modal-page-tab-trap]] [[view-change-runs-desktop-e2e]]

2026-12-14 later: PR #920 opened at 89be0cdcc (3 work, 0 fix, minimum 8, not armed; j394/j395/j399 join it). ui-slint 1013 ok; desktop-e2e human_app 102 ok once EVERY workspace binary was built (cargo build --workspace --bins: claude-channel and interweave-human are needed too, not only the three the older note lists). In an earlier partial run, three human_app cases (moving remove_from_this_contact..._removed_row_last, adding create_with_the_daemon_stopped, refusal a_click_on_the_path_after_tab) failed on their assertions and then passed on the full rerun, read as load flakes. Asked ux-designer (INFO 01a274de) whether the contact bar's overflow, which stands beside back in RTL (pre-existing), should mirror fully.

2026-12-14 15:10: the switch-time fold of main (fae09018a, tools/ only, no ui-slint path) pushed to #920; #920 now 3 work, 0 fix, 1 merge, minimum 8, CI green on 89be0cdcc, unreviewed. j390 delivered as pr:920; j394, j395, j399 go on as commits on the same branch, then one blind review and arm.

*References: slint-modal-page-tab-trap, view-change-runs-desktop-e2e*

*Anchors: `crates/human/ui-slint/ui/app.slint::pure function place(x: length, w: length) -> length`*

*Observed 2026-12-14 (rust-ui-dev)*
