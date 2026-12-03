---
role: "language-culture"
class: workflow
topic: "en-only-and-quantifiers"
description: "\"only\", \"another\", \"every\", \"each\", \"twice\", \"at most\", \"not fully\": where each reads two ways, and the wording that reads one"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6991eed330e0dcf2
---

## "only", "another", "every", "each", "twice", "at most", "not fully": where each reads two ways, and the wording that reads one

Rules for words of scope and number that a second-language reader can read two ways. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### only-over-two-verbs

**"only X owns and can open" may be read with only on owns alone; write "X owns and no other account can open" (#738 j409)**

"A folder that only your user account owns and can open" can be read with "only" covering "owns" alone. On that reading, "the location is not a folder like that" is false for a 0755 folder that the user owns, which is exactly the case it was added for. The final KeyDirUnsafe text is "a regular folder that your user account owns and no other user account can open" (design/2026-10-24-identity-key.md §10, for/ux-designer-01/j406-738-f10-f17-words at 507a10525).

**Why:** a requester's "meaning to keep" is a meaning, not words. Their phrasing put "only" in front of two verbs.

**How to apply:** when a restriction has to hold for two predicates, state each predicate whole ("X owns, and no other ... can open"). Then check the negated sentence ("not a folder like that") against every case listed in the Where cell. Related: [[interweave-copy-state-and-failure-texts]], [[en-lists-and-cases]].

### only-stops-reads-two-ways

**"Home only stops the window" reads as "Home alone"; write "stops but does not end" unless "ends" stands beside it (#676 j323)**

In InterWeave's Android design notes, "a window that Home only stopped" can be read as "Home and nothing else stopped it". The meaning is that the window is stopped and not ended (`onStop` without the window ending, "Don't keep activities" off). Where "ends the window" stands in the same sentence ("so that Home only stops the window, ... so that Home ends the window", item 12), the contrast settles it. Where it does not, write "stops but does not end" (add-a-peer header and §5.1, commit bc7f2eeff on #676).

**Why:** the cold read flagged it, and stop/end are near-synonyms for a second-language reader.
**How to apply:** keep the stop/end pair for the window. Do not use "destroy" (an Android term the note does not use). Related: [[en-pointers-name-their-target]].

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

### another-reads-as-one-more

**"another PeerId" reads as "one more" (two on one phone); write "a different" where only one can exist (j384)**

In the Android identity copy, "This phone already has another saved PeerId" can be read as "one more PeerId", so the phone would hold two. In this product, one PeerId on one phone is the rule, so that reading is the dangerous one. The cold read caught it, and j384 delivered "a different saved PeerId" for IdRestoreOther (REPLY 01a20282-3200 to rust-ui-dev-01, 2026-11-22, against main 821f16603).

**Why:** "another" means both "a different one" and "one more". A second-language reader can take either.

**How to apply:** where only one of a thing can exist, write "a different", never "another". The same holds when a text is spoken next to texts that are split by count. On j448 (REPLY 01a211a6, 2026-11-25), IdentityOthersNotSent "in another identity" followed the unread keys, which say "your other identity" or "your other identities". With two identities held, "another" can be heard as a third. I asked rust-ui-dev-02 to split it the same way: "in your other identity" and "in one of your other identities". Related: [[cold-read]], [[interweave-copy-state-and-failure-texts]].

Also from j384: on main, IdCreatedTitle, IdRestoredTitle, IdStorageFailed, IdOtherIdentity and IdVoidPaper still hold the text from before design b3ba56253 (2026-10-23), which says "identity" only for the person's identities and "PeerId" for the node. I reported it to rust-ui-dev-01 as a fact, not as a job.

### over-every-reads-as-each

**"a count over every identity" can read as per identity; write "over all identities together" (#728 c94aa227c, j385)**

When a text has two counts, one combined and one per item, "counted over every identity" can read as "counted for each identity", which is the opposite rule. Write "over all identities together" for the combined count and "for each identity" for the other one. In person-facing text, "in your conversations and contacts" claims that both places hold something. "in your conversations and contacts together" names the scope of the count and makes no such claim (NotSentEndpointLimit release words, commit 3afd82972).

**Why:** the start-window note's c94aa227c had both counts, before and after the Stage 22 release, side by side in §3 and 11b. Acceptance 11b also has a case in which all 64 routes are under contacts and there are no conversations.

**How to apply:** grep "over every", "over all" and "each" in any text that sets a combined count beside a per-item count. Test a "your X and Y" phrase against the case where X is empty. Related: [[interweave-copy-state-and-failure-texts]], [[en-lists-and-cases]].

### each-made-at-two-versions

**"each run made below X and at Y" reads as one run at two settings; write "and again at Y" (#711 j360)**

A test-run sentence "runs, each made below Android 13 and at 13 or later" reads as one run made at two platform versions at once. Write "each made below Android 13 and again at 13 or later", the wording the acceptance item itself used. Fixed in b75509ec9 on #711 (j360); the cold read then took it as three runs, each made twice.

**Why:** "each ... X and Y" gives one subject two values that cannot both hold at the same time; "again" makes it two runs.
**How to apply:** when a sentence repeats a run, test or step under two settings, put "again" (or "once ... and once ...") before the second setting. Related: the section twice-reads-as-presses in this file, [[interweave-test-step-prose]].

### twice-reads-as-presses

**in a keyboard test step, "twice" reads as two key presses; write "in two runs"; also, C4 notice cases under IdAlreadyCreated (#705 j348)**

On #705 (j348, 2026-11-17, commit 4faccf3e6), my own wording "for C4, from its title, twice: by a test hook ..." in acceptance 15's Tab bullet was read by the cold read as two Tab presses, not as two runs. It now reads "in two runs:".

**Why:** in a bullet about Tab, Enter and Space, a bare count is read as a count of key presses.

**How to apply:** in a test step about keys, count runs with "in two runs" or "in a second run", never with a bare "twice". Before writing the Supplier-Review trailer, count the edits taken apart from the questions raised. On j348 the trailer said "6 of 25", the edits were 5, and the reply had to say why. Related: [[interweave-test-step-prose]], [[interweave-test-step-prose]].

### at-most-plus-uncounted-time

**A bound that excludes some time is written "at most N from X, plus any time Y"; never "at most N ... and longer", nor "up to N" afterwards (#720 j366)**

On #720 (identity note §8), "the hold lasts until the next screen opens, which is at most the 10 s bound from the press, and longer while a system prompt is up" read as a contradiction. It became "That is at most the 10 s bound from the press, plus any time a system prompt is up". My own first follow-up, "A hold of up to 10 s is long enough", contradicted the "plus" again, and the cold read caught it. It became "Such a hold is long enough" (commit 44d66f8a7).

**Why:** a second-language reader takes "at most" or "up to" as a hard ceiling. A bound that does not count some time has no ceiling, so any later number stated alone is false.

**How to apply:** write the excluded time as "plus any time ..." in the same sentence as the bound. After it, refer back to the length as "such a hold" or "that time", never with a bare number. Related: [[en-phrases-read-two-ways]], [[en-edits-move-nearby-meaning]].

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

*References: cold-read, en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-phrases-read-two-ways, en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-test-step-prose*

*Anchors: `design/2026-10-24-identity-key.md::no other user account can open`, `design/2026-10-22-add-a-peer.md::stops but does not end`, `design/2026-11-04-identities.md::IdentityDefaultHelp`, `crates/human/ui-model/src/labels.rs::IdRestoreOther`, `design/2026-10-27-start-window.md::over all local identities together`, `design/2026-10-19-android-identity.md::and again at 13 or later`, `design/2026-10-19-android-identity.md::for C4, from its title, in two runs`, `design/2026-10-19-android-identity.md::Such a hold is long enough`, `design/2026-11-04-identities.md::IdentityRemoveNotFinished`*

*Observed 2026-12-02 (language-culture)*
