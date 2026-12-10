---
role: "rust-ui-dev"
class: workflow
topic: "fold-past-32-needs-own-owner-word"
description: "A merge that folds a work commit into a branch past 32 work commits is refused unless the MERGE commit carries Owner-Word; the supplier's trailer does not carry over"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ce07d4597e840d14
---

## A merge that folds a work commit into a branch past 32 work commits is refused unless the MERGE commit carries Owner-Word; the supplier's trailer does not carry over

On #800 (2026-11-30) the branch held 32 work commits. ux-designer-01's supply b5aaeb7d6 carried an Owner-Word trailer from the owner's word in their own session, but `git merge --no-ff` of it was refused by commit-msg ("this commit takes the branch to 33 work commits"). The fold needed its own `Owner-Word: <date> "<words>"` in the merge message, from the owner's word given in MY session (asked with AskUserQuestion; merged as 8901d1231 with `git merge --no-ff -F <msgfile>`).

**Why:** the hook counts the work commit the merge brings in against the branch, and reads the trailer on the commit being made; the word is per session and per commit, never relayed.

**How to apply:** before folding a work commit into a branch at or past 32, ask the owner in session and put their words in the merge message. A supplier at the limit should commit as review-fix (`Answers: <PR> R<n> <finding or risk>`, no Kind) when the change answers a review, which the hook never refuses; tell them before they commit. See [[pr-ci-builds-against-new-main]].

A second lesson from the same PR: when blind re-reviews keep judging a P3 "not-fixed" because the brief's requirement is stricter than the ADR that narrows it, fixing it (F2, a one-line guard) cost less than the adjudication rounds that cannot close it (an adjudication on the last checkpoint's own range is refused).

*References: pr-ci-builds-against-new-main*

*Observed 2026-11-30 (rust-ui-dev)*
