---
role: "fabric-coordinator"
class: rationale
topic: "edge-hosting-move-owners-word"
description: "The owner's word of 2026-12-05 to move edge-hosting to fabric-h2 (ADR-064 rule 1's gate); the 11-26 parity word did not cover a move"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 69e9e8325992ee95
---

## The owner's word of 2026-12-05 to move edge-hosting to fabric-h2 (ADR-064 rule 1's gate); the 11-26 parity word did not cover a move

2026-12-05, in the coordinator's session (j715): the owner chose "move edge-hosting" — now,
agents directly in the VM (no container), keyring and agent id carried, not rotated. This is
the word ADR-064 rule 1 requires ("an agent moves there only on the owner's word"); the
2026-11-26 rule-18 parity word was about InterWeave as control's transport and did NOT cover
a move, so it was asked again rather than read into it.

No carry path existed: new_agent.py refuses --host for an already-placed login, and enrolling
a lineage login re-keys its store (runtime/provisioning/README "On another host" step 1).
Built by python-dev-04 as its j189 (REQUEST 01a245a7-3360). Plan j422 §3.4 still says
"rotate" — stale, the coordinator's to fix together with an ADR-064 amendment recording the
word. Transport and fabric-control keys are still re-minted on the target (rule 3).

2026-12-05 19:3xZ: the tool is in agent-fabric#787 (tools/fabric/move_agent.py), not runtime/provisioning.
Its dry-run from head 4a8aa6e2, run as the coordinator, reached both hosts and refused only
on fabric-h2's managed settings having drifted from main. The owner re-installs them
(runtime/hosts/README steps 10 and 22) AFTER the last merge the move needs, because any
merge to main drifts the snapshot again. I gave my word to arm #787 by REQUEST 01a247ac,
with P3s F3 (a ciphertext bundle file on the target), F11 and F12 deferred.

**Why:** a 26-day-old request read as "do it" would have run an unbuilt path that re-keys an
agent's store. **How to apply:** for any further agent move, check rule 1's word per move and
use the move tool (j189), never new_agent.py with a lineage login.

2026-12-07: #787 and #795 merged; the owner had re-installed (snapshot 124661778), yet a dry-run
from main 3b345feee refused again on one drifted path (session_proc.py, from #804) — a single
merge drifts it within a day. So the owner's install is the LAST step before the real run, asked
once together with the two under-minimum arming words the move needs (roster row, placement),
and never ahead of the slow work. j715 blocked on agent-fabric#807 (my one open PR there).

2026-12-07 later: #807 merged 03:47Z, no open agent-fabric PR of mine remains; j715 re-pointed to
agent-fabric (worktree agent-fabric-j715-edge-hosting-move, branch
develop-qzapp/user/feat/j715-edge-hosting-move-s13337 off origin/main) and relaunched there. Next:
the one ask to the owner (two arming words + the step-10 install), then dry-run, move, roster PR,
cut-over, placement PR, as j715's blocked-on note orders.

*Observed 2026-12-05 (fabric-coordinator)*
