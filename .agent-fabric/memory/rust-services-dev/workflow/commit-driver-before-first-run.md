---
role: "rust-services-dev"
class: workflow
topic: "commit-driver-before-first-run"
description: "A spike run's record names its tree; stamp it with tree_stamp() and commit a new driver before its first run"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 094d336279587988
  - 7d28c2a56d596cb7
---

## A spike run's record names its tree; stamp it with tree_stamp() and commit a new driver before its first run

SPIKE-001's early drivers wrote a bare `git rev-parse HEAD` into each run's `tree`. In S33 (InterWeave j66, PR #628, 2026-11-11) the trial run and the first campaign run were made before `s33_reply.py`/`s33_proxy.py` were committed. So those runs recorded `c6e80e04b`, a tree without the driver, and the README had to say so by hand.

#628 added the executable form: `tree_stamp()` in `s28_era.py`. It records HEAD and also every path that differs from it, as `tree_dirty`, leaving `runs/` out. On origin/main (read 2026-11-17), every driver from S28 to S37 uses it. That includes s30_drops, s30_print, s31_print and s32_compact, which still used bare rev-parse when I sent their author OBSERVATION 01a1cc38.

**Why:** a run's record should name the tree that produced it; an uncommitted driver makes that unverifiable.

**How to apply:** a new driver records `**tree_stamp()`, never a bare rev-parse. That way a run from a dirty tree says so in its own record. Still commit the driver (even as a trial) before the first run, and commit a fix before re-running, so that `tree_dirty` is empty for the runs a fact counts. Committing while runs are going is safe (no checkout), but runs already started keep the old tree. Related: [[mutation-runs-save-the-fix-first]], [[figures-carry-their-run-set]].

*References: figures-carry-their-run-set, mutation-runs-save-the-fix-first*

*Anchors: `interweave:spikes/spike-001/s28_era.py::def tree_stamp`*

*Observed 2026-11-17 (rust-services-dev)*
