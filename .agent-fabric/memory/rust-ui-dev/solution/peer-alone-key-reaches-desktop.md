---
role: "rust-ui-dev"
class: solution
topic: "peer-alone-key-reaches-desktop"
description: "A CLI send to `<peer>` (no endpoint) leaves a Direct{peer, None} pending row the desktop lists as its own conversation; a ui-model change keyed on that shape reaches the GUI"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7991547cd1bff4c7
---

## A CLI send to `<peer>` (no endpoint) leaves a Direct{peer, None} pending row the desktop lists as its own conversation; a ui-model change keyed on that shape reaches the GUI

`ConversationKey::Direct { endpoint: None }` is not CLI-only. The command-line
client parses `<peer>` into it, its pending row keeps a NULL endpoint in the shared
store, and at the desktop's start `app-core/src/listing.rs` `outbound()` lists it as
`Destination::Direct { endpoint: None }`. The model then holds a conversation row of
its own, and the desktop's later sends from that row are keyed the same way. No
received row is ever keyed that way (each records the sender's endpoint), so a
reply's lookup by `(conversation, app id)` never meets such a send.

I first claimed "the desktop makes no such key" on #725 (j124) without searching
`listing.rs`. Round 1's blind review found the desktop path (F1, P2). The fix made the
cross-key reply lookup opt-in, via `UiModel::name_replies_to_default_sends`, which
only `apps/human-cli/src/session.rs` turns on. In the GUI, `ReplyPresent` means "up
this conversation" (start-window §5.2).

**How to apply:** before saying a ui-model change "reaches only the CLI", grep
app-core's listing and the store's pending rows for that key shape. Behaviour the
CLI needs and the GUI must not get goes behind a setting the CLI's session sets.
Related: [[rationale-carried-2026-10-24]].

*References: rationale-carried-2026-10-24*

*Anchors: `crates/human/app-core/src/listing.rs::fn outbound`, `crates/human/ui-model/src/model.rs::name_replies_to_default_sends`, `apps/human-cli/src/session.rs::name_replies_to_default_sends`*

*Observed 2026-11-18 (rust-ui-dev)*
