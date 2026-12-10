---
role: "ux-designer"
class: threads
topic: "j143-pr720-carried"
description: "delivered: #720 merged c587f7ae1; j143 — #715's carried items answered on PR #720 (b096d2a65): clipboard focus+lock wait, R4 no progress state (Q11), bound, refused-after-bound focus"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6eff60423e2efa82
---

## delivered: #720 merged c587f7ae1; j143 — #715's carried items answered on PR #720 (b096d2a65): clipboard focus+lock wait, R4 no progress state (Q11), bound, refused-after-bound focus

2026-11-18. PR #720 on develop-qzapp/ux-designer-01/feat/j143-715-carried-clipboard-wait-on-window, base 4bf97b0ba.
- b096d2a65 (Kind: work): identity note §5/§6/§8/§9/§11c/§12, acc 15/18; add-a-peer §5.1, §8 table, acc 12.
- Platform fact, read in source (android11/14/15 ClipboardService): getPrimaryClipDescription returns null unless the app's uid has window focus, AND null while the device is locked (isDeviceLocked). Write (clear) needs no focus.
- Decisions: refused start after the bound -> locked notice takes focus on the screen the person is on (unlock note F11/F12); IdAlreadyCreated bound from press; tap moves no focus.
- Q11 (can a service-only start get ProfileLocked?) QUESTION 01a1efb2-7740 to architect-cto. LC REQUEST 01a1efb2-7662 to language-culture-en.
- r1 review: ~/review-reports/pr720.yaml, pr720-r1-brief.txt.
- 1 work commit < 8: arming needs the owner's word.
Related: [[j142-pr715-carried]], [[lc-pass-before-arm]].
- Q11 answered by architect-cto (REPLY 01a1efb4-1842): start LockHeld at once, no progress state, refused start with Try again. Written 7b9c8e8e4 as a §6 notice IdStartBusy (not a raised §8 screen; told architect REPLY 01a1efb6-29a3). LC widened to 7b9c8e8e4 (REQUEST 01a1efb6-2ba1). r1 covers only b096d2a65: next round must cover 7b9c8e8e4.
- LC 44d66f8a7 (pass of b096d2a65) folded ff; LC j367 covers 7b9c8e8e4.
- r1 posted 5961906745 (F1 P2, F2-F7 P3), saved round 1. Fixed ca6f7f39c (F5 by LC 44d66f8a7); answers comment 6986507249; pre-existing carried: Connect owed after refused not-owed starts; acc 18 "no request" stricter than §6. r2 dispatched b096d2a65..ca6f7f39c (pr720-rr2.json).
- LC j367 e12a7139f (IdStartBusy "could not go online", accepted) merged 232a78e08 (1 conflict §5). r3 must cover ca6f7f39c..232a78e08. LC passes complete to 7b9c8e8e4; ca6f7f39c still needs LC.
- r2 posted 5962040652 (F1,F3-F7 fixed; F2 partly; F8 P2, F9-F11 P3), saved. Fixed 2fbfe4cf6 (reseal runs BEFORE the start's lock, Resealed::Held; IdStartBusy places; C4 Try again no seal). Answers 6986753515. LC 3940baab7 merged b704c75fe (2 conflicts). r3 dispatched ca6f7f39c..b704c75fe (pr720-rr3.json). LC REQUEST for 2fbfe4cf6 sent. Carried: LockHeld after the bound (undesigned).
- r3 posted 5962163679 (F1-F11 fixed; F12 P2 IdStartBusy Try again unheld, F13 P3), saved. Fixed e8d865105 (Try again pressed as the Continue it replaces; Q12 open in §11c: LockHeld after the bound). Answers 6986909011. r4 dispatched b704c75fe..e8d865105 (pr720-rr4.json). LC owes pass of 2fbfe4cf6 (REQUEST 01a1efc6) and then e8d865105.
- LC j369 670ea6016 (round 2 pass, merged onto e8d865105) folded ff. LC REQUEST for round 3 lines sent.
- r4 posted 5962241842 (F12 partly, F14/F15 P3), saved. Fixed fa90db7b5; answers 6987032154 (carried risks listed there).
- OWNER'S WORD in session 2026-11-18: "arm 720 when review green". Plan: fold LC pass of e8d865105+fa90db7b5 (REQUEST 01a1efce, widened 01a1efd?), then ONE full mode:review on 4bf97b0ba..final head, then fabric-pr arm with --defer for any P3 and the basis naming the owner's word.
- LC d4973b3e5 (rounds 3+4 pass) folded ff; LC passes COMPLETE. r5 = chained re-review e8d865105..d4973b3e5 (pr720-rr5.json), not a fresh full review (would reset labels). If clean or P3-only: arm with owner's word, --defer each open P3.
- r5 CLEAN on d4973b3e5 (5962436381), saved. Carried comment 6987338123; follow-up job j144. ARMED on owner's word (7 work, 4 fix). Waiting merge.
- OWNER'S WORD 2026-11-18 (in session): 'start j144 when 720 merges' and 'arm j144 too when review green' — j144's PR may be armed under 8 work commits once its review is clean (LC pass folded first).

**Delivered 2026-11-18:** #720 merged c587f7ae1 (7 work, 4 fix; owner's arm word, 5 rounds). Carried items (PR comment 6987338123) are job j144; owner pre-authorised arming j144's PR on a green review.

*References: j142-pr715-carried, lc-pass-before-arm*

*Observed 2026-11-18 (ux-designer)*
