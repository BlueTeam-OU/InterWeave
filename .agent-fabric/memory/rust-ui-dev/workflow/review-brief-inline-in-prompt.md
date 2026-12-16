---
role: "rust-ui-dev"
class: workflow
topic: "review-brief-inline-in-prompt"
description: "a review dispatch must carry the rendered brief's text in its prompt, not a path to it; otherwise the ledger row has dispatch_id null and fabric-pr post-review refuses the report"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a7acd2e070f70578
---

## a review dispatch must carry the rendered brief's text in its prompt, not a path to it; otherwise the ledger row has dispatch_id null and fabric-pr post-review refuses the report

Pass the rendered `fabric-review brief` output itself as the review agent's prompt. A prompt such as "your brief is the file X" does not work.

**Why:** on PR #874 (2026-12-10) both review dispatches pointed at the brief file. The SubagentStop hook wrote their ledger rows (`~/.local/state/agent-fabric/agents/<login>/ledger.jsonl`) with `"dispatch_id": null, "attribution": "inferred"`. Round 1 was posted anyway. Round 2 was refused: "the dispatch_id ... names no rendered brief: the subagent ledger has no dispatch row of it". A full review round was lost.

**How to apply:** render with `fabric-review brief <yaml> > brief.md` and check it rendered. Then dispatch the code-review class with the file's whole text as the prompt, adding at most one line about coverage. Related: [[render-brief-before-dispatch]], [[review-base-after-fold]].

*References: render-brief-before-dispatch, review-base-after-fold*

*Anchors: `agent-fabric:runtime/claude-code/agents/code-review.md::dispatch`*

*Observed 2026-12-10 (rust-ui-dev)*
