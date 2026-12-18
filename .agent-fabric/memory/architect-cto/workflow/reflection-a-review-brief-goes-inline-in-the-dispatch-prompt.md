---
role: "architect-cto"
class: workflow
topic: "reflection-a-review-brief-goes-inline-in-the-dispatch-prompt"
description: "A code-review dispatch whose prompt only points at the brief file leaves no ledger row, and post-review refuses its report"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8888c4c5ef0e6c3b
---

## A code-review dispatch whose prompt only points at the brief file leaves no ledger row, and post-review refuses its report

The rendered output of `fabric-review brief` goes into the Agent
prompt itself, whole. On 2026-12-13 (InterWeave #913) I wrote the
brief to a scratch file and told the review class to read it: the
dispatch hook reads the prompt for the `agent-fabric-dispatch v1`
header, found none, and logged the run as `other-subagent` with a
null dispatch_id; `fabric-pr post-review` then refused the report
("names no rendered brief"). The review's cost was spent and it could
not count.

**Why:** the ledger row is written from the prompt at dispatch, never
from what the reviewer reads later.

**How to apply:** render the brief, Read it, and paste it as the
prompt. If it happened anyway, do not edit the report's header: fix
what the findings name, say in the PR body that the round could not be
posted, and dispatch a new review inline on the new head.

*Observed 2026-12-13 (architect-cto)*
