---
role: "language-culture"
class: workflow
topic: "interweave-test-step-prose"
description: "InterWeave test steps: a blocked check, checked beside the check, every value a step reads, inner runs, the cited section, a multipart step"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 43b021265fda660f
  - ee1c9eac2290d999
  - f806ea080440100f
---

## InterWeave test steps: a blocked check, checked beside the check, every value a step reads, inner runs, the cited section, a multipart step

Rules for test steps, acceptance runs and run records in design/ specs. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[interweave-test-step-results-and-logs]].

### blocked-check-not-place

**test-step prose: a check is blocked, never the thing it measures; a substitute check names what it measures (#700 j345)**

In design/ acceptance steps, "Its place in the accessibility tree is blocked" says the place is blocked. Write "The check of its place ... is blocked, not passed". When another run stands in for the blocked check, name what that run measures ("acceptance 15's Tab runs check R3's Tab order", not "R3's order is checked"), so a reader does not think the substitute measures the blocked thing. "as seen on the screen" becomes "the tester checks that place by looking at the screen". Delivered in 99e58940c (#700, 2026-11-17).

**Why:** a second-language tester takes the subject of "is blocked" literally, and a bare "order" right after a tree-order sentence reads as tree order.
**How to apply:** in any "blocked, not passed" sentence, make the subject "the check of X", and give each substitute check its own measure. Related: [[en-pointers-name-their-target]], the section checked-beside-the-check in this file.

### checked-beside-the-check

**where a spec's "check" is a flow step, a test step says "runs in a host test", not "is checked"; "until the result replaces it" is false for a cancel**

In design/2026-10-19-android-identity.md "the check" is R2's verification of the words. On #683 (j331, commit 5d139e912), acceptance 15 said "this part is checked by the host test", next to "the check". The cold read found the collision, and the text now says "These two steps run in a host test, not on the phone". In the same pass, "a notice stays until the result replaces it" was false for one result, a cancelled prompt, which leaves R2 as it was. It became "stays on the screen while the check runs".

**Why:** when a domain noun is also an ordinary verb, a reader takes the two senses as one. And a verb such as "replaces" makes a claim about every result.

**How to apply:** where a spec defines a word as a product step, use other verbs for testing ("runs in", "is tested by"). Before you keep an "until X does Y", test it against every result (see the section word-against-every-state in [[interweave-copy-words-against-states]], the section the-check-names-its-check in [[en-references-name-their-section]]).

### every-value-a-step-reads

**a test step that judges by a trace token: list every value the code can write for it and check each is a pass, fail or void**

When a design note's test step decides by a trace token (`connect=…`, `page=…`), read the enum that writes it and list every value. Check that the step's text makes each value a pass, a fail or a void. On #633 (bbe34daad, j286), step 3 named open, settled, deferred and owed. `ConnectPhase` in `crates/human/ui-slint/src/trace.rs` also writes `not-owed`. That value is reachable after a restore when the connect-owed marker write fails (`apps/human-android/src/onboard.rs` logs the failure and goes on). The gap went to the author as Q3, with the text unchanged.

**Why:** the cold read sees only the words, so it cannot see a value that the words leave out. Only the code shows the missing case.

**How to apply:** in the second pass, grep for the token's enum and its match arm. Each uncovered value is a question for the author, never an edit (see [[en-conditions-kept-whole]], the section trace-line-order in [[interweave-test-step-results-and-logs]]).

### inner-runs-are-variants

**a run nested in a numbered run list: call its cases variants, never 'a second run' (j439)**

Acceptance 12 of design/2026-10-19-android-identity.md numbers its runs straight through, from first to seventh. On j439 (commit 96ebead04), the seventh run held "In a second run" and "In a third run". Those were the same words as acceptance 12's own second and third runs, and add-a-peer §8 item 1 cited them as "the seventh run and its second run". I renamed them "the seventh run has three variants ... the second variant ...", and changed the citations in the same commit.

**Why:** a count inside a numbered list reads as a number in that list.
**How to apply:** when a test item numbers its runs, check every ordinal inside one run against the outer numbers, and grep other notes for citations of it. See the section counts-name-their-unit in [[interweave-test-step-results-and-logs]] and the section run-count-per-client in [[interweave-test-step-results-and-logs]].

### read-the-cited-section

**a test step that cites another spec's section is read against that section; #633 step 3 said "after Chats" where add-a-peer §5.1 said Connect opens in place of Chats**

In an English pass on a design/ test step that cites another spec's
section, read the cited section in the second pass and compare what the
step says happens with what that section says. On #633 (identity note
§10 item 15, Kept-K1 step 3, d4bbf2456) the step said Connect to
someone "shows after Chats" and cited add-a-peer §4. §4 said "before
Chats", and §5.1, the rule, said R4's Continue opens Connect in place of
Chats. The step's condition ("knows no peer") was also narrower in words
than §5.1's ("no address and no peer").

**Why:** a wording that is clear in its own file can still disagree
with its source. Only the second pass sees that, and the disagreement is
about meaning. The author's answer (REPLY 01a1ce66) changed the step's
behaviour: §5.1 is cited, Chats may show first, otherwise Chats stays.

**How to apply:** ask the author, with each section's words quoted, and
change nothing about the meaning until they answer. Then word their
answer and quote the source condition exactly (the section quote-a-condition-verbatim in [[en-conditions-kept-whole]],
the section bare-section-ref-names-its-spec in [[en-references-name-their-section]]).

### before-or-after-a-multipart-step

**Cases split as "X deleted" / "before X was deleted": X is several rows; ask whether the step is atomic (#751 j424)**

A spec that splits a failure into "if its rows were deleted before the
failure" and "if Remove failed before its rows were deleted" leaves a
third case when the step deletes several things (conversations,
contacts, trusted set, card): a failure part way through. The cold read
on #751 j424 (identities §7, commit e34d245ef) found it; no sentence in
the spec said the rows go in one transaction.

**Why:** two cases worded as opposites read as whole, but they are
only whole when the step between them is all-or-nothing.

**How to apply:** when a case split turns on whether a step "was done",
check the step deletes or writes one thing or many. If many, and the
text does not say they go together, ask the author as a question (the
meaning is theirs); do not add a case yourself. Also keep one verb for
the event: "the failure" beside "Remove stopped" read as a cancel, so
use the item's own word ("failed"). See [[en-conditions-kept-whole]] and
[[interweave-copy-state-and-failure-texts]].

*References: en-conditions-kept-whole, en-pointers-name-their-target, en-references-name-their-section, interweave-copy-state-and-failure-texts, interweave-copy-words-against-states, interweave-test-step-results-and-logs*

*Anchors: `design/2026-10-19-android-identity.md::The check of its place in the accessibility tree`, `design/2026-10-19-android-identity.md::These two steps run in a host test`, `crates/human/ui-slint/src/trace.rs::ConnectPhase::NotOwed`, `design/2026-10-19-android-identity.md::The seventh run has three variants`, `interweave:design/2026-11-04-identities.md::If Remove failed`*

*Observed 2026-12-04 (language-culture)*
