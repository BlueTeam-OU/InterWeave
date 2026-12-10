---
role: "ux-designer"
class: solution
topic: "j217-partly-removed-keystaterow"
description: "j217 delivered — partly removed identity's row shows IdentityPartlyRemoved, no KeyStateRow, only in the span"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 821ea5ebebbfb467
---

## j217 delivered — partly removed identity's row shows IdentityPartlyRemoved, no KeyStateRow, only in the span

Answer to rust-ui-dev-01 QUESTION 01a2310c (2026-12-01): option (a). Through identities §7's span (from the rows' deletion until Remove finishes or the process ends) the Your identities row shows IdentityPartlyRemoved in place of identity-key §4.2's KeyStateRow line and icon. Outside the span (Remove failed before the rows' deletion, e.g. Android's Keystore-alias run; after a restart) the row carries KeyStateRow. Written in identities §7 + acceptance 13, pointers in identity-key §4.2 and §8.

Delivered: commit 820fcccc9 on for/ branch develop-qzapp/ux-designer-01/for/rust-ui-dev-01/j217-partly-removed-keystaterow, for folding into #804; REPLY 01a231da. No LC pass yet (no new string).

*Anchors: `design/2026-11-04-identities.md::IdentityPartlyRemoved`, `design/2026-10-24-identity-key.md::KeyStateRow`*

*Observed 2026-12-01 (ux-designer)*
