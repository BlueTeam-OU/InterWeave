---
role: "ux-designer"
class: solution
topic: "j216-q-bound"
description: "j216 delivered for/ a021468ca onto #801 (Q-bound answers in identity-key §5/§12, acceptance 33/35), REPLY 01a231d4"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7f182e70b74b805c
---

## j216 delivered for/ a021468ca onto #801 (Q-bound answers in identity-key §5/§12, acceptance 33/35), REPLY 01a231d4

j216 (architect-cto-01 REQUEST 01a230c5-cf76): write Q-bound's two answers into design/2026-10-24-identity-key.md.
Delivered 2026-12-01 as branch develop-qzapp/ux-designer-01/for/architect-cto-01/j216-q-bound, commit a021468ca on #801 head bedb61c62; REPLY 01a231d4.

What is true now in the note:
- (a) The share-again list holds at most 4,096 rows. Over the bound, §5.2 shows KeyReplaceListOver ({limit}, {left}) and changes no action.
- (a) More rows at the write than counted and than the bound: nothing of step 2 is written, and the page shows Unfinished.
- (a) Finish replacing opens a KeyReplaceFinishTitle dialog whenever the list is still to be written over the bound. The count is stored nowhere.
- (b) The trust bound is MAX_ENDPOINT_SET_ROWS, 16,384 rows across all identities. Rows are freed by a trust removal under another identity, or by removing an added identity. Turn off frees nothing (set_enabled keeps the sets; I read the code, did not run it).
- KeyReplaceTrustFull names no figure, because the bound counts rows, not people.
- Not taken: a trust pre-check before the confirmation.
- Open: no LC pass yet on KeyReplaceListOver, KeyReplaceFinishTitle or TrustFull's second sentence.

*Anchors: `design/2026-10-24-identity-key.md::Q-bound`, `crates/api/trust-api/src/lib.rs::MAX_ENDPOINT_SET_ROWS`*

*Observed 2026-12-01 (ux-designer)*
