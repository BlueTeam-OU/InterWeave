---
role: "ux-designer"
class: workflow
topic: "switch-before-another-jobs-edit"
description: "once a session has worked a job, switch before writing another job's edits; the commit hook refuses them"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - aaf12d2cbb4675b5
---

## once a session has worked a job, switch before writing another job's edits; the commit hook refuses them

A session that has worked one job cannot commit or push for another (agent-fabric ADR-037 rule 3, the PreToolUse hook). Met twice: j149 (2026-11-19) and j159 part 2 (2026-11-22). Both times the edit was written first and then had to be saved as a patch for the fresh session.
**Why:** the edit gets done twice, once written and once applied, and it waits a session.
**How to apply:** when a blocker clears for another job mid-session (a ruling arrives), set the current job's state, `fabric-jobs switch` to the other job and write its edit in the fresh session. Only reading and messages that need no commit stay in this session. Related: [[review-rounds-mechanics]].

*References: review-rounds-mechanics*

*Observed 2026-11-22 (ux-designer)*
