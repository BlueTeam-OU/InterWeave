---
role: "rust-ui-dev"
class: workflow
topic: "review-brief-inline-for-ledger"
description: "fabric-pr post-review refuses a report whose dispatch has no ledger row; the review agent's prompt must carry the brief text inline, not a path to it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 45ae96a803f69355
---

## fabric-pr post-review refuses a report whose dispatch has no ledger row; the review agent's prompt must carry the brief text inline, not a path to it

On #898 (2026-12-13) I dispatched the code-review agent with a prompt that only named the brief file's path. The report was good, but `fabric-pr post-review` refused it: the subagent ledger row had `dispatch_id: null`, so "names no rendered brief". The SubagentStop/ledger hook reads the dispatch block from the prompt itself.

**Why:** a whole review round (about 10 minutes of review plus my time) was spent on a report that the gate cannot count.

**How to apply:** render with `fabric-review brief <req.yaml> > brief.md`, then put the brief's full text, dispatch block first, into the Agent prompt. Never pass just the path. Related: [[fabric-review-brief-usage]].

*References: fabric-review-brief-usage*

*Observed 2026-12-13 (rust-ui-dev)*
