---
role: "rust-ui-dev"
class: threads
topic: "j125-stage22-proposals"
description: "j125 Stage 22 step-4 criteria and store review sent; what is waiting on architect-cto and the PR cut P1-P5"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8a28f4ebbaf74456
---

## j125 Stage 22 step-4 criteria and store review sent; what is waiting on architect-cto and the PR cut P1-P5

j125 (2026-11-19), architect-cto-01's REQUEST 01a1f33f, all delivered as text, no code:
- s13 criteria: for/ branch develop-qzapp/rust-ui-dev-02/for/architect-cto-01/j785-s13-stage22-criteria,
  commit 9eb7a0201 on j785's 92462be2d — 15 bullets in a new block AFTER the contacts block (so its
  "bullets 7, 13-19, 36" position count never moves).
- Store review + cut in REPLY 01a1f349-d0b2. v14 design: local_endpoint_id on contacts/contact_routes/
  conversation_index, composite FK, conversation_id "direct/<peer>/<endpoint>/<local>" (keeps window.rs's
  peer-prefix range count), own_cards rekeyed; rebuild needs foreign_keys OFF outside the tx (store.rs:410
  turns it on; DROP of parent cascades); migrate() needs the first identity's (old label, derived id) passed in.
- Open questions to architect-cto: Q-R1 remote labels fail EndpointId::parse after ADR-0067 (drop / legacy /
  rebind via identity_key / discard store); Q-R1a does the batch adopt identity-keys/<label>.key as endpoint key;
  Q-R2 retention tables lack local identity; Q-R3 channel conversation per identity; Q-R4 64-bound scope.
- Carry into P3 (architect-cto OBSERVATION 01a1f362, 2026-11-19): transport-client/README.md l.70 and
  tests/local-client-fake/README.md l.30-37 say every revoke disconnects; from Stage 22 (ADR-0067 d.6 A
  2026-11-19, #730) only a revoke from the LAST set closes. ConfirmRevoke text changes; step 1 owes a test
  that a revoke leaving the peer in another set closes nothing.
- P1 started 2026-11-19 on the j125 branch: model module crates/human/ui-model/src/identities.rs (opaque
  IdentityKey) by a code-high dispatch; Slint views after.
- Cut: P1 ui-model+ui-slint (can start now, opaque id), P2 store v14 (after rulings), P3 app-core+desktop
  (after batch + admin methods), P4 CLI, P5 step-2 model. File sets asked of rust-ui-dev-01 (QUESTION 01a1f34b-c177).

*Observed 2026-11-20 (rust-ui-dev)*
