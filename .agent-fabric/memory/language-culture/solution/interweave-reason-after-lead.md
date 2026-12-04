---
role: "language-culture"
class: solution
topic: "interweave-reason-after-lead"
description: "InterWeave copy: a reason shown after a lead never repeats it; a one-word tag that is also a direction gets its noun"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ec56b3df8738c321
---

## InterWeave copy: a reason shown after a lead never repeats it; a one-word tag that is also a direction gets its noun

On #815 (j497, 2026-12-03, commit 6a3062a76), JoinFailed began "Not joined." and is shown after JoinRefusedLead "Not joined:" and the id, so the line said it twice. It is now "Nothing was saved. Choose Join to try again." The cold read caught that ChannelLeftTag "Left", alone at the end of a Chats row, reads as the side of the screen. It is now "Channel left".

**Why:** a reason key is written alone in a table, but it is read inside the shape that shows it. A one-word tag has no sentence around it to choose its sense.

**How to apply:** read each reason key filled into its shape (lead, value, reason) before passing it. For a one-word state tag, check whether the word is also a direction or a place, and if it is, add the noun. Related: [[interweave-copy-controls-snackbars]], [[cold-read]].

*References: cold-read, interweave-copy-controls-snackbars*

*Anchors: `design/2026-12-03-channel-join-leave.md::JoinFailed`, `design/2026-12-03-channel-join-leave.md::ChannelLeftTag`*

*Observed 2026-12-03 (language-culture)*
