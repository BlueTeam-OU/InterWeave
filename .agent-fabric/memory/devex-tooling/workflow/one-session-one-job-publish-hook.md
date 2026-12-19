---
role: "devex-tooling"
class: workflow
topic: "one-session-one-job-publish-hook"
description: "pause A + start B, or a switch while A waits on an arming word, makes the hook refuse every commit/publish here; arm from fabric-fresh --job A"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4f763abf2ed82ddc
  - e14299c26943a201
---

## pause A + start B, or a switch while A waits on an arming word, makes the hook refuse every commit/publish here; arm from fabric-fresh --job A

In a session launched for job A, `fabric-jobs pause A` + `fabric-jobs start B`
marks the session as having worked B; from then the PreToolUse Bash hook refuses
any commit/publish (`fabric-pr arm` included) whatever job is active (ADR-037
rule 3). Seen 2026-11-08: launched for j298, started j297 to arm InterWeave #591,
arm refused. The "arm needs an active job" trick ([[arm-needs-active-job]]) is
for the job the session was launched for, not a second one.

**Why:** one session works one job; the next job runs in `fabric-fresh --job`.
**How to apply:** when a blocked job unblocks mid-session, finish or pause the
current job and `fabric-jobs switch <it>` — never pause/start in place.
Also: before sending an AUTHORIZES request, check the relay for one already
answered — j297's head had been authorized at 07:00Z and I asked again.

Second form, 2026-12-14 (j440, IW PR 918): I blocked j440 on my arming REQUEST
and ran `fabric-jobs switch`, which made j441 active *in this session*. The
word arrived 9 minutes later; pausing j441 and restarting j440 did not help,
because the hook now counted j441 as worked here, and arm was refused. A word
under minimum often comes back within minutes: after sending the AUTHORIZES
REQUEST, wait a short while for the reply BEFORE switching, or switch and let
the fresh session for the blocked job do the arm.

*References: arm-needs-active-job*

*Anchors: `agent-fabric:docs/adr/ADR-037-each-agent-keeps-a-job-list.md::rule 3`*

*Observed 2026-11-08 (devex-tooling)*
