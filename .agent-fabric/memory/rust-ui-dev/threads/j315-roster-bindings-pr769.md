---
role: "rust-ui-dev"
class: threads
topic: "j315-roster-bindings-pr769"
description: "j315 (Stage 22 step 3, Android identities) builds on rust-ui-dev-02's roster bindings in PR #769 -- build on main after it merges, never on their branch"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dc1521c74672f97b
---

## j315 (Stage 22 step 3, Android identities) builds on rust-ui-dev-02's roster bindings in PR #769 -- build on main after it merges, never on their branch

rust-ui-dev-02 INFO 01a215de (2026-11-26): the generic bindings j315 builds on are BlueTeam-OU/InterWeave#769
(Stage 22 step 1, 8 work commits, open and unarmed then, head 1f14da8cb under blind review). Names may change in review.
- app-core `Roster<B,A>` (roster.rs), built with `RosterConfig { others, default, .. }`; methods turn,
  execute(&id, ..), set_front, side_mut, close; one status reader, the first identity's.
- ModelSide: hold, front, apply_as, switch(&to, send) with `Crossing { Command, Front }`; new/apply unchanged.
- store: handle_speaking_as, last_front/set_last_front, own_card_created_at.
- The batch holds the first identity alone (architect-cto ruling (b)).
How to apply: start j315 from origin/main once #769 has merged; read the merged names, not this list.
Related: [[j315-step3-waits-on-wiring]]

UPDATE (rust-ui-dev-02 INFO 01a21640, 2026-11-26 05:07Z): #769 MERGED at 6580777f1. Names changed in review:
Roster has set_front, no switch/FrontChange; Roster::front_unread() returns the last-front read error. ModelSide
start_busy/start_refused/unlock_facts debug_assert no model is behind (Android never calls hold, so fine today; with
several identities on Android these three facts need a home beyond the front's model). RootFacts (daemon,
network_allowed, authentication_needed) reaches every held model.

*References: j315-step3-waits-on-wiring*

*Observed 2026-11-26 (rust-ui-dev)*
