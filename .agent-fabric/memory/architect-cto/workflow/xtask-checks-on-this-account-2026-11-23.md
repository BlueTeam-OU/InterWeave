---
role: "architect-cto"
class: workflow
topic: "xtask-checks-on-this-account-2026-11-23"
description: "cargo xtask checks on my account - runs past 10 minutes, two checks cannot run here, and which quick checks cover an architecture-text supply"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7e86f76ed720f734
---

## cargo xtask checks on my account - runs past 10 minutes, two checks cannot run here, and which quick checks cover an architecture-text supply

Measured 2026-11-23 on the j185 tree (j841/j842): `cargo xtask checks`
runs longer than 10 minutes on this host (the spike locks compile), so
it is a background command with its log in the scratchpad, never a
foreground call, and nothing moves the tree while it runs.

Two of its tasks cannot pass on my account whatever the tree holds:
`check_rustc_pin.sh` (system rustc 1.100.0, the pin is 1.99.1, no
rustup) and `check_unused_dependencies.sh` (no cargo-machete, exit 2).
Say them as not run in the fold REQUEST; they are no finding.

For a supply that changes only `architecture/` text, the checks that
read it finish in seconds: `verify_fixture_vectors.py` (it checks
prose), `validate_contracts.py`, `check_ipc_prose_versions.py`,
`validate_adr_index.sh`, `scan_semantic_collisions.sh`,
`check_security_matrix.py`, `check_license_headers.sh`.

**Why:** the first run went foreground, hit the 600 s limit, and held
the tree while two requests arrived.

**How to apply:** start the full run in the background when a supply
begins; run the quick set on the final tip before the push; a failure
of the full run is read against the base before it is called mine
(the two `check_security_matrix` problems of that day were the
batch's, see [[project-close-census-2026-11-21-p3]]).

*References: project-close-census-2026-11-21-p3*

*Observed 2026-11-23 (architect-cto)*
