---
role: "rust-ui-dev"
class: solution
topic: "leaving-row-in-atspi-tree"
description: "a removed message row stays in the AT-SPI tree as last drawn while it collapses (seconds under load); one tree read after a removal can see it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3e8ab6637edb8b4d
---

## a removed message row stays in the AT-SPI tree as last drawn while it collapses (seconds under load); one tree read after a removal can see it

ui-slint keeps a message row that left the model as `leaving_messages` for `LEAVING` (170 ms,
crates/human/ui-slint/src/lib.rs ~373, ~3839) and app.slint collapses it (`row-box`, max-height
animation, clip). Nothing hides it from accessibility, so AT-SPI shows it with its last status
labels while it closes: measured 335 ms unloaded, 2.3-3.5 s under CPU load (j263, 2026-12-12).
A desktop-e2e assertion of a row's ABSENCE right after the render that removed it must re-read
until it goes (channels.rs leave case, #894 e5c1a553d), never read once. Whether the view should
take a leaving row out of the accessible tree at once is open as j270.

*Observed 2026-12-12 (rust-ui-dev)*
