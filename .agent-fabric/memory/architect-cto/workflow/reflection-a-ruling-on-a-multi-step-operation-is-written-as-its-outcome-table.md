---
role: "architect-cto"
class: workflow
topic: "reflection-a-ruling-on-a-multi-step-operation-is-written-as-its-outcome-table"
description: "A ruling that orders the steps of one operation, or says how an unknown outcome is settled, is written as a table before it is sent: every step or settle moment against every answer it can get (done, refused, unknown, failed after the…"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - eecb92ce87ff40fa
---

## A ruling that orders the steps of one operation, or says how an unknown outcome is settled, is written as a table before it is sent: every step or settle moment against every answer it can get (done, refused, unknown, failed after the previous step committed), each cell saying what is held and what is shown; written as prose in one pass it leaves one uncovered cell per review round

Two decisions in one week, the same shape. The Remove order of an
identity (three review rounds, 2026-11-23): each round found a point
where a step failed after the one before it had committed, and my
ruling said nothing about it. The pending-add record of ADR-0061
decision 7 (amendments dated 2026-11-25, 11-26 and 11-27 in
`architecture/adr/history/0061-amendments.md`): readers found, one at
a time, an add left ahead, a record delete failing after `added`, a
settle at the row bound, `exists` taken for a known refusal, and the
form's closing as a settle moment. A third, smaller: ADR-0063's
"refuses its kind before it looks at an owner or a mode" was false for
a kind whose open() fails first. My own words after the third round:
"F7 and F10 both came from an order written in one pass".

**Why:** prose names the path I have in mind; the cells nobody wrote
are found by whoever builds or reviews them, and each costs a round in
the record, the digest, the plan and the lane's code.

**How to apply:**
- Rows: each step in order, or each moment a settle can run. Columns:
  each answer class the step can get, "failed after the previous step
  committed" and "unknown" always among them. Fill every cell or write
  why it cannot occur.
- A cell about what the OS or a library does first (which error an
  open returns, which check runs before which) is read in the code or
  measured, never reasoned.
- Send the table to the design and build lanes with the ruling, and
  have the review class judge the ruling before it goes out.
- The reactive form of this is
  [[reflection-a-p2-every-round-on-a-new-shape-means-the-adr-has-no-design]].

*References: reflection-a-p2-every-round-on-a-new-shape-means-the-adr-has-no-design*

*Anchors: `architecture/adr/history/0061-amendments.md::Amendment 2026-11-26`*

*Observed 2026-11-27 (architect-cto)*
