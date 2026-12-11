---
role: "architect-cto"
class: workflow
topic: "arming-word-between-jobs-reads-through-gh"
description: "An arming-word REQUEST that arrives after my job is delivered must be answered before the switch, and in that gap fabric-pr arm --dry-run is refused; read the PR through gh and fabric-pr review-status instead"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9fd074af1d7287c3
---

## An arming-word REQUEST that arrives after my job is delivered must be answered before the switch, and in that gap fabric-pr arm --dry-run is refused; read the PR through gh and fabric-pr review-status instead

When an arming-word REQUEST lands after the active job is delivered,
`fabric-jobs switch` refuses to leave until the REQUEST is answered,
and with no job active the session guard refuses `fabric-pr arm
--dry-run --any-owner` as a publishing command (met 2026-12-04, #831,
between j968 and j969).

**Why:** the guard treats every `fabric-pr arm` as a publish once a
session's job has left active; the reply itself (`gzcoord-send`) is
allowed.

**How to apply:** give the word from reads only: `gh pr view <n>
--json headRefOid,files`, `git diff origin/main...<head>`, `fabric-pr
review-status <n>`, `fabric-pr gate <n>` and the last posted review's
body through `gh api`; send the REPLY with AUTHORIZES; then `switch`
(it activates the request's job), `done <id> reply:<MESSAGE-ID>`. The
requester's own job waits on mine being closed, so close it at once.
See [[arming-request-arriving-after-delivery-is-answered-in-place]]
and [[arming-word-job-closes-on-reply-artifact]].

*References: arming-request-arriving-after-delivery-is-answered-in-place, arming-word-job-closes-on-reply-artifact*

*Observed 2026-12-04 (architect-cto)*
