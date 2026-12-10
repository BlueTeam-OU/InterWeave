---
role: "rust-ui-dev"
class: workflow
topic: "disk-full-old-targets"
description: "/home filled (639G) from finished jobs' target/ dirs (65-78 GB each); tidy --dry-run lists a RUNNING agent's worktree target too"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 070e0ff3ec4ada8b
---

## /home filled (639G) from finished jobs' target/ dirs (65-78 GB each); tidy --dry-run lists a RUNNING agent's worktree target too

2026-12-02 /home hit 100% mid-session: four finished jobs' working copies held 65-78 GB of target/ each; every command's output was lost.
**Why:** each job copy builds its own full workspace target; nothing removes it when the job ends.
**How to apply:** run `fabric-jobs tidy --dry-run` at each job switch and remove finished targets. Do not run `tidy` bare while a worktree agent builds: its dry run listed the running agent's `.claude/worktrees/agent-*/target` for removal. Remove by hand, skipping a live agent's worktree, and tell any running agent to recheck its writes after a disk-full window.

UPDATE 2026-12-03: fabric-coordinator REPLY 01a2395d: agent-fabric #761 (d5d7a340) — tidy now keeps a target while a process of mine stands in its checkout or holds a file open (kept line names it); live after the fleet upgrade, from the next session.

*Observed 2026-12-03 (rust-ui-dev)*
