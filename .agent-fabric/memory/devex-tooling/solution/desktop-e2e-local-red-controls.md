---
role: "devex-tooling"
class: solution
topic: "desktop-e2e-local-red-controls"
description: "A desktop-e2e case red locally but green in CI — the controls that clear or convict tools/ci/with_display.sh, and the -p vs workspace feature trap"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 07de32c9b4c012f5
---

## A desktop-e2e case red locally but green in CI — the controls that clear or convict tools/ci/with_display.sh, and the -p vs workspace feature trap

Measured 2026-12-13 (j430, contact snackbar's Undo never in the AT-SPI tree on
develop-qzapp while CI passed the same sha):

- **Wrapper/host control**: run the SAME test binary in `ubuntu:26.04` (CI's OS;
  the host's binaries need glibc 2.39) with `tools/ci/apt-display.txt` installed,
  `podman run --rm --security-opt label=disable -v $W:$W`, under with_display.sh.
  There the bus starts the AT-SPI launcher itself (no SELinux direct start) and the
  font is DejaVu, not the host's Noto Sans. Same red = not the wrapper, not the host.
- **Build control**: `cargo build -p human-desktop` is NOT CI's build. CI's
  `nextest run --workspace --all-targets` unifies dev-dep features: ui-trace on
  ui-slint (it dev-depends on itself), test-hooks on ui-model/app-core/
  transport-client/store/transport-composition, served-runtime on test-support.
  Diff with `cargo tree -e normal,dev -f '{p}|{f}'`, then pass them as
  `--features crate/feat,...` on both binaries and the test binary.
- The harness `env_clear`s the client (harness.rs), so host env is no suspect.
- `fabric-lease cpu` cannot be taken by hand (the cargo shims own it).
- superseded::* cases also need `cargo build -p interweave-transportctl`.

Outcome: none of it explained the red; handed to rust-ui-dev-01 as an OBSERVATION
(01a26f2a); they took it as their j387 (reply 01a26f2b): a missing accessible
node is a client defect whatever the host's speed. Remaining suspect: load/ordering
of snack-undo against the snackbar's show. The split that convinced them: the
identity snackbar's Undo reached the tree, the contact one's did not.
See [[solution-carried-2026-10-05]], [[no-cargo-nextest-on-account]].

*References: no-cargo-nextest-on-account, solution-carried-2026-10-05*

*Anchors: `tools/ci/with_display.sh::THE DIRECT START`, `tools/ci/apt-display.txt::at-spi2-core`, `crates/human/ui-slint/Cargo.toml::ui-trace`, `tests/desktop-e2e/tests/human_app/harness.rs::env_clear`*

*Observed 2026-12-13 (devex-tooling)*
