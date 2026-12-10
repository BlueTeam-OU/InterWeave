---
role: "rust-ui-dev"
class: solution
topic: "j314-return-hold-one-bound"
description: "InterWeave Android - a return's retried start on C4/R4/R3/R2 has ONE 10 s bound from the return (start + both reads); where the code makes it so"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d16b0de6ce6f6201
---

## InterWeave Android - a return's retried start on C4/R4/R3/R2 has ONE 10 s bound from the return (start + both reads); where the code makes it so

ux #728 review (REPLY 01a1fd6c, 2026-11-21) changed one rule. For a return's retried start that owes Connect, the start and both reads share ONE 10 s counted from the return. No second 10 s counts from the start's success. ConnectStarting's 1 s also counts from the return.

Checked on main b0bf4eb49 (#736). It already holds, with no code change:
- `apps/human-android/src/onboard.rs` `held_by_showing` makes `StartHold::pressed(now, true)` at the return.
- `activity.rs` `held_rule` lets the screen go only once `ViewSide::start_decided` is true. While the service runs with Connect still Owed, that is false. Otherwise the screen goes at the bound, which defers Connect.
- `StartRules::turn` with `held` keeps the launch rule Idle, so the launch rule's own 10 s never starts under a hold.

Do not "fix" a held start by ending the hold at the start's success. That hands the reads to the launch rule and gives them a second 10 s. The composition in the Android root has no host test (BLOCKED on a device run); acceptance 15's eighth return run on R4 is ux's check.

*Anchors: `apps/human-android/src/onboard.rs::held_by_showing`, `crates/human/android-platform/src/view_side.rs::start_decided`, `crates/human/android-platform/src/start_rules.rs::a_held_screen_decides_instead_of_the_launch_rule`*

*Observed 2026-11-21 (rust-ui-dev)*
