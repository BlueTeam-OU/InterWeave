---
role: "p2p-network-dev"
class: threads
topic: "pr796-declared-relay-armed-carry"
description: "Read every carry memory for a PR before adding commits to it; what the declared-relay build (#796) left for the next relay-server and DEPLOYING changes"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8326f64bf2b2c3f2
---

## Read every carry memory for a PR before adding commits to it; what the declared-relay build (#796) left for the next relay-server and DEPLOYING changes

Lesson: a carry written "for the next commit on PR N" is only seen if the memory index is read before that commit. On #796 the DEPLOYING wording carry was missed while 15 commits of other work went onto the PR, and once armed it could not be folded without disarming. Before stacking new work on an open PR, grep memory for the PR number.

#796 armed at 770644e2 (13 work, 5 fix), F4 deferred in the arming basis.

Carried to the next change to `crates/transport/libp2p/src/runtime/relay_server_driver.rs` or `hop_gate.rs`:
- F4 residue (P3): `from_profile`'s comment says the transport shape is held by profile-config alone; `validate` (via `literal_host`) also refuses `/ws` or a stacked host, and profile-config alone holds: a transport present, `udp` only with `quic-v1`, port 1..65535 bound by a listener, no `/p2p`, no duplicates, role on.
- Risk: `handle_autonat`'s immediate `sync_withheld` is not pinned (a withhold could lag one tick unnoticed).
- Risk: `hop_offered` can read false beside a served declared row before the server field's first sync.
- Open addition: a declaration now lets the RUNTIME relay grant on loopback, so a `tests/connectivity` test could observe `RelayServed` events end to end, which no test does.

Carried to the next change to `packaging/linux/DEPLOYING.md` (from the j245 round): §3's listen note says "the host the other dials may hold no entry for it, and then it sends only over the connection the other host dialled"; ADR-0055 5b/5c word it "holds no address for it, or has no way to dial one it learned" — reword to "no entry, or no address it can dial" so "only" does not overstate.

Part 2 (SPIKE-004 public-VM row on the second host) waits on fabric-coordinator's j1149 account; TCP only (UDP unmeasured); outbound reaches the forward over the public path via the owner's split tunnel. The owner asked not to exhaust the host CPU: one cargo job at a time, -j 4.

2026-12-01: fabric-h2 is capped (op, fabric-probe-h2, edge-hosting), so no new throwaway account. The owner said yes in my session to running the row on the existing throwaway fabric-probe-h2, its state removed after; sent to fabric-coordinator as REQUEST 01a23113 (asks login, forwarded TCP port by message, start/stop/read path, binary hand-over). Start nothing on fabric-h2 before their REPLY. j248 stays blocked on their j1149 until then.

*Observed 2026-11-29 (p2p-network-dev)*
