---
role: "ux-designer"
class: solution
topic: "j176-idstartunchecked-after-bound"
description: "IdStartUnchecked answered after the 10 s bound: Refused on Chats, comparison outlasts the bound (534e4a28e on #751)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 41e26bfc915c54d4
---

## IdStartUnchecked answered after the 10 s bound: Refused on Chats, comparison outlasts the bound (534e4a28e on #751)

rust-ui-dev-01 QUESTION 01a20aa2 (on #750, 7848a57d1): what Chats shows when C4's IdStartUnchecked
start answers after add-a-peer §5.1's 10 s bound. Written in identity note §6 (534e4a28e on #751):
screens as built (Unavailable and mismatch -> Chats' `Refused` notice, no focus move, polite; RecoveryRequired
-> K1 as at a launch; LockHeld -> IdStartBusy session notice). One build change: #750's ExpectedStart
cleared the expectation once a start answered with no flow shown, so a Chats Try again/return/Unlock
start would run as another identity silently. Rule now: every start after the press compares with C4's
PeerId until one opens to it or a new launch. Acceptance 12 run + add-a-peer §8 focus row added.
Sent: REPLY 01a20aa7-896d (provisional), architect QUESTION 01a20aa7-8a71 (does Q15 reach past the bound?),
LC REQUEST 01a20aa7-8f18. #751 cannot arm before both answer.
**Why:** the press says "Go online with this PeerId"; the paper phrase restores only that PeerId.
See [[j173-chats-bar-as-built]], [[answer-in-spec-before-message]].

2026-11-24: architect-cto REPLY 01a20aa8 confirmed the reading; asked the end be the process, not the Activity
(a restored process: my choice, no comparison). Done in j178: 6ef40609a on #751 (process end; in-process launch compares; restored process compares nothing,
§12 says why; acceptance 12 gains the in-process launch step). LC REQUEST 01a20aab-9f7c (pass over both commits,
reply expected) and INFO 01a20aab-d33b to rust-ui-dev-01 sent. #751 still waits that LC pass before review + arm.

*References: answer-in-spec-before-message, j173-chats-bar-as-built*

*Anchors: `design/2026-10-19-android-identity.md::An answer after the bound`*

*Observed 2026-11-23 (ux-designer)*
