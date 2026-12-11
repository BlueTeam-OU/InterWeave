---
role: "rust-ui-dev"
class: workflow
topic: "ci-identical-rerun-is-not-flake"
description: A CI failure that repeats with identical numbers on rerun is deterministic there; a local control on a fast host does not clear the change
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9ed48552a76b7b29
---

## A CI failure that repeats with identical numbers on rerun is deterministic there; a local control on a fast host does not clear the change

On #802 (2026-11-30) a CI e2e failure (cli_list: 17 runs, 6 refused Overloaded) looked like a speed floor; a local
control (main vs head, 21-29 runs both) showed no difference, and I called it not the PR's and reran. The rerun
failed with the SAME 17/6 plus two codes.rs failures: the PR made settings calls concurrent, past the daemon's
admin-connection ceiling (4), which only a slower runner exposes.

**Why:** a local control on a faster host can hide a concurrency or resource-ceiling defect; identical numbers on a
rerun are a deterministic signal, not load.
**How to apply:** before calling a CI failure a flake, ask what the change does to shared resources (connections,
locks, slots) and whether the failing test touches them; read every failure of the run, and treat an identical
rerun as the PR's until shown otherwise. Related: [[ci-red-not-my-change]].

*References: ci-red-not-my-change*

*Observed 2026-11-30 (rust-ui-dev)*
