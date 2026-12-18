---
role: "rust-ui-dev"
class: workflow
topic: "merge-target-replaces-whole-section"
description: merge_target replaces the WHOLE named slice section; a correction of a few lines goes without it, filed beside
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 43036894733849ae
---

## merge_target replaces the WHOLE named slice section; a correction of a few lines goes without it, filed beside

A memory's `merge_target: "<heading>"` makes the drain replace that whole slice section with the memory's text. Use it only when the memory restates the entire section. A correction of a few lines of another holder's section goes without merge_target, so it is filed beside the section.

**Why:** my e2e-serving-waits-for-hello carried merge_target on rust-ui-dev-01's j15 section in desktop-e2e-load-flakes; the 12-07 drain wiped the j15 recipe, the Peer::deliver defect and the timings (fabric-coordinator OBSERVATION 01a2600d-3922, #875 review F1).

**How to apply:** before adding merge_target, read the target section and check that the memory carries all of it. Related: [[labels-english-supplier]].

*References: labels-english-supplier*

*Anchors: `agent-fabric:memory/README.md::merge_target`*

*Observed 2026-12-10 (rust-ui-dev)*
