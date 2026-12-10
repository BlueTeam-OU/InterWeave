---
role: "p2p-network-dev"
class: workflow
topic: "git-apply-3way-stages-the-index"
description: "applying an agent's diff with git apply --3way stages every file; reset the index before committing per package"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c094f2988287d86a
---

## applying an agent's diff with git apply --3way stages every file; reset the index before committing per package

`git apply --3way <diff>` leaves every patched file STAGED. A per-package
loop of `git add <pkg>; git commit` then commits the whole index in the
first commit and the rest come out empty (j185, 2026-11-22: one
"transport-api" commit held 14 files across 8 packages; redone unpushed
with `git reset <base>`).

**Why:** one commit per package is a rule here (AGENTS.md §9), and the
mistake is silent: each later commit just reports "nothing to commit".

**How to apply:** after applying a collected diff, run `git reset -q`
(mixed, keeps the tree) before the per-package commits, and read
`git log --stat` of the range before pushing.

*Anchors: `AGENTS.md::Multi-package prompts`*

*Observed 2026-11-22 (p2p-network-dev)*
