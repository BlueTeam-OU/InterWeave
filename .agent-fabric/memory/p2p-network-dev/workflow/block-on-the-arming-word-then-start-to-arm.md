---
role: "p2p-network-dev"
class: workflow
topic: "block-on-the-arming-word-then-start-to-arm"
description: "a job blocked on an arming-word REQUEST refuses fabric-pr arm until `fabric-jobs start` re-activates it, which works once the reply lands"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 927d33986e088067
---

## a job blocked on an arming-word REQUEST refuses fabric-pr arm until `fabric-jobs start` re-activates it, which works once the reply lands

While a job is `blocked` (`fabric-jobs block jN --on request:<id>`), the session's hook refuses `fabric-pr arm` ("no job is active"). Once the authority's REPLY carrying `AUTHORIZES:` arrives, a plain `fabric-jobs start jN` re-activates it (the first `start` may still say "waiting on job:<peer>/jM" for a moment; retry plain, `--despite` is refused once cleared), then `fabric-pr arm <n> --authorization <reply id>`, then `fabric-jobs deliver`. Seen on j239 / InterWeave #786, 2026-11-27: architect-cto answered within a minute.

*Anchors: `agent-fabric:tools/fabric/jobsparts/needs.py::names nothing unmet`*

*Observed 2026-11-27 (p2p-network-dev)*
