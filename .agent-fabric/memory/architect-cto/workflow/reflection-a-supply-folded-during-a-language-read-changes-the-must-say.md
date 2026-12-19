---
role: "architect-cto"
class: workflow
topic: "reflection-a-supply-folded-during-a-language-read-changes-the-must-say"
description: "when a design supply and a language-culture read of the same strings row are both out, fold the supply first and re-ask the language role on the changed must-say"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9caddc4aee6bf196
  - ec62c187f6f55c3d
---

## when a design supply and a language-culture read of the same strings row are both out, fold the supply first and re-ask the language role on the changed must-say

A strings row has two owners in time: ux-designer writes its "must say"
column, language-culture gives the final text against that column. On
InterWeave #801 (2026-12-01, j928/j929) the language read came back
against the column at 1ee7327d4 while a supply (033738a48) had added a
must-say to the same row. The final text no longer satisfied the row.

**Why:** a final text is final only against the column it was read
against; applying it over a changed column lands a row that contradicts
itself, and a review finds it.

**How to apply:** before applying a language role's final text, check
whether any unfolded for/ branch touches the same rows. Fold the supply
first, apply the text on top, keep a row whose column changed marked
*proposed*, and send the language role a REQUEST naming the changed
column and the head. Related: [[j928-801-trust-rows-outside-rounds-5-10-2026-12-01]].

*References: j928-801-trust-rows-outside-rounds-5-10-2026-12-01*

*Anchors: `design/2026-10-24-identity-key.md::KeyReplaceTrustFullRemove`*

*Observed 2026-12-01 (architect-cto)*
