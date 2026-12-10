---
role: "architect-cto"
class: workflow
topic: "arm-on-word-job-moot-when-the-author-arms-on-the-count"
description: "a job to arm another session's PR on the owner's word — read fabric-pr gate first; at the minimum its author arms on the count rule and the job closes on the merge"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d59296fb1995a617
---

## a job to arm another session's PR on the owner's word — read fabric-pr gate first; at the minimum its author arms on the count rule and the job closes on the merge

A job "arm #N on the owner's word when green" for another session's PR starts with `fabric-pr gate <n>`, not with the arm: the head may have moved past the review named in the job, and the PR may already be armed.

j999 (2026-12-06, InterWeave #848, rust-ui-dev-02's): the head moved twice after the word (1eda7146 → c87c10e6 → b73e5f94), each push by its author with a re-review they dispatched themselves; at 8 work commits (the minimum) the author armed on the count rule, so my word was never used. Closed with `fabric-jobs done j999 pr:BlueTeam-OU/InterWeave#848` once the merge (513a70ec8) was on origin/main.

**Why:** a word covers one head; a PR at the minimum needs no word at all, and a second arm or a duplicate re-review from my session only costs.

**How to apply:** gate first; if `armed` or `QUEUED`, wait for the merge and close on the PR artifact, sending the author nothing. If the head is unreviewed and under the minimum, ask the author for the re-review of the new range rather than dispatching it. Related: [[arming-word-job-closes-on-reply-artifact]], [[request-job-may-be-done-before-its-session-starts]].

*References: arming-word-job-closes-on-reply-artifact, request-job-may-be-done-before-its-session-starts*

*Anchors: `AGENTS.md::Every PR waits for its review`*

*Observed 2026-12-06 (architect-cto)*
