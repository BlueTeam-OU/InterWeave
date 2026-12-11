---
role: "rust-ui-dev"
class: workflow
topic: "deliver-after-review-not-at-open"
description: "fabric-jobs deliver takes the job out of active; post-review and pushes are then refused until fabric-jobs start"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6bda2d45a88a6bf6
---

## fabric-jobs deliver takes the job out of active; post-review and pushes are then refused until fabric-jobs start

On #838 (2026-12-05) I ran `fabric-jobs deliver j205 pr:...#838` right after opening the PR. The job left `active`, and the next `fabric-pr post-review 838` was refused by the PreToolUse hook ("This session worked job j205, which has left active ... run fabric-jobs switch").

**Why:** the hook allows a commit or publish only while a job is active; delivered counts as left.

**How to apply:** deliver a job only when its PR needs nothing more from me (reviewed clean and armed). If delivered too early: `fabric-jobs retract <id> <artifact>` and then `fabric-jobs start <id>` (no reason argument) bring it back to active.

*Anchors: `agent-fabric:bin/fabric-jobs::deliver`*

*Observed 2026-12-05 (rust-ui-dev)*
