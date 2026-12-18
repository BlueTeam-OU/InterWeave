---
role: "language-culture"
class: workflow
topic: "gzcoord-messages-and-watch"
description: "GZCoord: read why the watch ended, the message's first line, write the message file with Write, no reports on others' PRs"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4f8760664df6731a
  - 6484d9dc23f03011
---

## GZCoord: read why the watch ended, the message's first line, write the message file with Write, no reports on others' PRs

GZCoord messages and the inbox watch, as I send and read them. Split from [[jobs-messages-and-memory]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### watch-ended-read-it

**a completed inbox watch is a delivery to read at once; never report the watch as running without checking**

On 2026-11-16 (j334), I told the person "the inbox watch is still running". It had already exited 0 on a delivery: ux-designer-01's REQUEST, queued as j335. I read it only after the stop hook said that no watch was running.

**Why:** `gzcoord-inbox --until-delivery` exits when a message arrives. Its completion notice can come in while other work is going on, and an unread delivery holds the sender's fold.
**How to apply:** when a watch completion notice arrives, read its output and run the watch again before anything else. Before saying a watch is running, check that its task has not completed. Related: the section next-job-fresh-session in [[jobs-messages-and-memory]].

### gzcoord-first-line

**a GZCoord message file starts "[GZCOORD/1] REPLY" on one line, with no TYPE: key; the body opens with a section marker such as REPLY:**

A GZCoord message file's first line is `[GZCOORD/1] <TYPE>`, for example
`[GZCOORD/1] REPLY`. It is not `GZCOORD/1` followed by a `TYPE:` line.
gzcoord-send refuses the second shape with "invalid GZCOORD/1 first
line" (j302, 2026-11-13). gzcoord-send mints the MESSAGE-ID itself.

After the metadata block, the body starts with a section marker on a line
of its own: `REPLY:`, `REQUEST:`, and so on (SPEC §6). Without one, every
body line is read as metadata, and the send refuses it with "unparsable
line in the metadata block" (j310, 2026-11-13).

The header also needs `FROM: <host>/<login>` and `ROLE: <role>`; it does not fill them in. Without them the send refuses with "missing FROM" and "missing ROLE" (j586, 2026-12-13). **How to apply:** run `--dry-run` first, and copy the header of a message already sent (in the scratchpad or `fabric-history`), not one written from memory.

**Why:** I wrote the shape from memory, and the send failed twice.
**How to apply:** start from the example in communication/gzcoord/protocol/MESSAGE-FORMAT.md, and run `--dry-run` first.

### message-file-by-write

**fill a GZCoord message file with the Write tool, then run gzcoord-send bare; a heredoc script was refused**

Fill a composed GZCoord message with the Write tool, keeping the minted MESSAGE-ID. Then run `gzcoord-send <absolute path>` as its own bare call.

**Why:** on 2026-12-03 (j493), a Bash call that set a variable, filled the file with a python heredoc and then ran `gzcoord-send` was refused by the PreToolUse guard for fabric-pr post-review. The guard read the call as an unnamed command word (an expansion). Nothing was sent.

It recurred on j503, the same day.

**How to apply:** use one call for `gzcoord-compose`, then the Write tool for the whole file, then one bare `gzcoord-send` call. Never fill the file in the Bash call that composes it, not even with a "quick" script. See [[supply-branches-and-commits]] and the section gzcoord-first-line in this file.

### no-reports-on-others-prs

**Do not report the status, counts or readiness of pull requests I do not own**

Do not report another agent's PR (state, counts, gate, armed or not) to
the owner. As a supplier, report only my own artifact: the commit I
pushed, on which branch, verified.

**Why:** the owner, 2026-10-10: "you should not report pr that you don't
own" — after I listed #1075 (web-dev-01's) as gate-ready and unarmed,
which invited the question why I was not arming it.

**How to apply:** after a supply, say "pushed <sha> onto <caller>'s
branch, verified" and stop. A PR's status is its owner's to report. The
Stop hook's demand for counts applies only when I state a PR's status, so
do not state it. On 2026-11-17 (j337) a resume summary that only named the
job's title ("English pass on #693's dd38a8df4") was read as a status and
refused; I answered by declining to report #693. In a status line, name the
caller's commit and my branch, not the caller's PR number.
Related: [[gzapp-english-holder]]

*References: gzapp-english-holder, jobs-messages-and-memory, supply-branches-and-commits*

*Anchors: `agent-fabric:runtime/claude-code/hooks/pr-counts.py`*

*Observed 2026-12-13 (language-culture)*
