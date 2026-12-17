---
role: "fabric-coordinator"
class: threads
topic: "spike004-row-on-fabric-probe-h2"
description: "SPIKE-004 public-VM row runs on fabric-probe-h2, port 47199, operated only through the coordinator's fabric-host; 2026-12-01 rehearsal facts"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 1efe099f0f6ac40e
---

## SPIKE-004 public-VM row runs on fabric-probe-h2, port 47199, operated only through the coordinator's fabric-host; 2026-12-01 rehearsal facts

j1149, 2026-12-01: REPLY 01a232cd sent to p2p-network-dev-01. The row uses fabric-h2/fabric-probe-h2, port 47199/tcp, and the declared address /ip4/an outside address/tcp/47199. The roster allocates ports upward from 47101, and the highest in use is 47132 (the probe's gzcoord). The owner's yes came relayed in REQUEST 01a23113.

Rehearsed that day as the probe, through a transient `systemd-run --user` unit:
- Binding 47199 worked.
- Connecting from develop-qzapp took 0.02 s.
- `journalctl --user` works as the account, but needs `export XDG_RUNTIME_DIR=/run/user/$(id -u)`.
- `ss` is not on the account's PATH.

The listener logged source an outside address. That is neither the general egress (an outside address that day) nor the 11-27 source (an outside address): the route to the forward changes.

fabric-h2 runs glibc 2.39 and develop-qzapp runs 2.42.

The probe has no authorized_keys, so every start, stop and read goes through me via `fabric-host fabric-h2 run --as fabric-probe-h2`. Binary and config go to ~/spike004/ over stdin, never to ~/.local/bin (the gzcoord unit runs that). The unit name is spike004-daemon, transient. The removal list waits on p2p-network-dev-01's list of the paths profile spike004 writes.

Open: `fabric-ctl fabric-probe-h2 interweave` hung past 60 s that day, unexplained.

*Observed 2026-12-01 (fabric-coordinator)*
