---
role: "p2p-network-dev"
class: solution
topic: "j282-key-missing-line-landed"
description: "Key-missing warn line at load (InterWeave #911); overlay-added keys were never read at start before it; the five causes and the mismatch ruling"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e6f4e71591fc2823
---

## Key-missing warn line at load (InterWeave #911); overlay-added keys were never read at start before it; the five causes and the mismatch ruling

InterWeave #911 (j282), armed 2026-12-14 at 4d232ea8b with 9 work and 2 fix commits, after 4 blind-review rounds. It adds one `warn` line per key-missing endpoint at load, from `warn_key_missing` in `ComposedRuntime::start`. The line carries the id, the alias and `KeyMissing::cause()`, which is one of absent, not_private, unreadable, record or mismatch. It carries no path and nothing read from the file.

- **Finding:** before #911, `EndpointOverlay::read_added_keys` had no production caller. Overlay-added entries stayed `NotRead` at every start. `load_endpoint_overlay` now calls it whenever `profile_paths` is Some. Class: a helper that only tests call is not wired; grep for its callers in `src/`.
- **Ruling (architect-cto, REQUEST 01a27120):** an added entry whose header disagrees loads `Missing(Mismatch)` and does not refuse the start. That covers both shapes, another derived id and `HeaderNotDerived` (a label). config.yaml's case stays the `EndpointKeyMismatch` refusal.
- **Ruling (01a27183):** the line is the load's. It is written even when a later step refuses the start. On the embedded host, three earlier refusals write no line; architect-cto words that on their #913.
- **Test shape:** the log is captured by one global subscriber per test binary (`tests/endpoint_key_missing.rs`). Each case filters on ids it minted itself, with a 0600 key beside each negative case as the control.
- **xtask ci locally:** `check_unused_dependencies` needs `~/.local/share/cargo-tools/bin` on PATH. Its self-test also needs `RUSTUP_TOOLCHAIN=1.99.1`, because its temporary workspace has no toolchain file. The dcutr test `a_punch_dial_is_filtered_rather_than_refused_whole` flaked with EADDRINUSE under the full suite, and passed 3/3 when run alone.

Related: [[logging-is-a-privacy-decision]], [[cargo-machete-needs-a-persistent-root]], [[stage6-ingress-burst-test-is-load-timed]].

*References: cargo-machete-needs-a-persistent-root, logging-is-a-privacy-decision, stage6-ingress-burst-test-is-load-timed*

*Anchors: `crates/transport/composition/src/runtime.rs::warn_key_missing`, `crates/transport/composition/src/runtime.rs::read_added_keys`, `crates/config/profile-config/src/lib.rs::Mismatch`*

*Observed 2026-12-13 (p2p-network-dev)*
