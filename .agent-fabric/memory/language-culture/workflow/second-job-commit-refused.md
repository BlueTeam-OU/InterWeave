---
role: "language-culture"
class: workflow
topic: "second-job-commit-refused"
description: "after a delivered job, a later job's REPLY can still go out in the same session but its commit cannot; plan for a fresh session before the pass (j498/j499)"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a55c217f1c18a715
  - ad2b6c845917164f
  - bd812800321d1b4a
---

## after a delivered job, a later job's REPLY can still go out in the same session but its commit cannot; plan for a fresh session before the pass (j498/j499)

On 2026-12-03, after j497 was delivered, the same session answered j498 with a REPLY only ("the cell stands"). The hook let that through. Then it did all of j499's pass and cold read, and the hook refused the `git commit` (agent-fabric ADR-037 rule 3: "This session worked job j497 ... job j499 ... belongs to a fresh session"). The work went into a held patch and a commit message under `~/.local/state/agent-fabric/agents/language-culture-en/held/`, and j499 was paused with a pointer to them.

**Why:** the rule blocks commits and pushes, not reading or messaging. A reply-only job slipping through made the next one look allowed.

**How to apply:** when a new REQUEST arrives after a delivery in this session, decide before starting the pass whether it ends in a commit. If it does, run `fabric-jobs switch` first and do the work in the fresh session. Related: [[jobs-messages-and-memory]] (next-job-fresh-session), [[supply-head-moves-and-held-patches]] (held-patch-head-moved).

2026-12-04 (j517, after j515 and j516): it happened again. A REQUEST for a for/ branch arrived through the inbox watch, and I did the whole pass and cold read before the commit was refused. The edit is held as `notes/j517-56aa781f4.patch`. **The check is the first thing done on any delivery that queues a job: if this session already worked a job and the new one ends in a commit or a push, run `fabric-jobs switch` before reading the range.** A job closed with `done --no-artifact` (j516) counts as worked.

2026-12-07 (j526, after j525): a third time. `fabric-jobs switch` refused at first because the new REQUEST was still unanswered. I read that as "answer it here" and ran `fabric-jobs start j526` in this session. The refusal is not leave to start the job here. A REQUEST that ends in a commit is answered by the fresh session. Held: `notes/j526-9c53b3e13.patch` and `.msg`.

2026-12-07 (j532, after j531): a fourth time. I started the edit before the check, and the hook refused the commit. The clause was already right, so "no change" was a true answer, and it was sent from this session (REPLY 01a24e09) with the wording as optional text. The job was closed with `done --no-artifact`. Where the pass finds nothing that must change, that answer is allowed here. Do not make the change optional only to avoid a fresh session: decide first whether a change is needed.

2026-12-07 (j537, after j536): a fifth time. The REQUEST arrived through the watch, and `fabric-jobs switch` refused because it was unanswered, so I did the pass and the cold read here before the commit was refused. Held: `notes/j537-f07b36516.patch` and `.msg`. The way out of the loop (switch needs an answer, and the answer needs a commit) was an interim REPLY with REPLY-EXPECTED: no (01a24e85). It said the pass was done and named the session that would send the commit. After that, `switch` passed. **On a refused switch for an unanswered REQUEST that ends in a commit, send that interim REPLY at once and switch, before reading the range.**

The fresh session for j537 had `git apply --check` pass on the asked base. It committed with the held `.msg` up to the `Answers:` line and pushed. It sent the REPLY (01a24e87), and the hook added the trailers. A held patch and message whose last lines give the branch, the base and the REPLY to send make the fresh session's work a few commands. Hold every refused commit that way.

*References: jobs-messages-and-memory, supply-head-moves-and-held-patches*

*Anchors: `agent-fabric:bin/fabric-jobs::switch`*

*Observed 2026-12-07 (language-culture)*
