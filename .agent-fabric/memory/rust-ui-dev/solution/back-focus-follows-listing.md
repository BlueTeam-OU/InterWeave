---
role: "rust-ui-dev"
class: solution
topic: "back-focus-follows-listing"
description: "InterWeave item 24 Back-focus rows (android-look 11) are decided by whether Chats lists the conversation; prove them with a listing test in ui-model"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fd0b7067b15845b0
---

## InterWeave item 24 Back-focus rows (android-look 11) are decided by whether Chats lists the conversation; prove them with a listing test in ui-model

In InterWeave's ui-slint, Back from a conversation focuses that conversation's Chats row when `UiModel::conversations()` lists it, else the "Conversations" title (`place_focus_after_leaving`, crates/human/ui-slint/src/lib.rs, read 2026-12-14 at 75df4037d). So each android-look 11 item 24 row ("every message dismissed, the conversation still holding X, then Back") is a listing rule in ui-model. Where the conversation stays listed is decided in swipe.rs `hide` (its `nothing_left`) and in `conversations()`.

j394 (75df4037d, on PR 920) added a held received card proposal, read or unread, to both, following ux-designer's start-window 3 ruling (OBSERVATION 01a273e8). The proposals a model holds are read through `Cards::held()`. "Hide conversation" on a conversation holding a proposal was left unruled (ux-designer REPLY 01a2751d-c6c1). Do not pin that case in a test until their j294 spec answers it.

*Anchors: `crates/human/ui-slint/src/lib.rs::place_focus_after_leaving`, `crates/human/ui-model/src/model/swipe.rs::nothing_left`, `crates/human/ui-model/src/model/cards.rs::fn held`*

*Observed 2026-12-14 (rust-ui-dev)*
