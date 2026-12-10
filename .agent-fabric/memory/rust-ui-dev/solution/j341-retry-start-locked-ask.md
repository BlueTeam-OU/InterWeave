---
role: "rust-ui-dev"
class: solution
topic: "j341-retry-start-locked-ask"
description: "DONE #759 merged efe368fba: retry_start doc cites identity §8; views test a_pending_locked_ask_survives_an_asked_refused"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 433f2096f920ffec
---

## DONE #759 merged efe368fba: retry_start doc cites identity §8; views test a_pending_locked_ask_survives_an_asked_refused

j341 (2026-11-25) closed #758's r1 and r3 risks in BlueTeam-OU/InterWeave#759, merged efe368fba on architect-cto's AUTHORIZES (REPLY 01a2105c; 2 work, 3 fix).
- `Opener::retry_start` (crates/human/app-core/src/model_side.rs) cites identity note §6 An answer after the bound and §8 A compared start answered before the bound.
- `a_pending_locked_ask_survives_an_asked_refused` (crates/human/ui-slint/tests/views.rs) pins that the refused branch of `follow_locked_notice` leaves `locked_focus_wanted` alone; the mutation fails it alone.
- What the view does with the two asks: the locked notice showing spends Refused's ask; Refused leaving for no notice clears both (last branch). No shell/app-core path is traced that leaves both pending together (r1 R1).
- Open risk from r4: no test pins "Refused leaving clears both".
Related: [[review-loop-p3-tail]].

*References: review-loop-p3-tail*

*Observed 2026-11-25 (rust-ui-dev)*
