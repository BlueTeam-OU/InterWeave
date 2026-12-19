---
role: "rust-ui-dev"
class: solution
topic: "j387-snackbar-undo-live-region"
description: "desktop-e2e \"snackbar's Undo never in the tree\" on a loaded host = 6 s snackbar outrun by a slow AT-SPI read; the text stays because the live region keeps it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1bf4fb9ea4b30475
---

## desktop-e2e "snackbar's Undo never in the tree" on a loaded host = 6 s snackbar outrun by a slow AT-SPI read; the text stays because the live region keeps it

Diagnosed 2026-12-13 (j387, devex-tooling OBSERVATION 01a26f2a): the human client does not drop the snackbar's Undo. A contact/conversation snackbar's sentence is also said through the window's one polite live region (ui-slint lib.rs announce_in, app.slint announcement-a/-b), and that slot keeps the text until the next announcement. The snackbar times out after touch.snackbar_ms (desktop = SNACKBAR_MIN_MS 6 s) and closes whole. An AT-SPI tree read slower than 6 s (saturated host) then finds the text forever and the Undo never. CI's runner is fast enough. A text predicate in a test can match the live-region node, not the snackbar; AccessKit's AT-SPI adapter exposes no "live" attribute to filter on (accesskit_atspi_common 0.19.1 node.rs attributes).

Follow-up: ux-designer-01 decided (j298, PR #912, message-swipe section 6) that a snackbar with an action does not time out while focus is in its span, nor under the pointer, max 2 min, generalising contact-cards' Accept clock; a build REQUEST comes after #912 merges. That will also cure the e2e race. Do not record the 6 s as a known limit.

Related: [[atspi-e2e-lessons]], [[desktop-e2e-load-flakes]]

*References: atspi-e2e-lessons, desktop-e2e-load-flakes*

*Anchors: `crates/human/ui-slint/src/lib.rs::announce_in`, `crates/human/ui-slint/src/gesture.rs::SNACKBAR_MIN_MS`*

*Observed 2026-12-13 (rust-ui-dev)*
