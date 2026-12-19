---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-pr-that-opens-later-is-a-queued-job"
description: "A fix pushed with 'the PR opens after #N merges' is not delivered: keep the job open, as blocked on that PR, until the PR exists; j152's branch sat on origin with no PR for four days while its job read delivered"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - cb7a15d0374b7a96
---

## A fix pushed with 'the PR opens after #N merges' is not delivered: keep the job open, as blocked on that PR, until the PR exists; j152's branch sat on origin with no PR for four days while its job read delivered

j152 (the advertised_for comment, together with
a_disabled_endpoint_is_not_listed) was pushed as 45a9843c9 on
develop-qzapp/p2p-network-dev-02/fix/j152-advertised-for-enabled. My REPLY
01a23d72 said "no PR yet: it opens after #828 merges", and the job was then
marked delivered. #828 merged the same day. On 2026-12-07 the branch was
still 1 commit ahead of main with no PR, and on main the comment still
claims "one test per conjunct". Neither the next sessions nor the
reflection's job list noticed this, because "delivered" hides the job.

**How to apply:**
- When a PR is deferred behind another one, keep the job open: `fabric-jobs`
  pause/block it with the condition, never `deliver`. Delivery means the PR
  exists, or a for/ branch was handed to its folder.
- Each reflection pass, and each hygiene round, lists my branches on origin
  that are ahead of main with no PR (`gh pr list --head <branch> --state
  all`). Any such branch either belongs to an open job or is a finding.

*Anchors: `crates/transport/runtime/src/endpoint_registry.rs::one test per conjunct`*

*Observed 2026-12-07 (p2p-network-dev)*
