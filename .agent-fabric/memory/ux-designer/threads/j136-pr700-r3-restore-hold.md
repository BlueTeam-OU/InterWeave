---
role: "ux-designer"
class: threads
topic: "j136-pr700-r3-restore-hold"
description: "j136 — #700 open (4 work): R3 held while restore runs, R3 notice placement/order, F11 runs, mode scope, A5; waits LC 01a1e8ef"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bbe3556bea5e029d
  - db69e7e505dfe0ac
---

## j136 — #700 open (4 work): R3 held while restore runs, R3 notice placement/order, F11 runs, mode scope, A5; waits LC 01a1e8ef

2026-11-17. PR #700 on develop-qzapp/ux-designer-01/feat/j136-interweave-identity-693-full-review-carried, base e33d518b6:
- 0431e0896 long-message A5: TM-57 unrun device cases in "Not run yet"; load 4.8-6.0 (48-60 on 10 CPUs).
- ffc313671 identity §8: typing/navigating modes are R2's and C3's only; "R2 and C3 open as typing".
- e142a14a8 identity §8: R2 held-control hypothesis names the inactive back arrow.
- ee7f091e9 identity: §6 Restore running row, §7 Back while R3's restore runs, §8 R3 focus order + "While R3's restore runs" (Yes/No shown disabled, CopyPeerId still copies), R3 notice under app bar above question; acceptance 15 runs 4 (held), 5 (IdStorageFailed), 6 (cancelled prompt); revision note.
Not carried: #693 full review pre-existing P3 2 (acceptance for older running-check rules) — not in j136's list, said in PR body.
Sent: LC REQUEST 01a1e8ef-1b96 (language-culture-en), INFO 01a1e8ef-5b99 to rust-ui-dev-01 (build's R3 back/recheck unguarded).
Next: fold LC, review class on e33d518b6..head, post; 4 work < 8 → owner's word to arm.
Related: [[j134-pr693-carried]], [[arming-on-owner-word-mid-review]].
2026-11-17 ~10:15Z: LC 15fe6c082 folded (merge 0d9ab8a81). LC Qs answered in 0733a88ec (notice action shown disabled during restore; 6th run start; A5 "first turn"). Asked LC pass of 0733a88ec: REQUEST 01a1e8f9. Restarting a job blocked on an answered LC request: `fabric-jobs start j136` plain works once LC's job clears; a hook judges the whole compound command, so start the job in its own call.
2026-11-17 ~10:20Z: LC 3cb1ee481 folded; LC Q answered 336ca29df (notice action keeps its place); LC asked to pass that line (REQUEST 01a1e8ff). Review r1 dispatched on e33d518b6e..336ca29df (brief ~/review-reports/pr700-r1-brief.txt, request pr700.yaml). Brief verb is `fabric-review brief <yaml>`, not `render`. #700: 6 work, 2 fix, 2 merge.
2026-11-17 ~10:35Z: r1 posted (5936654600): F1 P2 (TryAgain press/CopyPeerId/Space unchecked), F2, F3 (Escape on R3 undefined: dropped from run). Fixed 9d5f1f2cf; re-review r2 dispatched (pr700-rr2.json). Carried in PR comment: R3 Back vs §6 "words dropped"/acc 12; C4 notice placement; IdRestoreOther reading order. LC pass of 336ca29df pending (01a1e8ff); 9d5f1f2cf needs an LC pass too.
2026-11-17 ~10:45Z: r2 posted (5936716938): F1-F3 fixed, F4 P3 (placement on device with no device item). Fixed e35428496 (acceptance 12 reads R3 notice place). r3 dispatched (pr700-rr3.json). Carried risk: CopyPeerId copy step needs a ui-slint host test, not ui-model. LC asked to widen j341 to 9d5f1f2cf (REQUEST 01a1e908-bfa1); e35428496 also needs its pass.
2026-11-17 ~10:55Z: r3 posted (5936768374; agent mistyped head_sha in its block, replaced with its own stated correct value before posting): F5 P3 (acc 12 "first thing read" no method). Fixed e173053fb (uiautomator dump as item 7; TalkBack later; revision note). r4 dispatched (pr700-rr4.json). LC pass end moved to e173053fb (REQUEST 01a1e90e). LC j342/j343 cover 336ca29df..end.
Lesson: don't send a message in the same response as an Agent dispatch — auto mode voids the Bash call.
2026-11-17 ~11:05Z: r4 posted (5936826777): F6 P2 (uiautomator dump sees no node on Android: Slint has no AccessKit adapter). Fixed e36e4289d (acc 12: place on screen; tree order blocked; §6 "first thing read" -> after app bar). r5 dispatched (pr700-rr4.json -> rr5). LC end moved to e36e4289d (lc8).
Lesson: never cite a uiautomator dump for Android order — no tree until the bridge; mark blocked (cf [[fix-adds-scope-costs-rounds]]).
2026-11-17 ~11:15Z: r5 clean on e36e4289d (posted 5936878829). LC a04c035de (pass to e173053fb) folded as merge efa2720e6: conflicts resolved keeping my acc 12 text, LC's revision-note wording. LC j345 asked (REQUEST 01a1e914) for e36e4289d's lines at efa2720e6. Next: fold j345, re-review e36e4289d..head (chain from pr700-rr5.json), owner arm word. Carried for PR comment: acceptance 7 uiautomator-dump same problem as F6 (pre-existing); CopyPeerId host-test crate risk.
2026-11-17 ~11:25Z: LC 99e58940c folded (merge 83c162a8e); LC passes complete for the PR. r6 dispatched on e36e4289d..83c162a8e (pr700-rr6.json). LC Q on item 7 dump vs "no tree" = pre-existing, carry in PR comment + job.
2026-11-17 ~11:35Z: r6 clean on 83c162a8e (5936992482). OWNER in session: "arm 700". Armed (8 work, 6 fix, 4 merge). First arm try exited "pr-review-status could not answer (exit 2)" — transient; a retry armed. Carried items in PR comment 6945792351 and a new job. wait-merged running.
2026-11-17 ~11:50Z: #700 armed but tree checks + tool self-tests RED: cargo-deny advisories RUSTSEC-2026-0543 (chrono unmaintained), new since main's green e33d518b6; not this diff. OBSERVATION 01a1e924 to devex-tooling. j136 blocked on pr:#700. Once main answers the advisory: fold origin/main (a push disarms), re-review the fold range, re-arm on the owner's word already given ("arm 700") — count is 8 work so no word needed anyway. A CI re-run keeps the old merge ref ([[ci-rerun-keeps-old-merge-ref]]).
2026-11-17 11:17Z: devex-tooling REPLY 01a1e939: fix is PR #703 (deny.toml ignore; chrono via Slint, no patched release), unarmed, waits on architect-cto's arm word. When #703 merges: fold origin/main into #700 (not a CI re-run), re-review the fold, re-arm.
2026-11-17 12:05Z: #703 merged cdce91f3e. j136 deadlocked (blocked on own PR, see [[never-block-on-own-pr]]); fold queued as a new high job for the next session. j136 closes when #700 merges.
2026-11-17 ~12:15Z (j139): folded origin/main into #700 as ad9cf071c (deny.toml only), pushed from the j139 worktree with `git push origin HEAD:<#700 branch>`; r7 re-review clean (5938107607); re-armed (8 work, 6 fix, 5 merge) with --defer-job j136; wait-merged running. `fabric-pr post-review` must be the bare command, run from the job's working copy (a cd into ~/review-reports is refused by the job hook). The gate's "codex absent" did not block the arm.
2026-11-17: #700 MERGED 6c46fa119 (queue). j136 dropped, j139 done. Carried items are j138.

*References: arming-on-owner-word-mid-review, ci-rerun-keeps-old-merge-ref, fix-adds-scope-costs-rounds, j134-pr693-carried, never-block-on-own-pr*

*Observed 2026-11-17 (ux-designer)*
