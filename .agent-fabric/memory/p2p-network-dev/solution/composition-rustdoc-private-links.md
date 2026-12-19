---
role: "p2p-network-dev"
class: solution
topic: "composition-rustdoc-private-links"
description: "interweave-transport-composition fails rustdoc -D warnings on three public-to-private intra-doc links (gate.rs, notices.rs), as of 2026-12-14"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a4c17a7415e7da18
---

## interweave-transport-composition fails rustdoc -D warnings on three public-to-private intra-doc links (gate.rs, notices.rs), as of 2026-12-14

`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p interweave-transport-composition` fails on main as of 2026-12-14 (measured on branch j286 at e259a21b5, files untouched by it): `gate`'s docs link to private `Who::Class` / `Who::Listed` (crates/transport/composition/src/gate.rs:17-18), and `MAX_ROUTED_PEERS`' docs link to private `SessionNotices::revoked` (notices.rs:36). profile-config was fixed in #914 (j286); the composition crate is the same class of fix and was queued as its own job. Use plain backticks, or `--document-private-items`, only if the crate's docs are meant to be built that way.

*Anchors: `crates/transport/composition/src/gate.rs::Who::Class`, `crates/transport/composition/src/notices.rs::MAX_ROUTED_PEERS`*

*Observed 2026-12-14 (p2p-network-dev)*
