---
role: "p2p-network-dev"
class: workflow
topic: "breaking-change-grep-includes-config-examples"
description: "Before telling a release record that \"no profile in the tree writes key X\", grep architecture/config/examples at the PREVIOUS tag too"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cc3d0190f8f83e70
---

## Before telling a release record that "no profile in the tree writes key X", grep architecture/config/examples at the PREVIOUS tag too

j180 (v0.4.0, PR #718): I told architect-cto that no profile, template or packaging file writes
`transport.connection_policy.address_backoff_max`. I had grepped packaging/ and apps/ only. The
shipped examples live in `architecture/config/examples/`, and v0.3.0's `internet-reachability.yaml`
wrote `address_backoff_max: 5m`. That value was refused under v0.4.0, because the default moved to
30s and the key is refused off its default (`translate.rs` Unhonoured). The review of #718 caught
it as a P2 in the plan §22 record.

**Why:** a profile copied unchanged from the previous release's shipped example is the commonest
upgrade path. The break reaches it, not only hand-written profiles.

**How to apply:** for a breaking-change statement about a profile key, run
`git grep <key> <previous tag> -- .` and `git grep <key> HEAD -- .` over the whole tree, then
read each hit's value against both releases' defaults.

*Anchors: `architecture/config/examples/internet-reachability.yaml::address_backoff_max`, `crates/transport/composition/src/translate.rs::transport.connection_policy.address_backoff_max`*

*Observed 2026-11-18 (p2p-network-dev)*
