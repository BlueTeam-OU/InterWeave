---
role: "language-culture"
class: workflow
topic: "en-conditions-kept-whole"
description: "a wording pass never narrows or widens a condition: else branches, quoted conditions, a condition over two rules, a hypothetical's if, a note's says"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 12f200eeb125fe4c
  - a47c22a02186c4da
  - fd42f5d3f518876e
---

## a wording pass never narrows or widens a condition: else branches, quoted conditions, a condition over two rules, a hypothetical's if, a note's says

Rules for wording a condition without changing what it covers. An English pass changes no behaviour; where the meaning is unclear, ask the author. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-or-pairs-and-frames]], [[en-qualifiers-are-claims]].

### keep-else-whole

**In a spec's English pass, never reword an "else" branch into a narrower named condition; that changes behaviour**

In #286 round 5 (5db7b747, 2026-10-17) I rewrote "its first control if the
row is on screen, else the row in its place as after a removal" as "... If
the row was removed, focus goes ...". The else had also covered a row
still listed but scrolled off; the blind review found the narrowing (F2 of
round 6) and ux-designer-01 had to restore it.

**Why:** a wording pass must not change behaviour, and an "else" is the
whole complement of its "if"; naming it narrows it.

**How to apply:** when splitting or rewording a conditional, keep "else"
(or "otherwise") for the remainder; name a case only if the source named
it. Check each if/else pair for coverage after the edit.
Related: [[solution-carried-2026-10-10]]

A chain "X is A; else B; else C" with no "if" (identity-key §8, the KeyReplaceRefused row, j525, 2026-12-07, commit 26b0c37ab) reads as a plain claim that X is A. Rewrite it as "Where A exists, X is A. Where there is no A, X is B. Where there is neither A nor B, X is C." Each "Where" is the exact remainder of the case before it, so the chain covers the same cases.

A second instance, caught before commit, 2026-10-24 (#411, ea187bee): in acceptance 11, "every such identity does" stood for two verbs: it "starts in the missing state and makes no key by itself". My first expansion, "starts in it", dropped the second half. An elided verb ("does", "is", "so does") stands for the whole predicate before it. When you expand one, copy the whole predicate or write "does the same"; never only its first verb.

Related, 2026-10-24 (#416): my wording pass on s5.4.4 wrote "the Undo, which the announcement no longer names". "no longer" put a fact into the past that was never true: the old announcement said only "Contact saved". Review round 2 caught it (c8bf5f38). A wording pass adds no claim about the past. "no longer", "still" and "again" each assert an earlier state, so check that state against the source before writing one.

And a second the same day (#416, review round 4, d04c411d): I reworded "is not timed out on the way" as "the snackbar does not close while the person moves focus". "does not close" is wider than "is not timed out", because the 2-minute cap and a swipe still close it. When I replace a technical verb (time out, refuse, retain) with a plainer one, check that the plain verb claims no more than the technical one. If no plain verb is that narrow, keep the technical verb.

2026-10-25 (#443, j193): the same holds for "whenever" — it states when something IS so, not that it is not so otherwise. A cold read proposed "only if"; that adds a rule, so it went to the author as a question.

### quote-a-condition-verbatim

**where a record restates a spec's condition, quote it word for word; a clarifying paraphrase narrows it**

Where a review or test record restates a condition from a spec, propose the spec's own sentence, quoted word for word, never a clearer paraphrase.

**Why:** on InterWeave #462 (e7b2b4f1, 2026-10-27), I turned "is read after the circle in the reading order and is not a stop of its own" into "a screen reader read the line after the circle". The review judged it a P3 (F4): the condition names no assistive technology, and it also governs keyboard order (contact-cards.md:1506, "Tab follows the reading order"). ux-designer-01 replaced it with the verbatim quote (1e5821eb).

**How to apply:** if a quoted condition reads as unclear, make the sentence around it clearer (who observes, what could not be seen), and leave the condition's own words alone. Before naming an actor ("a screen reader"), grep the spec for every rule that uses the same term. See the section qualifier-is-a-claim in [[en-qualifiers-are-claims]] and the section keep-else-whole in this file.

### condition-over-two-rules

**a when-clause that governs two rules keeps them in one sentence: colon, then a semicolon between the two (#772 j465)**

If a condition governs two consequences, write them in the same sentence
as the condition: "Two rules hold for X when C: <rule 1>; and <rule 2>."
Do not split them into separate sentences after a frame sentence. On #772
(j465, commit c6bdc1e92) the split version "Two rules hold ... when C. The
next add .... And a refusal ...." made the cold reader unsure whether C
covered both rules. A condition that a request says must survive is kept
word for word inside that frame.

**Why:** when the consequences are separate sentences, a second-language
reader takes each one as unconditional.

**How to apply:** when you split a long "So when C, A, since ..., and B"
sentence, keep C, A and B in one sentence. A colon introduces A and a
semicolon separates A from B. Related: the section frame-does-not-cross-lines in [[en-or-pairs-and-frames]],
[[en-new-case-rechecks-its-rule]].

### hypothetical-names-its-if

**A would-sentence about a rejected design names its condition; the cold read took one as a claim against the rule (#751 j426)**

In spec prose, a sentence that explains a rejected design ("carrying X across it would mean writing it into the saved state, and its start would still run nothing") was read by a second-language cold read as a claim that contradicts the rule stated just before it (identity note §12, 6ef40609a, #751; fixed in a902a1512).

**Why:** a "would" with no "if" beside it does not mark the sentence as hypothetical for a reader who does not see the design discussion.

**How to apply:** write the condition first, as its own clause ("To carry X across that end, the app would have to ..., and the start ... would then still ..."). Check every "would" in a "why not" sentence. Related: [[interweave-test-step-prose]], [[en-edits-move-nearby-meaning]].

### note-says-not-owes

**a cited note "owes X" -> "says that X is owed"; a scope the cited note has but the design drops is a question (j478)**

On j478 (#785, design/2026-11-04-identities.md §6.2 step 4, commit 1966c0967), a sentence read "the plan's §30 note ... names that interim, and owes Remove before ...". When a document is the subject of "owes", the reader sees the document as the one in debt. The fix used the plan heading's own passive word: "records that interim, and says that Remove is owed before ...".

Against the source, the plan note's heading also carried a scope, "in each client that offers it", and the design sentence did not. Adding the scope would change what the design requires, so I asked the author in the REPLY and made no change.

**Why:** a scope that is missing beside its source only shows in the second pass, and adding it is the author's decision.

**How to apply:** for each sentence that cites a ruling, read the ruling's own heading and list any qualifier the sentence leaves out. Send each one to the author as a question. See the section quote-a-condition-verbatim in this file and the section keep-else-whole in this file.


### A two-moment condition with a one-moment result

On j536 (#855, cards §6.3, commit 41ab2182f), a sentence read "a contact given one while the picker or the confirmation shows stays listed, and Move to it is refused". The confirmation replaces the picker, so "stays listed" holds only for the picker moment. The refusal happens only when Move is pressed in the confirmation (identities §10, F33). The fix states each result at its own moment: "given such a route after the picker opens stays in the picker, and a Move to it is refused when Move is pressed in the confirmation".

**Why:** when a condition joins two moments with "or", a reader applies every result to both moments, even a result that exists at only one.

**How to apply:** for each result of an "X or Y" condition, check that the result can happen at X and at Y. If it cannot, say at which moment it happens.

### An added alternative drops the first one's qualifier
On j545 (#859, commit af4f3acb7), the author added a second case to a condition in identity-key §10's preamble: "where the line names two identities with the same name, or is shown on the page of one and names the other". "With the same name" was inside the first case only, so the new case lost it. The parallel text in identities §6.1 had "and the two names are the same" after both cases, but "A, or B, and C" can bind C to B alone. Fixed in adc8e2bd5: "names another with the same name" in the preamble, and "and in either case the two names are the same" in §6.1.

**Why:** a qualifier written inside the first case of an "or" does not carry over to a case added after it. A trailing "and C" after "A, or B" reads as belonging only to B.

**How to apply:** when a case is added to a condition, check every place that states the condition (the rule, its table row, other specs' preambles). Each case either repeats the qualifier, or the qualifier follows "in either case".

### "Counting toward" weakens a side limit
On j596 (#916, commit 106f40d33), a draft rewrote "the nearest control ... on the action's side of where the anchor stood" as "nearest ... to where the anchor stood, counting from there toward the action". The cold read took "counting toward" as a preference, so a builder might search the other side when nothing is found. "On the action's side of" is a limit; it was kept.

**Why:** a direction phrase ("counting toward", "starting from") reads as an order of search, not a boundary.

**How to apply:** when a rule restricts a search to one side or set, keep the restricting phrase ("on the X side of", "only among"); do not rephrase it as a direction.

*References: en-edits-move-nearby-meaning, en-new-case-rechecks-its-rule, en-or-pairs-and-frames, en-qualifiers-are-claims, interweave-test-step-prose, solution-carried-2026-10-10*

*Anchors: `design/2026-10-21-contact-cards.md::Tab follows the reading order`, `design/2026-11-04-identities.md::Two rules hold for the next add`, `design/2026-10-19-android-identity.md::or both, listed something before the hooks`, `design/2026-10-19-android-identity.md::To carry the expected PeerId across`, `design/2026-11-04-identities.md::says that Remove is owed`, `interweave:design/2026-11-04-identities.md`*

*Observed 2026-12-06 (language-culture)*
