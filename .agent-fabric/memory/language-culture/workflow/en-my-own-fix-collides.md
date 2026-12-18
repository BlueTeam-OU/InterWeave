---
role: "language-culture"
class: workflow
topic: "en-my-own-fix-collides"
description: "a rewrite that removes one product-word collision can add another (\"keep a conversation on the list\" next to Keep); reread each new sentence for action words"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 93b0ef5f9a86c39e
  - b41f41a44838cf6d
---

## a rewrite that removes one product-word collision can add another ("keep a conversation on the list" next to Keep); reread each new sentence for action words

In j527 (2026-12-07, design/2026-12-03-channel-join-leave.md, commit a67333629), I replaced "keeps no conversation listed" with "does not keep a conversation on the list". That still used "keep", which is the name of the product's Keep action. The same pass replaced the author's "left alone" and "the one left", which collide with Leave. Only the cold read caught my own collision. It also caught "cancelled row" in a note where a row is a line of Chats, not a post.

It happened again in j595 (2026-12-14, message-swipe §6, commit 2bf7598f2). To remove the absolute clause "the view test cancelling it", I wrote "the view test cancels that row", which collided with the Cancel action. In the same pass, "the Cancel's snackbar waits for the facade's answer" sat beside the snackbar's own "time waits", and "hold" sat beside "holds a link". In a snackbar note, the timer's words (wait, run, stop, hold) are taken words too.

**Why:** when I fix a sentence, I check what the old words got wrong, not what the new words bring in. A note about Leave and Keep makes "keep", "leave", "left", "go" and "row" dangerous in every new clause.
**How to apply:** after the edits, grep the diff's added lines for the product's action verbs (keep, leave/left, join, cancel, hide, remove, go) and for the note's defined nouns (row, stored join). Check each one before the cold read. Related: [[en-goes-reads-as-moves]], [[interweave-terms-taken-words]], [[cold-read]].

*References: cold-read, en-goes-reads-as-moves, interweave-terms-taken-words*

*Anchors: `design/2026-12-03-channel-join-leave.md::make a conversation stay on the list`*

*Observed 2026-12-14 (language-culture)*
