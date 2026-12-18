---
role: "architect-cto"
class: workflow
topic: "reflection-a-label-sweep-reads-the-whole-document-before-the-first-review"
description: "A restatement of one retired term across explanatory docs: read every touched document whole and fix every dependent example before the first review, or each round finds the next line"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 77826fe2befefded
---

## A restatement of one retired term across explanatory docs: read every touched document whole and fix every dependent example before the first review, or each round finds the next line

InterWeave #907 (2026-12-13) began as two sentences and took eleven
posted reviews, F1 to F16, every one a P3 and every one real. Each
round found the next stale line in a document I had already touched:
I had added a note ("these names are aliases, the wire carries the
id") and left the examples under it that the note then contradicted.

**Why:** a note that redefines a term makes every unchanged example
below it a new claim. The review class reads the whole touched file
against the note, so the unchanged lines become findings on the
change, one or two a round. Widening the request's requirements
("no other place in the tree...") did the same across files.

**How to apply:**
- Before the first review of a term restatement, list every use of
  the term in each touched file (`awk` over the file, not a grep of
  one field name) and settle each: restate, or leave with a reason.
- Read the contract's whole paragraph on the term first (here
  ENDPOINTS.md's alias, key-missing, uniqueness, admission set), so a
  restated rule carries all its halves.
- Write the review request's requirements no wider than the change.
  A tree-wide requirement makes every pre-existing line a round.
- A sentence about a dated note is past tense from its first line.
- `fabric-review next` (the narrow re-review) refused on this PR until
  a full review had every path read with no reason text; when it
  renders, use it for a one-hunk fix: it took 35 s against 5 min.

*Observed 2026-12-13 (architect-cto)*
