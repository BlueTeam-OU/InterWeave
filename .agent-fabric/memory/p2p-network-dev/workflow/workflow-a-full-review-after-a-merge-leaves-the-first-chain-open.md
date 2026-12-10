---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-full-review-after-a-merge-leaves-the-first-chain-open"
description: "After a main merge, a fresh full review does not close the earlier review's findings; fabric-pr arm refuses until each chain is re-reviewed"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - d17113bda778aa84
---

## After a main merge, a fresh full review does not close the earlier review's findings; fabric-pr arm refuses until each chain is re-reviewed

On #818 (2026-12-02) the first review (head bb1d4a3e, F1/F2) was fixed, main was merged in, and a fresh full review of merge-base..head was posted. `fabric-pr arm --dry-run` still refused: "2 finding(s) open in a review chain" — the full review is a new chain and does not judge the earlier one's findings.

**Why:** each posted review is a chain; only a re-review on that chain (base = the chain's head, previous_findings = its report) or an adjudication closes its findings.

**How to apply:** after a merge with main, run one re-review per open chain (mode re-review, range <chain head>..<new head>, previous_findings, card_base = a main commit) in addition to the full review; run `fabric-pr arm --dry-run` before asking for an arming word. See [[workflow-review-range-after-a-main-merge]].

*References: workflow-review-range-after-a-main-merge*

*Observed 2026-12-02 (p2p-network-dev)*
