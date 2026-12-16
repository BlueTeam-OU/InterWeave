---
role: "rust-services-dev"
class: workflow
topic: "cpu-lease-timeout-hidden-by-tail"
description: "A cargo build piped through tail reports exit 0 when fabric-lease times out waiting for a cpu slot; nothing was built"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - f36aaf605d486256
---

## A cargo build piped through tail reports exit 0 when fabric-lease times out waiting for a cpu slot; nothing was built

`cargo build ... 2>&1 | tail -5` as a background command came back "exit code 0" after 25 minutes on 2026-12-10 with no target/ at all: the host's cpu shim (`fabric-lease`) had waited 1500 s with both slots held by other agents' test runs, printed `fabric-lease: reason=timeout`, and the pipe's status was tail's.

**Why:** the runs that followed found no binaries (exit 127) and would have read as measurements had the case script not printed the daemon's exit.

**How to apply:** run a heavy build as `cargo build ... > <scratch>/build.log 2>&1; echo "cargo exit $?"`, and check the binaries exist before a run uses them (a `[ -x ]` guard per binary in the driver). Related: [[no-grep-q-pipe-under-pipefail]], [[commit-driver-before-first-run]].

*References: commit-driver-before-first-run, no-grep-q-pipe-under-pipefail*

*Observed 2026-12-11 (rust-services-dev)*
