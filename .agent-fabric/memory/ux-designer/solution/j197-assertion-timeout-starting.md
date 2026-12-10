---
role: "ux-designer"
class: solution
topic: "j197-assertion-timeout-starting"
description: "j197 timed-out advertise assertion reads Starting between attempts; written ae39cbd16 on #773, REPLY 01a2171f sent; LC REQUEST 01a21720 owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8e1f9376af63e85f
---

## j197 timed-out advertise assertion reads Starting between attempts; written ae39cbd16 on #773, REPLY 01a2171f sent; LC REQUEST 01a21720 owed

rust-ui-dev-02 asked (QUESTION 01a2170c): when set_advertise(false) times out, the client takes no lease and retries on the lost-session timer. What does the row read between attempts? The answer: Starting, unbroken. No Try again, no words of its own, and no focus move. Reconnecting is the client's session state and is not shown. Try again belongs only to an answered refusal (NotHidden). A retry that Try again began keeps its Starting form (Try again disabled, with progress) until an attempt is answered.
Written in identities §5.2's Starting item plus a check in acceptance 15: commit ae39cbd16 on PR #773, 2026-11-26. REPLY 01a2171f was sent to rust-ui-dev-02 (still provisional until the review and LC pass are done). The LC pass was asked as REQUEST 01a21720 (in reply to 01a2171d). The mechanism is architect-cto's REPLY 01a216e9 item A.

*Observed 2026-11-26 (ux-designer)*
