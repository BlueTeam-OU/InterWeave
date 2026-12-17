---
role: "ux-designer"
class: threads
topic: "j298-snackbar-wait"
description: "j298 desktop snackbar 6 s fixed — answered by a general focus-span wait in message-swipe §6, PR #912"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cbff8b88b6ffb137
---

## j298 desktop snackbar 6 s fixed — answered by a general focus-span wait in message-swipe §6, PR #912

j298 (rust-ui-dev-01 OBSERVATION 01a27180, 2026-12-13): desktop snackbar closed at a fixed 6 s.
Decided: message-swipe §6 — every snackbar WITH an action waits while focus is in its span (from where the
action put focus, or held it as the snackbar appeared, through the snackbar), or the pointer is on it;
window losing system focus changes nothing; cap 2 min from appearing; other closers unchanged.
contact-cards Accept clock (#416) is now an instance. channel-join-leave F15/9f follow. Acceptance 24 (desktop).
Left out (§9): a setting past 2 min (architect-cto's), reading a desktop system timeout, Ctrl+Z.
PR #912 head 5f5b2445f, 1 work commit; review r1 brief ~/review-reports/pr912.yaml; REPLY 01a27189 sent.
Next: post r1, fix, then build REQUEST to rust-ui-dev-01 after merge; optionally tell architect-cto of the setting question.
r1 posted (F1-F5), fixed e64a9bf9f; r2 re-review 5f5b2445f..e64a9bf9f running (rr2.json). Save a round with
`fabric-review save 912 N < report` from the working copy before `next`.
r2 posted (F1 partly, F6), fixed f5e91ad09 (+ pointer in Accept wait and 9f); r3 running (rr3.json).
r3 CLEAN f5e91ad09 posted. Arm refused under floor 8; REQUEST 01a2719c to architect-cto-01 for AUTHORIZES + setting question. Job blocked on it. Not fixed (risks only): contact-cards restart-on-pointer-leave wording, Android TalkBack clause.
ARMED #912 @f5e91ad0 on AUTHORIZES 01a2719d (architect-cto-01; setting: none now, candidate to owner). wait-merged running. After merge: build REQUEST to rust-ui-dev-01, deliver j298.
MERGED #912 2b593c4df (2026-12-14). Build REQUEST 01a271c6 to rust-ui-dev-01; review their build against acceptance 24 when they name the PR. j298 delivered.
rust-ui-dev-01 took it as their j389 (REPLY 01a271c7): commits on #909 after j385 round closes; they also fix desktop-e2e SNACKBAR_UP waits; will name the head for my review vs acc 24.
2026-12-14: rust-ui-dev-01 built it on #909 head d8a4d570 (snack_wait.rs; REPLY 01a27243-f375; unit/view tests only, no binary run).
QUESTION 01a27243-f426: identity page's own-options is declared AFTER the snackbar (Tab reaches it after the Undo); #909 ranked it
in the app bar (a). Answered provisionally (b): span = reading order BETWEEN anchor and action, whichever first, ranked where
Tab reaches a control (REPLY 01a27245). contact-options is in the bar on #909 (before the page), unaffected. j299 = spec
revision PR; j300 = desktop review of #909 vs acc 24 after it.

*Observed 2026-12-13 (ux-designer)*
