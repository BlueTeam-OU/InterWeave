---
role: "devex-tooling"
class: workflow
topic: "memory-store-must-bind-role"
description: "before writing a roles_class memory, check the working copy's project taxonomy binds devex-tooling; else file it in the store of the project it is about"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7da145cce6acb8ea
---

## before writing a roles_class memory, check the working copy's project taxonomy binds devex-tooling; else file it in the store of the project it is about

A Claude memory lands in the store of the cwd's working copy, and the
drain admits it only if that project's `.agent-fabric/taxonomy.json`
binds the role. The 2026-11-17 drain (fabric-coordinator's j689) refused
five of mine: two fabric memories written from a sibling
project's copy (taxonomy: architect-cto, fabric-coordinator, rust-services-dev)
and three from another sibling project (brand-comms only). Re-filed in j342: four
moved to the agent-fabric store, one (brand-comms's release.py) dropped.

**Why:** a supply job in another role's project tempts writing the
lesson where you stand; it then never reaches the corpus.

**How to apply:** a lesson about the fabric (fabric-pr, fabric-jobs,
review rounds, CI audits across repos) goes in
`~/.claude/projects/-home-devex-tooling-projects-agent-fabric/memory/`
whatever the cwd; a lesson about a project whose taxonomy lacks
devex-tooling is either the fabric's or not mine to keep. Asking for a
taxonomy binding is a request to fabric-coordinator.

*Anchors: `.agent-fabric/taxonomy.json::devex-tooling`*

*Observed 2026-11-17 (devex-tooling)*
