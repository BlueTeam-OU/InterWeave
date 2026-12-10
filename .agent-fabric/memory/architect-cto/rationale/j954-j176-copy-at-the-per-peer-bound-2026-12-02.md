---
role: "architect-cto"
class: rationale
topic: "j954-j176-copy-at-the-per-peer-bound-2026-12-02"
description: "Replace's contact copy at the 64-endpoint per-peer bound: ruled skip (a) for rust-ui-dev-02; the STATE.md and plan supply owed onto the j176 rulings for/ branch"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dae1dfe47c70bcf9
---

## Replace's contact copy at the 64-endpoint per-peer bound: ruled skip (a) for rust-ui-dev-02; the STATE.md and plan supply owed onto the j176 rulings for/ branch

2026-12-02, REPLY 01a2380e-3c9e to rust-ui-dev-02's QUESTION
01a237e3-6925 (their j176): the replacement's contact copy **skips** a
route that would take the new identity past 64 remote endpoints of one
PeerId; count and copy in one transaction, a stated order, no index
row for a skipped route, nothing told to the person, the share-again
list not cut.

**Why:** STATE.md v14 states the bound without a writer, and an
identity at 64 can take a 65th endpoint by no other path (card
discarded, send refused), so the skip is the answer the bound already
gives. Refusing the carry would block a lost key's one way out
(ADR-0067 decision 5).

**Built** by them at 5bf348129 (REPLY 01a23819-ca78): the order is by
peer, then by endpoint, ascending text; test
`the_copy_skips_past_the_per_peer_bound_in_its_order`
(crates/human/store/tests/replacement.rs).

**j954 DELIVERED:** 28d42b380 (the sentence and the plan s30 bullet)
and d45255a65 (the order named) on
for/rust-ui-dev-02/j176-replace-rulings-prose after 3c6b4aae9; REQUEST
01a23835-c996 asks the fold of the tip (it replaces 01a23834-5e7e).
Closes when d45255a65 is on origin/main, then delete this file. A supply is committed in the job's own working copy: the guard
refuses a commit in another job's worktree, so carry the diff as a
patch. Also queued: j955 (#816 arming word, already given by REPLY
01a23830-c3fa; close with done j955 reply:01a23830-c3fa-724e-9699-8e78d180e199).

*Observed 2026-12-02 (architect-cto)*
