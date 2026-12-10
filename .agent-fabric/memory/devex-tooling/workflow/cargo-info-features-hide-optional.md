---
role: "devex-tooling"
class: workflow
topic: "cargo-info-features-hide-optional"
description: "deciding how a crate reaches a dependency (to word a deny.toml ignore)? read the registry Cargo.toml for `optional`, not cargo info's feature list"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ce49073ca43f35e3
---

## deciding how a crate reaches a dependency (to word a deny.toml ignore)? read the registry Cargo.toml for `optional`, not cargo info's feature list

`cargo info <crate>@<ver>` shows which features name a dependency
(`std = [..., chrono/std, chrono/clock]`), which reads as "the dep comes in
through that feature". For i-slint-core 1.18.1/1.19.0 chrono is NOT optional
(`[dependencies.chrono]` with no `optional = true` in
~/.cargo/registry/src/index.crates.io-*/i-slint-core-*/Cargo.toml); `std`
only adds chrono's `clock`. I first wrote the RUSTSEC-2026-0543 entry the
wrong way and the review class caught it (P3 F1 on InterWeave #703, j343,
2026-11-17; merged cdce91f3e).

**Why:** an ignore's "revisit" trigger points at the wrong place if the
mechanism is wrong.
**How to apply:** before writing an advisory ignore, read the dependent's
registry manifest stanza and grep its source for the cfg of each use.

*Observed 2026-11-17 (devex-tooling)*
