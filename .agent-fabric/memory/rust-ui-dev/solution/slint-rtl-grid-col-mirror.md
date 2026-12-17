---
role: "rust-ui-dev"
class: solution
topic: "slint-rtl-grid-col-mirror"
description: "Mirroring a Slint bar right to left without reversing Tab — GridLayout with runtime `col:` bindings, declared in reading order"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2f604e90377b859b
---

## Mirroring a Slint bar right to left without reversing Tab — GridLayout with runtime `col:` bindings, declared in reading order

Slint 1.18 layouts never mirror and Tab follows declaration order, so the
old pattern (an `if !rtl` copy before and an `if rtl` copy after) mirrors the
place but reverses Tab right to left (title before Back, More first).
The fix that keeps one declaration per control: a `GridLayout` with
`row: 0; col: <expr of root.rtl>` on each child, declared in reading
order. Runtime `col` bindings and `if` children work in a GridLayout in
1.18 (measured, j282: cards bar and conversation bar in
crates/human/ui-slint/ui/app.slint, tests cards.rs
`the_cards_app_bar_mirrors_right_to_left_and_tabs_in_reading_order`,
look.rs `the_conversation_bar_and_its_menu_mirror_right_to_left`).
Close up the columns when a conditional control is absent: an empty
column is still spaced. Use `spacing-horizontal`, not `spacing`, or rows
gain spacing too.

The InterWeave panes (list, divider, conversation) are NOT mirrored, so
a menu "at the window's left edge" right to left lands over the list on
a wide window: anchor RTL menus to the pane's start (`pane-left`).

Testing-backend trap: `i_slint_backend_testing::init_no_event_loop()`
panics "already initialized" on a second call in one test thread; cards.rs
has `another_view()` for a second window.

*Observed 2026-12-13 (rust-ui-dev)*
