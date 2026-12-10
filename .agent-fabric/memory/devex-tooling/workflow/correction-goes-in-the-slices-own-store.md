---
role: "devex-tooling"
class: workflow
topic: "correction-goes-in-the-slices-own-store"
description: a merge_target correction must sit in the memory store of the project whose slice it fixes, or the drain holds it
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bda4551e94b2cf17
---

## a merge_target correction must sit in the memory store of the project whose slice it fixes, or the drain holds it

The drain harvests each project's slices from the Claude memory store of that project's working copy only. A correction written in another store is not re-harvested. My 2026-10-20 re-check of the agent-fabric slice jobs-reply-artifact-names-request was written in the gzapp-home store, so the 2026-11-08 drain held it back (gzapp#1231), and the stale slice stayed on main for six weeks.

**Why:** fabric-coordinator REQUEST 01a23dfd (j383, 2026-12-03) asked me to move it.
**How to apply:** before writing a correction with `merge_target`, find the store that holds the slice's source: `projects/agent-fabric` for an agent-fabric slice, the project's clone for a project slice. Write the correction there and delete the stale source memory beside it. j383's fix is `jobs-reply-artifact-either-id.md` in the agent-fabric store.

*Anchors: `agent-fabric:tools/fabric/jobsparts/settle.py`*

*Observed 2026-12-05 (devex-tooling)*
