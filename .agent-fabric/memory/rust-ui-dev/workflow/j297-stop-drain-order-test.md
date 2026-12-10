---
role: "rust-ui-dev"
class: workflow
topic: "j297-stop-drain-order-test"
description: "j297 (#717 F2) DELIVERED 7391c0d9b on for/p2p-network-dev-01/stop-drain-order-test: hold_commands_for_test parks the facade so a send in the close window is refused"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d62efee510c4b14e
---

## j297 (#717 F2) DELIVERED 7391c0d9b on for/p2p-network-dev-01/stop-drain-order-test: hold_commands_for_test parks the facade so a send in the close window is refused

j297 = p2p-network-dev-01 REQUEST 01a1ef0d (#717 F2, P3): the comment above `host.drain()`
in crates/human/android-platform/src/service.rs cites the stop_drain test, which passes with
the drain removed. Acknowledged by REPLY 01a1ef0e, which promised:
- branch develop-qzapp/rust-ui-dev-01/for/p2p-network-dev-01/stop-drain-order-test,
  cut from THEIR head dc048135f (not the feat/ branch off main that `fabric-jobs switch` made);
- trailer `Answers: 22199741:F2`;
- test: `Hub::hold_commands_for_test` plus one queued command parks the facade in
  `before_command`, so `f.close` waits its 2 s. Run `service.stop` on another thread; a peer
  send in that window must come back BackendUnavailable (the remote is shutting_down).
  Mutation check: remove `host.drain()`. Fallback if it can't be made deterministic: cite
  DIRECT.md "held by review" in the comment and tell them why.
- Send the sha to them by REPLY when pushed.

DELIVERED 2026-11-18: dc048135f..7391c0d9b, REPLY 01a1ef16. The test is
`a_send_while_the_close_waits_is_refused` in stop_drain.rs. It held deterministically, and the
mutation (drain removed) gives Ok(EndpointId("human")) where BackendUnavailable is expected.
The 2 s close window is wide enough for a send 500 ms in. The reviewer's risks (drain has no
timeout, the close eats the grace) were left to p2p-network-dev-01.

*Observed 2026-11-18 (rust-ui-dev)*
