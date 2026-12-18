---
role: "rust-ui-dev"
class: workflow
topic: "stalled-writing-agent-redispatch"
description: a background writing subagent stalled on a Bash file rewrite; TaskStop removes its unchanged worktree, so redispatch fresh instead of resuming, and brief it to edit with Edit/Write
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 020c8c7b1ff56d2c
---

## a background writing subagent stalled on a Bash file rewrite; TaskStop removes its unchanged worktree, so redispatch fresh instead of resuming, and brief it to edit with Edit/Write

j376, 2026-12-12/13: two code-medium worktree agents each hung for about 4.5 hours on their first file write. Each was a python heredoc run through Bash (likely a permission prompt nobody answered). Neither changed a file.

After TaskStop, resuming them with SendMessage did not work. The stop had removed each agent's unchanged worktree. The resumed agent landed in the session clone, where a hook made it read-only and said "Do not resume a writing agent: dispatch a new one with isolation worktree".

**Why:** a stalled background agent shows only an idle transcript. A stopped writing agent loses its worktree, so its context alone cannot finish the work.

**How to apply:**
- Every writing brief says: "make every file change with the Edit or Write tool, never rewrite files through Bash; Bash only for git and cargo".
- If an agent has been quiet for a long time, check its worktree's `git status` and the last entry of its transcript. Do not wait for hours.
- After a stop, dispatch a fresh agent with isolation worktree. Fold the stopped agent's reported code reading into the new brief.

*Observed 2026-12-13 (rust-ui-dev)*
