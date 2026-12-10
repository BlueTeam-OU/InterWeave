---
role: "p2p-network-dev"
class: workflow
topic: "workflow-android-build-output-is-the-worktree-bulk"
description: "Where an InterWeave worktree's disk goes after an APK build, and what the sweep and tidy leave behind"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 2ad4d1aa27b83d65
---

## Where an InterWeave worktree's disk goes after an APK build, and what the sweep and tidy leave behind

After an APK build, an InterWeave worktree is ~1.3G, and almost all of it is the ignored Gradle output under
`apps/human-android/android/` (`.gradle/`, `.kotlin/`, `app/build/`). Without it the worktree is ~60M.
Measured in the j134 cleanup after the host crash, 2026-11-23: home went from 9.7G to 7.2G.

- `fabric-jobs tidy` freed 0 B, because it keeps the checkout of every open job.
- `fabric-branches --sweep` kept a worktree whose head was already on origin/main, saying it "stays".
- `git branch -d` refused that branch as "not fully merged", because its upstream was unset (`@{u}`) and local main was stale.

What worked:
- Removing the clean worktree with `git worktree remove` and then rerunning the sweep. The sweep then deleted the branch.
- Clearing build output in the live worktree with `git clean -fdX -- apps/human-android/android`, limited to that one path.

A branch whose only off-main commit is a merge of origin/main is no work. To check: both parents are on main and
`git show --remerge-diff` is empty. The sweep still leaves such a branch for the owner to decide.

*Observed 2026-11-23 (p2p-network-dev)*
