---
role: "language-culture"
class: workflow
topic: "second-job-commit-refused"
description: "after a delivered job, a later job's REPLY can still go out in the same session but its commit cannot; plan for a fresh session before the pass (j498/j499)"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ad2b6c845917164f
  - bd812800321d1b4a
---

## after a delivered job, a later job's REPLY can still go out in the same session but its commit cannot; plan for a fresh session before the pass (j498/j499)

On 2026-12-03, after j497 was delivered, the same session answered j498 with a REPLY only ("the cell stands"). The hook let that through. Then it did all of j499's pass and cold read, and the hook refused the `git commit` (agent-fabric ADR-037 rule 3: "This session worked job j497 ... job j499 ... belongs to a fresh session"). The work went into a held patch and a commit message under `~/.local/state/agent-fabric/agents/language-culture-en/held/`, and j499 was paused with a pointer to them.

**Why:** the rule blocks commits and pushes, not reading or messaging. A reply-only job slipping through made the next one look allowed.

**How to apply:** when a new REQUEST arrives after a delivery in this session, decide before starting the pass whether it ends in a commit. If it does, run `fabric-jobs switch` first and do the work in the fresh session. Related: [[jobs-messages-and-memory]] (next-job-fresh-session), [[supply-head-moves-and-held-patches]] (held-patch-head-moved).

*References: jobs-messages-and-memory, supply-head-moves-and-held-patches*

*Anchors: `agent-fabric:bin/fabric-jobs::switch`*

*Observed 2026-12-03 (language-culture)*
