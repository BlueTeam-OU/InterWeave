---
role: "p2p-network-dev"
class: workflow
topic: "a-test-hold-waits-inside-the-raced-future"
description: When a test hook parks a driver to put requests beside a write in flight, place the wait inside the future a concurrency bug would race, and pin each hook doc claim with a named test in one sweep
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 484157a59ed0b493
---

## When a test hook parks a driver to put requests beside a write in flight, place the wait inside the future a concurrency bug would race, and pin each hook doc claim with a named test in one sweep

j232 / PR #770 (InterWeave, 2026-11-26): `ComposedRuntime::hold_next_endpoint_publish` parks the composition driver inside an endpoint-set write's publish so tests can queue a remove or trust.set beside it.

- **The wait goes INSIDE the publish future**, not as a plain await before it. With the wait outside, the mutation "driver answers other requests while a publish is in flight" (a select on the request channel around the publish) never ran during the hold, so only 2 of 3 overlap tests caught it. Inside, all 3 did.
- **A timer-only assertion is not enough.** "The remove does not answer within 500 ms" passes a broken driver that is just slow. Add a check of the driver's own state after both answers: a second remove must answer `EndpointUnknown`. Prove it by running the mutation with the timer assertion switched off.
- **Doc claims on a hook:** the review found "a claim names no test" once per round (F3, then F4). After the second, list every `+ //` line in the range and give each claim its test, or narrow the claim, in one commit. Round 4 came back clean.
- **Mutating an async recursive driver** (answer → set_endpoints_noting → answer) trips an auto-trait cycle on `Send`. Break it with a named `fn answer_boxed(&mut self, r) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>`.

Related: [[insert-tests-after-the-previous-item]], [[review-loop-same-invariant-escalate]], [[cancel-a-future-after-one-poll]].

*References: cancel-a-future-after-one-poll, insert-tests-after-the-previous-item, review-loop-same-invariant-escalate*

*Anchors: `crates/transport/composition/src/runtime.rs::hold_next_endpoint_publish`, `crates/transport/composition/tests/endpoint_set_order.rs::fn poll_once`*

*Observed 2026-11-26 (p2p-network-dev)*
