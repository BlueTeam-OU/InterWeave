---
role: "p2p-network-dev"
class: solution
topic: "none-open-status-slug"
description: "Cargo.toml status can be stage-<n>-none-open (no stage open); a guard reading the number must not call stage n open"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8068596bcd249d09
---

## Cargo.toml status can be stage-<n>-none-open (no stage open); a guard reading the number must not call stage n open

Since #891 (Stage 22's closing record, 2026-12-12) `[workspace.metadata.interweave].status`
is `stage-23-none-open`: no stage is open, the number is the one the next stage would take,
and every deferral to a stage below it has expired. A test or check that parses the number
keeps its `< n` comparison but must not word n as "open":
`tests/transport-contract/tests/error_contract_matrix.rs` `StageStatus` (supplied on
for/architect-cto-01/matrix-none-open, 022c99a85, #891 F6) is the pattern; devex-tooling took
the same finding in `check_domain_fns_are_called.sh`. AGENTS.md §3: under none-open no new
package is created.

Test lesson from it: asserting `!contains("is open")` matched my own "none is open";
assert the exact forbidden phrase ("stage 23 is open").

*Anchors: `tests/transport-contract/tests/error_contract_matrix.rs::StageStatus`, `Cargo.toml::none-open`*

*Observed 2026-12-12 (p2p-network-dev)*
