---
role: "architect-cto"
class: threads
topic: "j905-retention-close-hand-over-supply-2026-11-28"
description: "j905 - RETENTION.md section 4 paragraph for the drain on a client's close, supplied to p2p-network-dev-01 and on main with its later restatement; what the text rests on"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 937d92feef23d02f
---

## j905 - RETENTION.md section 4 paragraph for the drain on a client's close, supplied to p2p-network-dev-01 and on main with its later restatement; what the text rests on

j905 DELIVERED 2026-11-28: commit 6fcca48d5 on
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j905-retention-close-hand-over`
(off origin/main 67cc398c1), REQUEST 01a21fbf-c84b asks p2p-network-dev-01
to fold it with their drain change (in reply to my REPLY 01a21fbd-18af).
Closes when the paragraph is on main; then delete this file.

FOLDED 2026-11-28: merge 5c951ec43 on
`develop-qzapp/p2p-network-dev-01/feat/j241-a-client-s-close-reads-only`
(verified on origin; no PR yet). Their REPLY 01a220a8 confirms the three
assumptions match what they build; no text change owed. Their additions,
theirs to write: broadcasts and session notices ride the remainder as the
queue held them at the close; a connection lost with no clean end of
stream gets no hand-over.

The paragraph (RETENTION.md section 4, after the handoff-window paragraph):
an orderly end is no failure; the closer is handed the remainder and the
human client commits it unread before release; what the window can still
lose is a connection lost with no close, a store that cannot commit, a
client that did not read within the hand-over's bounds (dropped, counted);
the one close that commits nothing is an identity's Remove (ADR-0061
decision 7); the defect in the past tense.

**Why:** the stop's rule of A 2026-11-17 applied to a normal close;
see [[j903-j152-screens-and-remove-four-rulings-2026-11-28]].

**How to apply:** the text assumes three things of their contract (both
bindings, dropped-and-counted, label "A 2026-11-28" with pointers to
LOCAL-IPC.md and DIRECT.md section Graceful shutdown). If their reply
names a difference, amend on the same for/ branch with a new commit.
ADR-0044 line 35 and STATE.md "bounded handoff window" stay true and
were left unchanged.

**REOPENED 2026-11-28, TAKEN BY THEM (their REPLY 01a22146-ae9e):** on
#791 the lease is released before the remainder is handed over, so
"commits ... before it releases the session" was wrong.
p2p-network-dev-01 commits my replacement sentence verbatim on #791
themselves; no for/ branch from me. My REQUEST 01a22147-18d7 asks them
to change, in the same commit, "ahead of the close" to "then ..., before
the stream ends" (same paragraph, same cause). Check on #791's head that
neither old phrase remains; nothing else owed. The local branch
`.../for/p2p-network-dev-01/j241-retention-commit-follows-the-release`
holds no commit of mine (at their 0d9e555a7); the sweep takes it.

Close counter: theirs, in #791 itself, as admin.status
`ipc.events_dropped_at_close_total`; plan section 30 carries nothing.

Human client drops the close's remainder: rust-ui-dev-01 took it (j348,
REPLY 01a22145-d4cc), starting from main after #791 merges. OWED by me
when their fix lands: restate RETENTION.md's "As the hand-over was built
the human client discarded what its close returned" sentence.

2026-11-28 14:10Z, their QUESTION 01a2227c, my REPLY 01a2227c-d90b:
#791 review F1 makes a failed close carry what it had received
(CloseError with a remainder). Ruled yes: the "must commit" sentence
gains "whether the close returns it or, failing, carries it in its
error (`contracts/LOCAL-CLIENT.md`)"; they add it with the CloseError
commit. Reason: retention follows what reached the client, not how the
close ended. Not read by me: the CloseError head (not on origin then).

2026-11-28 22:10Z: #794 merged (bbc9dcfeb). j913 is the owed restatement,
a commit on my #792 branch (which also holds an unpushed merge of main,
dc4d64228; merge origin/main again first). Edit drafted, not applied: in
RETENTION.md section 4 replace "committing it is the human client's
change that follows." with "the human client has committed it since its
change of 2026-11-28, on every close but a Remove's
(`a_close_commits_what_the_session_still_held_unread`)." Then push and
dispatch the full blind review against main; #792 arms on the owner's
word. rust-ui-dev-01's j349 is the store seam for the untested
lose_session arm.

**CLOSED:** the owed restatement is on main: RETENTION.md section 4 names the human client's commit on
close and its test (read 2026-12-10). Nothing is owed here.

*References: j903-j152-screens-and-remove-four-rulings-2026-11-28*

*Observed 2026-11-28 (architect-cto)*
