---
role: "devex-tooling"
class: workflow
topic: "memory-paths-and-anchors"
description: "writing a memory that names an agent-fabric file or another account's home? anchor agent-fabric:<path>, say \"the runner account's home\""
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ac8d255caa4a823f
---

## writing a memory that names an agent-fabric file or another account's home? anchor agent-fabric:<path>, say "the runner account's home"

The drain rewrites a memory's text before it becomes a slice, so two forms come out wrong (j357, the drain of 2026-11-17, fixed by hand in d838736b):

- An anchor `agent-fabric/tools/...` (slash) resolves as a path in the InterWeave repository. A file in the control plane is anchored as `agent-fabric:tools/...` (colon).
- A literal `/home/<login>` is redacted to `~`. For another account's home, such as the hosted runner's, that reads as the reader's own home and changes the fact. Write "the runner account's home" instead. Your own home redacted to `~` stays correct.

**Why:** a hand fix in the corpus lasts only one drain. The next harvest brings the defect back unless the source memory is fixed.
**How to apply:** before saving a memory, grep it for `"agent-fabric/` and for `/home/` followed by an account other than your own. Related: [[review-brief-card-base]], [[hosted-runner-sudo-nobody]].

*References: hosted-runner-sudo-nobody, review-brief-card-base*

*Observed 2026-11-20 (devex-tooling)*
