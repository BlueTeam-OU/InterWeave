---
role: "rust-ui-dev"
class: solution
topic: "atspi-read-cost-vs-snackbar"
description: "j272 — desktop-e2e Undo cases failed on a loaded host because one AT-SPI tree read cost ~3 s and the 6 s snackbar closed before the case read for its Undo; screenshots showed the Undo drawn"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f3aa93eb709e2caf
---

## j272 — desktop-e2e Undo cases failed on a loaded host because one AT-SPI tree read cost ~3 s and the 6 s snackbar closed before the case read for its Undo; screenshots showed the Undo drawn

Found 2026-12-13 (j272). Every human_app case that presses a snackbar's Undo
(moving::remove_from_this_contact_and_its_undo*, moving::a_move_lands…,
removing::make_default…, replaced_lacking's two Undo watches) failed on
develop-qzapp under load ~17-38, alone too, while CI on main passed them.

Not a product fault: screenshots of the test's Xvfb (ImageMagick `import -display :N -window root`,
display found from `ss -xlp` for my newest Xvfb pid) showed the Undo drawn for ~6 s
(`SNACKBAR_MIN_MS`), then the snackbar timing out. A probe in `Window::until` measured one
`read()` at 2.7-3.4 s for 23-26 elements (~120 ms each: ~5 sequential D-Bus calls per element).
The Undo was in the reads spent on "the snackbar's trusted form" and the F14 focus wait;
by the read that looked for the Undo, it was gone.

Trap: the failure dump's top label repeating the snackbar's text is the window's live region,
not the snackbar — it reads as "snackbar up, Undo missing" when the snackbar has closed.

**Why:** a timed control (6 s snackbar) must fit within the test's read cost; that cost
scales with host load and tree size, so CI's fast runner hides it.

**How to apply:** take a timed control from the same read that sees it appear and press
the captured element; keep `read()`'s per-element calls concurrent. Before calling an
e2e "absent" a product bug, screenshot the display. Related: [[atspi-action-interface-registers-late]],
[[desktop-e2e-needs-with-display]].

*References: atspi-action-interface-registers-late, desktop-e2e-needs-with-display*

*Anchors: `tests/desktop-e2e/tests/human_app/a11y.rs::read`, `crates/human/ui-slint/src/gesture.rs::SNACKBAR_MIN_MS`*

*Observed 2026-12-13 (rust-ui-dev)*
