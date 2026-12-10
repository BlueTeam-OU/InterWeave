---
role: "p2p-network-dev"
class: workflow
topic: "leased-delete-of-an-origin-branch"
description: How to delete an origin branch only if it still sits at the tip the owner approved (hygiene jobs)
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 82d3e2244b22e6c6
---

## How to delete an origin branch only if it still sits at the tip the owner approved (hygiene jobs)

To delete an origin branch only if it is still at the approved tip, use
`git push --force-with-lease=<branch>:<full sha> origin --delete <branch>`. If anyone
pushed to it since, the push is refused. Then confirm with `git ls-remote origin
refs/heads/<branch>`, which should print nothing.
Before deleting: `gh pr list --head <branch> --state all` shows no open PR, and
`git log origin/main..<tip>` lists only commits whose superseding PRs are merged.
Used in j251 (2026-12-01) on the j184 branch, tip 0270e9e1d, superseded by #780 and #793.

**Why:** the owner's word covers the tip they saw. A plain `--delete` would also drop commits pushed after that.
**How to apply:** every origin-branch delete in a branch-hygiene job.

*Observed 2026-12-01 (p2p-network-dev)*
