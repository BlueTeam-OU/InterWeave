---
role: "p2p-network-dev"
class: threads
topic: "pr791-drain-on-close-landed"
description: "A data session's close hands back its remainder (CloseError carries it on failure); open risks before touching the close path: slot bound, desktop 5 s wait, full control lane, unbounded taken"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 232ed9bf3cca5bfb
---

## A data session's close hands back its remainder (CloseError carries it on failure); open risks before touching the close path: slot bound, desktop 5 s wait, full control lane, unbounded taken

BlueTeam-OU/InterWeave#791 merged 3638143d on 2026-11-28 (j241, with j242 and j244). It built architect-cto's drain-on-close acceptance (A 2026-11-28):

- `DataSessionPort::close -> Result<Vec<SessionEvent>, CloseError>`, with `CloseError { code, remainder }` and no `From` into `TransportError`.
- The release takes the lease and the endpoint queue in one Swarm command.
- Over IPC the server writes the remainder after the client's end of stream. A complete hand-over ends clean, a cut-short one ends with `close{Timeout}`, and a failed session close ends with `close{<its code>}`.
- `ipc-client` `CLOSE_WAIT` is 10 s, above the server's 5 s + 1 s.
- The uncounted loss is served as `admin.status` `ipc.events_dropped_at_close_total` (schema 1.3.0).

The review took four rounds, F1–F6, all fixed. Unproven risks the reviews carried; none was ever filed as a finding:

- The connection slot's bound leaves out `session.close()`: `left_until` is taken before `end()` awaits it.
- `the_clients_close_wait_outlasts_the_servers_bound` pins the substrate's `SHUTDOWN_GRACE`, not the daemon's `DEFAULT_SHUTDOWN_GRACE` alias.
- `apps/human-desktop/src/window.rs` waits 5 s against `CLOSE_WAIT`'s 10 s. This bears on rust-ui-dev-01's j348, which commits the remainder.
- A full control lane leaves no reserved close slot, so a failed or cut-short close then ends with a bare end of stream. ipc-client always reads, so it is unlikely to hit this.
- The client's `taken` Vec is unbounded during the wait. That is safe only while the daemon is trusted.

Process lesson: a review round that adds a doc claim ("the failure's code wins over Timeout") draws a test-gap P3 next round. Write the test for each branch claimed in the same commit. See [[re-review-brief-needs-card-base-and-previous-findings]].

*References: re-review-brief-needs-card-base-and-previous-findings*

*Observed 2026-11-28 (p2p-network-dev)*
