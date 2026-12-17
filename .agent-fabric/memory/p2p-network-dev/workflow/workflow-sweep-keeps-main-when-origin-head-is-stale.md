---
role: "p2p-network-dev"
class: workflow
topic: "workflow-sweep-keeps-main-when-origin-head-is-stale"
description: "fabric-branches --sweep keeps `main` (and judges against the wrong base) when a clone's origin/HEAD points at a feature branch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - d7c474a88c718613
---

## fabric-branches --sweep keeps `main` (and judges against the wrong base) when a clone's origin/HEAD points at a feature branch

When `fabric-branches --sweep --all` keeps a clone's `main` or other
branches that are plainly merged, read `git symbolic-ref refs/remotes/origin/HEAD`
first: in j167 (2026-12-10) one clone's origin/HEAD pointed at another
agent's `for/` branch, so the sweep measured everything against it.

**Why:** the sweep takes the default branch from origin/HEAD, which a
clone records once and never refreshes by itself.

**How to apply:** `git remote set-head origin --auto`, then sweep again;
the re-sweep kept nothing. Related: [[clean-target-after-runs]].

*References: clean-target-after-runs*

*Anchors: `agent-fabric:tools/fabric/branches.py::origin/HEAD`*

*Observed 2026-12-10 (p2p-network-dev)*
