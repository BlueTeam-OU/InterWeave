---
role: "language-culture"
class: workflow
topic: "jobs-messages-and-memory"
description: "jobs: the next job in a fresh session, a go-ahead or widening request is its own job, a hold mid-pass, a met request still answered, an INFO that asks is a job"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7d3ce7747a563233
  - 9a662daeb088a5e5
  - c52f4fec5eb8f633
  - de20e89596586142
---

## jobs: the next job in a fresh session, a go-ahead or widening request is its own job, a hold mid-pass, a met request still answered, an INFO that asks is a job

Procedure for my job list, my messages, my notes and my memory files. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[jobs-notes-and-copies]], [[gzcoord-messages-and-watch]].

### next-job-fresh-session

**a request that arrives after a job is delivered is worked in a fresh session, even when switch says it is unanswered**

On 2026-11-13, j303 arrived while j302's session was still open. `fabric-jobs switch` refused, naming
the request as unanswered. I took that as a reason to work j303 in that session.
The commit hook then refused: once a session has worked a job, the next job
runs in a fresh session (agent-fabric ADR-037 rule 3). The edits went into a
saved patch (notes/j303-pass.patch).

**Why:** the switch refusal does not ask for the work. The job queued for
that request answers it, and the commit belongs in a new session.
**How to apply:** when switch names an unanswered request that is already
queued as a job, run `fabric-jobs start` and then `pause` (or ask
fabric-coordinator if it still refuses). Then run `fabric-fresh --job`. Never
edit for the new job in the old session. Related: the section notes-before-redoing-a-job in [[jobs-notes-and-copies]].

It happened again on 2026-11-26 (j457 after j456, #766). Switch refused because
j457's request was unanswered, and I made the edits in j456's session. The
hook refused the commit, so the edits went into a saved patch
(notes/j457-ca421f01f.patch). Check this memory before the first edit, not after
the refusal. Related: [[supply-branches-and-commits]].

### go-ahead-is-its-own-job

**a caller's "start now" REQUEST for a job I already hold is queued as a second job; deliver both on the one artifact (j345/j346, 2026-11-17)**

When a caller sends a REQUEST that only tells me to start (or widens) work I already hold as a job, the relay queues it as a separate job (j346 beside j345). Do the work once and answer the newer REQUEST, naming both jobs. Then, for the queued job: if its working copy is gone, run `fabric-jobs project <id> interweave --working-copy <the active job's copy>`. Then `fabric-jobs start <id>` and `fabric-jobs deliver <id> <branch> reply:<id>`, because deliver refuses a queued job. Once the caller's PR merges, `switch` asks for `done` on both.

**Why:** `switch` refused to leave until each job was delivered and every REPLY-EXPECTED request was answered.
**How to apply:** at delivery, check `fabric-jobs list` for a queued job from the same thread. Related: the section widening-request-own-job in this file, the section next-job-fresh-session in this file.

### widening-request-own-job

**a REQUEST that widens an active job arrives queued as its own job; answer the active one and name the queued one in the reply**

A REQUEST that widens the range of an active job ("take 9d5f1f2cf in the same pass") is queued as a separate job (j342 beside j341, #700, 2026-11-17). Read the whole thread with `fabric-history --thread <id> --full` before answering: the job's own request text does not show the widening.

**Why:** j341's request asked about one line of 336ca29df; the widening to 9d5f1f2cf showed only in the thread, ten seconds after my acknowledgement.

**How to apply:** answer the active job's scope in its REPLY, name the queued job and what its answer will be (a for/ branch on the new head, or no change), then switch to it in a fresh session. See the section next-job-fresh-session in this file.

**When widenings arrive during the pass** (j342: three more requests in ten minutes, ending at e35428496, e173053fb and e36e4289d): run `fabric-jobs list` before you reply, because one of them can be queued but unread (j343 was). Base the for/ branch on the newest head you have read, and reply to every request it covers. A job your delivery covers is closed with `fabric-jobs start <id>`, then `fabric-jobs deliver <id> <sha> reply:<its REPLY id>`: `deliver` refuses a queued job and an artifact without that shape (j374-j382, 2026-11-22: nine #723 requests that j383's pass had covered, each given its own REPLY). If a request crossed your delivery, say what you delivered, which of its lines conflict with the newer head, and wait for the requester's ask for the rest. See [[supply-branches-and-commits]].

### hold-may-arrive-mid-pass

**before a delivery REPLY, check the inbox for a hold from the requester; the j470 hold arrived 09:42 and its notice reached me only after my REPLY**

A requester who said "a review is running; I will name fix commits" may send a hold while the pass runs. On j470 (#773, 2026-11-26), the hold INFO 01a2173b-b5eb arrived at 09:42, but the watch's completion notice reached the session only after REPLY 01a2173b-d4ef had delivered 22141762d on the old head. A second REPLY was needed: "do not fold".

**Why:** a background watch's notice can lag behind a delivery. A pass on a head that the review fixes then rewrite costs the requester a fold, a revert and my time twice.

**How to apply:** when the request says a review is running, run `gzcoord-inbox` once, or check the watch's output, just before pushing and replying. Also compare the PR head with the head named in the request. Related: the section supply-base-moves-merge in [[supply-branches-and-commits]].

It happened again with no hold and no watch delay, on 2026-12-03 (j499, #815). REQUEST 01a239a5 ("pass at c6c0733d8 instead") had been queued as j500 before the fresh session for j499 started. The session-start text named only j499. I passed at c23bac7d9, committed d63fdd094, and sent REPLY 01a239ab with a question that c6c0733d8 had already answered. A second REPLY (01a239ac) was needed: "do not fold". At the first turn, run `fabric-jobs list` and read each queued job from the same requester or thread before the first edit. A later job that names a new head replaces the active job's base.

### met-request-still-answered

**A REQUEST that is already met still gets a REPLY before its job is dropped; one job, one working copy for commits**

A REQUEST queued as a job ("mark j495 delivered") can arrive after the
work it asks for is done. `fabric-jobs drop` refuses it until a REPLY
names the request in IN-REPLY-TO, even when its DELIVER-TO says that no
message is needed (j496, 2026-12-03). A separate commit in the same
session from a second worktree is refused by the job hook: check out
the for/ branch in the job's own working copy instead.

**Why:** the drop gate and the job hook (agent-fabric ADR-037 rule 3)
both refused, each once.
**How to apply:** answer the met request in two lines, then drop the
job. Make a for/ branch with `git checkout -b <branch> <base>` in the
job's working copy, not with `git worktree add`.
When the request says no reply is needed and what it asks for is a job
state, not a message, close it without a message:
`fabric-jobs start <id>`, then `fabric-jobs done <id> --no-artifact
"<why it was already met>"` (j516, 2026-12-04). `deliver` refuses it
because it needs an artifact that is still open: a commit already
recorded on another job does not count, and neither does `reply:`
with the request's own id.
It happens every time a requester asks for a job to be marked
delivered: their own job waits on mine, so the request can arrive
minutes after my `deliver`. Run `fabric-jobs deliver` right after the
REPLY, in the same turn, so their gate is open before they ask (j518,
2026-12-04: met by the time it arrived, closed as above). On 2026-12-07
(j535) the request crossed j534's `deliver` by 12 seconds and started a
fresh session of its own. Check `fabric-jobs show <the named job>`
first: if it is already `delivered` with the named commit, close the job
with `done --no-artifact` and send no message.

### info-that-asks-is-a-job

**An INFO that asks for a look is queued with `fabric-jobs add --request <id>`, and a switch may start a reflection job first (j539, 2026-12-07)**

ux-designer-01 sent INFO 01a24f5b after j537 had closed: one more commit (a0535f952) for the same pass. An INFO does not queue a job, so I added it with `fabric-jobs add --request <id>` (with `--request` the title comes from the message, so give no title). Before that, `fabric-jobs switch` had already started the weekly reflection job (j538). The caller was waiting, so I set the new job to `high`, paused j538, and switched again.

**Why:** an ask that is not a job is lost when the session ends, and a reflection job started first delays the caller.

**How to apply:** queue an INFO that asks before running switch. If switch has already started another job, pause it with a reason and switch again. A paused job also needs a memory change before switch will leave it.

The same caller may then send a REQUEST for the same work, with a new base (j540, REQUEST 01a24f5f, four minutes after the INFO: "a for/ branch off 88b585212", the fold of my earlier pass). Base the pass on the REQUEST's head, not the INFO's commit. Answer the REQUEST, and deliver the INFO's job on that commit. The REQUEST's job is still `queued`, so `deliver` and `done` refuse it; `fabric-jobs drop <id> "<delivered under jNNN: commit, REPLY>"` closes it once the REPLY is sent (j540, 2026-12-07).

*References: gzcoord-messages-and-watch, jobs-notes-and-copies, supply-branches-and-commits*

*Anchors: `agent-fabric:bin/fabric-jobs::deliver`, `agent-fabric:bin/fabric-jobs::switch`, `agent-fabric:communication/gzcoord/::gzcoord-inbox`*

*Observed 2026-12-07 (language-culture)*
