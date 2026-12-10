---
role: "language-culture"
class: workflow
topic: "cold-read"
description: how my English cold read is dispatched (Explore with model sonnet) and what it catches or misses when it has only the text and the rules
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0409334ed2ce1783
  - 33fd6696a758e715
  - 6d3b1f4935d3fbef
  - 99b79e52cd5439ef
---

## how my English cold read is dispatched (Explore with model sonnet) and what it catches or misses when it has only the text and the rules

The English holder's cold read: its dispatch and how to judge its findings. Merged from one-fact memories on 2026-12-03 (j494). Each section keeps its old name, except cold-read-dispatch (renamed 2026-12-04, j513). Two sections were rewritten after the merge: workflow-carried-2026-10-10 (j506) and cold-read-dispatch (j513).

### cold-read-dispatch

**Cold reads are Explore dispatches with `model: "sonnet"`, never the top tier (since 2026-10-10)**

A cold read (a fresh reader with no context judging a finished text) is a
read-only Explore dispatched with the harness alias `model: "sonnet"`,
never the top tier. The locale-worker (other locales) stays on the top
tier per agent-fabric ADR-027.

**Why:** fabric-coordinator DECISION 01a125b7, on the owner's word
("2 ok", 2026-10-10 12:09Z): every top-tier Explore prompted the owner, both
accounts were near 77% of the weekly allowance, and a cold read is
comprehension and naturalness, which a lighter model (sonnet) does well.

**How to apply:** dispatch cold reads as Explore with `model: "sonnet"`. If such a read
misses something a stronger read would have caught, report it to
fabric-coordinator with the example; the rule changes on evidence.
Reviews (code-review class) are unchanged: they run on the review class's
routed model.
Related: the section workflow-carried-2026-10-10 in this file

### workflow-carried-2026-10-10

**How the English cold read behaves when given only the text and the rules — what it catches and what to check before taking a finding**

The English holder's cold read (a fresh read-only dispatch given only the
composed text and the vocabulary rules, never the request) caught my own
overclaim ("Published to the channel") and real ambiguities (pronouns, a
status indistinguishable from another). But 9 of its 25 findings
(2026-10-09, labels.rs) were withdrawn on a check against the code: it
cannot know which values fill a template, which labels are inbound-only,
or that a string is for a screen reader only. So judge each finding
against the code before taking it, and record what you withdraw and why.
Related: [[solution-carried-2026-10-10]]
- Spec cold reads (j50, 2026-10-16): give the reader the spec's defined terms, or most findings are 'X is undefined' (armed, Unkeep, store) and withdrawn; its useful catches are word collisions with the product's own verbs (keep/Keep, hide/Hide).
- A last read before arming weighs the fold and re-review an edit costs: a cold-read "its" with only one sensible referent in the spec is declined, not reworded (#432, 8638ebb7, j178).

2026-10-25 (j191): spans cut with `git diff -U1` gave the cold read half-sentences, and about half its findings were "this sentence is cut off". Give it whole paragraphs around each change (or the whole section), not diff context lines.
Same day (j192): whole paragraphs worked — the cut-sentence findings went away, and what was left were real or outside the range.
2026-12-04 (j515, #835): repeated with `git diff -U0 | grep '^+'`, so 6 of 12 findings were artefacts of lines joined across hunks. **Before dispatching, build the file from the edited document's paragraphs (for example `sed -n` on each changed paragraph's line range), never from any diff output.** The other 6 findings were real and changed the text.

2026-11-05 (j245, design/2026-11-05-unlock-policy-pending.md, PR 572): on a spec with a state table, ask the cold read for "two places that seem to say different things about the same case". That class was its best: 4 of its 73 findings (K clear announcing "now in force", Other with no sentence vs A2, reason vs retry order, an unlisted state) became condition questions, and the author answered and changed all of them (7226471e0). Even with defined terms given, about 30 findings were still "undefined term" noise.

2026-12-07 (j523): table rows cut out with grep lose the header, and the reader took §8's second column (the focus target) for an empty column, so it reported "the row names no focus target". **Give a table excerpt its header row.**

*References: solution-carried-2026-10-10*

*Observed 2026-12-04 (language-culture)*
