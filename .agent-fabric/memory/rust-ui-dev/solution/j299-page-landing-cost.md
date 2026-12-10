---
role: "rust-ui-dev"
class: solution
topic: "j299-page-landing-cost"
description: "InterWeave message list -- a page landing above held rows costs O(held) layout (release ~0.5-1 ms/held row, 92-155 ms real window at ~250); a conversation switch is ~40 ms"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2cff22bb8887b9fb
---

## InterWeave message list -- a page landing above held rows costs O(held) layout (release ~0.5-1 ms/held row, 92-155 ms real window at ~250); a conversation switch is ~40 ms

Measured 2026-11-19 (j299, release, develop-qzapp, main 9e4a0503b):
- Switching away from a conversation of 192-512 held rows: 38-80 ms.
- A page of 64 landing above N held rows (testing backend, timers+layout of the
  next turn): 134 ms at 64 held, 195 at 128, 301 at 256, 545 at 448. Layout
  dominates; timers ~60 ms flat. The turn after it is ~2 ms.
- Real window (draw_cost.rs under xvfb-run, --release --features desktop,
  software renderer): 92-155 ms per landing at ~224-256 held, ONE new row
  costing the same as 32. j77 recorded 70 ms for this.
- Rust side is minimal: update_by_key makes 64 inserts + 1 set.
- Cause (found by j307, 2026-11-21): not the repeater itself -- each held
  row's bubble was sized from the size the list's layout gave the row, and
  an insert marks that size changed for every row, so every bubble re-laid
  out and measured its text. j307 sized row-content from the list's width
  and its own preferred height: ~3x cheaper. See [[slint-list-row-size-decouple]].
- A release build of ui-slint has no Slint debug info (build.rs
  with_debug_info(!release)), so ElementHandle queries find nothing and
  window_faults tests fail in --release; SLINT_EMIT_DEBUG_INFO does not help.
Related: [[j296-desktop-test-wait-bound]].

*References: j296-desktop-test-wait-bound, slint-list-row-size-decouple*

*Anchors: `crates/human/ui-slint/ui/app.slint::row-box`, `crates/human/ui-slint/tests/draw_cost.rs`, `apps/human-desktop/tests/window_faults.rs::turn`*

*Observed 2026-11-21 (rust-ui-dev)*
