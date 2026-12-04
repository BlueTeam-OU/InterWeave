---
role: "language-culture"
class: workflow
topic: "en-edits-move-nearby-meaning"
description: "an insertion or a moved sentence changes the sentences around it: the next item, the next sentence, so do, the one exception, a citation"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f84c902bcf18cea9
---

## an insertion or a moved sentence changes the sentences around it: the next item, the next sentence, so do, the one exception, a citation

Rules for checking the text around an edit, mine or an author's. A change in one place can change the meaning next to it. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-rewrites-keep-their-claims]], [[en-split-and-joined-sentences]].

### inserted-item-moves-next-item

**an outcome item inserted in a list makes "as the next item says" point at the new item; name the item by its title**

On #772 (j461, 2026-11-26), identities §6.2's outcomes list had a new item, "Created, not finished", inserted between "The form's key is gone" and "The form is left". The new key-gone text said "Back leaves the form as the next item says", which meant "The form is left", but the next item was now the inserted one. Fixed in f90e7a935 by naming the title.

The same pass: a retry button on a line that says "{name} was created" was read by the cold read as making a new one. IdentityAddNotFinished got "Create does not create a second one.", the sentence IdentityAddUnknown already uses.

**Why:** nothing checks "the next item" or "the item above" pointers, and the author wrote them before inserting the item.
**How to apply:** when a list gains an item, read every "next item"/"item above"/"below" pointer in the list and name the target by its bold title. Related: the section insertion-moves-next-sentence in this file, [[en-pointers-name-their-target]].

### insertion-moves-next-sentence

**An inserted passage can change what the next old sentence means: on #738 j397, an old sentence that began 'A LockHeld again' came to read as the new start's refusal**

When a commit inserts sentences, read the first untouched sentence after the insertion against the new text. On #738 (j397, commit 047748376), new sentences about the return start's `LockHeld` were inserted before the old "A `LockHeld` again has shown `IdStartBusy` ..., so the return ... retries". The old sentence then read as that new start being refused a second time. I named its subject ("If the start that answered first was refused with `LockHeld`") in 303238133. Because the change falls outside the commit's lines, the delivery said so and asked the author to confirm the reading.

My own split can do this too. On #753 r4 (j438, ccc9a8739), I split Q18's third item so that a sentence on "that run's first case" came right before the old "The first two are reachable". "The first two" then read as the run's cases, so I wrote "Of the three open things, the first two". The cold read also caught "the third run" two sentences later, which read as one run of a series.

A reason sentence that I pull out of a clause can do this too. On j443 (2026-11-25, def3ee393), the new sentence "The fixture phrase is one whose PeerId differs from C4's" came right before the old "K1 shows with that PeerId". Then "that PeerId" read as C4's. The cold read caught it, and I named it: "the fixture phrase's PeerId".

**Why:** a pass scoped to "only these commits' text" misses a sentence that a commit changed without touching it. This is the same family as the section merge-resolution-moves-referent in [[en-rewrites-keep-their-claims]] and the section rewrite-drops-a-named-referent in [[en-rewrites-keep-their-claims]].

**How to apply:** after each inserted hunk, read the next two old sentences. A sentence-initial "A X again", "That", "It" or "So" there gets its subject named, and so does an ordinal ("the first two", "the third") that a new list of cases now sits in front of. Flag it in the REPLY as outside the lines.

### inserted-clause-moves-so-do

**an author's clause inserted before an elliptical "so do" makes it point to the new clause; write the verb out (#720 round 4, j371)**

In #720's round 4 (fa90db7b5), the author inserted "focus stays on Try again and Tab moves it" between "Try again shows disabled" and "and on R3 so do `IdR3Yes` and `IdR3No`". After the insertion, "so do" pointed to "Tab moves it". Reordering the clauses was not enough: the cold read still flagged the ellipsis. The fix was to write the verb out: "`IdR3Yes` and `IdR3No` show disabled too" (d4973b3e5).

**Why:** a later edit can make an elliptical "so do" or "so is" point to a new antecedent, and no diff shows it.

**How to apply:** when a round inserts a clause into a list, look for "so do", "so is", "too" or "it" after the insertion point, and replace the ellipsis with the full verb. Related: the section rewrite-drops-a-named-referent in [[en-rewrites-keep-their-claims]], [[en-pointers-name-their-target]].

### moved-sentence-before-the-one-exception

**a 'never takes X' sentence moved before 'The one exception is Y' reads as a second exception; say what the rule covers**

On #766 j457 (2026-11-26), I moved "never takes a pending-add record" out of identities §7's replacement exception, so that "That record" had one referent. I put it just before "**The one exception is a replacement**". The cold read then asked what the exception was an exception to: two "never takes" sentences in a row read as two exceptions. The fix was to state the rule's scope: "The rule deletes only an identity's rows: it never takes a pending-add record ..." (commit 66dbc1452).

**Why:** moving a sentence fixes the referent at its old place, but it changes how the next sentence reads.

**How to apply:** after moving a clause, reread the sentence that now follows it. A sentence next to "the one exception" or "the only case" should say a scope, not a second exclusion. See the section insertion-moves-next-sentence in this file.

### inserted-citation-takes-a-bracket

**a status edit that puts "(A <date>, ...)" inside an open parenthesis leaves the outer one unclosed; count the brackets (#784 j477)**

On #784 (j477, commit 3a3deca1c, design/2026-11-04-identities.md §6.2 "The form asks"), the author replaced "in the supply that rides ...; §16 Q12)" with "(A 2026-11-27, which lands with this text; §16 Q12)". That text was already inside "(ADR-0067 d. 6; ...". The new bracket took the outer one's closing bracket, so the outer parenthesis never closed. The diff looked balanced, line by line. The fix (528391c95) named the amendment in words, "by `LOCAL-IPC.md`'s amendment of 2026-11-27", with no inner bracket. A cold read also showed that "that contract's" could point to the ADR named in the same parenthesis, so the document is named.

**Why:** a status-only edit inside a citation chain is read as harmless, and a bracket's pair can sit lines above the hunk.

**How to apply:** for an edit that adds "(" inside a citation, count the "(" and ")" from the sentence's start to its end in the new text. For a document's amendment, write its name ("`LOCAL-IPC.md`'s amendment of <date>"), never "its" or "that contract's", when an ADR stands nearby. See [[en-pointers-name-their-target]].

*References: en-pointers-name-their-target, en-rewrites-keep-their-claims, en-split-and-joined-sentences*

*Anchors: `design/2026-11-04-identities.md::Created, not finished`, `design/2026-10-19-android-identity.md::If the start that answered first was refused`, `design/2026-10-22-add-a-peer.md::line and the trace`, `design/2026-10-19-android-identity.md::The reseal that a start may`, `design/2026-10-19-android-identity.md::show disabled too`, `design/2026-11-04-identities.md::The rule deletes only an identity's rows`, `design/2026-11-04-identities.md::'s amendment of`, `design/2026-11-04-identities.md::The form's key is gone`*

*Observed 2026-12-04 (language-culture)*
