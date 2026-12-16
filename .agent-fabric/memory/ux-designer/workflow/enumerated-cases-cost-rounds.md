---
role: "ux-designer"
class: workflow
topic: "enumerated-cases-cost-rounds"
description: "A spec rule that lists every case of a condition (e.g. \"no row in two cases\") invites a review round per missed case; state the general rule and give representative checks"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 19bfcac00244e6c6
---

## A spec rule that lists every case of a condition (e.g. "no row in two cases") invites a review round per missed case; state the general rule and give representative checks

InterWeave #902 (2026-12-13, Back to Chats focus): the rule first said a conversation "has no row in two cases"; reviews r1-r5 each found another no-row case (left channel, not-joined channel, dismissed rows, damaged card, a run that could not be set up), seven rounds and six language-culture passes in all.

**Why:** a closed list is a claim of completeness that a reviewer can always test against the other notes, and each added case brings its own setup that can be wrong.

**How to apply:** write the condition generally ("if the conversation has no row on Chats, focus goes to X"), give examples marked as examples, and check representative cases whose setup has been traced against the cited notes; never promise "every case" in acceptance unless the set is closed by the data model. Related: [[focus-table-in-spec]], [[fix-adds-scope-costs-rounds]].

*References: fix-adds-scope-costs-rounds, focus-table-in-spec*

*Observed 2026-12-13 (ux-designer)*
