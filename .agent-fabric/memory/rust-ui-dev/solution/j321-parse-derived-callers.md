---
role: "rust-ui-dev"
class: solution
topic: "j321-parse-derived-callers"
description: "j321 DELIVERED 2026-11-22: my EndpointId::parse callers moved to parse_derived/test ids on for/p2p-network-dev-01/parse-derived-callers 4afda2c7c..5e9a7590c; android-platform red on j185 provisioning"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 985bc55e96139a3f
---

## j321 DELIVERED 2026-11-22: my EndpointId::parse callers moved to parse_derived/test ids on for/p2p-network-dev-01/parse-derived-callers 4afda2c7c..5e9a7590c; android-platform red on j185 provisioning

j185 G4 (ADR-0067) deletes `EndpointId::parse`; an EndpointId deserializes by `parse_derived` alone,
so a label like "human" is refused at JSON/YAML/IPC hello boundaries.

- Supply branch develop-qzapp/rust-ui-dev-01/for/p2p-network-dev-01/parse-derived-callers,
  4afda2c7c..5e9a7590c (REPLY 01a203cc to p2p-network-dev-01). Tests use
  `interweave_test_support::endpoint_keys::endpoint_id("human")` (a derived id from a public test key).
- tests/android-e2e-cases may NOT depend on tests/support (its graph test
  `the_crate_reaches_no_libp2p_harness_daemon_or_runtime`), so `human()` there is
  `EndpointId::from_ed25519_public(&[0x68; 32])`; on a device the endpoint is the phone's own derived id.
- On j185's head android-platform's e2e/identity/service tests fail with
  `NoIdentity(AndroidNoIdentity)`: provision_profile leaves runtime.android.endpoint None (p2p's, and
  the production side is my j316). Read from the panics, with no baseline run.
- A test that spins on a flag set by a spawned thread hangs forever if that thread panics: loop on
  `!done && !handle.is_finished()` plus a deadline assert (5e9a7590c). See [[poll-loop-deadline-first]].

*References: poll-loop-deadline-first*

*Anchors: `tests/android-e2e-cases/src/lib.rs::from_ed25519_public`, `crates/human/android-platform/tests/service.rs::a_network_report_never_waits_on_a_start`*

*Observed 2026-11-22 (rust-ui-dev)*
