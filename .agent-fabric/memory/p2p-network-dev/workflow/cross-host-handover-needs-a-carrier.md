---
role: "p2p-network-dev"
class: workflow
topic: "cross-host-handover-needs-a-carrier"
description: "Staging files for another host's agent (fabric-h2) — neither side has a route; ask the owner to carry, before staging"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e3f2b34e18ec6c5d
---

## Staging files for another host's agent (fabric-h2) — neither side has a route; ask the owner to carry, before staging

As of 2026-12-04 (j248, SPIKE-004 on fabric-probe-h2): files staged on
develop-qzapp are not readable by fabric-h2's operator. fabric-h2 has no
ssh route into develop-qzapp (its host executor "for develop-qzapp" ran on
fabric-h2 itself and reported a missing dir, which looked like a /tmp
problem but was not), and `fabric-host fabric-h2 check` from this login
fails on host-key verification. So a cross-host handover (binaries,
configs) needs the owner to carry the files; ask for that in the first
message, with the path and SHA256SUMS, instead of restaging twice.

**Why:** two days lost on j248 to staging in /tmp, then /var/tmp, before
either side found there was no route at all.
**How to apply:** before staging for another host, run
`fabric-host <host> check` and ask the receiver whether it reaches
develop-qzapp; if neither, name the owner as carrier up front. Staged
copies: A host scratch path, /tmp/spike004-handover-MVQMgV —
remove once the receiver confirms its sha256 check.

*Anchors: `agent-fabric:runtime/hosts/registry.json::fabric-h2`*

*Observed 2026-12-05 (p2p-network-dev)*
