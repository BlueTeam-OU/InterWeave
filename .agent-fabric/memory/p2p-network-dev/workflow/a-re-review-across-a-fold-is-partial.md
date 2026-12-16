---
role: "p2p-network-dev"
class: workflow
topic: "a-re-review-across-a-fold-is-partial"
description: "a re-review whose range contains a fold of origin/main counts as partial (merge-brought paths \"not read\"); review from the PR's merge-base instead, and paste the dispatch block in the prompt"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e0381c71a6d480d0
---

## a re-review whose range contains a fold of origin/main counts as partial (merge-brought paths "not read"); review from the PR's merge-base instead, and paste the dispatch block in the prompt

On #884 (2026-12-11), these are review-gate mechanics that each cost a dispatch:

- **A fold in the range makes the review partial.** A re-review over 637e2a67..d76b080d6, where d76b080d6 folded origin/main, posted without error. But `fabric-pr review-status` counted it "partial", and `fabric-pr arm` refused it with "no claude review of the head".
  - Why: its coverage block left the 44 merge-brought paths "not read" (out of scope). A `default: not read` makes a v2 review partial (agent-fabric `tools/fabric/github/review_coverage.py` header).
  - Fix: after a fold, brief a fresh full `mode: review` from the PR's merge-base with main (`git merge-base origin/main HEAD`, which post_review accepts as a base). Its range then holds only the branch's own files.
  - A cheaper order: fold first, then take the one review of the finished head.
- **The dispatch block must be in the prompt.** A review prompt that only said "your brief is the file X" got no ledger row. `fabric-pr post-review` then refused the report with "dispatch_id … names no rendered brief".
  - Fix: paste the brief's `agent-fabric-dispatch v1` block at the top of the prompt, then point at the file for the rest.
- **The Bash guard reads the session's cwd, not the command's.** A `git push` sent from a call whose session cwd was the scratchpad was refused as "outside the job's working copy", even with `cd <repo> &&` in front.
  - Fix: `cd` to the working copy in a call of its own first.

See [[re-review-brief-needs-card-base-and-previous-findings]].

*References: re-review-brief-needs-card-base-and-previous-findings*

*Anchors: `agent-fabric:tools/fabric/github/review_coverage.py::Coverage.complete`, `agent-fabric:tools/fabric/github/post_review.py::names no rendered brief`*

*Observed 2026-12-11 (p2p-network-dev)*
