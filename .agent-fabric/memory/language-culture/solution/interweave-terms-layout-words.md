---
role: "language-culture"
class: solution
topic: "interweave-terms-layout-words"
description: "InterWeave layout words: say rows, not layout, beside the layouts, and name both layouts"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f3677347533d39d8
---

## InterWeave layout words: say rows, not layout, beside the layouts, and name both layouts

InterWeave words for layouts: rows beside layouts, and both layouts named. Split from [[interweave-terms-taken-words]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### rows-not-layout-beside-layouts

**a bar's one-row/two-row form called a "layout", or its change a "reflow", collides with the window layouts and WCAG reflow; count rows instead (j486)**

In InterWeave identities acceptance 26, "records which layout the sum asks for" stood a few lines from "the desktop's wide layout" and "narrow layout" (window layouts). In §12, "never reflows the bar" stood beside "which reflow allows (WCAG 1.4.10)". Each word had two senses in one passage. The pass (a9bd988e7, j486, 2026-12-01) counted rows: "how many rows the sum needs" and "never changes the bar's number of rows".

**Why:** a builder could read "layout" as the window layout and "reflow" as the WCAG term. The second-language cold read caught "reflow". I caught "layout" in the first pass.

**How to apply:** when a spec talks about a component's arrangement, grep the passage for "layout", "reflow" and "wrap". If the spec already uses the word for something else, name the arrangement by what can be counted (rows, columns). Related: the section both-layouts-names-them in this file, [[interweave-terms-android-notes]].

### both-layouts-names-them

**"both layouts" beside a bar that can be one row or two read as desktop/phone; name "the one-row and the two-row bar" (#728 j389)**

In InterWeave design notes, "in both layouts" in a rule about a bar that has one row or two (identities §12, the Chats bar) could mean the one-row and two-row bar, or the desktop and the phone. Acceptance 26 had both kinds nearby. Name the pair: "in the one-row and in the two-row bar". Also on that pass: "Drop the switch to X" read as moving it to a lower row beside a two-row rule ("Shrink" fixed it). A layout word next to row talk can be read as a direction.

**Why:** the cold read on #728 j389 (commit 09abdc01f) read the two meanings of "both layouts", and "Drop" as a downward move.

**How to apply:** when a spec has two kinds of variant (row count, platform), grep "both"/"either" and name the pair each time. Related: [[en-lists-and-cases]], [[en-pointers-name-their-target]].

*References: en-lists-and-cases, en-pointers-name-their-target, interweave-terms-android-notes, interweave-terms-taken-words*

*Anchors: `design/2026-11-04-identities.md::records how many rows`, `design/2026-11-04-identities.md::in the one-row and in the two-row bar`*

*Observed 2026-12-04 (language-culture)*
