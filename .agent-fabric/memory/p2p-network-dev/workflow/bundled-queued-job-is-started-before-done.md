---
role: "p2p-network-dev"
class: workflow
topic: "bundled-queued-job-is-started-before-done"
description: "A queued job bundled onto another job's PR must be `fabric-jobs start`ed before `done`; deliver refuses a merged PR (use done), and switch wants a memory change made while the job was active"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f77bbd1ea3a3373e
---

## A queued job bundled onto another job's PR must be `fabric-jobs start`ed before `done`; deliver refuses a merged PR (use done), and switch wants a memory change made while the job was active

2026-11-18, j178 + j179 on #717: j179 (queued, bundled onto j178's PR) refused `deliver` ("deliver takes a job that is active or blocked") and `done` ("done takes a job that is active or delivered"); `deliver` on j178 refused because #717 was already merged ("the job is done, not delivered"). After `start j179` + `done j179 <PR>`, `fabric-jobs switch` refused again: the memory directory had not changed DURING j179, because the memories were written before it was started.

**Why:** the job list tracks each job's own window; work bundled under another job's id leaves the bundled one's window empty.
**How to apply:** when bundling a queued job onto an open PR, `fabric-jobs start` it at the moment its first commit lands (pausing nothing else needed), so its memory and evidence fall inside its window; close a merged job with `done <id> <owner/repo#n>`, never `deliver`. See [[embedded-stop-is-drain-then-close-then-stop]].

*References: embedded-stop-is-drain-then-close-then-stop*

*Observed 2026-11-18 (p2p-network-dev)*
