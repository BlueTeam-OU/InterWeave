---
role: "rust-ui-dev"
class: solution
topic: "j302-refusal-driven-presence"
description: "j302 — InterWeave identity screens prompt only on UserNotAuthenticated (no presence clock); how a held C4/R4's refused start prompts over the screen"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ceb7f3c801de53a6
---

## j302 — InterWeave identity screens prompt only on UserNotAuthenticated (no presence clock); how a held C4/R4's refused start prompts over the screen

j302 (ux REPLY 01a1f301 P2): PresenceGate's 60 s clock (WINDOW_MS, admit) removed.
Pushed on develop-qzapp/rust-ui-dev-01/feat/j302-interweave-ui-model-presencegate-keeps-a: 1c19ab1ab, dd2855253, 7f0079ff5, 11ffccdb4 (4 work, no PR yet).

- Gate API: `refused(effect)` holds a key operation refused for the person; `prompted(granted)` resumes or drops it; `holding_start()`.
- onboard.rs `one()`: a seal or restore answered `WriteRefused::UserNotAuthenticated` goes to `prompt_for` (it used to fall to StorageFailed). Restores clone the phrase text for the retry.
- Service start: `FLOW_START` (AtomicBool) is set in `ask_service` when the flow's start is held. `refused_locked` (Service thread) takes it: when the route says Prompt (`unlock_route::flow_prompts`) the window's `flow_start_refused` holds StartService in the gate over the held C4/R4. `start_answered` clears it. `activity.rs held_rule` does not decide while `flow_answers_refusal()`. Otherwise the hub's authentication flag would hand over to Chats before the prompt.
- S2's Done: unchanged route path (the flow ends before the start).
- Not device-verified; needs a user-presence profile (j232's owner step).

*Observed 2026-11-19 (rust-ui-dev)*
