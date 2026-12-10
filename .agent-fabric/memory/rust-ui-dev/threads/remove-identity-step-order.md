---
role: "rust-ui-dev"
class: threads
topic: "remove-identity-step-order"
description: "Remove of an added identity has one ordered sequence (architect-cto DECISION 01a20a89, ADR-0061 d.7 A 2026-11-23); for whoever builds Remove"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 71de428e5b3ec365
---

## Remove of an added identity has one ordered sequence (architect-cto DECISION 01a20a89, ADR-0061 d.7 A 2026-11-23); for whoever builds Remove

2026-11-23 architect-cto DECISION 01a20a89 (commit 819dbf54c, PR #751): Remove of an added identity runs
1. key path (one unlink / one empty-dir removal), 2. platform key retirement, 3. store rows of the identity,
4. admin.endpoints.remove LAST. From step 3 until Remove completes or next start, the client admits nothing
to its store for that identity. Failure before step 4 leaves the identity listed with key missing; Remove
again finishes it. Lost step-4 answer: read admin.endpoints.list (absent = done; present/no answer = not
finished). Internal with overlay ahead = not finished until next start.
Nothing built against it yet (identity_key::remove had no non-test caller at 9617da984). How the client
declines a delivery in that window, and what the sender gets, is mine inside the contracts; if IPC 3.0
has no mechanism, tell architect-cto and they amend. Related: [[identity-key-rulings-j37]].

*References: identity-key-rulings-j37*

*Observed 2026-11-23 (rust-ui-dev)*
