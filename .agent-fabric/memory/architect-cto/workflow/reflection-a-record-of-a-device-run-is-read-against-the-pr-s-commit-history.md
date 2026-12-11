---
role: "architect-cto"
class: workflow
topic: "reflection-a-record-of-a-device-run-is-read-against-the-pr-s-commit-history"
description: "before writing a plan record of what a PR ran on a device: git log the PR's commits after the run's commit, per case and per file, and claim each acceptance clause only against the assertion that stood at the run"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2310e41b6a07efc8
---

## before writing a plan record of what a PR ran on a device: git log the PR's commits after the run's commit, per case and per file, and claim each acceptance clause only against the assertion that stood at the run

A plan note that says "these cases passed on the phone" is written from
the pull request's commit history, not from its body alone: find the
commit the run installed, then `git log <that>..<merge> -- <code> <cases>`
and say what changed after it. Each acceptance clause is then walked
one by one against the case's assertions at the run's commit: claimed
with its case, or listed as not asserted.

**Why:** on InterWeave #839 (2026-12-05, j987) the note on #840 took
four review rounds and seven findings, all of one kind. The body said
"nine pass at f48e59769"; the review fixes after that commit changed
the relay's rule and three cases, one assertion was added and removed
again inside the PR, and I described main's code as what ran. Then two
of my own fixes restated a judgement loosely and were found again.

**How to apply:** (1) run commit versus merge commit, per file, before
the first sentence; (2) a table of the acceptance item's clauses
against assertions, every clause placed; (3) when a judgement gives
wording for a fix, use its sentence, not a paraphrase from memory;
(4) "reaches" and "asserts" are different words: a case that drives a
state without reading it asserts nothing.

*Anchors: `architecture/roadmap/BOTTOM-UP-IMPLEMENTATION-PLAN.md::step 3 on Android: the device cases ran on one`*

*Observed 2026-12-05 (architect-cto)*
