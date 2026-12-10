---
role: "rust-ui-dev"
class: solution
topic: "j340-q18-held-compared-answer"
description: "j340 Q18 — how a compared start held on R2/R3/R4 answers before the bound (answer_held, focus_refused_notice); batch branch carries j337-j339"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fcf2a00fed10f879
---

## j340 Q18 — how a compared start held on R2/R3/R4 answers before the bound (answer_held, focus_refused_notice); batch branch carries j337-j339

j340 (2026-11-24), branch develop-qzapp/rust-ui-dev-01/feat/j340-interweave-build-q18-a-compared-start.
It merges the pushed j337, j338 and j339 branches (4 work commits) so they share one PR.

Built (4 work): d777cdfb7 ui-model `answers_compared` now covers R2 started, R3 started, and R4 held with
after_k1 false; `unchecked_refused` there gives [OpenChats] for a mismatch or Unavailable, and K1 + [Hold] for
Recovery. da598bad7 ui-slint `View::focus_refused_notice` (`refused_focus_wanted`, landing like the locked ask).
9df0d49d7 human-android `answer_held` -> AnswerFocus {K1Heading, Refused, Kept}, start_decided uses it,
activity REFUSED_FOCUS.

Before this, a held R4/R3/R2 handed a compared RecoveryRequired over to Chats, and the K1 that
`recovery_refused` keeps could be dropped by at_flow_end (opened_from_start -> Drop). That was a race.

Trap met: a fresh UiModel shows `Reconnecting` as its session notice, so a rule "any other notice spends the ask"
ate the Refused ask before the hub's answer arrived. Only the locked notice spends it.

Acceptance 12 runs 6/7 on a device: not run (the design marks them blocked). Host tests cover the decisions.

PR #758 MERGED 2026-11-25 as 986a8e950, armed on architect-cto AUTHORIZES 01a21017. Head 984443b22. Commits: 7 work, 4 fix (minimum 8; boundary change via identity_flow.rs). Follow-up is j341.
- Reviews: r1 6049552675 (F1/F2 P3 comments), r2 6049600978 (F3 P3), r3 6049621698 (clean). No finding open.
- Arming: blocking the job took it out of active, so the hook refused the arm. `fabric-jobs start j340` worked plainly once the reply had cleared the blocker.
- Carried, unproven: no test that a pending locked ask survives an asked Refused (r1 risk). The ask may carry to the next window (r1 risk; needs a design ruling).

*Anchors: `interweave:apps/human-android/src/unchecked_start.rs::answer_held`, `interweave:crates/human/ui-model/src/identity_flow.rs::answers_compared`*

*Observed 2026-11-24 (rust-ui-dev)*
