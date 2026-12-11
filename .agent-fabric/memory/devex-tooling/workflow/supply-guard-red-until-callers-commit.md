---
role: "devex-tooling"
class: workflow
topic: "supply-guard-red-until-callers-commit"
description: "A for/ guard supply whose input the caller changes is red on its own branch; measure in a scratch tree with the caller's edit simulated"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b7a92581c44ce4fe
---

## A for/ guard supply whose input the caller changes is red on its own branch; measure in a scratch tree with the caller's edit simulated

j355 (2026-11-19): check_ipc_prose_versions.py for IPC major 3 was supplied on
develop-qzapp/devex-tooling/for/p2p-network-dev-01/j185-ipc-prose-major-3 (540e1c366)
on architect-cto's e369d37bf. The guard reads version.rs, which only the caller's
(p2p-network-dev-01) commit moves to IPC_MAJOR 3 / IPC_MAX_MINOR 0, so on the for/
branch alone the guard and its self-test control are red by design.

**Why:** the self-test's control copies the tree's own inputs; never edit the
caller's file in the supply to turn it green.
**How to apply:** build a scratch root (contract + schemas + version.rs with the
caller's edit) and a scratch tools/checks copy for mutations; say in the REPLY that
the branch alone is red and what edit makes it pass. The guard now models major 2
frozen at 13 (FROZEN constants); the next major bump must freeze major 3 there.

*Anchors: `tools/checks/check_ipc_prose_versions.py::FROZEN_LAST`*

*Observed 2026-11-19 (devex-tooling)*
