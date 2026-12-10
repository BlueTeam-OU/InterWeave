---
role: "fabric-coordinator"
class: workflow
topic: "drain-project-half-pins-fabric-ref"
description: "A drain's project half writes .agent-fabric/fabric-ref to the fabric commit it indexed against, in the drain PR; InterWeave #735 left it out until review 4 caught it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - ca1f7ed46efd5243
---

## A drain's project half writes .agent-fabric/fabric-ref to the fabric commit it indexed against, in the drain PR; InterWeave #735 left it out until review 4 caught it

The project half of the 2026-11-17 drain (InterWeave #735, j968) regenerated the role indexes against agent-fabric 2629b337 (#658's merge). It left `.agent-fabric/fabric-ref` at f8f91855. The fourth review flagged it as a risk. agent-fabric `memory/README.md` ("Landing a drain") says the project's drain branch writes that commit to fabric-ref. CI then checks the fabric out at the commit the indexes list.

**Why:** an index that lists domain slices from a newer fabric than the pin is the drift lint reports. And the pin is what moves a fabric change into the project's CI.

**How to apply:** make it part of the assembly step, before the first commit:
1. Write the full id of the commit you assembled against to `.agent-fabric/fabric-ref`.
2. Run `cargo xtask checks` and the self-test loop with `AGENT_FABRIC_ROOT` at that commit.
3. Commit the pin as its own `Kind: work` commit on the drain PR.

On develop-qzapp, check_unused_dependencies and its self-test fail because cargo-machete is not installed; that is the host, not the pin. Related: [[fabric-ref-bump-rides-the-consumer]], [[drain-review-brief-states-committed-hygiene]].

*References: drain-review-brief-states-committed-hygiene, fabric-ref-bump-rides-the-consumer*

*Anchors: `agent-fabric:memory/README.md::Landing a drain, in this order`*

*Observed 2026-11-20 (fabric-coordinator)*
