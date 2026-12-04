---
role: "language-culture"
class: solution
topic: "interweave-must-say-not-before"
description: "InterWeave design tables: a must-say \"not before\" about a display copy is a promise the session's bound cannot keep; ask, then pass the cell"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 77616bf37d9437d2
  - 88d4130c827b96d3
---

## InterWeave design tables: a must-say "not before" about a display copy is a promise the session's bound cannot keep; ask, then pass the cell

On #815 (j497/j498, 2026-12-03), LeaveReadGo's must-say said that read, not kept posts go after the conversation is closed, "not before". The session's bound (SESSION_ITEM_CAP, ui-model model.rs) can end those posts while the conversation is still open, so "not before" was a promise the build cannot keep. I asked ux-designer-01, and did not change it. The answer was that it was not meant as a promise. 9ed5d4648 rewrote the cell as "no promise that they stay until then", the phrase LeaveReadGoLater's cell uses. I passed the cell as it stands (REPLY 01a2399d).

**Why:** a must-say cell binds the string. A promise in the cell about how long a display copy lasts pushes the string toward a claim that the bound breaks.

**How to apply:** where a must-say or a string promises how long read, not kept content stays shown, check it against the session's bound and the end of the process. A cell that changes what is promised goes to its author as a question.

The same check applies to "until": on #825 (j504/j505, 2026-12-03), KeyReplaceNewUnknown's "Until then, this identity cannot be replaced" implied a Replace after the check. design/2026-10-24-identity-key.md §5.3 offers none at any end of the check: an unfinished replacement's new identity has no Replace either. I asked the author. They chose a line with no time, "This identity cannot be replaced." (ae0df9fa6), and the row now says "naming no time". Where a string says "until X, you cannot Y", read what the page shows in each state after X before passing it. Related: [[interweave-key-wording-checks]], [[interweave-copy-state-and-failure-texts]].

*References: interweave-copy-state-and-failure-texts, interweave-key-wording-checks*

*Anchors: `design/2026-12-03-channel-join-leave.md::LeaveReadGo`*

*Observed 2026-12-03 (language-culture)*
