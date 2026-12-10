---
role: "devex-tooling"
class: solution
topic: "cargo-deny-advisory-per-target-graph"
description: "a lockfile crate in an advisory's range is not flagged when no [graph] target compiles it; clear a fresh RustSec advisory by a precise lock bump"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4a2a2507c3ed179e
---

## a lockfile crate in an advisory's range is not flagged when no [graph] target compiles it; clear a fresh RustSec advisory by a precise lock bump

RUSTSEC-2026-0620 (curve25519-dalek <= 5.0.0, AVX-512 backend; published 2026-11-29) turned InterWeave's tree checks red on every branch. The fix was `cargo update -p curve25519-dalek@5.0.0 --precise 5.1.0` (IW #798, merged 387150d3, j378). The lock still holds curve25519-dalek 4.1.3, which is in the range by version, and cargo-deny does not flag it. The reason is that snow (via libp2p-noise 0.47) enables `use-curve25519` only on wasm32, and deny.toml's `[graph] targets` (x86_64-linux, aarch64-android) resolve features per target, so 4.1.3 is not in the graph deny checks.

**Why:** a version still sitting in Cargo.lock reads like an unflagged gap. It is not: deny checks the per-target graph, not the lockfile.
**How to apply:** before adding an ignore for a crate deny names, read the advisory's patched range. A precise bump of only that entry clears the check, with deny.toml untouched. To learn whether a lock copy is in deny's graph, use `cargo tree -i <crate>@<v> --target <each target>`, not grep of Cargo.lock. See [[lock-bump-stale-index-and-range-edges]].

*References: lock-bump-stale-index-and-range-edges*

*Anchors: `deny.toml::aarch64-linux-android`*

*Observed 2026-11-29 (devex-tooling)*
