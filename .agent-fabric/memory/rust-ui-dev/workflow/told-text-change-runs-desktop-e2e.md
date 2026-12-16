---
role: "rust-ui-dev"
class: workflow
topic: "told-text-change-runs-desktop-e2e"
description: "A change to what a dialog or line tells (which UiText a state maps to) owes a local desktop-e2e human_app run under with_display before the PR, not only the crate suites"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 93ec9b20ff04eb3e
---

## A change to what a dialog or line tells (which UiText a state maps to) owes a local desktop-e2e human_app run under with_display before the PR, not only the crate suites

On #857 (2026-12-07) ruling (ii) changed which Leave line a refused-attempt post is told under (LeavePending ->
LeavePendingMayHaveReached). The crate suites, clippy and the shipped-hooks check were green, but the desktop e2e case
`leave_under_b_keeps_its_posts_cancels_the_waiting_one_and_takes_no_later_post` still waited for the old line: its
seeded post is 2,048 bytes against SMALL_PAYLOADS, so its attempt is refused before it leaves. CI's `rust` job failed on
it, which cost a fix commit (c2214873d) and a review round.

**Why:** desktop-e2e asserts the rendered text over AT-SPI and seeds real store rows, so a change in what a state is told
reaches it while no crate test notices. The e2e also exposed an ordering race (dialog before the attempt), fixed by
waiting on the store.

**How to apply:** before opening a PR that changes a told line, a count, or a label's key, grep `tests/desktop-e2e` and
`tests/android-e2e` for the old `UiText::` key, then build human-desktop and the daemon and run
`tools/ci/with_display.sh cargo test -p interweave-desktop-e2e-tests --test human_app <module>::` in the background.
Related: [[desktop-e2e-needs-with-display]], [[e2e-runs-prebuilt-binary]].

*References: desktop-e2e-needs-with-display, e2e-runs-prebuilt-binary*

*Anchors: `tests/desktop-e2e/tests/human_app/channels.rs::leave_under_b_keeps_its_posts_cancels_the_waiting_one_and_takes_no_later_post`, `tools/ci/with_display.sh`*

*Observed 2026-12-07 (rust-ui-dev)*
