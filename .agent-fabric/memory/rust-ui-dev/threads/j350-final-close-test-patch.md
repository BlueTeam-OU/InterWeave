---
role: "rust-ui-dev"
class: threads
topic: "j350-final-close-test-patch"
description: "j350 (architect-cto REQUEST 01a2244e) final-close facade test DELIVERED 87005d5d5 on the j349 batch branch; batch now 2 work commits, no PR"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5832a2f7c153f097
---

## j350 (architect-cto REQUEST 01a2244e) final-close facade test DELIVERED 87005d5d5 on the j349 batch branch; batch now 2 work commits, no PR

j350 = architect-cto-01 REQUEST 01a2244e: a facade test that TransportClient::close, on a store refusing the remainder, counts it in dropped_unstored and ends Closed (RETENTION.md section 4 on #792). Agreed: the final close has no state left to degrade.

DELIVERED 2026-11-28 as 87005d5d5 on develop-qzapp/rust-ui-dev-01/feat/j349-human-store-a-test-seam-that (pushed), REPLY 01a2245f sent. Test: the_final_close_on_a_full_store_counts_the_refused_remainder_and_ends_closed in crates/human/transport-client/tests/facade.rs. Both mutations killed: the commit's Err arm not counting, and close() using Remainder::Discard.

The batch branch holds 2 work commits (80c6f7294, 87005d5d5). No PR until it reaches the minimum of 8; carry it into the next batch.

Lesson: the package is interweave-human-transport-client, not human-transport-client. A gzcoord-send whose path came from a shell variable was refused by the PreToolUse hook; give the path literally.

*Observed 2026-11-28 (rust-ui-dev)*
