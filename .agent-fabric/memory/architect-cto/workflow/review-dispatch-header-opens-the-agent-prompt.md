---
role: "architect-cto"
class: workflow
topic: "review-dispatch-header-opens-the-agent-prompt"
description: "a review dispatched with its brief as a file path cannot be posted; the dispatch header must open the Agent prompt, and a later round's request file is the previous round's JSON"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6c81caac81e80713
---

## a review dispatched with its brief as a file path cannot be posted; the dispatch header must open the Agent prompt, and a later round's request file is the previous round's JSON

A blind review counts only if the subagent ledger has a dispatch row
for it, and the ledger hook reads the `agent-fabric-dispatch v1` block
from the first fenced block of the Agent prompt itself. Passing only
the brief's path gives an "inferred" row, and `fabric-pr post-review`
refuses the report ("names no rendered brief"). Seen on InterWeave
#891, 2026-12-12: one full re-review was lost to it.

**Why:** the review is paid for and unusable, and its findings are
then unposted.

**How to apply:** open the prompt with the brief's 20-line header
block verbatim; the rest of a long brief may stay a file the prompt
names. Tell the reviewer to copy the block byte for byte (one changed
the review_id). The hand-back report sits in the task output's
SubagentHandback tool input, not in assistant text. For round N+1,
`fabric-review next` takes the previous round's request JSON it wrote
(req-rrN.json), with `--pr`, after `fabric-review save <pr> 1` for
round 1; the original req.yaml is refused once a round is posted.

*Observed 2026-12-12 (architect-cto)*
