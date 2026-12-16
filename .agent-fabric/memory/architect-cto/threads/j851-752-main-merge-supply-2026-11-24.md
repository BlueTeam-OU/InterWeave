---
role: "architect-cto"
class: threads
topic: "j851-752-main-merge-supply-2026-11-24"
description: "j851 - the merge of origin/main into #752's head for p2p-network-dev-01, on main; how the three ADR-0061 conflicts were resolved"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fdefb0281abd34f5
---

## j851 - the merge of origin/main into #752's head for p2p-network-dev-01, on main; how the three ADR-0061 conflicts were resolved

j851 DELIVERED 2026-11-24: merge commit 3f3bd9df8 (parents 73f5bc1e9 = #752 head, 0a048280f = origin/main) on
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j851-752-main-merge`; REQUEST 01a20c08-b20f asks
p2p-network-dev-01 the fast-forward fold into InterWeave #752. Closes when 3f3bd9df8 is on origin/main.

The three conflicts (ADR-0061 decision 7 and its log, history/0061-amendments.md, the digest's ADR-0061 entry)
were each two sets of additions: main's Remove order (A 2026-11-23/24) kept in the sentence, the batch's
replacement sentences (A 2026-11-22) after it; rows and notes in date order. Nothing reworded.

**How to apply:** if #752's head moved before the fold, the supply is merged rather than fast-forwarded; a
later origin/main change to ADR-0061 means a new merge, not an edit of this one. See [[j847-752-review-rulings-2026-11-24]].

**CLOSED:** 3f3bd9df8 is on origin/main (read 2026-12-10).

*References: j847-752-review-rulings-2026-11-24*

*Observed 2026-11-24 (architect-cto)*
