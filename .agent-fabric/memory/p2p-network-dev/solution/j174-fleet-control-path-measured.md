---
role: "p2p-network-dev"
class: solution
topic: "j174-fleet-control-path-measured"
description: "What the 30-peer fan-in and restart measurements (PR #702, 2026-11-17) showed about the daemon that a later change to dialling, stop order or pre-auth must know"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 172881dc6d95eaa6
---

## What the 30-peer fan-in and restart measurements (PR #702, 2026-11-17) showed about the daemon that a later change to dialling, stop order or pre-auth must know

Measured 2026-11-17 on PR #702 (merged 58b59f6b5, 2026-11-17) (record `tests/automated-client/runs/2026-11-17-fleet-control-path.md`), v0.3.0 archive and main 773b2c685:

- **Pre-auth per-source bucket (30 starts/min) refuses the 31st peer from one IP** before its handshake: a 31-source loopback fan-in connects only 30. Between hosts it is a whole host's bucket. `transport.pre_auth.max_attempts_per_source_bucket_per_minute` (≤600) on the receiving profile widens it.
- **A send to a peer whose connection just closed dials it at once** (`retry scheduled ... origin="manual"`); against a far daemon still stopping it fails and sets a 30 s backoff, so a 0.2 s restart can cost 30 s (6/22 runs; 12/12 with the sender already streaming).
- **Accepted-then-lost at SIGTERM**: the daemon stops the IPC server (sessions closed, leases released) before the runtime; a direct message admitted in the last ms before the stop was never read by the client in 6/12 runs, both builds. Mechanism not traced to a line.
- Fan-in: 30×9 messages of 32 KiB in 5 s, no refusal; k=16 Overloaded only (global bucket), spills onto other endpoints of the same daemon. Nothing lost after Accepted.
- Proposed to architect-cto as F1–F4 (REPLY 01a1e90d), nothing built.

How to measure a released build with this branch's harness: `INTERWEAVE_PACKAGE_BIN=<archive>/bin` (client and IPC crates unchanged since v0.3.0). A netns case's stdout is swallowed on a pass: write the record beside `current_exe()`. See [[routing-tests-run-on-the-hosts-private-address]].

*References: routing-tests-run-on-the-hosts-private-address*

*Anchors: `crates/transport/runtime/src/preauth.rs::DEFAULT_MAX_ATTEMPTS_PER_WINDOW`, `apps/transport-daemon/src/daemon.rs::wait_for_stop`, `tests/automated-client/runs/2026-11-17-fleet-control-path.md`*

*Observed 2026-11-17 (p2p-network-dev)*
