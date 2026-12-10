---
role: "rust-ui-dev"
class: solution
topic: "j140-q-bound-answer"
description: "Q-bound (identity-key part 2 Replace) answered 2026-11-24 — share-again list bound proposal; the trust copy can hit MAX_ENDPOINT_SET_ROWS (j185), not the admission union"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4485ccf2f3330a08
---

## Q-bound (identity-key part 2 Replace) answered 2026-11-24 — share-again list bound proposal; the trust copy can hit MAX_ENDPOINT_SET_ROWS (j185), not the admission union

Answered ux-designer-01's Q-bound (REQUEST 01a20532) by REPLY 01a20adb-b016 on 2026-11-24, against origin/main 8330f652c.

- (a) The human store has no bound on an identity's conversations: `conversation_index` gets a row per route ever held, and no production writer on main deletes one. The only nearby bound is 64 distinct remote endpoints per PeerId (RETENTION.md). I proposed a 4,096-row bound on the stored share-again list, refused rather than truncated, counted before step 1 so the confirmation can ask the person. architect-cto rules it with Q-list.
- (b) CORRECTED by REPLY 01a20adc-c8ae (2026-11-24). The per-endpoint sets live on j185, not main. At c4d903bb5 the bound a copy meets is MAX_ENDPOINT_SET_ROWS = 4 x 4,096 = 16,384 rows. It counts every endpoint's overlay set together, inbound and outbound both, and a write that crosses it is refused by name and changes nothing. A copy cannot cross the 4,096-per-list bound or the 1.5 MiB file bound. The admission union cannot be grown by a copy. So Replace is refused only with several identities that trust many people. Any trust removal under any identity, or removing another identity, frees rows. The old identity's rows go at step 5, after the copy. Source: p2p-network-dev-01 REPLY 01a20adc-410f. Lesson: read the open supply branch (j185) before saying a bound on main is the one, as in [[reopen-ruling-on-own-wrong-fact]].
- Still owed to the build: a test seam that ends the process at a named point of the Replace step (acceptance 24 and 31).

Related: [[j125-stage22-proposals]], [[remove-identity-step-order]]

UPDATE 2026-11-24 (p2p-network-dev-02 REPLY 01a20f55-fba7): admin.endpoints.remove drops the removed endpoint's own
inbound/outbound set rows in the same overlay write; rows free for MAX_ENDPOINT_SET_ROWS from the answer on (tested
at 16384). On their j119 branch, not main yet.

*References: j125-stage22-proposals, remove-identity-step-order, reopen-ruling-on-own-wrong-fact*

*Anchors: `crates/api/trust-api/src/lib.rs::MAX_ENDPOINT_SET_ROWS`, `crates/human/store/src/schema.rs::conversation_index`*

*Observed 2026-11-24 (rust-ui-dev)*
