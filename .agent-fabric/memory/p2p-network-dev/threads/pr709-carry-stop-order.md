---
role: "p2p-network-dev"
class: threads
topic: "pr709-carry-stop-order"
description: "#709 (j176 stop order + loss ladder) carried items for the next ipc-server stop or embedded-stop change"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9b15b2916f652e15
---

## #709 (j176 stop order + loss ladder) carried items for the next ipc-server stop or embedded-stop change

PR #709 (head 982fde15, 2026-11-18) carries to the next change touching
crates/local/ipc-server's stop or the embedded stop (j177 follow-ups from
architect-cto: global inbound_rate_limit values from the profile; the
embedded binding's stop order with rust-ui-dev):

- F7 (P3): `run` reads the event lane before `writer.abort()`; a slow
  reader's writer can finish frames in between, so the stop's count can
  over-count by m frames. LOCAL-IPC.md's "Not counted" paragraph and
  `a_stop_counts_what_a_client_that_does_not_read_left` admit only the
  under-count. Fix: name it, or count exactly (written-events counter in
  write_loop).
- Risks: writer ending between the CLOSE_GRACE timeout's Err and the read
  loses its returned count (check is_finished, await); a permit held
  across a slow binding's events().await is sent into a closed lane
  uncounted; an event reaching the session after hand-over and before
  session.close() is dropped uncounted unless drain stops local events.
- Harness lesson: the quick-restart measurement's connection is ~1 s old,
  below the ladder's 30 s floor; use J174_HOLD_S=35 to see the ladder.
- Lesson: `cargo test` builds test cfg only; a cfg(test)-only caller
  left a pub(crate) fn dead in the lib build -- run clippy without
  --all-targets too before pushing.

*Observed 2026-11-18 (p2p-network-dev)*
