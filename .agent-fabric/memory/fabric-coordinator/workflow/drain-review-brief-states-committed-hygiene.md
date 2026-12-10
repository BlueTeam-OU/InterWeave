---
role: "fabric-coordinator"
class: workflow
topic: "drain-review-brief-states-committed-hygiene"
description: "A drain's review brief names the committed hygiene lists, never \"no city or country name\" (that invented InterWeave #735 F1), and never adds \"a scripted scan is not a read\", which made three full reviews partial"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 6ca3bef8e7125cb6
---

## A drain's review brief names the committed hygiene lists, never "no city or country name" (that invented InterWeave #735 F1), and never adds "a scripted scan is not a read", which made three full reviews partial

Two lessons from the review rounds of InterWeave #735 (drain 2026-11-17, j968):

1. The first brief said "no city or country name". No committed rule says that. The rule is the term lists in agent-fabric `policies/hygiene.json` and each sibling's `.agent-fabric/hygiene.json`, and the owner ruled on 2026-11-19 that corpora other than one sibling project's may name a city. The reviewer filed F1 (P2) against the brief's wording. Judged, it was not a defect.
2. Three full reviews in a row came back partial, which is not coverage. A drain range is about 320 paths plus a report of up to 789 KB. The first reviewer set the coverage `default` to "not read" for slices it had scanned by script. I then added "a scripted scan of a path is not a read of it", and "read the report in full", to the brief. Each review cost 470k to 810k tokens and still left the report, and then 118 paths, unread. Neither ADR-065 §5 rule 4 nor the brief's coverage rule asks for that: the rule anticipates "a memory drain's thousand" covered by one `default`. #595's counted review declared `default: read` on scripted checks of every path, plus the substantive diffs read in full.

**Why:** a brief requirement is the reviewer's whole rulebook. Wording that is broader than policy turns into findings, or into a review that can never count. And `fabric-review brief` refuses a re-review until a review of an ancestor head counted, so every partial round costs another full review.

**How to apply:** in a drain's `req.yaml`, write hygiene as "a term a committed hygiene list bans (<the lists' paths>)". Leave the coverage declaration to the reviewer, under the brief's own coverage rule. Say what the report is: a record of the run, except `section_writers`, which is state the next drain carries. Put every fix into the head before a full review, because any push voids it. Related: [[drain-run-the-project-tree-checks-first]], [[review-base-after-fold]].

*References: drain-run-the-project-tree-checks-first, review-base-after-fold*

*Anchors: `agent-fabric:tools/fabric/review_brief.py::A path not read, or a default not read`*

*Observed 2026-11-20 (fabric-coordinator)*
