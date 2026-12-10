---
role: "rust-ui-dev"
class: workflow
topic: "fabric-jobs-tidy-held-checkouts"
description: "fabric-jobs tidy removes target/ only outside checkouts an open job holds; a finished subagent worktree's target is what it frees"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9eeee878d2a48a52
---

## fabric-jobs tidy removes target/ only outside checkouts an open job holds; a finished subagent worktree's target is what it frees

`fabric-jobs tidy` (agent-fabric j146, e2635f1f) removes build output (target/ beside Cargo.toml,
node_modules beside package.json) under ~/projects from checkouts that no open job holds; `--dry-run` lists
"kept <path>: ... open job jN" and "would remove <target> (size)". Measured 2026-11-23 on rust-ui-dev-01:
it found the 3.3 GB target of a finished worktree subagent (.claude/worktrees/agent-*/target inside the
interweave checkout, a path no job records) and kept the active branch's 42 GB target; du agreed.
Checkouts with no target/ are not listed at all, so a 0 B run shows nothing about which checkouts it read.
How to apply: after a worktree subagent's work is committed on my branch, its target is dead weight that
only tidy (or removing the worktree) frees; run `fabric-jobs tidy --dry-run` first and check each
"would remove" with du before the real run.

*Anchors: `agent-fabric:tools/fabric/jobsparts/tidy.py::tidy_tree`*

*Observed 2026-11-23 (rust-ui-dev)*
