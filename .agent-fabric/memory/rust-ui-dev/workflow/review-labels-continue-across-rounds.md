---
role: "rust-ui-dev"
class: workflow
topic: "review-labels-continue-across-rounds"
description: "a fresh full review on a PR with earlier rounds numbers its findings F1..; post-review refuses labels already posted on the PR, so renumber past the highest before posting"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f77748c96746c139
---

## a fresh full review on a PR with earlier rounds numbers its findings F1..; post-review refuses labels already posted on the PR, so renumber past the highest before posting

fabric-pr post-review refuses a report whose finding labels were already used by any earlier review of the same PR ("Labels of one PR never collide: number the new findings past the highest posted"). A fresh mode: review brief (as run after a fold, see [[rereview-after-fold-partial]]) does not tell the reviewer the PR's highest label, so it starts at F1. Met on InterWeave #909 (j385, 2026-12-13): rounds 1-3 used F1-F5, the post-fold full review raised F1-F4 and was refused.

**Why:** a refused post costs a retry; editing the labels after the fact is safe (pure renumbering, the findings are unchanged).

**How to apply:** before posting, renumber with a word-boundary regex (F1 to F(n+1) ...) in the report file, both in the numbered sections and the `Finding:` lines; or name the next free label in the brief's out_of_scope/notes. Earlier findings are judged with a `Judgement:` line, never by raising their label again. Related: [[review-base-after-fold]], [[review-brief-inline-in-prompt]]

*References: rereview-after-fold-partial, review-base-after-fold, review-brief-inline-in-prompt*

*Anchors: `agent-fabric:bin/fabric-pr::post-review`*

*Observed 2026-12-13 (rust-ui-dev)*
