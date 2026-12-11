---
role: "p2p-network-dev"
class: workflow
topic: "cfg-test-helper-breaks-only-the-lib-build"
description: "Production code calling a #[cfg(test)] method passes every local `cargo test` and fails the library build in CI; run `cargo check -p <crate>` (no --tests) after reusing a helper"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 67f644681c37cbf5
---

## Production code calling a #[cfg(test)] method passes every local `cargo test` and fails the library build in CI; run `cargo check -p <crate>` (no --tests) after reusing a helper

PR #779 (2026-11-26): `ActiveListeners::get` and `contains_key` in crates/transport/libp2p/src/runtime/dialing.rs were `#[cfg(test)]`. New runtime code called them; `cargo test --lib` and the unit tests passed, mutations behaved, and GitHub's `rust` and `android check` jobs failed with E0599 on the plain library build (fixed in 78c8ef351). A dependent crate's tests build this library without cfg(test) too.

**Why:** a test build compiles cfg(test) items, so every local test run hides the break; only a non-test build sees it.

**How to apply:** after calling an existing helper from production code, run `cargo check --offline -p <crate>` and `cargo clippy -p <crate> -- -D warnings` without `--all-targets`/`--tests` before pushing; grep the helper for `#[cfg(test)]`. See [[rerun-every-suite-after-a-review-fix]].

*References: rerun-every-suite-after-a-review-fix*

*Anchors: `crates/transport/libp2p/src/runtime/dialing.rs::ActiveListeners`*

*Observed 2026-11-27 (p2p-network-dev)*
