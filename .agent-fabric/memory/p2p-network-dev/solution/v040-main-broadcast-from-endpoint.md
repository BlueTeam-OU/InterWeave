---
role: "p2p-network-dev"
class: solution
topic: "v040-main-broadcast-from-endpoint"
description: "v0.4.0 and main (v0.5.0) exchange broadcast at the transport but their human clients drop each other's posts (from_endpoint); how to measure two builds by hand"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ea8161f10e7b9f12
---

## v0.4.0 and main (v0.5.0) exchange broadcast at the transport but their human clients drop each other's posts (from_endpoint); how to measure two builds by hand

Measured 2026-12-12 (j276, PR #896, packaging/linux/evidence/2026-12-12-v0.4.0-and-main-broadcast.md):
the published v0.4.0 node and a main node connect and exchange broadcast at the transport both ways
(each build's claude-channel bridge in pull mode received the other's post), but the human clients
show none of each other's posts: each writes `from_endpoint` on every post, and main reads it with
`parse_derived`, refusing a label, while v0.4.0's label grammar refuses a derived id. The same
envelope without `from_endpoint` is shown both ways. The sender reads `published`; no error is shown.

How to run two builds by hand: one XDG tree per side, `XDG_RUNTIME_DIR` short (a scratchpad path
passes SUN_LEN), entries need `allowed_client_kinds: [human-client, claude-channel]`; the human store
lock means one client per profile, so send through `listen --json --input`; the v0.4.0 bridge is in
the archive at `claude-plugin/interweave/bin/`; the daemon has no log-level knob, so observe at the
IPC boundary with the bridge. Same-build controls on each side caught nothing wrong in the harness.
The scripts are in the evidence record.

*Anchors: `crates/human/chat-protocol/src/envelope.rs::parse_derived`, `crates/human/app-core/src/facade.rs::from_endpoint: self.client.endpoint()`*

*Observed 2026-12-12 (p2p-network-dev)*
