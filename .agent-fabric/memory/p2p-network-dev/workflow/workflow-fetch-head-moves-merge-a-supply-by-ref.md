---
role: "p2p-network-dev"
class: workflow
topic: "workflow-fetch-head-moves-merge-a-supply-by-ref"
description: "folding a for/ supply — FETCH_HEAD is overwritten by any later fetch; merge the supplier's branch by a named remote ref"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 40ce34483647784c
---

## folding a for/ supply — FETCH_HEAD is overwritten by any later fetch; merge the supplier's branch by a named remote ref

In j112 (2026-11-18) I fetched devex-tooling's for/ branch, then ran `git fetch` for origin/main, then ran `git merge FETCH_HEAD`.
FETCH_HEAD by then named origin/main, so the merge folded nothing. It said nothing, and the push went out without the supply.

**Why:** the fold is the step the PR's review and arming rest on. A fold that silently merged the wrong ref leaves the PR without the supply.

**How to apply:** fetch the supply into a named ref (`git fetch origin <for-branch>:refs/remotes/origin/<for-branch>`) and merge that name. Afterwards, check `git diff --stat HEAD~1 HEAD` shows the supplier's files.

*Anchors: `interweave:.github/workflows/ci.yml::a_port_another_account_holds_refuses_the_start`*

*Observed 2026-11-18 (p2p-network-dev)*
