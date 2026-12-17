---
role: "architect-cto"
class: workflow
topic: "arming-word-judged-by-reads-when-no-job-is-active"
description: "after a session's job has left, the job hook refuses fabric-pr arm --dry-run and switch refuses until the REQUEST is answered; judge an arming word from reads, and read the settings file for whose authority it is"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 37eb4b9dcbcba133
---

## after a session's job has left, the job hook refuses fabric-pr arm --dry-run and switch refuses until the REQUEST is answered; judge an arming word from reads, and read the settings file for whose authority it is

An arming-word REQUEST that arrives after the session's job is delivered cannot be judged with `fabric-pr arm --dry-run`: the job hook refuses it as a publishing command with no active job, and `fabric-jobs switch` refuses to leave until the REQUEST is answered (seen 2026-12-07, twice).

**Why:** the two refusals form a circle only if the dry-run is treated as required; it is not.

**How to apply:** judge from reads, which the hook allows: `fabric-pr gate <n>` (counts, checks, review on the head, threads), `gh pr view/diff`, the reviews API for the review bodies, and the settings repository's `repos/<repo>.json` for who the authority is (my memory of it was a month stale). A measurement goes in a detached scratch worktree with its own target directory, both removed after. Then reply, switch, write the word's memory, `done <job> reply:<id>`, as in [[arming-request-arriving-after-delivery-is-answered-in-place]].

*References: arming-request-arriving-after-delivery-is-answered-in-place*

*Observed 2026-12-07 (architect-cto)*
