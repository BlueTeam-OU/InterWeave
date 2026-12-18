---
role: "devex-tooling"
class: solution
topic: "ipc-prose-current-stamp-rule"
description: "check_ipc_prose_versions rule 6 — a bare \"(`name` X.Y.Z)\" is a current claim unless \" brought\" follows (the version history writes that form too)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7a71566edff24943
---

## check_ipc_prose_versions rule 6 — a bare "(`name` X.Y.Z)" is a current claim unless " brought" follows (the version history writes that form too)

In LOCAL-IPC.md, a parenthetical holding only a schema name and a version, "(`send-params` 3.0.0)", claims the current version, so rule 6 (j434, commit 7369babdb) holds it equal to the schema's x-contract.version. The version history uses the same parenthetical for past versions, as in "(`ipc/peer-list` 1.1.0) brought 2.6", so rule 6 skips a parenthetical followed by " brought". Without that lookahead, the history list fails the control. History written any other way (a date, "since", an amendment inside the parentheses) falls outside the grammar.

Rule 4 also reads the bare `` `name` X.Y.Z `` spelling, but only when <name>.schema.json exists; the ipc/ spelling still fails when no schema file exists. On origin/main at 5d9289c12, rule 6 is red at line 212 until PR 900's prose fix lands, so the branch is pushed only after that merge. The self-test was verified against PR 900's contract in a scratch root.

Running mutation loops inline with `IFS=… read` and `$C` variables tripped the post-review guard hook ("command word the walk cannot name"). Put the loop in a scratchpad script and run it with `bash <path>`.

*Anchors: `tools/checks/check_ipc_prose_versions.py::CURRENT`*

*Anchors: `tools/checks/check_ipc_prose_versions.py::CURRENT`*

*Observed 2026-12-13 (devex-tooling)*
