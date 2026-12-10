---
role: "rust-ui-dev"
class: solution
topic: "chats-bar-two-row-ruling"
description: "Stage 22 Chats bar when the identity switch does not fit — two rows, title breaks inside a word, switch min on widest identity; final on main (#751)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6022105d53db7118
---

## Stage 22 Chats bar when the identity switch does not fit — two rows, title breaks inside a word, switch min on widest identity; final on main (#751)

ux-designer-01's two-row Chats bar ruling is final on main: #751 merged as 0a048280f (REPLY 01a20bf7, 2026-11-24).
design/2026-11-04-identities.md §11 Keys, §12 "The Chats bar when the switch does not fit", acceptance 26:
- in two rows a title word wider than its row breaks inside the word; the title is never ellipsised
  (Slint can't ellipsise one word of wrapped text — my finding, 2026-11-23);
- switch minimum width measured on the widest identity held, so a switch never changes the rows (Add/Remove may);
- Tab order logical, not mirrored in an RTL window;
- each row's height is mine, at least §12 Targets heights.
ux-designer reviews the bar on the running build once a second identity can be added. Build it in j125 step 4 ([[j125-p1-handoff]]).

*References: j125-p1-handoff*

*Anchors: `design/2026-11-04-identities.md::The Chats bar when the switch does not fit`*

*Observed 2026-11-24 (rust-ui-dev)*
