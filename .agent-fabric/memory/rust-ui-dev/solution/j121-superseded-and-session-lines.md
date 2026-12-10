---
role: "rust-ui-dev"
class: solution
topic: "j121-superseded-and-session-lines"
description: "What a real daemon can and cannot produce for acceptance 10 and TM-45's session lines; the unsettled-lines model defect it found (j121)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5a75f864a19d1710
---

## What a real daemon can and cannot produce for acceptance 10 and TM-45's session lines; the unsettled-lines model defect it found (j121)

j121 (2026-11-17, branch develop-qzapp/rust-ui-dev-02/feat/j121-idle-round-11-acceptance-10-s):

- The e2e hold in `tests/desktop-e2e/tests/human_app/superseded.rs` can also LOSE a write's answer
  after the daemon wrote it (`Arming { lose_answer }`, answered BackendUnavailable → facade
  Unconfirmed). That is how a real `AddUnknown` is made against a daemon.
- Against a real daemon a Trust "answered Internal, nothing written" cannot be produced: the
  daemon's Internal to admin.trust.set is may_have_reached → Unconfirmed. Writes-nothing is
  reachable as TrustUnavailable by `world.a_daemon.terminate()` (the trust port cannot open).
- Snackbar timing (ui-slint `NO_ACTION_MIN_MS`) and the screen-reader announcement are the view's;
  the e2e client has no view (Scripted surface), so they stay ui-slint's tests.
- Focus is a model fact (`Peers::focus()`), so e2e cases can assert it.
- The running e2e case found a ui-model defect: an add answered unchanged that carried an
  unsettled line read AddedUnchanged (design §5.7 says AddedChecked). The fix gives AddPage a
  separate `unsettled` set (the `unknown` field stays the AddUnknown note's own lines);
  `set_list` clears it, since any list read settles every unsettled line. An `AddUnknown` said
  because an add carries an unsettled line must set `unknown` to that add's lines: `read_decides`
  and `field_changed` both ask `unknown` (review F1 on #707, test
  `an_unknown_said_for_an_unsettled_line_is_decided_by_its_own_lines`).
- TM-45 "session closed" is never written by the shipped desktop: FacadeThread's close branch
  breaks without forwarding the Closed update, and App::close has taken the facade.
  Reconnecting is reached by `FakeNode::restart()`, storage degraded by reopening a file store
  with `max_pages: Some(1)`.

*Anchors: `tests/desktop-e2e/tests/human_app/superseded.rs::lose_answer`, `crates/human/ui-model/src/peers.rs::unsettled`, `apps/human-desktop/src/facade_thread.rs::side.close().await`, `apps/human-desktop/tests/log_lines.rs::a_degraded_store_is_logged_as_storage_degraded_alone`*

*Observed 2026-11-17 (rust-ui-dev)*
