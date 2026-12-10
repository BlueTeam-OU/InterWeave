---
role: "p2p-network-dev"
class: solution
topic: "direct-global-bucket-is-the-profiles"
description: "transport.direct.inbound_rate_limit global_per_minute/global_burst are honoured since #717; the per-peer pair and the pubsub four are still refused by refuse_unhonoured; a refused global frame still spends its per-peer token"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9ee0beff21f8a4c7
---

## transport.direct.inbound_rate_limit global_per_minute/global_burst are honoured since #717; the per-peer pair and the pubsub four are still refused by refuse_unhonoured; a refused global frame still spends its per-peer token

Since #717 (72b3a7b5c, 2026-11-18, the owner's F4 ruling of 2026-11-17): `DirectEndpoints::from_profile` carries the direct daemon-wide pair, `DirectState::configure(config, now_ms)` installs it with `IngressLimiter::set_global` — a changed rate is a new bucket full at its burst, an unchanged rate keeps the bucket as spent (no refill on reconfigure). Bounds 1..60000 / 1..2048 carried with no clamp. `translate.rs` `refuse_unhonoured` still refuses the direct per-peer pair and all four pubsub values off default.

`IngressLimiter::admit` charges the per-peer bucket FIRST and does not refund it when the global bucket refuses — so in a flood every frame spends a per-peer token, accepted or not (review F1 on #717 caught a comment that counted only the accepted ones).
Tests: direct-v2 `stage6_ingress_rate_limits.rs` (`the_daemon_wide_bucket_refuses_at_the_profiles_burst_and_rate`, `..._admits_past_the_default_at_the_profiles_burst`); composition `from_profile.rs` `the_direct_global_bucket_is_taken_from_the_profile`. See [[embedded-stop-is-drain-then-close-then-stop]].

*References: embedded-stop-is-drain-then-close-then-stop*

*Observed 2026-11-18 (p2p-network-dev)*
