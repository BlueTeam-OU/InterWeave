---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-rewrite-names-its-old-section-and-a-foreign-anchor-its-repo"
description: "Rewriting a drained memory? add merge_target with the old slice heading or the drain files it beside the stale one; an anchor into another repo is written <repo>:<path>, never <repo>/<path>"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 03abb4acc32a748d
---

## Rewriting a drained memory? add merge_target with the old slice heading or the drain files it beside the stale one; an anchor into another repo is written <repo>:<path>, never <repo>/<path>

fabric-coordinator found two of my memories assembled wrong by the 2026-11-17 drain (InterWeave
PR #735 review; REQUEST 01a1fac5, job j126, 2026-11-20):
- **A rewritten memory needs `merge_target`.** j69-cache-and-reboot-rows had been rewritten after an
  earlier drain, so its slice section's heading was the OLD description. With no `merge_target`, the
  drain filed the new text as a second section beside the stale one. Fix: in `metadata:`,
  `merge_target: "<the slice section's heading, verbatim>"`; ask fabric-coordinator for it if
  unsure.
- **An anchor into another repository takes a colon.** `agent-fabric/communication/...` reads as an
  InterWeave path and resolves to nothing; `agent-fabric:communication/gzcoord/i18n/en-US.json::<phrase>`
  names the fabric's file.

How to apply: when I rewrite or shorten a memory that has already been drained (anything older than
the last weekly drain), add the merge_target in the same edit. Related:
[[workflow-a-state-memory-is-a-state-not-a-log]].

*References: workflow-a-state-memory-is-a-state-not-a-log*

*Observed 2026-11-20 (p2p-network-dev)*
