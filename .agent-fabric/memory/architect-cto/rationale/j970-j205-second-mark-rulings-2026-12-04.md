---
role: "architect-cto"
class: rationale
topic: "j970-j205-second-mark-rulings-2026-12-04"
description: "j205 first identity's replacement — Q1-Q6 on STATE.md's second mark ruled for rust-ui-dev-02; supply on a for/ branch; the plan §30 note is still owed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4293c3871bf737ae
---

## j205 first identity's replacement — Q1-Q6 on STATE.md's second mark ruled for rust-ui-dev-02; supply on a for/ branch; the plan §30 note is still owed

Ruled 2026-12-04 for rust-ui-dev-02 (their REPLY 01a23fd1-7f27, my REQUEST 01a23fdc-1b69 asks the fold).
Supply: branch `develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j205-second-mark-text`, e3fbe8646 (ADR-0067 decision 5, A 2026-12-04) and 825fde64d (STATE.md). Closes when both are on main with j205's PR.

The rulings and why:
- The new identity takes the default only where the first identity holds it at that step. **Why:** the default moves only because a default cannot be turned off; "always" took a default the person had given to a third identity, and the confirmation says nothing of the default.
- A marked (finished) record whose new identity the list lacks is settled as any record; after a discard the first identity is offered Replace and never KeyReplaceFailed (the person saw it finish).
- "No Replace of a record's new identity" is scoped to unmarked records: a permanent record must not close a lost key's one way out. The clean-up rule stays unscoped: the settle's discard is the one path.
- Mark unset is not always "offered Finish": not-known and new-key-missing states settle or open the new identity instead.

**How to apply:** open items — (1) plan §30 note of this: written as my IW #839 (j980), open, owner's word to arm; Android's replacement asked of rust-ui-dev-01 (REQUEST 01a2451e, their j364); (2) ux-designer-01 asked for design §5.3 step 4 (REQUEST 01a23fdc-1e8c); (3) if the column `turned_off` or schema v17 changes before the PR, the STATE.md sentence changes with it.

*Observed 2026-12-04 (architect-cto)*
