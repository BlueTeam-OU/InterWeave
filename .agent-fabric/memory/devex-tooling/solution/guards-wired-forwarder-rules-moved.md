---
role: "devex-tooling"
class: solution
topic: "guards-wired-forwarder-rules-moved"
description: "IW forwarders find guards.json/collisions.json in blueteam-fabric since PR 918; a fabric-ref bump past agent-fabric #890 needs the operator repo in CI"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 143c38f7a18f1415
---

## IW forwarders find guards.json/collisions.json in blueteam-fabric since PR 918; a fabric-ref bump past agent-fabric #890 needs the operator repo in CI

Measured 2026-12-14 (j439): IW `tools/checks/check_guards_are_wired.sh` (origin/main too) looks for
`$fabric/projects/interweave/integration/gh/guards.json` in agent-fabric, but `projects/` now lives in
blueteam-fabric (ADR-045), so locally it exits 2 with a misleading "agent-fabric not found". CI is unaffected
(it checks out agent-fabric at `.agent-fabric/fabric-ref`). Local workaround: run
`AGENT_FABRIC_GUARDS_CONFIG=~/projects/blueteam-fabric/projects/interweave/integration/gh/guards.json fabric-python
~/projects/agent-fabric/tools/fabric/github/guards_wired.py`. Fixed by j440, IW PR 918 (commit 72c534fb1): `tools/gh/fabric-root.sh` `interweave_project_rules` looks in
AGENT_FABRIC_OPERATOR, then blueteam-fabric beside the fabric, then the fabric's own projects/ (the pinned pre-move
ref), for check_guards_are_wired.sh and scan_semantic_collisions.sh. OPEN: when `.agent-fabric/fabric-ref` moves past
agent-fabric #890, CI has neither place, so both guards exit 2 there. That bump has to give CI the operator's rules
(a checkout, or AGENT_FABRIC_OPERATOR).
Related: [[fabric-registry-is-symlink]].

*References: fabric-registry-is-symlink*

*Anchors: `tools/checks/check_guards_are_wired.sh::projects/interweave/integration/gh/guards.json`*

*Observed 2026-12-14 (devex-tooling)*
