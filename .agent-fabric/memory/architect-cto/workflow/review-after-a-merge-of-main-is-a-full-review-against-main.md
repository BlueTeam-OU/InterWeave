---
role: "architect-cto"
class: workflow
topic: "review-after-a-merge-of-main-is-a-full-review-against-main"
description: "after merging origin/main into a reviewed PR, brief a full review of origin/main..head, never a re-review of the merge range with main's code out of scope"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b14cae0e0a6ff79b
---

## after merging origin/main into a reviewed PR, brief a full review of origin/main..head, never a re-review of the merge range with main's code out of scope

After a merge of origin/main into a PR whose earlier head was reviewed,
the review of the new head is briefed as `mode: review`, `pr: <n>`,
`range: <origin/main sha>..<head>`: the PR's own diff, every path of
which the reviewer reads.

**Why:** on #755 (2026-11-25, j867) I briefed a re-review of
`<last reviewed head>..<merge head>` and put the code that arrived from
main out of scope. That range lists every file main brought in (62),
the reviewer's coverage block answered them with a default of "not
read", and `fabric-pr review-status` filed the posted review as
partial, not coverage: the arm stayed refused and the round was paid
for twice.

**How to apply:** a re-review range is for fix commits only. When the
range since the last review holds a merge of main, write a full-review
request against origin/main with an empty `out_of_scope`; the renderer
numbers new findings past the earlier chain's labels on its own.

**Repeated 2026-11-25 evening (j784, same PR), three rounds lost.** The index line for this memory was past
MEMORY.md's load limit, so the session never saw it. What the repeat added: `fabric-pr post-review` refuses a
range whose base is neither the merge-base nor the last counted head; a posted PARTIAL review removes the
checkpoint, after which only the full review from the merge-base is accepted. Check
`fabric-pr review-status <n>` for the last counted head before writing the request.

*Anchors: `agent-fabric:tools/fabric/review_brief.py::A path not read`*

*Observed 2026-11-25 (architect-cto)*
