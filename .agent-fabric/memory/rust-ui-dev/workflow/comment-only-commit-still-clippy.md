---
role: "rust-ui-dev"
class: workflow
topic: "comment-only-commit-still-clippy"
description: "a doc-comment-only change still owes clippy -D warnings: doc_markdown fails a bare path in /// (CI rust red, #894)"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ccaca7e4209205dd
---

## a doc-comment-only change still owes clippy -D warnings: doc_markdown fails a bare path in /// (CI rust red, #894)

On #894 (2026-12-12) a code-low agent appended `(tools/checks/check_shipped_test_hooks.sh)` to ~24
`///` labels; I took the commits on "comments only, cargo fmt clean" and CI's rust job failed at
clippy `doc_markdown` (a path in a doc comment needs backticks), red for a whole round.

**Why:** rustdoc comments are linted; "comments only" is not "lint-free".

**How to apply:** any `///` or `//!` change runs `cargo clippy -p <crate> --all-targets --all-features
-- -D warnings` before commit, and a dispatch brief for one says so. A file name in backticks
(`check_shipped_test_hooks.sh`) keeps lines short too.

*Observed 2026-12-12 (rust-ui-dev)*
