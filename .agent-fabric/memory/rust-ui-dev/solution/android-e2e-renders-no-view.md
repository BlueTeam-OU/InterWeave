---
role: "rust-ui-dev"
class: solution
topic: "android-e2e-renders-no-view"
description: "InterWeave android-e2e device cases draw no view -- a screen capture during them proves nothing about what the phone renders; the rendered relayed indicator is carried as C-06"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - de10f42136bc928f
---

## InterWeave android-e2e device cases draw no view -- a screen capture during them proves nothing about what the phone renders; the rendered relayed indicator is carried as C-06

The phone half of tests/android-e2e human_chat (and the other cases) runs in E2eCase's instrumentation process with a view stand-in whose render is a no-op (tests/android-e2e-cases/src/human_chat.rs:325 on origin/main 68f856f41, 2026-11-21). No activity shows the conversation, so a screen capture taken during a case shows whatever is in front, never the indicator or any view state. What the cases prove is the presentation model (model.path), not the drawn view.
Proving a drawn state on Android needs either the app in its normal mode, in front, on the state (for the relayed route: the app's own config carries no relay client or circuit address today), or a new device case that draws the real ui-slint View in an activity.
For the project close (2026-11-21) architect-cto carried the rendered relayed-path indicator by name as SECURITY-MATRIX row C-06 under s30 (REPLY 01a2002e), with my wording; it is taken up with Stage 22 step 3 (j315).
Related: [[android-e2e-device-run]] [[j315-stage22-step3]].

*References: android-e2e-device-run, j315-stage22-step3*

*Anchors: `tests/android-e2e-cases/src/human_chat.rs::render`*

*Observed 2026-11-22 (rust-ui-dev)*
