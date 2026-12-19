---
role: "rust-ui-dev"
class: solution
topic: "j389-snackbar-wait-merged"
description: "How InterWeave's snackbar wait (message-swipe s6) is built in ui-slint snack_wait.rs, merged in #909 72116a0d8 (2026-12-14), and what it does not prove"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5ef79f6ac02a73b9
---

## How InterWeave's snackbar wait (message-swipe s6) is built in ui-slint snack_wait.rs, merged in #909 72116a0d8 (2026-12-14), and what it does not prove

#909 merged as 72116a0d8 on 2026-12-14. It carries j389 (the snackbar wait, message-swipe s6 as revised in #915) and j391 (anchor that leaves, menus, #916).

The code is crates/human/ui-slint/src/snack_wait.rs:
- One 100 ms poll per snackbar kind (Model, Channel, Identity, Peers), timed by the view's injected monotonic clock.
- Each page has a `Ranking`: focus keys are ranked in app.slint DECLARATION order (Tab and screen-reader order), never drawn position.
- The span is min(anchor, action)..max(anchor, action). The anchor is a `Held`, which keeps its row and its `toward` list (the controls between it and the action), so a replacement is found from the page as it stood. Ranks are positions that shift when a row goes.
- `SnackWait::origin` restores an anchor that comes back.
- A menu item counts as its `opener`.
- The channel page ranks reader-* keys as None, because the channel snackbar has no instance over the reader.
- Pointer: each Snackbar instance writes a root *-snack-pointer-on in both `changed pointer-on` and `init`. Never reset it at a new id: a resting pointer never re-fires has-hover.

A Cancel's row is held in its space until the facade answers, and springs back after COMMIT_HOLD (1.5 s, lib.rs). ux-designer ruled the client's hold right, and #917 rewrote s8 to match. So "an anchor that leaves" is drivable in a view test only as Cancel, then another row's Dismiss, then the success.

Not proven:
- nothing seen in a rendered window, on a phone, or with a screen reader;
- `init` under a resting pointer;
- reader keys rank while the reader is closed;
- card handles are positional (cards.rs), so a remembered card key could name another card.

Open follow-ups: j390 (the RTL bars mirror the Tab order, against identities s11) and j392 (Cancel-hold questions). Related: [[j391-anchor-leaves]]

*References: j391-anchor-leaves*

*Anchors: `crates/human/ui-slint/src/snack_wait.rs::in_span`, `crates/human/ui-slint/src/snack_wait.rs::Held`, `crates/human/ui-slint/src/lib.rs::COMMIT_HOLD`*

*Observed 2026-12-14 (rust-ui-dev)*
