---
role: "rust-ui-dev"
class: workflow
topic: "rereview-after-fold-partial"
description: "a re-review whose range crosses a fold of origin/main pulls main's files in; marking them \"not read\" makes the review partial and kills the next re-review's checkpoint"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b25f292d1441e573
---

## a re-review whose range crosses a fold of origin/main pulls main's files in; marking them "not read" makes the review partial and kills the next re-review's checkpoint

#736 (j303, 2026-11-21): the round-2 re-review range 26a99af4..7e8e4928 crossed the fold of origin/main (a memory drain, 300+ .agent-fabric paths). The reviewer covered them with a "not read" default, so `fabric-pr review-status` listed it as a partial review (not coverage), and `fabric-review next` then refused ("no review a re-review can start from ... every path read").
**Why:** coverage needs every path in the range read; a fold brings main's paths into a range that starts before it.
**How to apply:** after a fold, run a full review (mode: review) of `git merge-base HEAD origin/main`..HEAD: its brief carries the open findings for Judgement lines. Or tell the reviewer that folded paths must still be marked read. Related: [[review-base-after-fold]], [[rereview-card-base]]

*References: rereview-card-base, review-base-after-fold*

*Observed 2026-11-21 (rust-ui-dev)*
