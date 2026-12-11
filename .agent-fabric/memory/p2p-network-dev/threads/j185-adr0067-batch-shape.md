---
role: "p2p-network-dev"
class: threads
topic: "j185-adr0067-batch-shape"
description: "How the Stage 22 ADR-0067 batch (j185) is assembled — one PR, who supplies what, what deleting EndpointId::parse drags with it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 66c453f8c932d690
---

## How the Stage 22 ADR-0067 batch (j185) is assembled — one PR, who supplies what, what deleting EndpointId::parse drags with it

j185 (ADR-0067 batch, plan §30) is ONE PR on
develop-qzapp/p2p-network-dev-01/feat/j185-stage-22-is-open-the-adr: G5
(endpoint trust sets, c1617ef84) was folded into G4 on architect-cto's REPLY
01a20739, armed by count, not by their word.

- Callers of `EndpointId::parse` outside transport-api are rust-ui-dev's lane:
  rust-ui-dev-01 moved chat-protocol, human-cli, human-desktop tests
  (19a1c73d0, folded 2026-11-23, their j327); rust-ui-dev-02 owes
  crates/human/store src+tests (their j132).
- Deleting parse drags: fixtures/endpoints/endpoint-id-grammar-v1.json, its
  README sentence, `endpoint_id_grammar_v1` in
  tools/checks/verify_fixture_vectors.py and its self-test, and the dead
  `NotDerivedEntry::Label` in profile-config (validate builds it from e.id).
  The plan's fixture table (BOTTOM-UP-IMPLEMENTATION-PLAN.md ~L124, L129)
  names the grammar fixture: architect-cto's to edit, tell them.
- spike-002's harness is its own workspace pinned at 94f72cc4: unaffected.
- Known red until the store/chat-protocol callers move:
  negative_conformance human-chat.envelope (53-char from_endpoint).
- A STATE.md fold conflict (2026-11-23) was two disjoint phrase edits in one
  paragraph: resolve the conflict hunk only (`git checkout --merge`), never
  take one side's whole file — that dropped two of our edits on the first try.
- 2026-11-24: opened as PR #752 at 836d7c24e (208 non-merge commits, past
  the 16 advice by architect's one-PR ask). Three-part blind review
  (A wire/ids, B overlay/trust, C clients), each with a coverage default
  for the other parts' paths. Pending: rust-ui-dev-02's j148 (unused
  transport-api dev-dep in apps/human-android) -> fold, re-review, arm.
- Leftover-label class after deleting parse: a label in a JSON envelope
  (from_endpoint "gzcoord"), a string compare (`as_str() == "human"`),
  an admin-shaped bait payload naming "human" (makes a negative test
  vacuous), and a second test-only key ([0x68;32]) disagreeing with the
  example profiles' SHA-256-seeded id. Sweep for all four shapes.
- check_unused_dependencies needs ~/.local/share/cargo-tools/bin on PATH
  (cargo-machete 0.9.2), or xtask reports it exit 2 "not installed".
- Round 1 of #752 (3 parts on 836d7c24e): 17 claims, 16 confirmed. All
  fixed by 2026-11-24 03:20 as review-fix commits, head 3c53e4968.
  architect-cto ruled: B-F1 refuses an added overlay entry with no set
  at load; C-F2 defers the v14 notice to rust-ui-dev's PR; B-F2 means
  peers.list is the admission set's.
- `cargo test --workspace` (xtask ci) stops at the first failing test
  binary: one red binary hid desktop-e2e human_cli's 5 failures. Before
  reading xtask ci as evidence, run once with --no-fail-fast.
- GitHub CI runs upgrade_matrix_previous with --ignored against
  tools/ci/previous-builds.txt; locally it is skipped, so a major break
  shows only in CI. Build it with tools/ci/build_previous_builds.sh.
- Worktree agents sometimes stamp `Kind: work` beside `Answers:`;
  restamp unpushed commits with a rebase --exec before pushing.
- Owner 2026-11-24: "arm 752 when green". The owner's word does not lift
  the review gate. Coverage is a CHAIN of full reviews over consecutive
  first-parent ranges from the merge-base (agent-fabric ADR-065 rule
  4/5; fabric-coordinator REPLY 01a20c02); partial reviews of one head
  never union. #752 cut into 16 ranges (scratchpad rev/cuts.txt), posted
  in order; round-1/2 labels on 836d7c24e closed at arm with --defer.
  Chain must be posted before the main fold moves the merge-base.
- Owner 2026-11-24, mid-chain: "if these code review find P1 or P2 fix but
  stop before re-reviewing". So: judge and fix the chain's P1/P2, then stop;
  no re-review dispatch. post-review refused link R1: GitHub lists only 250
  of #752's 291 commits (00cb5b345 cut). Raised to fabric-coordinator,
  OBSERVATION 01a20c20; the 16 reports are held unposted.
- Owner 2026-11-24 later: the re-review block is lifted; a re-review must
  stay focused on fixing the previous findings (range = the fix commits,
  previous_findings = the judged list, nothing else).
- 2026-11-24: post-review's 250 cut fixed (agent-fabric #698), but link 1
  still refused: "base 8330f652ca0d is not an ancestor of head 00cb5b345b4c".
  A branch cut from an older main has first-parent commits that do not
  contain the later merge-base, so a first-parent chain from the merge-base
  does not exist for it. Lesson: cut a long batch's chain only after folding
  main, from the commit that folded it, or keep the batch small enough for
  one reviewer. Asked fabric-coordinator (REPLY 01a20d85).
- #752 posting plan agreed with fabric-coordinator (REPLY 01a20da6):
  new link 1 = 37e348581..00cb5b345 (fork point); links 2-16 as held;
  re-review 1 REPLACED by a full review of 73f5bc1e9..c267c496c (fold
  read); re-review 2 redone to judge the new one's F<n>; then one
  finding-adjudication per head with findings, read at 504a4934f
  (needs `pr: 752`, renders only AFTER the chain is posted, reads posted
  findings). Post nothing until j272 (review_checkpoint past the 250 cut)
  is merged and distributed. CodeQL 100/116/117 dismissal: owner's script
  (classifier denied mine).

- 2026-11-24: new re-review 1 (rr1b.report, 73f5bc1e9..c267c496c) raised
  F1 (P2: M3's private read refused a 0644 config.yaml) F2 F3 (P3s);
  fixed in ce85641af (local, unpushed); re-review 2 REDONE as rr5.report
  over c267c496c..ce85641af: F1-F3 fixed, Finding: none. Replaces rr4.
  Adjudications now read at ce85641af. Known limit for the PR body: form 1
  at 0644 beside one sealed key is refused ProfileInvalid by the host's
  provision_identity (loud; form 1 is the app's owner-only text).
  CodeQL 100/116/117 dismissed by the owner; check re-runs on next push.
- 2026-11-24 posting done: chain links 1-16 + rr1b + rr5 + 15 adjudications
  posted (j272 = agent-fabric#700 live). post-review refuses a coverage
  path outside the report's own range: trim named paths to
  `git diff --name-only base..head` before posting (scratchpad
  trim_coverage.py). Gate 4c then held 59: 34 labels of the six partial
  reviews on 836d7c24e (defer as superseded) + 25 open at head (24 P3, one
  ruled P2 e876e4f7:F3). Main fold a8e738190: a line merge of Cargo.lock
  can drop a dependency one side moved and the other side's lock edit
  touched; the fold review caught it; run `cargo metadata --locked` after
  every fold. Fix 46041af91.

*Observed 2026-11-23 (p2p-network-dev)*
