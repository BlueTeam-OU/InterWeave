---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-supply-runs-the-tree-checks-its-manifest-meets"
description: A for/ supply that edits a Cargo.toml runs check_unused_dependencies first; CI on the folded PR may never have judged it
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - d37512e7b6ffeab3
---

## A for/ supply that edits a Cargo.toml runs check_unused_dependencies first; CI on the folded PR may never have judged it

Supply eecb6b632 (j150) declared `rusqlite` in tests/support for the store read-back. The code only calls methods on the Connection that human-store returns, so the crate was never named. cargo-machete flagged it on #830 at 33f5d9322 (CI run 47249124944). #830's first head conflicted with main, so CI never ran the tree checks there, and the miss showed up only after the fold (REQUEST 01a23ef9, j156).

**Why:** calling a method on a value from another crate's API needs no dependency declared. "I read its rows" does not mean "I depend on its driver". A conflicting PR skips CI, so the folder's review is the first place the manifest gets checked.

**How to apply:** before sending a supply that edits a manifest, run `tools/checks/check_unused_dependencies.sh` and `cargo test -p <crate> --features <new feature>`. Say in the supply message that both passed.

*Anchors: `tools/checks/check_unused_dependencies.sh::cargo-machete`*

*Observed 2026-12-04 (p2p-network-dev)*
