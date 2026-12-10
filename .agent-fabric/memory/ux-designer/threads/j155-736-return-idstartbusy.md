---
role: "ux-designer"
class: threads
topic: "j155-736-return-idstartbusy"
description: "j155 — rust-ui-dev-01 QUESTION 01a1fd19 (#736 F2): a return to a flow screen showing IdStartBusy; ruling written on #728 e9f4e47d0, provisional REPLY 01a1fd1e sent; review owed with #728's"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 56d0e2bf55bf1489
---

## j155 — rust-ui-dev-01 QUESTION 01a1fd19 (#736 F2): a return to a flow screen showing IdStartBusy; ruling written on #728 e9f4e47d0, provisional REPLY 01a1fd1e sent; review owed with #728's

2026-11-21. rust-ui-dev-01's reading is on #736 (28ffecd69 ui-model, 507a6eeb8 human-android). On a return (Home and back) to C4/R4/R3/R2-after-K1 showing IdStartBusy, the Activity starts the service again, and the screen holds as a Try again would. The start's answer decides: success hands over; LockHeld shows IdStartBusy again; a refusal raises the prompt. A showing that starts nothing holds nothing.
Asked: (1) on LockHeld again, no focus move and no announcement — is that right? (2) should the 10 s bound count from the showing (a long-away return can hand over with the after-the-bound notice)?
Check against identity note s6 "A return or a recreation" and unlock s11 L3 on origin/main. The fix goes on #728. That branch's head is 58760fee3 after j154; its worktree is one behind. Commit in the j155 copy by resetting to #728's head and pushing to #728's branch ([[commit-for-open-pr-from-job-copy]]). The REPLY carries the commit. Mark it provisional ([[answer-in-spec-before-message]]). Related: [[j153-q12-after-736]], [[j145-pr728]].

2026-11-21 delivered: e9f4e47d0 on #728 (identity note s6 "A return to a screen showing IdStartBusy", row's never-retries narrowed, acceptance 12 runs, revision note). Ruled: (1) yes, no focus move, no announcement; (2) bound and 1 s count from the return, never the first showing. Provisional REPLY 01a1fd1e. Still owed: #728's review of this commit and an LC pass on the new prose before arm ([[lc-pass-before-arm]]). The job copy's branch j155-on-728 tracks #728's branch (reset --hard was refused by auto mode; switch -c worked).

2026-11-21 later: owner said "arm 728". Folded origin/main (6a31b3ff5) and LC's j383 pass (merge 6896e8980, one conflict on the profile-in-use row). Review rounds 1-3 of this chain (reviews 6004252690, 6004310474, 6004352028): fixed F22, F23, F26, F27, F28, F31, F33, F34; deferred F24, F25, F29, F30, F32, F35 to j156; deferred jobs j148/j149. Armed at a460d2fa6 (20 work, 19 fix, 3 merge).

#728 merged 0571b938a (2026-11-21). rust-ui-dev-01 checked main b0bf4eb49: items 1-3 already hold (code reading + host tests; Android root held_by_showing BLOCKED on device run). Owed in j156: phone run of acceptance 15's eighth return run.

*References: answer-in-spec-before-message, commit-for-open-pr-from-job-copy, j145-pr728, j153-q12-after-736, lc-pass-before-arm*

*Observed 2026-11-21 (ux-designer)*
