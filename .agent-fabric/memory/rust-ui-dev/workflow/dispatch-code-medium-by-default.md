---
role: "rust-ui-dev"
class: workflow
topic: "dispatch-code-medium-by-default"
description: "Dispatch writing subagents as code-medium (sonnet), never code-high/code-plan unless the owner asks: the premium class prompts the owner"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cac68a44e25d2546
---

## Dispatch writing subagents as code-medium (sonnet), never code-high/code-plan unless the owner asks: the premium class prompts the owner

Default writing dispatch: `subagent_type: code-medium`, `model: sonnet`,
`isolation: worktree`. Do not pick code-high (opus) or code-plan because a task
looks hard.

**Why:** the dispatch guard asks the owner to confirm every code-high dispatch
("premium tier only when you explicitly asked for it"); the owner said "try to
avoid this" on 2026-11-26 after two j315 code-high dispatches.

**How to apply:** brief code-medium more tightly instead (exact files, the
reference to mirror, the tests owed); keep the hard design decisions in the
session. code-review on fable is unaffected (standing authorisation).

*Anchors: `agent-fabric:runtime/claude-code/aliases.json::code-medium`*

*Observed 2026-11-26 (rust-ui-dev)*
