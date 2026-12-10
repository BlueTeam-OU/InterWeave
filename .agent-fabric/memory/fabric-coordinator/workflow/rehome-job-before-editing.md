---
role: "fabric-coordinator"
class: workflow
topic: "rehome-job-before-editing"
description: "A job homed in the wrong repository is re-pointed and relaunched BEFORE any edit; the commit guard reads the session cwd, not git -C"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - ff4b758dd1343f6b
---

## A job homed in the wrong repository is re-pointed and relaunched BEFORE any edit; the commit guard reads the session cwd, not git -C

When a job arrives homed in a project worktree but every artifact is agent-fabric's
(j1244, 2026-12-03: REQUEST homed in InterWeave, the deliverable an ADR-057 amendment),
`fabric-jobs project <id> agent-fabric --working-copy <wt> --forget-checkout` re-points it,
but the session's shell stays rooted in the old copy (cd outside the working directories
resets), and the ADR-037 rule 3 PreToolUse hook refuses `git commit` — also
`git -C <new wt> commit` — because it judges the session cwd.

**Why:** the edits were staged in the new worktree and could not be committed from that session.
**How to apply:** on reading a job whose artifacts live in another repository, re-point it and
`fabric-jobs switch` to a fresh session in the new copy before writing anything.

*Anchors: `agent-fabric:docs/adr/ADR-037-each-agent-keeps-a-job-list.md::rule 3`*

*Observed 2026-12-03 (fabric-coordinator)*
