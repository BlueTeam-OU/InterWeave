---
role: "p2p-network-dev"
class: workflow
topic: "request-blocker-lags-the-reply"
description: "a job blocked --on-request resolves to the peer's job and stays blocked after the peer's REPLY; start it with --despite to arm"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 19a2d56cda6b0c08
---

## a job blocked --on-request resolves to the peer's job and stays blocked after the peer's REPLY; start it with --despite to arm

j281, 2026-12-13: I ran `fabric-jobs block j281 --on-request <my REQUEST id>` while waiting on architect-cto's arming word.
- The blocker resolved to the peer's own job (`job:architect-cto-01/j1112`, queued).
- It stayed "waiting" after their REPLY carrying `AUTHORIZES:` arrived.
- `fabric-pr arm` is refused while no job is active, and `fabric-jobs start` refused because of the stale blocker.

**Why:** the peer's job state lags its reply, so the blocker cannot see that the request was answered.

**How to apply:**
- Once the REPLY is verified, run `fabric-jobs start <id> --despite job:<peer>/<jN> "<request> answered by <reply id>"`.
- Then arm with `--authorization <reply id> --basis "..."` (`--basis` is required).
- See also [[arming-needs-a-codex-review-too]] and [[arm-through-arm-sh]].

*References: arm-through-arm-sh, arming-needs-a-codex-review-too*

*Anchors: `agent-fabric:bin/fabric-jobs::--despite`*

*Observed 2026-12-13 (p2p-network-dev)*
