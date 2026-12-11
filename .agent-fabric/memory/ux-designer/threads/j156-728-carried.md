---
role: "ux-designer"
class: threads
topic: "j156-728-carried"
description: "j156 — j311 dep e78449f49, LC folded, Q3 ruled 5c6538aed, LC Qs 047748376; waits LC j397 then re-review; #728's carried F24/F25/F29/F30/F32/F35 + Interruptions qualifier + ConnectStarting risk, written on #738 (8f0351504, 346acfd9e…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a7365c21ae51c711
---

## j156 — j311 dep e78449f49, LC folded, Q3 ruled 5c6538aed, LC Qs 047748376; waits LC j397 then re-review; #728's carried F24/F25/F29/F30/F32/F35 + Interruptions qualifier + ConnectStarting risk, written on #738 (8f0351504, 346acfd9e, eae1039b4); waits LC 01a1fd9f, then review

2026-11-21, on PR #738 (branch develop-qzapp/ux-designer-01/feat/j153-q12-after-736-decide-whether-foreground; 4 work commits, unarmed, unreviewed).
- F24 decided as "design it": a recreation keeps focus on the control that had it (Chats/conversation and flow screens; Android keeps a focused view through a configuration change). Identity §12's "focus after a recreation is the build's" item dropped; Chats recreation variant now checks focus. Risk: buildability unconfirmed — INFO 01a1fda0 to rust-ui-dev-01 asks to say if not buildable.
- F25: The hold says the retry after IdStartUnchecked repeats the PeerId comparison; tenth return run, blocked like acceptance 12's comparison run.
- F35: ninth run "answers as started and both reads empty".
- add-a-peer: Interruptions qualifier, §8 return row names the mismatch result, §9 ConnectStarting row names the retry.
- Migration F29 (late-banner row wins), F30 (§5 session notice under the dialog; focus to that notice after the refused OK; acceptance 8 second run, 9 rewritten).
- Identities F32: acceptance 26 measures the fit and asserts the layout it asks for.
LC REQUEST 01a1fd9f covers #728's 6a31b3ff5..a460d2fa6 (minus LC's j383 merge) and #738's range; earlier REQUEST 01a1fd96 covers 6874e04ce. 2026-11-21 11:35Z INFO 01a1fde3 (rust-ui-dev-01): F24 not buildable on identity flow screens yet — a recreation (locale change; not in configChanges) restarts the flow at Welcome (onboard.rs ONBOARDING thread_local, l.691), queued as their j311; Chats/conversation not checked. Owed on #738 after the LC fold (not mid-pass): write the dependency into identity §6/§12 with the acceptances it blocks (flow-screen recreation focus blocked on j311; Chats variant stands), per [[spec-cites-only-recorded-methods]].
2026-11-22 19:05Z: LC pass ARRIVED (REPLY 01a2027b-09b0, j391): one commit 6374c7046 on origin/develop-qzapp/language-culture-en/for/ux-designer-01/j391-english-pass, parent eae1039b4 (#738 head) — ff-only fold. I read the word diff: conditions whole; the "Only one start" second-pass edit ("leaving the app stops the service, and a start that has not answered by then ends with the service") IS my rule. LC's untouched suggestion "refused as soon as the start takes its lock" -> "as soon as it tries to take the lock" (identity profile-in-use row, add-a-peer §5.1): carry, not on #738.
Next: fold LC, blind review of #738 whole, arm only on owner's word (under 8). Related: [[j155-736-return-idstartbusy]], [[j153-q12-after-736]], [[lc-pass-before-arm]].
- 2026-11-22 ~19:55Z (j156 session): LC j391 was already folded. Wrote the j311 dependency as e78449f49 (§6 The hold, revision note, acceptance 15's sixth return run, acceptance 12's R2 recreation run). Folded LC j395 b8dcfeed4 as 3791a7ed7 and LC's pass of e78449f49 (084b6574a) as af449e7b9. j148's Q3 ruling went in as 5c6538aed. LC's two questions are answered in §6 as 047748376: the return's launch start can meet the stopping lock and then shows the session notice; the retry sentences name their exception. QUESTION 01a204cf-b741 to rust-ui-dev-01 asks whether that order can happen (if it cannot, drop the sentence). The LC pass of 5c6538aed and 047748376 is REQUEST 01a204ce-8bd7, their j397.
- Carried to the next batch, NOT #738: LC's cold-read findings on add-a-peer §5.1's exceptions after "The return is then a new launch", acceptance 15's busyStarts sentence, and the notice's §3 "until the person presses OK" beside a refused delete. Also LC's "refused as soon as it tries to take the lock".
- Next: fold j397, re-review #738 (fabric-review next ~/review-reports/pr738-rr1.json, or a fresh brief from pr738.yaml), post it, and arm at >=8 work (12 now) once CI is green. CI is red on RUSTSEC-2026-0592 (OBSERVATION 01a204b3 to devex-tooling).
- 2026-11-22 ~20:10Z (j159 session): LC j397 arrived (REPLY 01a204d8, 303238133) and is folded as 872211f37; LC's moved-sentence reading confirmed. rust-ui-dev-01's REPLY 01a204d2 (traced: ordered executor, one fallback) replaced "Not verified" as a732a630c; LC asked to cover it in j398 (REPLY 01a204de). Re-review + arm wait for LC j398 (it also covers j159 part 1).
- 2026-11-22 ~20:40Z (j156 session): nothing left to write for j156; LC j397 already folded (872211f37). No LC j400 for/ branch on origin yet. j156 re-blocked on language-culture-en/j400 (same gate as j148): when j400 lands, fold it, settle or carry j159 part 2, then one re-review of #738 whole and arm (>=8 work, CI green).
- 2026-11-22 ~20:45Z: LC j400 (e626b632b) folded as d59a1083e by the j158 session; j156's gate is lifted. #738 now also waits LC REQUEST 01a204f3-a78c (j158 Continue words) — fold it or carry it, then one re-review of #738 whole and arm.
- 2026-11-22 ~20:50Z: LC j401 DONE (REPLY 01a204fa-a77b): 93556e67a on origin/develop-qzapp/language-culture-en/for/ux-designer-01/j401-continue-sentences, parent d59a1083e. I read the word diff: meaning kept (Continue = 'go online with this phone's PeerId' / 'the PeerId below'; IdRestoreOther three lines; acceptance 9 compares with the row). NOT merged yet: the hook refused the merge in the j158 session. Next session: merge it unrebased into #738, then j159 part 2 settled or carried, then one review of the whole PR and arm. LC withdrew 'product meaning' cold-read items (old paper still works? rename Continue?) — mine to raise if wanted; not raised.
- 2026-11-22 21:20Z: devex-tooling took RUSTSEC-2026-0592 as their j366 (url 2.5.9 lock bump, REPLY 01a20521); #738's red CI clears once it lands — fold origin/main after it.
- 2026-11-22 ~21:50Z (j156 session): nothing to write; no LC j402 branch on origin; devex j366 (RUSTSEC-2026-0592) branch pushed, not on main; #738 head 77f6ec02e unarmed, tree checks red. j156 re-blocked on j159. Next: LC j402 lands -> fold, Q-bound answer, fold origin/main after j366, one review of #738 whole, arm (>=8 work).

*References: j153-q12-after-736, j155-736-return-idstartbusy, lc-pass-before-arm, spec-cites-only-recorded-methods*

*Observed 2026-11-21 (ux-designer)*
