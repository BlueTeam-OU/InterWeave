---
role: "rust-ui-dev"
class: solution
topic: "j301-facade-thread-test-observables"
description: "human-desktop tests: what to wait on instead of a sleep around FacadeThread -- its last message, the notify after the first send, its notify Arc dropped when the thread ends"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 61e5a656ce97d5ec
---

## human-desktop tests: what to wait on instead of a sleep around FacadeThread -- its last message, the notify after the first send, its notify Arc dropped when the thread ends

j301 (commit d5f980e96 on develop-qzapp/rust-ui-dev-01/feat/j301-interweave-human-desktop-tests-still-ordere, pushed, no PR yet) replaced three ordering sleeps:
- thread ended before close: `take()` until `FromFacade::Closed`, then close (only the Disconnected arm can end it).
- one-slot full queue: `Started` fills a capacity-1 slot and `notify` fires right after it; once seen,
  every later send (a turn's Diagnostics, or Closed) blocks until close drains. FacadeSide::turn's first
  call always pushes Update::Diagnostics, so the facade never drains bob's traffic in that case.
- thread dead (log_lines): the `notify` Arc lives in the thread closure's environment, which is dropped after the
  future that owns the command receiver, so `Arc::strong_count(flag) == 1` (flag held by probe + notify) means
  `command()` now returns false. The first daemon probe runs ~100 ms after start, not 1 s.
Mutations: close reading only Closed fails test 1; close never receiving fails test 2; no end wait fails
log_lines only when the death is slowed (500 ms), and then at the 120 s bound.
**Why:** a sleep "long enough" orders nothing under load ([[j296-desktop-test-wait-bound]]).
**How to apply:** prefer these observables to a new sleep around FacadeThread; `let _: &T = &x;` captures x in a move closure without clippy's underscore-binding lint.

*References: j296-desktop-test-wait-bound*

*Anchors: `apps/human-desktop/tests/headless.rs::closing_while_the_facade_waits_on_a_full_queue_completes`, `apps/human-desktop/tests/log_lines.rs::until_ended`*

*Observed 2026-11-19 (rust-ui-dev)*
