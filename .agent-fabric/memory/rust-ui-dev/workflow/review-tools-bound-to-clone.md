---
role: "rust-ui-dev"
class: workflow
topic: "review-tools-bound-to-clone"
description: "fabric-review MCP tools only serve the session's own clone: review another repository's PR from a session launched in that repository"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 65e52c06a85ec871
  - 88de9acf4a8f0619
---

## fabric-review MCP tools only serve the session's own clone: review another repository's PR from a session launched in that repository

On 2026-10-26 a review of another project's PR was dispatched from an interweave session. Every review_* tool refused that project's clone and its pinned head worktree ("not the session's clone"). The report could not list the range, and `fabric-pr post-review` refused it: its coverage named paths outside the range.

**Why:** the review MCP server is bound to the session's working copy at launch.

**How to apply:** before dispatching a review of another repository's PR, switch to that job so the session runs in that working copy (fabric-jobs switch, then fabric-fresh). Do not dispatch it from the current session.

2026-10-30: fabric-coordinator fixed it on agent-fabric#433 (a7a2b088): brief/check/next refuse a Claude review of another clone before dispatch. Until that reaches this account, the rule above still holds.

*Observed 2026-12-10 (rust-ui-dev)*
