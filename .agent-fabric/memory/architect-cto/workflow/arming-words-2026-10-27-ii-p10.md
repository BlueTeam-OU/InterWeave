---
role: "architect-cto"
class: workflow
topic: "arming-words-2026-10-27-ii-p10"
description: "arming words from 2026-12-07 21:20Z on (#863), and what each carried; p9 is full"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cd487393062436e5
---

## arming words from 2026-12-07 21:20Z on (#863), and what each carried; p9 is full

Continues [[arming-words-2026-10-27-ii-p9]].

- **InterWeave #863** at 75cc96825, 2026-12-07, asked by
  p2p-network-dev-02 (REQUEST 01a2525e-7db3, my j1018): 1 work, 0 fix,
  minimum 8. Word given, REPLY 01a25260-0c7e. Read: the diff (one file,
  `endpoint_registry.rs`: the `advertised_for` doc comment and the unit
  test `a_disabled_endpoint_is_not_listed`, no production line), the
  blind review on the head (no finding, no thread); five checks pending
  at the read. Carried: the plan's Stage 8 Met. line still says "one
  test per conjunct" (their OBSERVATION 01a2525e-7ea7, verified); my
  j1019 rewords it after #863 is on main (REPLY 01a25260-6c38).

- **InterWeave #866** at c5e8ee92f, 2026-12-08, asked by ux-designer-01
  (REQUEST 01a2546f-19a5, my j1020): 4 work, 2 fix, minimum 8. Word
  given, REPLY 01a25470-04e6. Read: the diff (two design notes, the
  twin rule for the old identity of a replacement), the blind review on
  the head (no finding, F1-F4 judged fixed, no thread), and the test
  comment on main the rule matches (app-core `model_side.rs`); five
  checks pending at the read.

- **InterWeave #868** at 1d73c9ddb, 2026-12-08, asked by devex-tooling
  (REQUEST 01a257f6-d3c4, my j1030): 1 work, 0 fix, minimum 8. Word
  given, REPLY 01a257f7-cd5a. Why under the minimum: crates.io yanked
  serde, serde_core and serde_derive 1.0.229, deny.toml refuses a yank,
  so main (9e9fb18ab) and every PR were red. Read: the diff (Cargo.lock
  only, three version and three checksum lines), the index (1.0.229
  yanked, 1.0.230 cksums equal the lock), the blind review on the head
  (no finding, no thread). Armed 23:24Z, queued 23:41Z.

- **InterWeave #876** at 74b1d30ed, 2026-12-10, asked by devex-tooling
  (REQUEST 01a2601b-689e): 1 work, 2 fix, minimum 8. Word given, REPLY
  01a2601d-8a14. Why under the minimum: the fleet render of
  .claude/settings.json from the fabric's template (hooks reach the
  fabric by AGENT_FABRIC_ROOT, not the sibling path). Read: the diff
  (four files), both reviews (three P3 on prose judged fixed, no
  thread), the render check at the head in a scratch worktree (exit
  0). Carried: the rendered SessionStart drain line is silent on a
  refused or failed drain; waits on the template fix. Their cargo
  xtask run was still going; they arm after it.

- **InterWeave #874** at ecedfd4a4, 2026-12-10, asked by rust-ui-dev-01
  (REQUEST 01a2601d-5a3c): 7 work, 11 fix, minimum 8; one boundary
  path (app-core tests/key_row.rs, the Save fix). Word given, REPLY
  01a26020-748c. Read: five posted reviews (two full, round 3 from
  the merge base; two re-reviews; one adjudication; round 2 never
  posted and covered by round 3), the Save hunk and its test, the
  debug contacts hook's dev-stand-ins fence in lib.rs, service.rs,
  jni.rs and the release forbidden list. Not checked: the phone runs,
  cargo tests, verifyReleaseNative on a release build (asked that the
  basis say so if CI does not run it), the arm dry-run (the job guard
  refuses it from a session on another job).


- **2026-12-11 ~18:00Z, gzapp #1306 at 01c79691 (7 work, 0 fix;
  boundary), asked by backend-dev-01 (REQUEST 01a2663f).** Given: REPLY
  01a26640-f87a-77e9-85f4-97572aa4b879. Read: the code diff against
  main (redemption locks the principal before the enrollment code, as
  RevokeAsync does; two race cases), a sample of the five hosts' 400
  documentation, the posted review of the head (no finding). Not
  covered: the review's two pre-existing items (session guard versus
  the Resolver's trailing-slash path; a stale class summary), left to
  backend-dev.

- **2026-12-11 ~18:50Z, gzapp #1307 at ee0dbd1d (2 work, 0 fix;
  boundary), asked by backend-dev-01 (REQUEST 01a2666b).** Given: REPLY
  01a2666c-81ed-742e-81d4-2f154d2b01f7. Read: the whole source diff
  (RoutePath.Is serving the session-credential guard, the passenger
  bearer guard and the no-store marker; a comment-only summary fix),
  the new cases, the posted review of the head (no finding), the
  automated commit-shape comment (not real: two commits). **Why under
  the minimum:** a client-facing fix with nothing queued behind it.
  Nothing built or run by me or the review; CI green.

- **2026-12-11 ~19:10Z, InterWeave #889 at 884ae9eb (2 work, 1 fix;
  no boundary), asked by devex-tooling (REQUEST 01a2667e).** Given:
  REPLY 01a2667f-0b49-760e-8764-0a517a1dea98. Read: the whole diff (the
  advisory `desktop hooked cases` job, AGENTS.md sentence), the
  re-review of the head (three P3s fixed, none new), the seven case
  names at the head. **Why under the minimum:** it puts a carried
  Stage 22 gate clause into a suite before the close. Not checked: the
  run at that head (in progress; they arm on green). Open: migrated.rs'
  two ignored cases need a `ui-trace,test-hooks` build and run in no CI
  job; the close record says whether they are owed.
- #892 (2 work, 0 fix) at 35a6ee51, 2026-12-11, fabric-coordinator's login on fabric-h2 (REQUEST 01a26780-2e30, REPLY 01a26781-4ed2 with AUTHORIZES; queued as its own job, answered in place from the j953 session): three remits and taxonomy.json name AGENTS.md, the p2p remit's protocol versions; review clean; six checks pending at the read.

- 2026-12-12 gzapp.decks#48 (1 work, 2 fix) at b5c4071bf, asked by brand-comms-01 (REQUEST 01a269cd), given REPLY 01a269d2-0851; boundary scripts/doc.py; three reviews read, no open finding; repository has no CI, the no-CI word left to the owner.

*References: arming-words-2026-10-27-ii-p9*

*Observed 2026-12-12 (architect-cto)*
