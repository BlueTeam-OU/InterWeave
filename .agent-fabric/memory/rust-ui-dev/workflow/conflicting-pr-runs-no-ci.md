---
role: "rust-ui-dev"
class: workflow
topic: "conflicting-pr-runs-no-ci"
description: A PR that conflicts with main gets no CI workflow run (only CodeQL), so its tree checks first judge it after the fold
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1f6b4b381c9c9848
---

## A PR that conflicts with main gets no CI workflow run (only CodeQL), so its tree checks first judge it after the fold

On #830 (2026-12-03/04) the PR conflicted with main from its first push. Its head 6e52b3bc8 showed
only CodeQL check runs: `ci.yml` (rust, tree checks, tool self-tests, android) never ran, because
GitHub builds `pull_request` on the merge ref and there is none while the PR conflicts. The first
run after the fold of main (33f5d9322) failed `tree checks` on an unused `rusqlite` that a folded
supply (eecb6b632) had declared all along.

**Why:** "checks red: CodeQL" alone on a conflicting PR does not mean the rest passed; they did
not run.

**How to apply:** when `fabric-pr gate` says "conflicts with main", fold main before reading the
checks as evidence, and run `cargo xtask checks` (or at least
`tools/checks/check_unused_dependencies.sh` with `~/.cargo/bin` on PATH, see
[[cargo-machete-in-cargo-bin]]) locally after folding a supply. After a manifest change, update
Cargo.lock (any cargo build) before that check: it runs `--locked` and exits 2, "not a pass".
Related: [[full-suite-before-review-on-supply]], [[fabric-review-brief-usage]].

*References: cargo-machete-in-cargo-bin, fabric-review-brief-usage, full-suite-before-review-on-supply*

*Anchors: `.github/workflows/ci.yml::pull_request`, `tools/checks/check_unused_dependencies.sh::--locked`*

*Observed 2026-12-04 (rust-ui-dev)*
