---
role: "fabric-coordinator"
class: workflow
topic: "arming-word-arrives-as-reply"
description: "when a PR under the work-commit minimum waits on architect-cto, the word is a REPLY with AUTHORIZES; find it with gzcoord-inbox --history"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - a00c31feab64c24f
---

## when a PR under the work-commit minimum waits on architect-cto, the word is a REPLY with AUTHORIZES; find it with gzcoord-inbox --history

A PR under the minimum (InterWeave #735, 2 work commits of 8) waits on a REQUEST to architect-cto; the job's blocker repoints to their job (j801) and clears when it closes, but the clearing says nothing about the answer. The answer is a REPLY whose metadata carries `AUTHORIZES: <repo>#<n>@<sha>`: `gzcoord-inbox --history` lists it, `--replay <id>` shows it. Check the sha is still the head, then `fabric-pr arm <n> --authorization <id>`, plus `--defer "<head8>:F<n>" "<why>"` for any finding the reply accepts as deferred. After the arm, `fabric-pr gate` shows `armed=no queue=1` — GitHub clears auto-merge once queued; that is not a disarm.

*Anchors: `agent-fabric:tools/fabric/github/arm.py::--authorization`, `agent-fabric:tools/fabric/gzcoord/inbox.py::--history`*

*Observed 2026-11-21 (fabric-coordinator)*
