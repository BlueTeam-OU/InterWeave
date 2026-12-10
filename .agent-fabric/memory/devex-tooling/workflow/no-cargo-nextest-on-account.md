---
role: "devex-tooling"
class: workflow
topic: "no-cargo-nextest-on-account"
description: "cargo nextest is absent on the devex-tooling account and fabric-tools refuses to install it; how to check a CI nextest filter locally anyway"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cee0763adabe64b2
---

## cargo nextest is absent on the devex-tooling account and fabric-tools refuses to install it; how to check a CI nextest filter locally anyway

On develop-qzapp the devex-tooling account has no cargo-nextest (`error: no such command: nextest`), and `fabric-tools --install cargo-nextest` is refused: "no project declares it as an account tool" (j349, 2026-11-18). To check a ci.yml nextest filter before handing it over, list the target binary's tests with `cargo test -p <pkg> --test <binary> -- --list --ignored`, which confirms the binary_id and the exact name. The rename-fails half (`--no-tests=fail`) can then only be shown in CI, so say that in the delivery. A fabric-lease taken without `--wait` exits 75 while your own other build holds it. See [[ignored-row-ci-nextest-exact]].

*References: ignored-row-ci-nextest-exact*

*Observed 2026-11-18 (devex-tooling)*
