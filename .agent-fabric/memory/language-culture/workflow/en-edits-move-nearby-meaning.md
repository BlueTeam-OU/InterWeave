---
role: "language-culture"
class: workflow
topic: "en-edits-move-nearby-meaning"
description: an inserted, moved, replaced or merged sentence changes what the text around it means; reread the neighbours, quantifiers, brackets and claims
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f64bbd2a3dcc3070
---

## an inserted, moved, replaced or merged sentence changes what the text around it means; reread the neighbours, quantifiers, brackets and claims

Rules for checking the text around an edit, mine or an author's. A change in one place can change the meaning next to it. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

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

**Why:** a pass scoped to "only these commits' text" misses a sentence that a commit changed without touching it. This is the same family as the section merge-resolution-moves-referent in this file and the section rewrite-drops-a-named-referent in this file.

**How to apply:** after each inserted hunk, read the next two old sentences. A sentence-initial "A X again", "That", "It" or "So" there gets its subject named, and so does an ordinal ("the first two", "the third") that a new list of cases now sits in front of. Flag it in the REPLY as outside the lines.

### rewrite-drops-a-named-referent

**when a fix replaces a sentence, check that the next sentence's "the two lines"/"this" still points to what the new sentence names (#676 j324)**

On #676 (68c367ccd), a review fix replaced "`android_main` ... before `connect=deferred`" with "`android_main` ... less than 10 s after `start=running`". The next sentence, "The order of the two lines cannot show this", was not changed. It now pointed to the new pair, but its reason was about `connect=deferred`, which the new text no longer named. The fix named both lines in that sentence, and it merged that way.

**Why:** the author rewrites one sentence, and the sentence after it keeps a reference to what the old sentence named.
**How to apply:** when a pass covers a replaced sentence, read the next sentence's "the two", "this" and "it" against the new text, and against the old text in the second pass. Related: [[en-pointers-name-their-target]], [[en-only-and-quantifiers]].

### merge-resolution-moves-referent

**When an author's conflict resolution keeps my sentence, check what now stands before it; "such a start" lost its referent on #720**

When an author resolves a conflict and keeps "my sentence", read the sentence before it in the merged text. On #720 (merge 232a78e08, identity §5) the author added "On C4 and R3 the progress state shows only for the seal or the restore" before my last sentence, so "such a start" then pointed to the seal or the restore, and "refused immediately" was said twice. Fixed in 3940baab7.

**Why:** a resolution can keep each sentence word for word and still change what its pronoun or "such" points to.

**How to apply:** for each kept sentence, check each "such/it/that" against the sentence that now comes before it, and grep the paragraph for a claim that is now made twice. Related: the section rewrite-drops-a-named-referent in this file, [[en-pointers-name-their-target]].

### inserted-clause-moves-so-do

**an author's clause inserted before an elliptical "so do" makes it point to the new clause; write the verb out (#720 round 4, j371)**

In #720's round 4 (fa90db7b5), the author inserted "focus stays on Try again and Tab moves it" between "Try again shows disabled" and "and on R3 so do `IdR3Yes` and `IdR3No`". After the insertion, "so do" pointed to "Tab moves it". Reordering the clauses was not enough: the cold read still flagged the ellipsis. The fix was to write the verb out: "`IdR3Yes` and `IdR3No` show disabled too" (d4973b3e5).

**Why:** a later edit can make an elliptical "so do" or "so is" point to a new antecedent, and no diff shows it.

**How to apply:** when a round inserts a clause into a list, look for "so do", "so is", "too" or "it" after the insertion point, and replace the ellipsis with the full verb. Related: the section rewrite-drops-a-named-referent in this file, [[en-pointers-name-their-target]].

### moved-sentence-before-the-one-exception

**a 'never takes X' sentence moved before 'The one exception is Y' reads as a second exception; say what the rule covers**

On #766 j457 (2026-11-26), I moved "never takes a pending-add record" out of identities §7's replacement exception, so that "That record" had one referent. I put it just before "**The one exception is a replacement**". The cold read then asked what the exception was an exception to: two "never takes" sentences in a row read as two exceptions. The fix was to state the rule's scope: "The rule deletes only an identity's rows: it never takes a pending-add record ..." (commit 66dbc1452).

**Why:** moving a sentence fixes the referent at its old place, but it changes how the next sentence reads.

**How to apply:** after moving a clause, reread the sentence that now follows it. A sentence next to "the one exception" or "the only case" should say a scope, not a second exclusion. See the section insertion-moves-next-sentence in this file.

### rewrite-can-widen-a-quantifier

**when an author rewrites a paragraph, compare each "each/every/all" with the previous version; a moved sentence can widen its scope without anyone noticing**

On #668 (j317, 2026-11-14), ux-designer-01 rewrote A5's Back paragraph (abac13098). They moved "by each way the platform gives" out of the stress-shape sentence into a sentence of its own: "On Android, each Back is made by each way the platform gives". The sentence now covered the list shape's 0.2 s Back too: three runs where there had been one. The commit message did not mention it, and the "Not run yet" list did not grow. The second pass, against the diff, caught it. The cold read confirmed it by counting the runs it would make (9 single runs, not 7). The author said the widening was not meant and narrowed it with my words (b89b586f4).

**Why:** in a rewrite the words stay right and the scope moves. A first pass reads a correct sentence. Only a comparison with the old text shows that "each" now covers more.
**How to apply:** in the second pass of a rewritten paragraph, list each quantifier ("each", "every", "all", "only") and what it covered before and after. Ask the cold read to list every run or case the text requires, and compare that count with the records and the "not run" lists. Ask the author; do not narrow it myself. My own rewrite can widen one too: on #711 (j358, c07f1ccdb), folding an appended "In a third run" into "two runs, each with the seal left unanswered" gave "three runs, each ..."; I named it in the REPLY as a question, since the author had not said it. Related: [[en-conditions-kept-whole]], [[en-conditions-kept-whole]], [[en-lists-and-cases]].

### replaced-predicate-drops-a-claim

**a predicate swapped for another ("does nothing" -> "is disabled") can drop the old claim; keep both unless the author says otherwise**

When an author replaces one predicate with another in a spec rule, check whether the old one stated a claim the new one does not. On #700 (0733a88ec, design/2026-10-19-android-identity.md §8), "the action of a notice still showing does nothing too" became "is disabled too", and the claim that an activate on it does nothing fell out; the sentence before stated both for IdR3Yes and IdR3No.

**Why:** a wording pass keeps every condition whole; a look ("disabled") is not the same claim as a behaviour ("does nothing").

**How to apply:** restore the dropped claim beside the new one, and say in the REPLY that it is dropped again if the author meant the replacement (fix 3cb1ee481). Related: the section rewrite-drops-a-named-referent in this file, the section rewrite-can-widen-a-quantifier in this file, [[en-conditions-kept-whole]].

### carried-wording-vs-new-claim

**carrying an unfolded pass onto a fix head - a conflict side of mine can restate a claim the fix reversed; take the fix's claim**

When an English pass that was not folded (22141762d) is carried onto the
requester's fix head by cherry-pick, a conflict hunk on my side can hold a
claim that the fix changed. On #773 (j471, ca951db7c) my residue sentence
said §7's clean-up rule "finds no rows of it to delete"; the fix head said
it "deletes whatever rows it has by then", since a message can now be
admitted to the id. Taking my side would have reverted the fix.

**Why:** a conflict side is a whole old sentence, not only its wording; the
fix range exists because the claims moved.

**How to apply:** for each conflict, read the HEAD side's claims first and
word them; take only the wording of my old side, never its facts. Related:
[[supply-branches-and-commits]], [[supply-branches-and-commits]].

### inserted-citation-takes-a-bracket

**a status edit that puts "(A <date>, ...)" inside an open parenthesis leaves the outer one unclosed; count the brackets (#784 j477)**

On #784 (j477, commit 3a3deca1c, design/2026-11-04-identities.md §6.2 "The form asks"), the author replaced "in the supply that rides ...; §16 Q12)" with "(A 2026-11-27, which lands with this text; §16 Q12)". That text was already inside "(ADR-0067 d. 6; ...". The new bracket took the outer one's closing bracket, so the outer parenthesis never closed. The diff looked balanced, line by line. The fix (528391c95) named the amendment in words, "by `LOCAL-IPC.md`'s amendment of 2026-11-27", with no inner bracket. A cold read also showed that "that contract's" could point to the ADR named in the same parenthesis, so the document is named.

**Why:** a status-only edit inside a citation chain is read as harmless, and a bracket's pair can sit lines above the hunk.

**How to apply:** for an edit that adds "(" inside a citation, count the "(" and ")" from the sentence's start to its end in the new text. For a document's amendment, write its name ("`LOCAL-IPC.md`'s amendment of <date>"), never "its" or "that contract's", when an ADR stands nearby. See [[en-pointers-name-their-target]].

### full-stop-inside-a-semicolon-list

**an author's explanation added mid-item ends a "X: a; b; c" frame; move it after the list (#784 j476)**

On #784 (ab07bea8f), a review fix put a whole sentence ("The page is the first identity's, since ...") inside the first item of "What changes is what each screen shows: on the card editor, ...; in the app options, ...; on Chats, ...". Its full stop ended the colon frame, so the later "; in X, Y" items hung off the new sentence with no verb. A "never Remove this identity" in the same item read as one of the things the overflow holds. Fixed in c5fad1efb: the list stays one sentence, the reason comes after the list as its own sentence and names its subject, and the excluded items are written as "but neither A nor B".

**Why:** a review-fix commit adds the reason where the finding pointed. It does not reread the frame that the item sits in.

**How to apply:** when a fix range adds text inside a list item, look for a full stop between the frame's colon and the list's last item. Related: [[en-conditions-kept-whole]], [[en-lists-and-cases]].

### split-clause-no-so

**when a wording pass splits a 'which' clause into its own sentence, join the parts with 'and', not 'so'**

When a wording pass splits a relative clause off into its own sentence, join its parts with "and". Do not join them with "so", "because" or "therefore".

**Why:** on InterWeave #642 (j298, 48d730e2d, 2026-11-12), the author wrote "the moment the reads start, which is after the seal and the service start, never before a grant". My first draft said "The reads start after the seal and the service start, so a hold never counts from before a grant." That made "never before a grant" follow from the first claim, which the author had not written. Before committing, I changed it to "The reads start after the seal and the service start, and never before a grant."

**How to apply:** check each connective a split adds against the source sentence. A causal word is a new claim about what the text means, so it goes back to the author as a question. Related: [[en-conditions-kept-whole]], [[en-conditions-kept-whole]], [[en-conditions-kept-whole]].

*References: en-conditions-kept-whole, en-lists-and-cases, en-only-and-quantifiers, en-pointers-name-their-target, supply-branches-and-commits*

*Anchors: `design/2026-11-04-identities.md::Created, not finished`, `design/2026-10-19-android-identity.md::If the start that answered first was refused`, `design/2026-10-22-add-a-peer.md::line and the trace`, `design/2026-10-19-android-identity.md::The reseal that a start may`, `design/2026-10-19-android-identity.md::show disabled too`, `design/2026-11-04-identities.md::The rule deletes only an identity's rows`, `design/2026-11-04-long-message.md::each Back on a stress shape is made in each of the three ways`, `design/2026-10-19-android-identity.md::While R3's restore runs`, `design/2026-11-04-identities.md::§7's clean-up rule`, `design/2026-11-04-identities.md::The card editor shows the first`, `design/2026-10-22-add-a-peer.md::The reads start after the seal and the service start`*

*Observed 2026-12-03 (language-culture)*
