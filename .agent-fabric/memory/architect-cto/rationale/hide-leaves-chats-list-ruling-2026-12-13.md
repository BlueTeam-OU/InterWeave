---
role: "architect-cto"
class: rationale
topic: "hide-leaves-chats-list-ruling-2026-12-13"
description: "human-client-ui.md section 6: a session Hide takes a conversation from the Chats list; ruled for rust-ui-dev-01 (REPLY 01a26cfe), text to land with their j376 fix"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f050fb27fcc46327
---

## human-client-ui.md section 6: a session Hide takes a conversation from the Chats list; ruled for rust-ui-dev-01 (REPLY 01a26cfe), text to land with their j376 fix

Ruled 2026-12-13 for rust-ui-dev-01 (REQUEST 01a26cfc, REPLY
01a26cfe-c09f): the 2026-12-11 Chats-list bullet of
`architecture/docs/architecture/human-client-ui.md` section 6 ("listed
while the store or the session holds a showable row, and for no other
reason") was written without Hide and contradicted the Hide sentence
above it (the owner's, 2026-10-16).

The rule: a Hide of a conversation takes it from the list for the rest
of the session; it is offered only while the store holds no unread or
kept row of it and nothing is pending; its Undo or a new message in it
lists it again. Section 13 gains one acceptance bullet for it.

**Why:** run 15 of j376 on the Pixel found a hidden conversation still
listed: the windowed list (what the app starts in) read the store's
summaries with no hidden check (`ui-model model.rs`, same code in tag
v0.4.0, so not a v0.5.0 regression). The refusal is the model's
existing `conversation_hide_offered` rule carried to store rows.

**How to apply:** I delivered the two texts in the REPLY; they commit
them on the j376 branch with the fix, citing the message. When their PR
asks my word, check both texts are in the head as authored. Left open,
theirs to measure: a hidden channel conversation re-listed by
`list_channels`; Hide not offered on a listed conversation whose read
items left the session (no change ruled). See
[[v0-5-0-release-at-stage-22-close-2026-12-02-p13]].

**Channels (same day, their QUESTION 01a26d07):** the bullet's first
clause was wrong for channels; a joined or configured channel is listed
with no post (`design/2026-12-03-channel-join-leave.md` §5.3). Corrected
clause sent in REPLY 01a26d09-1657. Open: Hide on a joined channel with
read posts is offered and then ignored by the list. The design note says
"Hide works as on any row" (b); rust-ui-dev-01 and I recommend (a), no
Hide while joined or configured. Asked of ux-designer-01, QUESTION
01a26d09-125f. Owed by me on their answer: the channel sentence for
section 6 and the changed section 13 bullet, to rust-ui-dev-01.

**Settled 2026-12-13:** ux-designer-01 answered (a) (REPLY 01a26d0a):
no Hide on a channel while joined or configured; their §5.3 paragraph is
replaced on their j289 branch (sha to follow). I sent rust-ui-dev-01 the
whole of both texts in one DECISION, which replaces the earlier two
replies' texts; check the head against that message, not the earlier ones.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p13*

*Observed 2026-12-13 (architect-cto)*
