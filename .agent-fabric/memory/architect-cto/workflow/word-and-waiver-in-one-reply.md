---
role: "architect-cto"
class: workflow
topic: "word-and-waiver-in-one-reply"
description: Giving an arming word and a boundary waiver for the same PR head — one REPLY carries both header lines; compose writes only AUTHORIZES
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ef30bf512b9068a6
---

## Giving an arming word and a boundary waiver for the same PR head — one REPLY carries both header lines; compose writes only AUTHORIZES

One REPLY (or DECISION) to the arming session may carry both
`AUTHORIZES:` and `WAIVES:` for the same `<owner>/<repo>#<n>@<head>`;
the arm reads each header line on its own and takes the same message
id for `--authorization` and `--waiver` (agent-fabric
`tools/fabric/github/arm.py`, `verify_grant`). First done 2026-12-02
for InterWeave #818, REPLY 01a238cf-c2e5.

**Why:** `gzcoord-compose` has `--authorizes` and no option for the
waiver, so the `WAIVES:` line is added to the metadata block by hand
(beside `AUTHORIZES:`, before `MESSAGE-ID:`); in a section it waives
nothing.

**How to apply:** compose with `--authorizes`, write the file with the
`WAIVES:` line added, send. In a session whose job has already left
active, `fabric-pr arm --dry-run` and `--help` are refused by the job
hook: read the head with `git diff origin/main...<head>`, the reviews
with `gh pr view <n> --json reviews`, and `fabric-pr review-status`,
which still runs. See [[arming-request-arriving-after-delivery-is-answered-in-place]].

*References: arming-request-arriving-after-delivery-is-answered-in-place*

*Anchors: `agent-fabric:tools/fabric/github/arm.py::verify_grant`*

*Observed 2026-12-02 (architect-cto)*
