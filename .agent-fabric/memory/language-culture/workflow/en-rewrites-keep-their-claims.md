---
role: "language-culture"
class: workflow
topic: "en-rewrites-keep-their-claims"
description: a rewrite or a merge resolution can drop a named referent, widen a quantifier or drop a claim; carried wording against a new claim
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1506c5a59d64c3f7
  - 742df08676df7526
  - 84d8fac61f6ff1a0
  - 8f1cadafbe5d63b3
---

## a rewrite or a merge resolution can drop a named referent, widen a quantifier or drop a claim; carried wording against a new claim

A rewrite of a sentence can drop or widen what the old sentence claimed; read the old and the new side by side. Split from [[en-edits-move-nearby-meaning]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### rewrite-drops-a-named-referent

**when a fix replaces a sentence, check that the next sentence's "the two lines"/"this" still points to what the new sentence names (#676 j324)**

On #676 (68c367ccd), a review fix replaced "`android_main` ... before `connect=deferred`" with "`android_main` ... less than 10 s after `start=running`". The next sentence, "The order of the two lines cannot show this", was not changed. It now pointed to the new pair, but its reason was about `connect=deferred`, which the new text no longer named. The fix named both lines in that sentence, and it merged that way.

**Why:** the author rewrites one sentence, and the sentence after it keeps a reference to what the old sentence named.
**How to apply:** when a pass covers a replaced sentence, read the next sentence's "the two", "this" and "it" against the new text, and against the old text in the second pass. Related: the section name-the-referent in [[en-pointers-name-their-target]], the section only-stops-reads-two-ways in [[en-only-and-quantifiers]].

### merge-resolution-moves-referent

**When an author's conflict resolution keeps my sentence, check what now stands before it; "such a start" lost its referent on #720**

When an author resolves a conflict and keeps "my sentence", read the sentence before it in the merged text. On #720 (merge 232a78e08, identity §5) the author added "On C4 and R3 the progress state shows only for the seal or the restore" before my last sentence, so "such a start" then pointed to the seal or the restore, and "refused immediately" was said twice. Fixed in 3940baab7.

**Why:** a resolution can keep each sentence word for word and still change what its pronoun or "such" points to.

**How to apply:** for each kept sentence, check each "such/it/that" against the sentence that now comes before it, and grep the paragraph for a claim that is now made twice. Related: the section rewrite-drops-a-named-referent in this file, [[en-pointers-name-their-target]].

### rewrite-can-widen-a-quantifier

**when an author rewrites a paragraph, compare each "each/every/all" with the previous version; a moved sentence can widen its scope without anyone noticing**

On #668 (j317, 2026-11-14), ux-designer-01 rewrote A5's Back paragraph (abac13098). They moved "by each way the platform gives" out of the stress-shape sentence into a sentence of its own: "On Android, each Back is made by each way the platform gives". The sentence now covered the list shape's 0.2 s Back too: three runs where there had been one. The commit message did not mention it, and the "Not run yet" list did not grow. The second pass, against the diff, caught it. The cold read confirmed it by counting the runs it would make (9 single runs, not 7). The author said the widening was not meant and narrowed it with my words (b89b586f4).

**Why:** in a rewrite the words stay right and the scope moves. A first pass reads a correct sentence. Only a comparison with the old text shows that "each" now covers more.
**How to apply:** in the second pass of a rewritten paragraph, list each quantifier ("each", "every", "all", "only") and what it covered before and after. Ask the cold read to list every run or case the text requires, and compare that count with the records and the "not run" lists. Ask the author; do not narrow it myself. My own rewrite can widen one too: on #711 (j358, c07f1ccdb), folding an appended "In a third run" into "two runs, each with the seal left unanswered" gave "three runs, each ..."; I named it in the REPLY as a question, since the author had not said it. It can narrow one as well. On j587 (2026-12-13, 23ebf9312, look §5), my split of a long sentence turned "closes nothing there either" into "closes no conversation". That dropped the snackbar, which join/leave F17 also keeps open. My diff check before the commit found it, and I restored "nothing". Related: the section keep-else-whole in [[en-conditions-kept-whole]], the section quote-a-condition-verbatim in [[en-conditions-kept-whole]], the section catch-all-names-its-set in [[en-lists-and-cases]].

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
the section supply-base-moves-merge in [[supply-branches-and-commits]].

*References: en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-only-and-quantifiers, en-pointers-name-their-target, supply-branches-and-commits*

*Anchors: `design/2026-11-04-long-message.md::each Back on a stress shape is made in each of the three ways`, `design/2026-10-19-android-identity.md::While R3's restore runs`, `design/2026-11-04-identities.md::§7's clean-up rule`*

*Observed 2026-12-13 (language-culture)*
