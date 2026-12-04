---
role: "language-culture"
class: workflow
topic: "en-ordinals-and-figures-name-targets"
description: an ordinal names its branch and variant, a time names the switch it counts from, figures in brackets name their shapes
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 069089dd2d5fbfd1
  - 90035145f9f52e76
---

## an ordinal names its branch and variant, a time names the switch it counts from, figures in brackets name their shapes

Ordinals, times and figures in my English name what they count from or stand for. Split from [[en-pointers-name-their-target]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### ordinal-branch-names-its-words

**a "first branch" of a rule list must be counted in that list; name the branch by its own words (#772 j463)**

On #772, c5b9d7341 (F7) said "The settle's first branch then makes the id an identity". In identities §6.2 the settle's first bullet is "The list fails". The branch that was meant is the second one: "The id is listed and its key file is at its key path". Neither the review nor the author caught it, because the old text (before F7) had said "Its first branch" too. Commit 6119600e2 named the branch by its words. In the same pass, "key state" became "kind", the word identity-key §3 uses for a refusal.

**Why:** an ordinal points into a list that the reader counts. The author may count a different list, such as a decision's branches.

**How to apply:** when a sentence says "first/second branch/bullet/case", count the list it names in the target file. Prefer the branch's own words. Use the cited spec's noun ("kind", not "state"). Related: the section that-bullet-names-its-title in [[en-pointers-name-their-target]], the section name-the-referent in [[en-pointers-name-their-target]].

### ordinal-names-across-variants

**naming "the first fixture phrase" in a run's opening made a later variant's "entered on R2" read as a contradiction (#757 j444)**

When an English pass names one of two things by an ordinal ("the first
fixture phrase is entered on R2" against "a second fixture phrase"),
read every later clause of the same step for the other thing in the
same place. On #757 (j444, b76bedae1) the eighth run's third variant
said "the second phrase is the one entered on R2". Once the opening
named the first phrase there, the two clauses read as a contradiction,
and "on R2 after K1" fixed it. My own first draft ("the phrase that the
run enters on R2") was false for that variant too.

**Why:** an ordinal makes a contrast that the old, unnumbered text did
not have, so a clause that was harmless before now contradicts it.

**How to apply:** after you add "first"/"second", grep the step for
the place word (R2, R3, ...) and check each variant's entry against it.
Link: [[en-edits-move-nearby-meaning]], [[interweave-test-step-prose]].

### time-from-a-named-switch

**in a test run with several switches, time each one "after the first switch"; "after the switch" or "after it" names no single switch (#762 j454)**

In a test run that has several switches (or several presses or reads), each timing is written "N s after the first switch". Do not write "after the switch" or "N s after it". On #762's acceptance 27, run 6, "1.5 s after it" could start from the first switch or from the switch back. A result such as "shows at once" also names when it is checked ("at once on the switch at 1 s"). "No failure row shows" says "at any point in the run". Commit 0ceeb9ffe.

**Why:** a tester reads the timing as a stopwatch. With two possible start points, a run can pass while it tests the wrong case.

**How to apply:** in each run that has more than one event of the same kind, find every "after the X" and "after it", and name the event it counts from. See the section ordinal-names-across-variants in this file and the section name-the-referent in [[en-pointers-name-their-target]].

### pair-figures-name-their-shapes

**"(X s and Y s)" after two named items: pair each figure with its name, checked against the record; "the build" is the app in design/ §10**

In design/ test items, a pair of figures in brackets after two names ("distinct headings and distinct links ... (1.41 s and 1.02 s)") does not show which figure goes with which name, and a second-language reader cannot check it. Write each figure with its name ("1.41 s for distinct headings and 1.02 s for distinct links"). Check the pairing in the device record first. Do not trust the order of the names. Found on #668 (j317, f9af1869f). The record was apps/human-android/device-runs/2026-11-13-samsung-a40-back-during-opening.md.

In the same file, "the build" means the app as built ("The build measures and reports"). "Waits for the build to end", written about building the reader's first screen, collided with that meaning. Name the process instead ("until the first screen is built").

**Why:** the cold read flagged the unpaired figures. Neither pass had caught them, because each pass read the figures in the author's order.
**How to apply:** check every bracketed pair or list of figures that follows a list of names. Related: the section name-the-referent in [[en-pointers-name-their-target]], the section word-against-the-where-cell in [[interweave-key-wording-checks]].

*References: en-edits-move-nearby-meaning, en-pointers-name-their-target, interweave-key-wording-checks, interweave-test-step-prose*

*Anchors: `design/2026-10-19-android-identity.md::the one entered on R2 after K1`, `design/2026-11-04-long-message.md::1.41 s for distinct headings`*

*Observed 2026-12-04 (language-culture)*
