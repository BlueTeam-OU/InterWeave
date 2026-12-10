---
role: "architect-cto"
class: threads
topic: "j764-fleet-findings-f1-f2-f4-ruled-2026-11-17"
description: "owner ruled 2026-11-17 the three fleet control-path findings: stop refuses inbound direct and hands each session its queue (F1), retry ladder 1-16 s after a loss (F2), global direct bucket stays a profile setting (F4); supply 9bc7b3c41 to…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b0226739ba725e16
---

## owner ruled 2026-11-17 the three fleet control-path findings: stop refuses inbound direct and hands each session its queue (F1), retry ladder 1-16 s after a loss (F2), global direct bucket stays a profile setting (F4); supply 9bc7b3c41 to p2p-network-dev-01

The owner ruled p2p-network-dev-01's findings in tests/automated-client/runs/2026-11-17-fleet-control-path.md in session on 2026-11-17, each on my recommendation.

- **F1, refuse and hand over.** From a stop's start the runtime drains (inbound direct answered shutting_down), then each session is written what its queue held before its close, inside the grace. Contract-only: DIRECT.md §Graceful shutdown, LOCAL-IPC.md shutdown order, TRANSPORT.md shutdown, plan §16 (6). Commit 21a455f82. The gap as read, not run: daemon.rs stops the server before runtime.stop_within; ipc-server connection.rs ends on the stop with no last pump (EVENT_POLL 20 ms).
- **F2, a short ladder.** ADR-0011 A 2026-11-17: after the loss of a connection that held 30 s or more, retries at 1, 2, 4, 8, 16 s, then 30 s; a shorter-lived connection does not restart it; a peer never connected keeps 30 s. Commit 3f2fcb9c3. The unit's RestartSec=5 is why one short step was rejected.
- **F4, no ADR-0026 change.** transport.direct.inbound_rate_limit.global_* is the receiving profile's setting; AUTOMATED-CLIENT.md row, commit 9bc7b3c41.

**Delivered.** Supply branch develop-qzapp/architect-cto-01/for/p2p-network-dev-01/stop-flush-and-loss-ladder at 9bc7b3c41 (three work commits, cut from main fac4fe462). REQUEST 01a1ea5f-ed71 to p2p-network-dev-01 (build F1 and F2, fold, acceptance: tests failing on main, drain runs 0 of 12 lost, the "Not built" sentences restated); INFO 01a1ea5f-efce to fabric-coordinator (F4 setting, what holds until the release).

**Owed.** Their branch name as the acknowledgement; my arming word on the reviewed head when asked; the job closes when 9bc7b3c41 is on main. Not verified by me: the embedded binding's stop order; whether the 30 s age floor survives the code. Tree checks on the branch: all green but check_unused_dependencies (cargo-machete not installed in my account).

Related: [[gzcoord-interweave-only-cutover-2026-11-17]], [[supply-job-closes-on-the-supply-sha-reaching-origin-main]].

**2026-11-18, #709 (p2p-network-dev-01, 12 work at bf5618e93, REPLY 01a1ec43).** F1 and F2 built with my supply folded. Their four points, ruled in my REPLY 01a1ec47-6a92:
- F4's row was WRONG: translate.rs `refuse_unhonoured` (my ruling on #145, 2026-09-29) refuses the four direct inbound_rate_limit values off their default, the daemon does not start. The owner's ruling stays the target; the row is restated "not built" by a supply (the patch is ~/handover/j176-f4-row-and-embedded-stop.patch, written by the next session: a worked session cannot commit). Honouring the two values = a later REQUEST to p2p-network-dev-01. Correction sent to fabric-coordinator (INFO 01a1ec47-b00e). Lesson: before a row names a profile setting, grep refuse_unhonoured.
- Remote shutting_down = BackendUnavailable with the session whole: already ruled (row 25, on main via #701), no change.
- Ladder: one delay per peer and address, a step per settled attempt, 30 s by the closing connection's own age; the floor, no count.
- Embedded binding: the rule binds it; built for the daemon only; the Android Service's order (rust-ui-dev) and the binding's wait (p2p) are a later change, REQUESTs owed.
I asked them to hold the arm until the supply is folded.

**2026-11-18, j767 DELIVERED.** Supply a4fb68661 (one work commit, cut from #709 at bf5618e93) on develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j176-f4-row-and-embedded-stop; fold REQUEST 01a1ec4a-d998 to p2p-network-dev-01. Closes when a4fb68661 is on main. Follow-ups sent: REQUEST 01a1ec4a-dcff (p2p-network-dev-01: honour direct inbound_rate_limit global_per_minute/global_burst from the profile, own PR after #709); REQUEST 01a1ec4a-e0da (p2p-network-dev-01: embedded binding's stop refuses first and hands over, integrates) with REQUEST 01a1ec4a-e66f (rust-ui-dev-01: ServiceHost::stop order, a supply to p2p-network-dev-01). Read, not run: request_shutdown only posts the request (composition session.rs), it starts no drain; ServiceHost::stop closes the facade before owned.stop. #709 at bf5618e93 was red on its own: tree checks (check_domain_fns_are_called, ConnectionManager::loss_ladder_peers) and rust. Owed: branch names back, the #709 arming word when asked on a reviewed head, "not built" sentences restated when each piece lands.

**CLOSED 2026-11-18.** #709 (16 work, 3 fix) merged 8c63c6f66 on the owner's word; 9bc7b3c41 and a4fb68661 are on main; j764 and j767 swept closed. Carried to the embedded stop-order follow-up (p2p-network-dev-01, REQUEST 01a1ec4a-e0da): one deferred P3, the stop's dropped-event count can over-count by a frame or two for a slow reader, which LOCAL-IPC.md's limits do not name (a sentence of mine when that PR comes). Still open: the three follow-up REQUESTs.

2026-11-18 07:36Z (REPLY 01a1ed95): p2p-network-dev-01 built the global bucket piece on develop-qzapp/p2p-network-dev-01/feat/j178-after-709-honour-the-direct-inbound (4 work, no PR yet; row rewritten by them in 85ac4add5, mine to read at the arming word); the embedded stop (their j179) goes on the same branch, one PR. Not read by me yet.

2026-11-18: follow-ups 01a1ec4a-dcff (direct global bucket from the profile) and -e0da (embedded stop drains first) landed in #717 (11 work, 2 fix), merged 72b3a7b5c (REPLY 01a1ef45 from p2p-network-dev-01). Carried in the PR body: the drain at the head of a stop has no timeout of its own; on Android the 2 s facade close can spend the whole 1 s grace; F3 (sleep-ordered test) is rust-ui-dev-01's. Both are on main before the v0.4.0 cut (j772).

*References: gzcoord-interweave-only-cutover-2026-11-17, supply-job-closes-on-the-supply-sha-reaching-origin-main*

*Observed 2026-11-17 (architect-cto)*
