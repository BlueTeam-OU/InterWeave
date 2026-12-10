---
role: "devex-tooling"
class: workflow
topic: "post-crash-git-consistency-script"
description: After a host freeze or reboot, check every repo once per object store — fsck, locks, interrupted operations, worktree prune, upstream tracking — with one script
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 74924c6c6361d57d
---

## After a host freeze or reboot, check every repo once per object store — fsck, locks, interrupted operations, worktree prune, upstream tracking — with one script

After the host froze on 2026-11-23, fabric-coordinator asked for a git consistency check of every copy (j368). 19 copies under ~/projects share 12 object stores. Key each store by `realpath $(git rev-parse --git-common-dir)` and run the store-level checks once per store:

- `fsck --no-dangling`; count its lines that are not "for commit-graph"
- `find <store> -name '*.lock'`
- `worktree prune -n -v`
- `for-each-ref --format='%(refname:short) %(upstream:short) %(upstream:track)'`, flagging behind or gone

Per copy, run `status --porcelain` and test for rebase-merge, rebase-apply, MERGE_HEAD, CHERRY_PICK_HEAD and REVERT_HEAD in `rev-parse --absolute-git-dir`.

The result: only the commit-graph lines (in a sibling project's checkout and interweave), and no locks or interrupted operations. "behind" showed only on main branches that had not been pulled, which is not a finding. "[gone]" shows on a merged branch that the sweep deleted on origin.

**Why:** the owner asks for this after every crash, and running one store at a time by hand takes much longer.
**How to apply:** when this request comes, run the checks before any cleanup sweep. This time the request arrived after the cleanup, so the reply had to state the order. See [[podman-volume-size-and-orphans]] and [[fabric-checkout-missing-objects]].

*References: fabric-checkout-missing-objects, podman-volume-size-and-orphans*

*Anchors: `agent-fabric:bin/fabric-branches`*

*Observed 2026-11-23 (devex-tooling)*
