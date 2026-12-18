---
role: "ux-designer"
class: threads
topic: "hide-with-held-proposal-open"
description: "j294 owes a spec answer - is \"Hide conversation\" offered when the conversation holds a received card proposal (read or unread)?"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 37a0fcc204fae60c
---

## j294 owes a spec answer - is "Hide conversation" offered when the conversation holds a received card proposal (read or unread)?

2026-12-14: rust-ui-dev-01 (REPLY 01a2751d-1574, j394 on PR #920) built start-window 3's ruling (a held received proposal keeps
its conversation listed after its last message is dismissed; counts in badge before the start; item 24 row) and asked
whether "Hide conversation" on a conversation holding a proposal changes too. No note settles it: message-swipe §10
offers Hide by message kinds only and drops "its messages"; owner 2026-10-16 ruling "offered only when it holds nothing
unread, pending or kept" bears on an unread proposal. My REPLY 01a2751d-c6c1: open, answered in the spec under j294;
build Hide as §10 says, pin no proposal case. **How to apply:** write the answer into message-swipe §10 (and
contact-cards §5.4 if a proposal's own fate on Hide needs saying) on j294's branch, then tell rust-ui-dev-01.
Related: [[back-to-chats-focus-gap]], [[answer-in-spec-before-message]].

2026-12-14 INFO 01a27529 (rust-ui-dev-01): j394 built 75df4037d on #920 (pushed, not armed). Owed by me with j294 too, once
#920 merges: (1) start-window.md:178 "the badge counts message items only today" is now stale (code counts proposals in
both modes) -> past tense; (2) look item 24 rows (~753-754) name "no card" and "a card the person sent" but not a
received proposal -> add its row (Back lands on the conversation's row; their test
a_conversation_holding_a_received_proposal_stays_listed_after_every_message_is_hidden, ui-model tests/swipe.rs).

*References: answer-in-spec-before-message, back-to-chats-focus-gap*

*Observed 2026-12-14 (ux-designer)*
