---
role: "rust-ui-dev"
class: solution
topic: "j313-p3-android-supply"
description: "j313 DELIVERED — for/architect-cto-01/p3-android f34d9ea1d; flow-end start ask host-tested in ready_check, cameraLost comment unheld"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c3fc35c580c7d520
---

## j313 DELIVERED — for/architect-cto-01/p3-android f34d9ea1d; flow-end start ask host-tested in ready_check, cameraLost comment unheld

j313 (architect-cto REQUEST 01a1fd4e, 2026-11-21) supplied on
develop-qzapp/rust-ui-dev-01/for/architect-cto-01/p3-android at f34d9ea1d
(base 86627ed46), to be folded into architect-cto's next batch PR.
- 0d01918e6: the Android-only onboard.rs condition for asking the service
  at a flow's end is `ready_check::asks_start_at_end`, which the host tests
  together with `at_flow_end`. Pattern: logic in an Android-gated module
  moves to a module built on every target (ready_check, store_follow) so
  the host tests it, and the mutation is checked.
- f34d9ea1d: the MainActivity.cameraLost comment is marked as unheld,
  BLOCKED on a device case. The app has no JVM unit-test source set, so a
  Kotlin-only claim has no cheap test home.

*Anchors: `interweave:apps/human-android/src/ready_check.rs`*

*Observed 2026-11-21 (rust-ui-dev)*
