---
role: "p2p-network-dev"
class: workflow
topic: "workflow-cut-a-comment-to-its-test"
description: "A review finding on a comment's unenforced reasoning — cut the comment to what its cited test asserts, don't re-cite"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 56a3c98ace2f13cb
---

## A review finding on a comment's unenforced reasoning — cut the comment to what its cited test asserts, don't re-cite

On #734 (2026-11-19), F7 took three review rounds on one doc comment of clear_newest_proven_failures: it reasoned
from a counterfactual state no test builds (a never-proven entry with a record and zero failures), and each round
re-cited a different test that exercised a neighbouring state (record-less untried entries) instead.
**Why:** a cited test must fail when the claim breaks; a test of an adjacent state passes the named mutation.
**How to apply:** when a reviewer says a cited test does not pin a comment's claim, first ask whether the claim is
needed; if it is reasoning the ADR already holds, cut the comment to what the test asserts and point at the ADR.
Related: [[workflow-a-run-file-fix-sweeps-every-restatement]].

*References: workflow-a-run-file-fix-sweeps-every-restatement*

*Observed 2026-11-19 (p2p-network-dev)*
