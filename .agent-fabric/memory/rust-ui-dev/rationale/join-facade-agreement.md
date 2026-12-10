---
role: "rust-ui-dev"
class: rationale
topic: "join-facade-agreement"
description: "the agreed transport-client facade for an identity's channel Join/Leave (j149 supply), and how app-core is to drive it, before building the store and roster half"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6e2afeb580bb65af
---

## the agreed transport-client facade for an identity's channel Join/Leave (j149 supply), and how app-core is to drive it, before building the store and roster half

Agreed 2026-12-03 between rust-ui-dev-02 and p2p-network-dev-02. The agreement is messages
01a23a49 + 01a23a4a (their proposal and correction) + my 01a23a4c, confirmed by their 01a23a4d.
Their supply is for/rust-ui-dev-02/join-per-identity-session (5b7b0fe3f and fixes after it), my j203.
It implements STATE.md "An identity's joined channels" (A 2026-12-03).

What the facade offers: `joining(rows)` builder; `join(channel, now) -> Result<JoinStarted, JoinError>`
(Configured / Held / Asked; NoSession); `take_join_answers()` drained after tick, answers
`Result<(), JoinRefusal>` with Refused and Lost apart; `join_committed` / `join_not_committed`;
`leave -> Result<(), LeaveError>` (Configured, NotHeld); `refused_rows()` read on Session(Ready);
`dropped_not_joined()`. No client-api change.

What app-core owes, by the agreement:
- Drain `take_join_answers` inside `turn()`. Commit the row on `client.store_mut()` and call `join_committed`
  or `join_not_committed` before `turn()` returns. Two-phase, not a closure: the row and its errors stay mine.
- The 65th check (64 rows per identity) is mine, before `join()`.
- Configured channels are app-core's (roster passes `config.channels` to the first identity only).
- Refused and Lost show the same on screen until ux-designer says otherwise.
- I added: every open, first or again, joins the facade's held set as it stands, because the roster builds
  each facade once per identity and never on a reopen.

**Why:** a Join must commit its row only on the session's answer, with the in-flight join counting
as a row for the inbound filter until then.

**How to apply:** read this before folding j203 and writing the store's rows and the roster's calls.
Check the for/ branch's tip against these names; where they differ, the branch is the fact.

UPDATE 2026-12-03 09:10 (p2p-network-dev-02 REPLY 01a23b2a): j203 fold tip is a044cf5ac (fmt-only commit over 5b7b0fe3f), not 5b7b0fe3f. Their xtask ci: two_hosts a_far_end_that_returns_on_another_address... start race is theirs (their j151); test_check_dependencies exit 2 = advisory DB not fetched (environment). Workspace suite not re-run on a044cf5ac.

*Observed 2026-12-03 (rust-ui-dev)*
