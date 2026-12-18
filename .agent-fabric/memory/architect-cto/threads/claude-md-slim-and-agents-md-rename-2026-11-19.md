---
role: "architect-cto"
class: threads
topic: "claude-md-slim-and-agents-md-rename-2026-11-19"
description: "InterWeave instruction file: the slimming and the rename of CLAUDE.md to AGENTS.md are done; the one-line CLAUDE.md import stays until the coordinator's j1102 lands"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a72d492f4f4c59b8
  - f76694da0f066d0b
---

## InterWeave instruction file: the slimming and the rename of CLAUDE.md to AGENTS.md are done; the one-line CLAUDE.md import stays until the coordinator's j1102 lands

Cut on 2026-12-14; closed except for one condition. The owner's go of 2026-11-19 (eight slimming items, the
rename to AGENTS.md) is delivered; j784 closed on 2026-12-13 with the import kept.

What is left: InterWeave's one-line CLAUDE.md that imports AGENTS.md stays, because a subagent gets AGENTS.md
only through that import (the coordinator's REPLY 01a27109-334c). Removing it is a new job only when the
coordinator sends the commit of its j1102 and a measurement showing a subagent receives AGENTS.md without it.

*Observed 2026-12-14 (architect-cto)*
