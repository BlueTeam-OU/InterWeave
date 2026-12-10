---
role: "rust-ui-dev"
class: solution
topic: "j300-fleet-drain-on-the-wire"
description: "j300 fleet a_peer_shutting_down flake: B stopped before b2 was on the wire; fix waits on frozen D's /proc TCP Recv-Q (5 s bound), ed2fb3cc0 rides j307's PR"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 47633515a11a53a0
---

## j300 fleet a_peer_shutting_down flake: B stopped before b2 was on the wire; fix waits on frozen D's /proc TCP Recv-Q (5 s bound), ed2fb3cc0 rides j307's PR

InterWeave desktop-e2e `human_cli/fleet.rs` a_peer_shutting_down_leaves_the_senders_session_ready
(CI flake on bba45a402, 2026-11-18): a human-cli `sending` line is the STORE taking the line, not the
daemon holding the exchange. A daemon asked to `shutdown --grace` with nothing in flight
(pending_direct empty, `crates/transport/libp2p/src/runtime/mod.rs` Shutdown arm) stops at once, so
the peer sees disconnect + no-network-path. Reproduced deterministically by not sending b2.

Observable for "request reached a SIGSTOPped peer": the unread bytes in its established TCP
sockets' rx queue (/proc/<pid>/fd socket inodes matched against /proc/net/tcp field 9, rx in field 4).
Measured on loopback: b2 = 76 bytes about 22 ms after send; with nothing sent the queue stays 0 for 10 s,
then 92 bytes of B's own idle-connection traffic arrive about 14.5 s after the freeze, so the
wait is bounded at 5 s, not PATIENCE (a 30 s wait read that traffic as b2: the mutation passed).
Port-based matching failed (D's end may be an ephemeral port: D dialled B).
The daemon's debug log records no direct sends, so it cannot answer "was it in flight".

Fix ed2fb3cc0 on develop-qzapp/rust-ui-dev-01/feat/j300-interweave-desktop-e2e-fleet-a-peer
(pushed, no PR): 64/64 at 16-way load, mutation fails at the wait. It joins j307's PR together with
a03354e68 (j299 branch). Load harness: A scratch path. See [[desktop-e2e-load-flakes]].

*References: desktop-e2e-load-flakes*

*Observed 2026-11-19 (rust-ui-dev)*
