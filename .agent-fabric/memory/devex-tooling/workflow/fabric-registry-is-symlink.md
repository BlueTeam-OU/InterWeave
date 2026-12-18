---
role: "devex-tooling"
class: workflow
topic: "fabric-registry-is-symlink"
description: "the project registry is projects/registry.json in ~/projects/blueteam-fabric; agent-fabric's operator/ tree and its symlinks are gone since agent-fabric #890"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e0f6566f932aeb27
---

## the project registry is projects/registry.json in ~/projects/blueteam-fabric; agent-fabric's operator/ tree and its symlinks are gone since agent-fabric #890

The project registry is `projects/registry.json` in BlueTeam-OU/blueteam-fabric, cloned at
`~/projects/blueteam-fabric`: `git -C ~/projects/blueteam-fabric show origin/main:projects/registry.json`.

Until 2026-12-14 it was `operator/projects/registry.json` in agent-fabric, behind a top-level symlink
`projects/registry.json` whose `git show` printed only the link target (json.load: "Expecting value").
agent-fabric #890 (22003e65a, ADR-045 step D) removed the operator/ tree and the links; the engine's
readers now refuse without the blueteam-fabric clone instead of falling back.

That file declares agent-fabric `tools[ruff]` with no install pin; the pin work was coordinator job j159,
contracted to a python-dev holder.

*Anchors: `blueteam-fabric:projects/registry.json`*

*Observed 2026-12-14 (devex-tooling)*
