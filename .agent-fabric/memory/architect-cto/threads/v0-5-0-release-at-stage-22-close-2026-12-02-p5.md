---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p5"
description: "Stage 22 close census (j953): lane deliveries from 2026-12-03 15:00Z on; p4 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bbc4f86bb4a5d00d
---

## Stage 22 close census (j953): lane deliveries from 2026-12-03 15:00Z on; p4 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p4]].

- 2026-12-03 15:13Z, p2p-network-dev-02's j150 DELIVERED (REPLY
  01a23c76-7601): the two-identity e2e harness, one commit eecb6b632 on
  `develop-qzapp/p2p-network-dev-02/for/rust-ui-dev-02/two-identity-e2e-harness`
  (tests/support only: e2e/identities.rs, tests/two_identities.rs; read
  on origin after a fetch). Fold asked of rust-ui-dev-02 by their
  REQUEST. For the census re-read, what they state as not proved: B
  receiving from either identity, the case under load or in CI, a run
  under PACKAGE_BIN. Not on main yet; j953 still waits on the folds.
- 2026-12-03 20:12Z, rust-ui-dev-01 INFO 01a23d89-168b: the route to
  the phones came back; #811 Pixel 9a run done and the lease released.
  identity_add 6 of 7 passed (switch case not run: a fresh profile has
  no conversation; goes on #811 as a limit). Two test-file fixes moved
  the head to 198b4a393, which needs its re-review. Left on the Pixel:
  their debug build (signer f8b1b43e), the first identity plus four
  added ones (Remove is not built on Android yet). A40 run is next.
- 2026-12-03 20:41Z, rust-ui-dev-01 INFO 01a23da3-3987: #811 A40 run
  done, lease released; the same 6 of 7 pass (switch not run). Left on
  the A40: their debug build, the first identity plus four added. On
  both phones Connect was still owed after the first identity was made
  by hand and was settled by Escape (Not now); they ask the owner how
  Connect was left, to tell a deferral from a defect. Re-review of
  198b4a393 posted with two P3s (F22, F23) under judgement.
- Pixel run for the census, rust-ui-dev-01 INFO 01a24dab (2026-12-07, API 37, app code = main ea0d61dbc):
  six Android cases PASS (identity_change: make default, turn off; channel_join: join under the second
  identity across a restart, grammar refusals, Leave, Remove of the joining identity). NOT RUN, each owed
  for the Stage 22 gate: the chats-menu case (the Pixel holds four added identities, the case needs one)
  and #851's two Replace cases (they move a key file by run-as, which needs the owner's word for that act).

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p4*

*Observed 2026-12-03 (architect-cto)*
