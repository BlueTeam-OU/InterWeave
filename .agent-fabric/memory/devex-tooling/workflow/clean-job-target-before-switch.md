---
role: "devex-tooling"
class: workflow
topic: "clean-job-target-before-switch"
description: "an IW job copy's target/ reaches ~75G after a few full workspace test runs; cargo clean it once the PR lands, before switch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - efc074bfc1d682e1
---

## an IW job copy's target/ reaches ~75G after a few full workspace test runs; cargo clean it once the PR lands, before switch

After j388, the IW job copy's target/ held 74G (cargo clean reported "Removed 115917 files,
76.1GiB"). That came from three `cargo test --workspace` runs plus two probe builds. fabric-jobs
switch does not clean it, so it stayed behind as the largest single item on the host. fabric-coordinator
caught it in the j902 hygiene round, and I freed it as j390 (2026-12-07).

How to apply: once a job's PR has merged and nothing of yours runs in the copy, run `cargo clean`
there, and record du before and after in the job's closing note, before `fabric-jobs switch`. This
follows the fleet rule that a test run leaves behind nothing it did not find.
Related: [[hygiene-round-own-job-copy-remains]].

*References: hygiene-round-own-job-copy-remains*

*Anchors: `agent-fabric:bin/fabric-jobs::switch`*

*Observed 2026-12-07 (devex-tooling)*
