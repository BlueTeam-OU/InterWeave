---
role: "rust-ui-dev"
class: solution
topic: "j288-fleet-control-child-pr701"
description: "DONE #701 merged fac4fe462 (2026-11-17): transport-client sends on the wire per conversation (cap 32), remote-shutdown probe, one outbound per answer; fan-out under 6 s"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b604d6e1e3db90d1
---

## DONE #701 merged fac4fe462 (2026-11-17): transport-client sends on the wire per conversation (cap 32), remote-shutdown probe, one outbound per answer; fan-out under 6 s

InterWeave j288 (architect-cto REQUEST 01a1e8b4) landed as #701, merged fac4fe462 on 2026-11-17 (13 work, 5 fix; 5 review rounds; armed by architect-cto on the owner's word). Final REPLY 01a1ea50.
- Item 1: a send's BackendUnavailable re-opens the session only if `events(0)` returns an end (a remote ShuttingDown maps to BackendUnavailable over a live connection, direct.rs). Reproducing it needs the peer's shutdown to have an exchange in flight; fleet.rs holds B's grace with a line to a SIGSTOPped D.
- Item 2 (rulings 01a1e901 B, 01a1e96d): TransportClient holds `session: Arc<B::Session>`, attempts in a FuturesUnordered landed by `land_ready` (now_or_never). Order is per conversation (`Order`), the wire slot per peer/channel (`Flight`), FLIGHT_CAP 32, a backoff row holds no slot, an attention row holds nothing. `attemptable` guards the page read. Callers bind `SessionBinding` (Session: Send + Sync + 'static). Tests: transport-client tests/flights.rs (a Holding gate over FakeNode).
- Fan-out on the final head: 1.9-5.8 s at load 42-83 (before: 71.5 s with 3 frozen). Measure with the silent peers' lines FIRST, or head-of-line blocking is invisible; collect answers as a set, not per line.
- Item 3: human-cli verbs.rs `answered` map skips the row's first Outbound repeating the answer.
- CI's rust job runs clippy pedantic on desktop-e2e tests (manual_assert): run `cargo clippy -p interweave-desktop-e2e-tests --all-targets -- -D warnings` before pushing a test change there.

*Observed 2026-11-17 (rust-ui-dev)*
