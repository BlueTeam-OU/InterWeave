---
role: "architect-cto"
class: rationale
topic: "j998-j200-section-8-closed-ports-supply-2026-12-06"
description: "j998 section 8 supply for InterWeave #848 (admin budget awaits the close) — what the paragraph now claims and what stays open"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 99d8eb9223bdce57
---

## j998 section 8 supply for InterWeave #848 (admin budget awaits the close) — what the paragraph now claims and what stays open

**j998 ON MAIN 2026-12-06 (InterWeave #848, merge 513a70ec8); delivered as:** 929cb8c33 (Kind: work) on
develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j200-admin-budget-close,
one commit on InterWeave #848's head e78c42cfb; REQUEST 01a24b36-4ac0
asked rust-ui-dev-02 the fold. Kept for the open items below.

**Why the text reads as it does:** section 8 of
architecture/docs/architecture/human-client-ui.md states the budget
gives a place on when the port's close answered and keeps it for
CLOSE_WAIT after an unclosed drop; counts are rust-ui-dev-02's runs
(0 of 64 in 8 runs; 3, 5, 8 before), not rerun by me. It names three
cases where Overloaded stays possible (close answered with an error,
daemon not freed at the end of the close wait, open dropped in flight)
so the paragraph does not claim "never" beyond what the e2e test holds.
"Twice the budget" survives only as past-tense history of the gap.

**Open:** section 13's "counted as the client opens and drops them"
left as is; the open-dropped-in-flight slot and the awaited advertise
assertion past OPEN_WAIT_MS are rust-ui-dev-02's "not done".
Continues [[j172-admin-connection-budget-ruling-2026-12-02-p2]].

*References: j172-admin-connection-budget-ruling-2026-12-02-p2*

*Observed 2026-12-06 (architect-cto)*
