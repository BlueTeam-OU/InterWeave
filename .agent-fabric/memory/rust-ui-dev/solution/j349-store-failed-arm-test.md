---
role: "rust-ui-dev"
class: solution
topic: "j349-store-failed-arm-test"
description: "j349 DELIVERED 80c6f7294 (pushed, no PR, rides next batch): a store commit that fails with health Healthy is reached by a wall clock past i64::MAX, no store seam"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8a98136763a67ba7
---

## j349 DELIVERED 80c6f7294 (pushed, no PR, rides next batch): a store commit that fails with health Healthy is reached by a wall clock past i64::MAX, no store seam

j349 (architect-cto's #794 carry, REPLY 01a22404): lose_session's `failed == StoreFailed::Yes` arm had no test telling it from the health read.

Done 2026-11-28 on develop-qzapp/rust-ui-dev-01/feat/j349-human-store-a-test-seam-that at 80c6f7294 (1 work commit, pushed, NO PR: rides the next batch). Test: crates/human/transport-client/tests/facade.rs a_lost_session_whose_remainder_fails_its_commit_degrades_on_a_healthy_store. Mutant (arm asking only health) killed; the full-store close test passes under it. INFO 01a2244a sent to architect-cto-01.

Reusable fact: a human-store commit failing with health left Healthy needs no test seam. Give the TransportClient a switchable WallClock (Arc AtomicU64) and set it to u64::MAX: commit_unread_inbound refuses TimestampOutOfRange via sql_timestamp, which does not go through note_store_failure, so health stays Healthy. Flip it after send() (created_at uses the wall) and before the tick.

Route that worked to reach lose_session with an undrained remainder: deliver a direct, inject_send(EndpointNotRegistered), send, tick. The admin revoke_endpoint route did NOT get the direct to the close's remainder in the fake (state ended Reconnecting); cause not traced.

Still untested: a settle's failure during the close (its result is dropped in close_session), which degrades only through health.

*Anchors: `crates/human/transport-client/tests/facade.rs::a_lost_session_whose_remainder_fails_its_commit_degrades_on_a_healthy_store`, `crates/human/store/src/store.rs::fn sql_timestamp`*

*Observed 2026-11-28 (rust-ui-dev)*
