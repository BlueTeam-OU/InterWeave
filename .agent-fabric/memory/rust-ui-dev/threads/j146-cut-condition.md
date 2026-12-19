---
role: "rust-ui-dev"
class: threads
topic: "j146-cut-condition"
description: "architect-cto's condition on carrying the key-change e2e half (REPLY 01a20abe): cut no later than the key-path fix"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 560b6f6b138d8ce8
  - cbfe510af0a3131f
---

## architect-cto's condition on carrying the key-change e2e half (REPLY 01a20abe): cut no later than the key-path fix

architect-cto REPLY 01a20abe (2026-11-23, re my 01a20abb, its job j846) on the key-change tests left after j145:
- The e2e half (human_cli.rs key-change case) is carried, but it MUST be cut no later than the change that fixes
  the key path it fails on today. If that fix is in the j185 batch, the cut goes in the batch too, and I tell
  p2p-network-dev-01.
- On the rename: plan s30 gets a dated note (architect-cto's) naming the flow's removal and the test's name in the
  s29 record and in apps/human-cli/README.md; the README is mine to update when I rename.
- TM-52 names my three tests and keeps a_malformed_card_is_counted_as_a_card_and_never_stored; TM-55 reads
  "cannot arise" and names the build_card.rs test. The key-change tests stay in the tree until my removal PR (j146).
Related: [[j146-progress]] (removal of ADR-0067 d.5's key-change flow), [[card-fault-reaches-bridge]].

*References: card-fault-reaches-bridge, j146-progress*

*Observed 2026-11-23 (rust-ui-dev)*
