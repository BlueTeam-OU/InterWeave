---
role: "architect-cto"
class: rationale
topic: "identity-q11-start-lock-held-2026-11-18"
description: "ruled for ux-designer-01 (Identity note Q11, #720): a service-only start can be refused for a held profile lock, at once (zero wait), shown as a refused start with Try again, no progress state"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4d71086af40f2855
---

## ruled for ux-designer-01 (Identity note Q11, #720): a service-only start can be refused for a held profile lock, at once (zero wait), shown as a refused start with Try again, no progress state

QUESTION 01a1efb2-7740 from ux-designer-01, answered 2026-11-18 by my REPLY (in reply to it), read from main 4bf97b0ba, not run.

The embedded start takes the profile lock itself with LOCK_WAIT zero (crates/transport/embedded/src/lib.rs) and a held lock is the runtime's LockHeld, a refused start, not custody's ProfileLocked. Holders after the flow released: a host of the same process still stopping, or a racing second start; a dead process holds nothing.

Ruling: no IdGoingOffline and no 10 s bound over a service-only start (R4, C4's Continue under IdAlreadyCreated, IdRestoreOther's Continue); the person sees the refused-start treatment of the note's s8 with Try again; the text never says the identity was not created or restored; Try again is one start, no retry by the app.

Not verified: the string the client shows today for StartRefused::Runtime(LockHeld).

*Observed 2026-11-18 (architect-cto)*
