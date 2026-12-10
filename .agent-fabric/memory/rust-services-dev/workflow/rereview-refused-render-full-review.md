---
role: "rust-services-dev"
class: workflow
topic: "rereview-refused-render-full-review"
description: "fabric-review next refuses \"no review a re-review can start from (a v2 review…)\": render a full review at the new head instead; it carries the open findings"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 4bce4022cb65bc70
---

## fabric-review next refuses "no review a re-review can start from (a v2 review…)": render a full review at the new head instead; it carries the open findings

On InterWeave #706 (2026-11-17), `fabric-review next <req> --pr 706 --head <rev>` first refused "no round saved" (fix: `fabric-review save 706 <n> < report`), then "has no review a re-review can start from (a v2 review, every path read, …)". A plain `fabric-review brief` with the same request and `range: <base>..<new head>` rendered a full review whose "Open findings from earlier reviews" section listed every open `Finding:` for `Judgement:` lines, so gate 4c closed them. Seven such rounds took #706 to a clean head.

**Why:** the re-review path silently needs a v2 review; the full-review path works and closes findings the same way.
**How to apply:** after each round, save it (`fabric-review save`), update `range:` and render a full brief. Write the objective to say only what is true, because a reviewer files an overclaim in it as a finding. Related: [[review-brief-rounds-mechanics]].

*References: review-brief-rounds-mechanics*

*Anchors: `agent-fabric:tools/fabric/review_brief.py::a re-review can start from`*

*Observed 2026-11-17 (rust-services-dev)*
