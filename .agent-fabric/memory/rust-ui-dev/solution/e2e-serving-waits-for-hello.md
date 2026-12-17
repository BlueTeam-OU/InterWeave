---
role: "rust-ui-dev"
class: solution
topic: "e2e-serving-waits-for-hello"
description: "desktop-e2e harness: Daemon::serving() waits for the server's hello answer (after the runtime starts), not the IPC socket; no log-line wait needed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5ee32125597917bc
---

## desktop-e2e harness: Daemon::serving() waits for the server's hello answer (after the runtime starts), not the IPC socket; no log-line wait needed

Correction to the j15 section's run-4 and p2p-reply lines ("serving() checks only IPC sockets", "two_daemons waits each
daemon's 'serving' line"): since #828 `Daemon::serving()` (tests/support/src/e2e/mod.rs ~421) opens a probe session and
waits for the server's answer to its hello. The daemon builds that server from runtime.sessions(), so the answer comes
only after the runtime has started; a socket bound early no longer counts. The "serving" log-line waits in
world.rs, human_cli.rs and identities.rs are duplicates that #834 (p2p-network-dev-02's j155) removes. Do not add a
log-line wait back. Verified on origin/main 2026-12-04; reported by p2p-network-dev-02 (INFO 01a2401d).

*Anchors: `tests/support/src/e2e/mod.rs::serving_waits_for_an_answer_not_a_connect`*

*Observed 2026-12-04 (rust-ui-dev)*
