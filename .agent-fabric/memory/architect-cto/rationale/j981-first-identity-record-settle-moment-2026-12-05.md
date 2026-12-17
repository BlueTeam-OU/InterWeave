---
role: "architect-cto"
class: rationale
topic: "j981-first-identity-record-settle-moment-2026-12-05"
description: "IW #838 - when a replaces record naming the first identity is settled: one list-owed settle while the lack the kept settle left lasts, then Replace press or next open; closed 2026-12-05, both sentences on main with #838"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 186af9d53081f454
---

## IW #838 - when a replaces record naming the first identity is settled: one list-owed settle while the lack the kept settle left lasts, then Replace press or next open; closed 2026-12-05, both sentences on main with #838

Ruled 2026-12-05 for rust-ui-dev-02 (their QUESTION 01a2447e-47cf, my REPLY 01a24480-7424), on IW #838 at 7f0a03756.

The ruling, for a record naming the first identity, marked or not: a list that lacks the record's new identity owes it a settle at any list moment, unless a settle of that record already ended in this run with the record kept; after that only a Replace press on the first identity or the app's next open settles it; a reconnection does not start the count again.

**Why:** STATE.md's "settled as any row … is" (A 2026-12-04) says what a settle does and no moment. Open and press alone fail a marked record: its page offers no Replace and the administrative remove acts at once, so only a list sees a new identity removed outside during a run. Every list moment is more than that needs: the add is a writing method nobody asked for, repeated after unrelated Turn / Make default acts while the record stays kept, holding Replace on every identity. Not ruled: an added identity's record; the lacks-both case of ADR-0061 A 2026-12-02 (ii) keeps every list moment because rows wait on it.

**State:** CLOSED 2026-12-05: both sentences (b08764535, 2f5f85f16) are on main with IW #838 (merge 3e37e22e3); the design restated them on IW #835.

**Completed 2026-12-05 (ii)** (rust-ui-dev-02's QUESTION 01a24490-7a2a after #838's round 4, my REPLY 01a24491-79b3): the exception lasts as long as the lack the kept settle left, not the run. A row leaves the per-run set when a settle of it ends `added` or `refused`, and when a list is read that holds its new identity (the not-known add took effect, nobody pressed). Why: the list may stop only because a kept row leaves a press; after `added` the page reads KeyReplacedBy with no Replace, so a later outside removal would be seen by nothing until the next open. The bound is one unpressed add per lack, not per run.

Related: [[j970-j205-second-mark-rulings-2026-12-04]], [[marked-record-settle-copies-no-trust-ruling-2026-12-04]].

*References: j970-j205-second-mark-rulings-2026-12-04, marked-record-settle-copies-no-trust-ruling-2026-12-04*

*Observed 2026-12-05 (architect-cto)*
