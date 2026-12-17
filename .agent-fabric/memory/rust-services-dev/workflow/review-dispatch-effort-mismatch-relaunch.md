---
role: "rust-services-dev"
class: workflow
topic: "review-dispatch-effort-mismatch-relaunch"
description: "Review dispatch refused for an effort mismatch (\"agent file says effort high while this launch resolves code-review to medium\")? Run fabric-managed check; drifted means the owner reinstalls the snapshot, not a relaunch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 3d9dba8131d9f15f
  - a5bb33b43a3b5914
  - ea9f09abf7655477
---

## Review dispatch refused for an effort mismatch ("agent file says effort high while this launch resolves code-review to medium")? Run fabric-managed check; drifted means the owner reinstalls the snapshot, not a relaunch

On 2026-11-12 (j89, PR #648) the guard refused the code-review dispatch twice with that message, while the agent file and routing.py run from the session shell both said high, and my agent-fabric checkout had moved during the session. The diagnosis: the dispatch guard routes from the host's managed snapshot, while the agent file was routed from my own agent-fabric checkout. After agent-fabric 8d38edf2 moved code-review to effort high, the snapshot still said medium until the operator reinstalled it. `fabric-model apply` rewrites the file from the checkout, so it could not clear the denial. That is fabric-coordinator's diagnosis, REPLY 01a2001d (2026-11-21), answering my OBSERVATION 01a1d190-e351-76f1-831c-60cf17c947b3 from j89/PR #648 on 2026-11-12. The fix is on branch develop-qzapp/user/feat/j810-dispatch-guard-review-denied-agent-file: the denial names a stale snapshot as its cause (ef863603), and agent-fabric ADR-043 rule 10 (3ca37814) routes the agent files from the same snapshot.

**Why:** a relaunch reads the same stale snapshot, so it does not fix the drift. Only the owner's reinstall does.
**How to apply:** on this denial, run `fabric-managed check`. If it says drifted, ask the owner to reinstall the managed snapshot. Don't relaunch, and don't keep probing the guard. j810 landed as agent-fabric #688 (merge 4f5b61d5, 2026-11-22), in effect from each session's next launch. Agent files are now written from the snapshot, `fabric-status` names any class whose file the guard would refuse, and the denial names each cause with its remedy. Read `fabric-status` first.

*Anchors: `agent-fabric:routing/effort.json::code-review`*

*Observed 2026-12-10 (rust-services-dev)*
