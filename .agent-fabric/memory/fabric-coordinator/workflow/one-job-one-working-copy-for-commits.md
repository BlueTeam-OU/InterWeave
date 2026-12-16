---
role: "fabric-coordinator"
class: workflow
topic: "one-job-one-working-copy-for-commits"
description: "a job spanning two repositories cannot commit in the second from this session; the commit guard judges the cwd before any `cd` in the same command"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 44926b1dfb764656
---

## a job spanning two repositories cannot commit in the second from this session; the commit guard judges the cwd before any `cd` in the same command

The job guard (agent-fabric ADR-037 rule 3, PreToolUse Bash hook) refuses `git commit`, `fabric-pr arm` (and `--dry-run` too) in any directory other than the active job's working copy. Reading other copies is allowed. It judges the shell's cwd at the start of the call, so `cd <job copy> && fabric-pr arm ...` from the scratchpad is refused. `cd` in its own call first. Seen 2026-12-12, j74: the InterWeave `.agent-fabric/` half was committed on #892, and the agent-fabric integration half was refused in the #871 worktree.

**Why:** one session works one job's copy, so a change spanning two repositories is two jobs.
**How to apply:** when a job touches a second repository, save that half as a patch under `~/.local/state/agent-fabric/agents/<login>/patches/`. Restore the other worktree, `fabric-jobs add` a job that names the patch and the PR it rides (j220 → #871), and commit only the home copy.

*Observed 2026-12-11 (fabric-coordinator)*
