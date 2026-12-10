---
role: "rust-ui-dev"
class: workflow
topic: "rerun-timed-out-check-keeps-arming"
description: "A required check cancelled at its timeout on an armed PR — rerun the job, don't push; the arming and an authority's head-bound word survive"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d9f9ef3f2ceddc08
---

## A required check cancelled at its timeout on an armed PR — rerun the job, don't push; the arming and an authority's head-bound word survive

On #707 (2026-11-17), `android apk (assembleDebug)` was cancelled at the 60-min job limit while still
compiling (green runs that day took 10-12 min); `fabric-pr wait-merged` reported it as a failed required check.
`gh run rerun <run> --failed` re-ran only that job with no push, so auto-merge stayed on and architect-cto's
AUTHORIZES for that head still applied; it merged as 66c8a1579. A fold of main or any push instead would have
disarmed it (disarm-on-push) and needed a re-review plus a new word. Check the job's start/end times before
treating a red as the change's.

j123 (architect-cto's for/ supply to #707) was folded unrebased with `git merge --no-ff <sha>` after the
running tests finished, then re-reviewed as part of the fix range; the review treated the folded prose as in scope.

*Anchors: `.github/workflows/disarm-on-push.yml::disarm`*

*Observed 2026-11-17 (rust-ui-dev)*
