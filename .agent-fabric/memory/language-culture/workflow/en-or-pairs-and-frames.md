---
role: "language-culture"
class: workflow
topic: "en-or-pairs-and-frames"
description: "or-pairs and colon frames: say or both, one moment per or, a trailing clause over a pair, a frame ends at its full stop and its line"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3c836098657f66b7
  - 8225c1aaa59d58d9
  - b4c483bb8cef1e71
  - e10138c585ecc340
---

## or-pairs and colon frames: say or both, one moment per or, a trailing clause over a pair, a frame ends at its full stop and its line

Or-pairs and colon frames in my English: a second-language reader takes or as one of two, and a frame as reaching past its full stop. Split from [[en-conditions-kept-whole]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### colon-frame-ends-at-full-stop

**"X is the one that step 2 gives: case A. Otherwise B." puts B outside the frame; make the source the subject of its own sentence (#772 j467)**

On #772 (j467, 2026-11-26) the author wrote "Its alias is the one that step 2 gives: once ..., the alias of the first such add. Otherwise it is made from what the Name field says ...". The full stop ended the colon's frame, so the "Otherwise" case read as a second source of the alias. The acceptance step said that step 2 was the only source. Delivered in 77c92934f as "Step 2 gives the alias of that add. Once ..., it is ...; otherwise it is made from ...".

**Why:** a reader closes a colon's frame at the next full stop. A case after that stop is read as an independent rule.

**How to apply:** when every case of a list must come from one source, make the source the subject of its own sentence. Then put all the cases in the next sentence, joined with ";". Check "at that time" in the moved text too: beside "once X has happened", it can name that moment. Related: the section frame-does-not-cross-lines in this file, [[en-new-case-rechecks-its-rule]].

### frame-does-not-cross-lines

**a conditional header ("If you accept, ...") does not set the tense of the lines listed under it; a bare participle there reads as done**

In a list of changes shown before a control is pressed, each line is read on its own: "If you accept, your contact {X} is updated." above does not make "Current photo removed" read as future. A bare past participle reads as a thing already done, so the status claims more than happened. Use a whole sentence that says it has not happened ("Your contact's photo will be removed.") and that names whose thing it is.

**Why:** on #440 (j189, 2026-10-25) I withdrew this first-pass finding on the second pass, because the header seemed to govern the list. The cold read found it again with the header in view, so the withdrawal was wrong. Delivered to rust-ui-dev-02 in REPLY 01a1729f-62d2; the spec table line went to ux-designer-01 as OBSERVATION 01a1729f-6f95.

**How to apply:** do not withdraw a first-pass tense finding because of a frame on another line. Parallel short lines are worth less than a status a reader takes for done. Related: the section workflow-carried-2026-10-10 in [[cold-read]], the section word-against-the-where-cell in [[interweave-key-wording-checks]].

### inclusive-or-says-or-both

**a condition meaning "either or both" is written "X or Y, or both"; a bare "or" reads as one only to a second-language reader**

In a spec condition that holds when either of two things is true, or both, write "X or Y, or both,". A bare "or" can be read as exclusive (one only). Check the code first: on #633 (2a6008ab0, design/2026-10-19-android-identity.md item 15 step 3) the fail case "Peers page or Trust page listed something" became "..., or both, ..." after `connect_turn` in crates/human/ui-model/src/model.rs was seen to settle when either list has an entry. The cold read then read all four states correctly.

**Why:** an ambiguous "or" changes which phones fail a test step.
**How to apply:** whenever a request says "OR, either one", add "or both" and quote the code that decides it. See [[en-lists-and-cases]] and the section quote-a-condition-verbatim in [[en-conditions-kept-whole]].

### or-between-two-moments

**"where it was when A, or when B" — if both moments happen in one case, name each case: "when A or, after B, where it was when B"**

A rule that ties a state to one of two moments ("focus where it was when the check began, or when Continue was pressed") reads two ways when, in one of its cases, both moments have happened (the check came before Continue). Name each case: "when the check began or, after X's Continue, where it was when that Continue was pressed". Found on #715 at e5ebeab38, delivered as e819ffb55 (j365).

**Why:** a bare "or" between two times does not say which time holds when both are past, and a builder picks one.

**How to apply:** for each "when A, or when B", check whether any case of the row holds both A and B. See also the section inclusive-or-says-or-both in this file and [[en-lists-and-cases]].

### trailing-clause-over-or-pair

**"shows A or B after X" puts X on B only; write "shows, after X, either A or B" (#773 j468)**

On #773 (j468, 2026-11-26), identities §6.2, my rewording said "when it
shows `IdentityAddKeyGone` or `IdentityAddUnknown` after a Create chosen
on `IdentityAddNotFinished`". The cold read could not tell whether
"after a Create" governed both texts or only the second. The old text
("reached from it") governed both.

**Why:** a modifier at the end of an "A or B" pair attaches most easily
to B alone. A second-language reader takes the nearer reading.

**How to apply:** when a condition governs both items of an "or" pair,
put it before the pair: "shows, after X, either A or B". Check each
trailing "after/when/with" clause that I place after a pair. See
[[en-new-case-rechecks-its-rule]] and the section condition-over-two-rules in [[en-conditions-kept-whole]].

### citation-after-or-pair

**"(by A, or by B, start-window §5)" reads as three ways; write "(by A or by B, start-window §5)" (#902 j585, 12acbe783)**

In the android-look spec, item 24's channel row (af820ab84) had a comma
before "or" and another before the citation. Read that way, the
citation became a third item in the list. With no comma before "or",
the pair reads as one unit, and the citation after the comma covers
the whole pair.

**How to apply:** in a parenthesis that ends with a citation, keep an
"A or B" pair free of commas. Check every citation that follows an
"or" pair inside the same brackets. See the section trailing-clause-over-or-pair in this file.

### order-rule-in-the-text

**A case list whose order the author called binding: state "the first of these cases that applies" in the text; "as X does" can read as because (#751 j428)**

On j428 (identities F22, 1a43a7864), the author's REQUEST said that F22's four focus cases apply in order, and that the first one that applies wins. The table cell did not say so. It only listed "when ...; when ...; otherwise". The English pass added "the first of these cases that applies:" (ec7ed4f20). In the same pass, the cold read read "leaves ..., as any endpoint taken out of the configuration does" as a reason ("because"). It now reads "like any endpoint that is taken out of the configuration".

**Why:** a rule that only the request states is lost once the request is gone. A builder reads only the text. A clause with "as X does" placed after a verb can mean "in the way that" or "because".

**How to apply:** when a request names an order or precedence rule, check that the text states it, and add it in the text's own words. Write "like" for a comparison after a verb, not "as ... does". Related: [[en-lists-and-cases]], [[en-only-and-quantifiers]].

### colon-after-a-result-lists-results

**"When X, nothing moves: A, B, or C" reads A-C as results of "nothing moves", not as the cases of X; give the causes their own sentence (j534)**

On j534 (identities §10, "do not change while they show", 2a39a8134), the author wrote "When Move is pressed and what the confirmation said no longer holds, nothing moves: the chosen contact can no longer take the route, the route is no longer this contact's, or ...". The colon came after the result, so the list read as more results. Delivered in 6ce0da492 as "... nothing moves. What the confirmation said no longer holds in three cases: ...". In the same text, "since nothing changed" stood after a refusal caused by a change. It became "since nothing moved".

**Why:** a reader attaches a colon's list to the clause just before the colon. A result ending the sentence makes the causes read as effects.

**How to apply:** when a colon list follows a result clause, check whether the list is causes. If it is, put the causes in their own sentence, with the condition as the subject. Check also that a "nothing changed" does not deny the change the sentence names. Related: the section colon-frame-ends-at-full-stop in this file, [[en-claims-hold-on-every-path]].

### or-pair-inside-a-list-repeats-its-word

**An or-pair inside a list of places reads as one more item; repeat the preposition on its second half (j594, 1389b0e1c)**

On j594 (#915, message-swipe §6), the author wrote "after the last row, before the composer, or the line a channel shows in its place". It read as three places, and the author asked that "the composer, or the line ..." be kept whole. Delivered as "after the last row, and before the composer, or before the line ...". The same fix in "Tab on from the Undo to the composer, or to the line ...". In the same pass I wrote "starts the 6 s, and so does X" myself, and the cold read flagged it. It now reads "X also starts the 6 s".

**Why:** a reader attaches "or Y" to the nearest list that has an "or". A repeated preposition shows which noun Y stands beside.

**How to apply:** when a list holds an or-pair, repeat the pair's preposition ("before X, or before Y") or put the pair in parentheses. Never write "and so does" in my own fixes. Related: [[that-is-and-only-once]], [[en-my-own-fix-collides]].

*References: cold-read, en-claims-hold-on-every-path, en-conditions-kept-whole, en-lists-and-cases, en-my-own-fix-collides, en-new-case-rechecks-its-rule, en-only-and-quantifiers, interweave-key-wording-checks, that-is-and-only-once*

*Anchors: `design/2026-11-04-identities.md::Step 2 gives the alias of that add`, `crates/human/ui-model/src/model.rs::connect_turn`, `design/2026-10-19-android-identity.md::where it was when that Continue was pressed`, `design/2026-11-04-identities.md::after a Create chosen on`, `design/2026-11-04-identities.md::the first of these cases that applies`*

*Observed 2026-12-13 (language-culture)*
