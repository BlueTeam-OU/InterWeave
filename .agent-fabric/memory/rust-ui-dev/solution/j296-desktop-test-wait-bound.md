---
role: "rust-ui-dev"
class: solution
topic: "j296-desktop-test-wait-bound"
description: "apps/human-desktop tests wait on events through common::Wait (WAIT_BOUND 120 s); a debug-build turn that leaves ~190 held rows costs 4-6 s, so a near bound flakes under xtask ci"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1f069722b9a9395f
---

## apps/human-desktop tests wait on events through common::Wait (WAIT_BOUND 120 s); a debug-build turn that leaves ~190 held rows costs 4-6 s, so a near bound flakes under xtask ci

In `apps/human-desktop/tests/`, every wait for an event (`until`, `pump_until`,
the session and fill-count loops in `headless.rs`) goes through
`common::Wait::on(what)` and `check()`/`check_showing()`, under
`common::WAIT_BOUND` (120 s). The bound exists only so a lost event cannot hang
the suite, never to time the client (PR #719, commit bba45a402, j296).

Measured alone on a debug build with Slint's testing backend: in `window_faults`,
the "B open" wait after `select` costs Slint timers ~1 s and the layout query
(`find_first`) 3.4-4.7 s. j299 showed that cost is the PREVIOUS page landing
above ~128 held rows (laid out again on the next turn), not the switch, which
is ~40 ms in release ([[j299-page-landing-cost]]). The 10 s bound sat next to
that, so a full `cargo xtask ci` ran it out ("waiting for B open") while the
test passed alone.

**Why:** a bound near a wait's real cost fails under load about a client that did
nothing wrong. This is the same class as #708's human-cli `listen_stops`.
**How to apply:** a new positive wait in these tests uses `common::Wait`, not a
fresh `Instant + from_secs(n)`. Negative windows ("nothing within X") and
timing claims keep their own durations.  Related: [[threaded-facade-reach-after-page]].

*References: j299-page-landing-cost, threaded-facade-reach-after-page*

*Anchors: `apps/human-desktop/tests/common/mod.rs::WAIT_BOUND`, `apps/human-desktop/tests/window_faults.rs::at_the_session_bound_the_limit_row_asks_and_asks_again_after_a_reopen`*

*Observed 2026-11-18 (rust-ui-dev)*
