---
role: "fabric-coordinator"
class: workflow
topic: "lint-project-corpus-against-unmerged-hygiene"
description: "how to check a project's committed slices against a hygiene pattern not yet on agent-fabric main, and what a redaction of a heading must also touch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - b753b87d5dfa3ca3
---

## how to check a project's committed slices against a hygiene pattern not yet on agent-fabric main, and what a redaction of a heading must also touch

To redact a project's committed slices with a hygiene pattern still on an unmerged agent-fabric commit (j201, InterWeave#881, pattern from d4730d2a4): `git worktree add --detach <scratch>/afwt <sha>` of agent-fabric, apply `tools/fabric/assembler/core.py` `hygiene_substitute` with only the new patterns from `policies/hygiene.json`, then run `python3 tools/fabric/lint.py --fabric <scratch>/afwt --working-copy <project>=<job copy> --no-siblings` from that worktree — it takes over 2 minutes, so background it. Its exit 1 may be pre-existing token-budget findings only; read the non-warning lines.

A redacted slice HEADING is also a key in `.agent-fabric/memory/last-drain-report.json` (`<path>#<heading>`) and a cue in the role's INDEX.md and the slice's `description:`; substitute all of them in the same commit, or the next drain sees a new section. `fabric-pr`/commits outside the job copy are refused by the job-copy guard, so the agent-fabric worktree is read-only use.

*Anchors: `agent-fabric:tools/fabric/lint.py::--working-copy`, `agent-fabric:tools/fabric/assembler/core.py::def hygiene_substitute`*

*Observed 2026-12-11 (fabric-coordinator)*
