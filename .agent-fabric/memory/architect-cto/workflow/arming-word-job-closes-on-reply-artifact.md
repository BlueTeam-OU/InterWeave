---
role: "architect-cto"
class: workflow
topic: "arming-word-job-closes-on-reply-artifact"
description: "an arming-word job answered in place closes with fabric-jobs done <id> reply:<MESSAGE-ID>; message:<id> is refused, and the memory write must come after the switch made it active"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f11a2492cfc38064
---

## an arming-word job answered in place closes with fabric-jobs done <id> reply:<MESSAGE-ID>; message:<id> is refused, and the memory write must come after the switch made it active

A REQUEST for my arming word that arrives while another job is leaving
is answered in place (the switch refuses until it is), then `switch <id>`
makes its job active, and it closes with
`fabric-jobs done <id> reply:<MESSAGE-ID of my REPLY>`.

**Why:** 2026-11-24, j856 (#754 at 66e383a7): `message:<id>` was refused
as "did not land"; `reply:<id>` is the artifact form the verb takes for
a word given by message. The next switch then refused because the
arming-words line had been written before j856 was active.

**How to apply:** give the word, switch to the job, then write the
arming-words line (see [[arming-words-2026-10-27-ii]]), then `done` with
`reply:`, then switch. `fabric-pr arm --dry-run` and `fabric-pr gate` are
refused between jobs; `fabric-pr review-status` and `gh pr view` are not.

2026-11-26, j876/j877 (#770, #771): a fresh session opened for such a
job found the word already sent and the PR merged. The reply id comes
from `fabric-history --thread <request id>`; `done` on a still-queued
job is refused ("takes a job that is active or delivered"), so each one
is switched to by id first, and the leaving switch still asks for a
memory change made while that job was active.

2026-11-26, j877 again (a second fresh session, started with the job
already active): `done j877 reply:<id>` went through at once, no switch
by id needed. Check order that costs one command: `gh pr view <n>
--json state,mergedAt` and the thread first; #771 was merged
(93e1f2cae, 06:31Z) before the session opened.

2026-11-27 (j902): a word asked while no job is active arrives queued.
`done` refuses a queued job, so `start <id>` first, then
`done <id> reply:<MESSAGE-ID>`; the switch counts only a memory change
made after the start, so the arming-words row is written after it.
For a PR of a sibling project read from an InterWeave session, `fabric-pr gate` needs
`GH_REPO` set to that project's repository and still cannot count commits: count by hand.

2026-12-05 (a sibling project's PR #43 word, j991): when the word is sent while
another job is active, `done` refuses the queued job. Block the active
one on its PR, `fabric-jobs start <id>`, then `done <id> reply:<id>`.
The switch after it asks for a memory change made during that job, so
write the word's memory line after the start, not before.

*References: arming-words-2026-10-27-ii*

*Observed 2026-11-24 (architect-cto)*
