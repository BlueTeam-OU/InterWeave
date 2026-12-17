---
role: "rust-ui-dev"
class: solution
topic: "j378-fresh-model-focus-seq"
description: "j378 handover -- cards-title focus lost after a service restart is a fresh UiModel reusing focus request numbers; fix 457cfc128 on worktree-agent-ab8a1d37fc0d76abd, root fix proposed in ui-model"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 428fc8af295ede04
---

## j378 handover -- cards-title focus lost after a service restart is a fresh UiModel reusing focus request numbers; fix 457cfc128 on worktree-agent-ab8a1d37fc0d76abd, root fix proposed in ui-model

j378 (cards page loses its first focus) root cause, found 2026-12-12 by a worktree agent from j376's session: NOT the endpoint-list answer. Android makes a fresh UiModel at each service running-state change; a fresh model numbers focus requests from 1 again (ui-model identities.rs ~1416 ask_focus), and ui-slint identities.rs ~939 carries a request out only when focus_seen != Some(seq), so the fresh model's first request (IdentitiesTitle) collided with the old model's last number and was dropped; focus stayed on app-own-card. Failures: A40 run3 21:14:09, A40 run5 21:41:55, Pixel run6c 21:59:33 (silent case clean-up's second Your identities open).

Fix built, NOT on any pushed branch: commit 457cfc128 "ui-slint: a fresh model's focus requests are carried out from its first" on local branch worktree-agent-ab8a1d37fc0d76abd (worktree ~/projects/interweave/.claude/worktrees/agent-ab8a1d37fc0d76abd), on top of 49c78906e of develop-qzapp/rust-ui-dev-01/docs/j376-run-record. View::forget_window_reports resets identities/Peers/channels focus_seen to the request held at last render (focus_held); tests identities.rs a_fresh_models_first_focus_request_is_carried_out, peers.rs peers_under_a_fresh_model_takes_focus_on_its_title, channels.rs join_under_a_fresh_model_takes_focus_on_its_field, each mutation-checked.

Known gaps of that fix: a fresh model asking at its very first render is still dropped; ViewSide::show_kept can re-apply the kept model's last request (ChatsTitle unconditional). Same class not fixed: snackbar/outcome seen-marks (identities model_snack_seen, peers snack_seen/note_seen/trust_line_seen, channels open_seen, lib.rs outcome_seen/undo_closed_seen). Proposed root fix: make ui-model's request/snack/outcome sequence numbers unique across models (one process-wide monotonic counter) so the view's seen-marks cannot collide, then drop or keep the view reset. Fix the class in one pass.

j378 must run in a fresh session (ADR-037 rule 3: this session worked j376). See [[j376-stage22-phone-census]].

*References: j376-stage22-phone-census*

*Anchors: `crates/human/ui-slint/src/identities.rs::focus_seen`, `crates/human/ui-model/src/identities.rs::ask_focus`*

*Observed 2026-12-12 (rust-ui-dev)*
