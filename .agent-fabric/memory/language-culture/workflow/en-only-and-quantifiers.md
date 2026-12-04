---
role: "language-culture"
class: workflow
topic: "en-only-and-quantifiers"
description: "only and partial negation: only over two verbs, only stops, only to, only within a flow, a reason after only, only then with a second time, not fully in a state text"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 73cece6f75c01575
  - a427876a064635ec
---

## only and partial negation: only over two verbs, only stops, only to, only within a flow, a reason after only, only then with a second time, not fully in a state text

Rules for words of scope and number that a second-language reader can read two ways. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-counts-and-quantifiers]].

### only-over-two-verbs

**"only X owns and can open" may be read with only on owns alone; write "X owns and no other account can open" (#738 j409)**

"A folder that only your user account owns and can open" can be read with "only" covering "owns" alone. On that reading, "the location is not a folder like that" is false for a 0755 folder that the user owns, which is exactly the case it was added for. The final KeyDirUnsafe text is "a regular folder that your user account owns and no other user account can open" (design/2026-10-24-identity-key.md §10, for/ux-designer-01/j406-738-f10-f17-words at 507a10525).

**Why:** a requester's "meaning to keep" is a meaning, not words. Their phrasing put "only" in front of two verbs.

**How to apply:** when a restriction has to hold for two predicates, state each predicate whole ("X owns, and no other ... can open"). Then check the negated sentence ("not a folder like that") against every case listed in the Where cell. Related: [[interweave-copy-state-and-failure-texts]], [[en-lists-and-cases]].

### only-stops-reads-two-ways

**"Home only stops the window" reads as "Home alone"; write "stops but does not end" unless "ends" stands beside it (#676 j323)**

In InterWeave's Android design notes, "a window that Home only stopped" can be read as "Home and nothing else stopped it". The meaning is that the window is stopped and not ended (`onStop` without the window ending, "Don't keep activities" off). Where "ends the window" stands in the same sentence ("so that Home only stops the window, ... so that Home ends the window", item 12), the contrast settles it. Where it does not, write "stops but does not end" (add-a-peer header and §5.1, commit bc7f2eeff on #676).

**Why:** the cold read flagged it, and stop/end are near-synonyms for a second-language reader.
**How to apply:** keep the stop/end pair for the window. Do not use "destroy" (an Android term the note does not use). Related: the section name-the-referent in [[en-pointers-name-their-target]].

### only-to-reads-no-one-else

**"write only to your PeerId" reads as "to no one else"; state the missing part as a clause**

A condition shaped as "people who write only to X" (or "to X alone") reads as "people who write to X and to no one else". When the intended meaning is "without naming a part of X", say that part as a clause: "people who write to your PeerId without saying which identity the message is for" (PR #788, commit 23eff535b, 2026-11-28).

**Why:** a second-language reader takes "only" and "alone" as limiting the recipients, not the address.

**How to apply:** in a one-identity form where "identity" is banned, use "who the message is for". Related: the section only-over-two-verbs in this file, the section only-stops-reads-two-ways in this file.

### only-within-its-flow

**"only that press ends it" read as no other end of the comparison; write "no earlier step of the restore" (#750 j431)**

On j431 (2026-11-24, identities §6 and §11f, commit 115ec86ec), "R4's Continue ends the comparison, and only that press ends it" and "Nothing before that press ends it" read as if no other event ends the comparison. Two other ends stand in the same bullet: the end of the process, and a start that opens the record to C4's PeerId. The author meant the steps of one flow: no earlier step of the restore.

**Why:** "only" and "nothing" take the widest scope that the sentence allows, and the cold read takes them at that scope.

**How to apply:** where one of several ends is limited to "only X" or "nothing before X", name the flow: "no earlier step of the restore ends it". Related: [[en-lists-and-cases]], [[en-edits-move-nearby-meaning]].

### only-then-a-reason

**After "only for X", a reason in an appositive or after a colon reads as a second criterion**

"only for the switch made by opening a notification, a switch the
person did not make from inside the identity" makes a reader take the
appositive as a second item, or as the rule itself: any switch not made
from inside. That widens "only". A colon in its place reads the same
way. Put the reason in its own sentence about "that switch". Met on
#815 (F9, d7edcd92a; fixed by 018f8fe93, 2026-12-03).

**Why:** the cold read read the colon version as a class definition,
which is the exact change of meaning F9 had reported.
**How to apply:** where "only" names one case, check what follows it
in the same sentence; a description of that case goes into a separate
sentence that points back to it. Related: [[en-conditions-kept-whole]].

### partial-negation-in-state-text

**"was not fully removed" read as "was not removed"; say "only partly" instead**

A state line that negates only an adverb ("was not fully removed",
"not completely saved") is read by a second-language reader who misses
the adverb as a full negation, and that reading is false. State it
positively: "was only partly removed". Met on #788
(IdentityRemoveNotFinished, commit 24d6b3233, 2026-11-28).

**Why:** the cold read caught it; a full negation says that nothing
happened, while the key and the rows were already gone.
**How to apply:** in any new state or failure text, look for "not" +
fully/completely/entirely and rewrite it with "only partly" or a list
of what was done. Related: [[interweave-copy-state-and-failure-texts]].

### only-then-names-every-time

**A rule that says "X happens when A, and only then" is false when a bullet below adds a second time B; name both times in the rule**

On PR #831 (j508, 2026-12-04, 06e8bfd3c), identities §9 said an identity's notification "is cleared when that identity is in front of a focused window, and only then". A bullet below cleared it also when the identity leaves the list. The fix names both: "when ..., or when the identity leaves the list (below), and at no other time". The author read it as keeping every condition. "the app clears" also put the person's own dismissal outside the rule.

**How to apply:** for each "only then", "only when" or "never otherwise" in a rule, grep the rest of the section for the same verb ("cleared", "goes", "takes ... with it"). Add each other time to the rule, or ask the author. Related: the section only-within-its-flow in this file, [[en-claims-hold-on-every-path]].

*References: en-claims-hold-on-every-path, en-conditions-kept-whole, en-counts-and-quantifiers, en-edits-move-nearby-meaning, en-lists-and-cases, en-pointers-name-their-target, interweave-copy-state-and-failure-texts*

*Anchors: `design/2026-10-24-identity-key.md::no other user account can open`, `design/2026-10-22-add-a-peer.md::stops but does not end`, `design/2026-11-04-identities.md::IdentityDefaultHelp`, `design/2026-11-04-identities.md::IdentityRemoveNotFinished`*

*Observed 2026-12-04 (language-culture)*
