---
role: "p2p-network-dev"
class: solution
topic: "embedded-stop-is-drain-then-close-then-stop"
description: "The embedded binding's graceful stop is EmbeddedHost::drain, then each in-process session's last read and close, then EmbeddedHost::stop — never a stop that waits (#717, 2026-11-18)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e4698232078da513
---

## The embedded binding's graceful stop is EmbeddedHost::drain, then each in-process session's last read and close, then EmbeddedHost::stop — never a stop that waits (#717, 2026-11-18)

Since #717 (merged 72b3a7b5c, 2026-11-18) the embedded owner stops in three steps, as DIRECT.md §Graceful shutdown requires: `EmbeddedHost::drain()` (blocking, idempotent; from its return inbound direct is answered `shutting_down`, seen by a sender as `TransportError::BackendUnavailable`, while sessions stay open), then the owner reads each session's queue and closes it (`TransportClient::close` takes the queue in one read and commits it unread), then `EmbeddedHost::stop(grace - elapsed)`. A stop alone already refused (the substrate's Shutdown arm calls `begin_shutdown`) but hands nothing over, because drain+stop is one command that ends at once with no exchange in flight.

**Why not one waiting stop:** the sessions are read on the owner's threads; a stop that waited for them could wait on the thread calling it.
**Carried:** `ask_driver` has no timeout, so a wedged driver holds the drain (daemon and embedded alike) past the grace; review F3 (sleep-ordered `a_send_while_the_close_waits_is_refused`) is rust-ui-dev-01's j298, to fold into my next PR. Android's 2 s FACADE_CLOSE can spend the 1 s GRACE.
Tests: local-client-conformance `the_embedded_stop_refuses_first_and_hands_over`; android-platform `stop_drain.rs`; transport-client `a_close_commits_what_the_session_still_held_unread`. See [[direct-global-bucket-is-the-profiles]].

*References: direct-global-bucket-is-the-profiles*

*Observed 2026-11-18 (p2p-network-dev)*
