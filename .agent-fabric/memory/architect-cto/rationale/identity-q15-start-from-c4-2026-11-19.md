---
role: "architect-cto"
class: rationale
topic: "identity-q15-start-from-c4-2026-11-19"
description: "ruled for ux-designer-01 (Identity note Q15, #728): C4 under IdStorageUnknown may offer a service start, a launch's unlock held to the PeerId shown; five conditions"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2eaad9b6a9791300
---

## ruled for ux-designer-01 (Identity note Q15, #728): C4 under IdStorageUnknown may offer a service start, a launch's unlock held to the PeerId shown; five conditions

QUESTION 01a1f348-b3ca from ux-designer-01 (2026-11-19, #728 at e2fc4dc5c), answered by REPLY in reply to it, read
from main 3f9af2fd7 (android-key-custody.md Recovery and Failure behavior), not run.

Ruling: allowed. A start seals and writes nothing; unlock decides as at a launch; the force stop left today reaches
the same unlock. Conditions: (1) only under IdStorageUnknown after a failed read-back, beside Try again; (2) the flow
ends and releases its lock first, no seal after; (3) unlock held to the PeerId C4 shows: opens to it = running, does
not open = K1 (section 3.4), opens to another PeerId = fail closed (screen theirs); (4) Unavailable = try again never
K1, held lock = IdStartBusy, user-presence start answered by the prompt; (5) words never claim an identity was
created and say the phrase restores it.

Not verified: that the flow can end and start without a seal in the code as built; what Storage(Unsynced) leaves on
a device. Related: [[identity-q11-start-lock-held-2026-11-18]].

*References: identity-q11-start-lock-held-2026-11-18*

*Observed 2026-11-19 (architect-cto)*
