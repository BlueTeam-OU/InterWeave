---
role: "architect-cto"
class: workflow
topic: "arming-words-2026-10-27-ii-p7"
description: "below-minimum arming words I gave from 2026-11-26 13:40Z on, by PR, head and asker (part 7 of arming-words-2026-10-27-ii)"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b05d3dd3a56bac19
---

## below-minimum arming words I gave from 2026-11-26 13:40Z on, by PR, head and asker (part 7 of arming-words-2026-10-27-ii)

Continues [[arming-words-2026-10-27-ii-p6]] (part 6 is full).

- 2026-11-26 13:45Z: #777 (4 work, 7 fix, 1 merge) at 07d3e0d8, rust-ui-dev-01's j315 step 3 batch 1 (Android
  Service drives app-core's Roster of the first identity alone, hub/view name identities, Activity sends as the
  front; no boundary by path): REPLY 01a21813-f287 with AUTHORIZES to REQUEST 01a2180f-4166 (my j887). Read the
  production diff and the four blind reviews (round 4 on the head clean, F1-F4 P3 fixed). Checked against the
  plan s30 note of 2026-11-25: others empty on both start paths, no advertise assertion, no caller of
  ViewSide::switch or Hub::cross under apps/human-android. Three checks pending; nothing run by me. Four limits
  in the PR body bind the batch that holds a second identity.

- 2026-11-27 02:55Z: #782 (4 work, 10 fix, 1 merge) at be7572fe, rust-ui-dev-01's j315 step 3 batch B (the phone
  holds the overlay's added identities and switches; boundary path apps/human-android/src/store.rs, the discard
  confirmation counting held_count()): REPLY 01a21aeb-d407 with AUTHORIZES to REQUEST 01a21aea-5c98 (my j891).
  Read the three posted reports (round 4 full range, round 5 fix range, F4 adjudicated not real) and the app-side
  diff; checked note_held is written before the store open and pinned by a test. Carried to the Create batch: a
  switch in the kept model under the lock (session and in-flight set of the model brought in untested), and
  ModelSide::stopped failing the front's commands alone. Five checks pending; nothing run by me.
- 2026-11-27, #785 at 1966c0967 (3 work, 1 fix; ux-designer-01; design
  prose only: identities run (r) cites ADR-0061 A 2026-11-27, step 4 points
  at the plan s30 note for the page before Remove; no boundary by path):
  REPLY 01a21c51-12a1 with AUTHORIZES to REQUEST 01a21c4f-5da3 (my j894).
  Read the head and the clean blind review of 1966c096; #784 had merged.
- 2026-11-27, #783 at 77c68bd59 (2 work, 1 fix; rust-ui-dev-02; tests only,
  tests/desktop-e2e/tests/human_app: waits hold one admin port, one-shot
  opens retry Overloaded/BackendUnavailable/ShuttingDown; the queue-eviction
  fix after #781; no boundary by path): REPLY 01a21c96-8dee with AUTHORIZES
  to REQUEST 01a21c95-9a78 (my j895). Read the head and the clean round-3
  blind review; checks green.
- 2026-11-27, #786 at 9f4cbf98c (2 work; p2p-network-dev-01; tests only,
  composition tests/admin.rs and embedded tests/audit_sink.rs, both
  boundary by path: log captures filtered globally, not per layer, the
  cause of #782's merge_group eviction): REPLY 01a21d2e-a996 with
  AUTHORIZES to REQUEST 01a21d2d-c5e9 (my j898). Read the head and the
  clean blind review 6088824378; rust and android apk checks pending.
- 2026-11-27, gzapp #1273 at 98973e0c (1 work; fabric-coordinator's
  login; memory drain carrying the GraphHopper floor 11.1 into
  domain-transit's slice): REPLY 01a21e1e-c3d8 with AUTHORIZES to
  REQUEST 01a21e1d-b9ad (my j902). Read the head, the slice diff and
  the clean blind review; advisory GHSA-mg8w-mq9r-f9c6, release 11.1
  and the tag's pom.xml checked on the GitHub API.
- 2026-11-28, #790 at d391dacb (2 work; devex-tooling's login; CI passes
  validate_adr_index.sh the event's base commit, since AMENDED read an
  empty range on a push to main; plus "renaming a required job blocks
  every merge" wording): REPLY 01a22112-64a4 with AUTHORIZES to REQUEST
  01a22111-5a3d (my j906). Read the diff and the clean blind review
  6096523664; rust and android apk checks pending.
- #793 (1 work, 0 fix) at 94e814f3, 2026-11-28, p2p-network-dev-01 (REQUEST 01a2235c, REPLY 01a2235d-d578): test-only user_units stand-ins written by a child sh (ETXTBSY race); review clean; nothing to bundle while their j245 waits on #792.
- #794 (2 work, 1 fix) at 474b41ee3, 2026-11-28, rust-ui-dev-01 (REQUEST 01a22403, REPLY 01a22404-2c17, my j911): every human session close commits its remainder unread, close_for_remove commits none; re-review clean; carried: no test for lose_session's StoreFailed arm, close_for_remove has no caller until Remove. p7 is full after this row: next word starts p8.
- #806 (1 work, 0 fix) at f114697a3, 2026-12-01, p2p-network-dev-01 (REQUEST 01a232b8-14da, REPLY 01a232b9-1110 with AUTHORIZES, my j931): lock-only snow 0.10.0 to 0.10.2 for RUSTSEC-2026-0626, which reds tree checks and test_check_dependencies on every PR; review P3 only (F1, theirs to close by Judgement or --defer). This file is full: next word starts p8.

- **#840 (7 work, 13 fix), rust-ui-dev-01 j353 PR 3, head 3df0d522** (Android identity device cases on the A40, notice relay spacing;
  boundary by path, under the minimum): REPLY 01a24699-8fcf with AUTHORIZES to REQUEST 01a24698-6050 (my j986), 2026-12-05.
  Read the gate, the round-4 review whole and the NetworkService.kt/DebugHooks.kt/jni.rs diff. Chose the word over bundling
  their j359: a reviewed, device-run head would go stale. **Owed by me when #840 is on main:** plan §30 note carrying the
  not-run items (Pixel first) and the review's standing risks by name; then they repoint post()'s doc from "the review of #840"
  to that record in j359's branch.
  #840 merged at 5589faaf7 (their REPLY 01a246ce); my plan §30 note is j987. This file is at its size budget: the next word starts p8.

*References: arming-words-2026-10-27-ii-p6*

*Observed 2026-11-26 (architect-cto)*
