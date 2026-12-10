---
role: "p2p-network-dev"
class: workflow
topic: "workflow-fmt-check-before-a-supply-commit"
description: "run cargo fmt --all --check beside clippy before committing a supply; clippy-clean is not fmt-clean"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 43170ed299c524a8
---

## run cargo fmt --all --check beside clippy before committing a supply; clippy-clean is not fmt-clean

j149's supply 5b7b0fe3f (transport-client) was clippy -D warnings clean and 251 tests green, yet
`cargo xtask ci` failed fmt on its own hunks; the fix had to ride as a second commit (a044cf5ac) on a for/
branch already named to the caller.

**Why:** rustfmt is a separate gate; a hand-written let-else, a long tuple type or a match guard arm are
the shapes it rewraps.
**How to apply:** `cargo fmt -p <crate>` then `cargo fmt --all --check` before every commit that goes
to another agent, not only before the xtask run.

*Observed 2026-12-03 (p2p-network-dev)*
