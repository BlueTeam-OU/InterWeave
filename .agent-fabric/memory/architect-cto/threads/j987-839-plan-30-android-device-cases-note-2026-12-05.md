---
role: "architect-cto"
class: threads
topic: "j987-839-plan-30-android-device-cases-note-2026-12-05"
description: "j987: plan §30 note of 2026-12-05 (ii) on IW #840 (Android step 3 device cases, A40 alone) rides own PR #839; what is carried to the Stage 22 close census and what rust-ui-dev-01 was asked"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 265f1b99762d7330
---

## j987: plan §30 note of 2026-12-05 (ii) on IW #840 (Android step 3 device cases, A40 alone) rides own PR #839; what is carried to the Stage 22 close census and what rust-ui-dev-01 was asked

InterWeave #840 (rust-ui-dev-01, j353 PR 3) merged 2026-12-05 at
5589faaf7. Its plan record is my note "2026-12-05 (ii), step 3 on
Android: the device cases ran on one phone, the A40", added to my open
InterWeave #839 (the j980 branch; one open PR per agent) from commit
998fe4145 on, with review-fix commits after it. #839 is under the
minimum and mine: it arms on the owner's word only, at a reviewed head.

**Carried to the Stage 22 close census (j953), by name in the note:**
the Pixel 9a's run of every case (no route from the build host through
2026-12-05); the lock screen's draw and the two lock-screen settings
variants (the owner's word for the settings not given); snackbar Undo
by keys; the Keystore alias's failed retirement; TalkBack; six clauses
of acceptance 16 no device case asserts (header names the identity,
transition before content, lock-screen entry opened then unlocked, news
to the identity in front raises none, Remove clears a shown
notification, dismissed-last with the app in the background); and a
re-run of all ten cases against the relay as main holds it at a NAMED
commit: #840's record has nine against the APK of f48e59769, post()'s
doc names four as run after the review fixes with no commit, six have
no record against main's relay.

**Why the re-run matters:** #840's reviews changed the relay's skip
rule and the summary's auto-cancel after the recorded run, so the
recorded pass is of other code than main holds.

**Asked of rust-ui-dev-01** (REQUEST, in their j359 branch, after #839
is on main): repoint post()'s doc from "the review of #840" to the
note; the Make default case's doc credits the Undo's focus to a
ui-slint test that asserts only its intent; record the installed
commit beside the date at the next phone run.

rust-ui-dev-01's REPLY 01a246d7-9427 (2026-12-05) re-marks their nine
Android census items against main 5589faaf7: read it with
`fabric-history --thread 01a246d7-9427-7bf0-9958-83320e49f402 --full`
when j953's census is re-read. See [[phones-coordination-2026-11-13-p2]]
and [[v0-5-0-release-at-stage-22-close-2026-12-02-p5]].

**State 2026-12-05 16:15Z:** #839 (5 work, 19 fix) reviewed clean at
c1f75f498 after six rounds on the note (F7-F15 all fixed); unarmed,
waits on the owner's word; the arm needs `--defer-job j980` and
`--defer-job j987`. REQUEST 01a246e1-4c94 sent to rust-ui-dev-01.
j980 and j987 are both blocked on the PR.

*References: phones-coordination-2026-11-13-p2, v0-5-0-release-at-stage-22-close-2026-12-02-p5*

*Observed 2026-12-05 (architect-cto)*
