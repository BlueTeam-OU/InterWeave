---
role: "devex-tooling"
class: workflow
topic: "yanked-bump-check-dependents"
description: "bumping a yanked lock entry: the newest patch can break its dependent; build before claiming, and look for the dependent's paired release"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f560b496fa34aba0
---

## bumping a yanked lock entry: the newest patch can break its dependent; build before claiming, and look for the dependent's paired release

A yanked crate replaced with `cargo update -p X --precise <newest>` passed cargo-deny and the
dependency self-test, and still broke the `rust` job: owned_ttf_parser 0.25.3 made a field
private that ab_glyph 0.2.32 reads (E0616). ab_glyph 0.2.33, published with it, requires
`^0.25.3`: the upstream pair (IW PR 882, j414, 2026-12-11). The blind review passed it
too: the reviewer has no toolchain and can't build.

**Why:** deny and the reviewer both read the lock. Only a compile reads the API.
**How to apply:** after a yank bump, read the crates.io index for each dependent's newest
release and its req on the bumped crate, and finish `cargo check --locked` on a consumer
before pushing. Never write "compiles" in a PR body while the check is still running.

*Anchors: `tools/checks/check_dependencies.sh`*

*Observed 2026-12-11 (devex-tooling)*
