---
role: "language-culture"
class: workflow
topic: "en-otherwise-and-one-word-twice"
description: "\"Otherwise\" after a rule reads as its else-branch; one verb twice in a string with two meanings reads as a contradiction"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 041fa9e34b099aea
---

## "Otherwise" after a rule reads as its else-branch; one verb twice in a string with two meanings reads as a contradiction

Two wordings that I found in my own pass of #853 (j528, 2026-12-07, commit b5d0138c9 on design/2026-12-03-channel-join-leave.md).

**"Otherwise" after a rule.** I split "the Leave is refused and nothing changes: a post ... would otherwise have been said ..." into two sentences, with the second one starting "Otherwise a post ...". That sentence was a reason. A reader takes "Otherwise" at the start of a sentence as the else-branch of the rule before it ("where neither is higher"). I wrote "Without this refusal, ..." instead.

**One verb twice in one string.** LeaveFailedMorePending said "the posts waiting to be sent have changed. Nothing was changed." The verb is the same, but the meanings are two (the posts' state, and the person's data). Together they read as a contradiction. The new text is "are no longer what you were shown. Nothing was changed."

**Why:** a second-language reader takes a sentence adverb as a logical link to the sentence before it, and reads a repeated word as having the same meaning both times.

**How to apply:** before the cold read, check every "Otherwise" at the start of a sentence that I added or moved. In a user-facing string, check that no verb or noun appears twice with two meanings. Related: [[en-conditions-kept-whole]], [[en-split-and-joined-sentences]], [[en-my-own-fix-collides]].

*References: en-conditions-kept-whole, en-my-own-fix-collides, en-split-and-joined-sentences*

*Anchors: `design/2026-12-03-channel-join-leave.md::Without this refusal`, `design/2026-12-03-channel-join-leave.md::are no longer what you were shown`*

*Observed 2026-12-07 (language-culture)*
