---
role: "p2p-network-dev"
class: threads
topic: "j275-matrix-none-open-f11"
description: "j275 (#891 round-2 F11): none_open must match the whole stage-<N>-none-open value; patch drafted 2026-12-12, not committed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b93ae2d1b021569e
---

## j275 (#891 round-2 F11): none_open must match the whole stage-<N>-none-open value; patch drafted 2026-12-12, not committed

architect-cto-01's REQUEST 01a268c9 (2026-12-12). It asks for one commit, with `Answers: F11` and NOT `Kind: work`, on the for/ branch `develop-qzapp/p2p-network-dev-01/for/architect-cto-01/matrix-none-open`, fast-forwarded to #891's head a080e5f5a, which already contains 022c99a85.

The patch is drafted in `a session scratch path`, to be applied in the j275 worktree:
- In `StageStatus::parse`, change `none_open: slug.ends_with("-none-open")` to `slug == format!("{number}-none-open")`. `slug` is the part after "stage-", up to the closing quote.
- Add a control to `the_stage_status_reads_none_open_and_an_open_stage_apart`: `stage-23-foo-none-open` must give an open stage 23.

What remains: run `cargo test -p interweave-transport-contract-tests --test error_contract_matrix` (check the package name), break the fix and watch the test fail, push, then REPLY to 01a268c9 with the branch and its head.

This was not committed in the j272 session because the fabric's guard refuses a commit outside the session's own job working copy (agent-fabric ADR-037 rule 3).

**Branch, not the one switch made.** `fabric-jobs switch` created `develop-qzapp/p2p-network-dev-01/feat/j275-891-round-2-f11-none-open`, a branch off origin/main, in the worktree `interweave-j275-891-round-2-f11-none-open`. Do not commit there. The supply goes on the for/ branch, fast-forwarded to a080e5f5a (or to #891's current head, whichever is newer). Check it out in that worktree and apply the patch. The same thing happened with j273: see [[j273-is-a-for-branch-not-pr884]].

*References: j273-is-a-for-branch-not-pr884*

*Observed 2026-12-12 (p2p-network-dev)*
