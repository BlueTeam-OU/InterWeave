---
role: "rust-ui-dev"
class: threads
topic: "j218-plan"
description: "j218 (+j238 F1) one branch: marked settle standing, Turn off end held for its list, focus to KeyReplacedBy, 47(f)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c2c60bd7ef15f31c
---

## j218 (+j238 F1) one branch: marked settle standing, Turn off end held for its list, focus to KeyReplacedBy, 47(f)

2026-12-07, branch develop-qzapp/rust-ui-dev-02/feat/j218-after-838-835-312db6780-items-not off origin/main 95e5961d9.
#835 (spec) MERGED 7fb4413b3; spec design/2026-10-24-identity-key.md §5.4 l.1421, §8 rows, acceptance 47.

Items (ux REPLY 01a244a7, my REPLY 01a244d7): 1 ConfirmIdentityOff without Undo when a settle starts at that Turn off's
end (47 d); 2 focus Replace/KeyReplacedByUnknown/KeyReplaceRefused -> KeyReplacedBy when a list holds new (47 g, §8);
3 47(f) new identity of a marked record with key missing offers Replace, first page KeyReplacedBy, no settle.
Batched: j238 = ux OBSERVATION 01a25000 F1: focus drops to window when settle starts after Turn off (47 d/e).

F1 CAUSE (found 2026-12-07): app-core tells ReplaceState::Running for a marked settle too; ui-model first_unfinished
counts Running -> can_turn_on false -> first identity (off, not default) overflow empty -> ui-slint own-overflow-shown
false -> button removed -> focus to window. Spec: marked settle's overflow items shown DISABLED.
Item 1 cause: EnabledEnded told at the Turn's end, settle Running only after the end's list read -> Undo shows ~0.5 s.

Plan: new standing for a marked record's settle (app-core ReplaceState + ui-model ReplaceStanding), not first_unfinished,
overflow kept disabled, Undo withdrawn at start; app-core holds a turn's EnabledEnded of a first identity in ReplacedBy
until the end's list read decides the settle (only while cleaning); conditional focus to KeyReplacedBy on list-holds.
Also offered to ux: 46(j) first-identity model runs, 45(d) + KeyReplacedByUnknown/KeyReplaceNewUnknown drawn in ui-slint.
Then desktop-e2e 47(d)(e)(f) via bare admin.endpoints.remove.

2026-12-07: REPLY 01a250f7 to ux on j238 F1 (fix on j218 branch, tests listed). Core agent (code-high, worktree) dispatched
for A-E (A marked settle standing, B hold EnabledEnded, C focus to KeyReplacedBy, D 47f, E missing tests). Next after it:
cherry-pick, then desktop-e2e 47(d)(e)(f) agent; j238 deliver with this PR.
2026-12-07: ux REQUEST 01a25142 (#859 on main 560dd3fab, spec changed 46h/47b) queued as j245: twin names (identities §6.1,
48a), KeyCannotShareOff (48b), KeyReplaceStaysOff (48c). Undertook in REPLY: on j218's branch after core, after folding
main 560dd3fab; one PR. Core agent commits so far 48e68d428 (ui-model), 0e6bc113c (app-core), ui-slint in progress.
2026-12-07: rust-ui-dev-01 QUESTION 01a25143-7e59 (Move shared half): answered mine j225 item 4, after j218 batch; owe them Move branch name at start, merge at land.
2026-12-07: core agent DONE: ff to a58871f2d (48e68d428 ui-model, 0e6bc113c app-core ReplacedBySettling + held_end,
a58871f2d ui-slint ReplacedByIfOnBlock + own-key-after no longer a Tab stop -> check e2e). Folded main -> 33b0e8f1b, pushed.
D (47f) needed no code, tests only. Dispatched in parallel: e2e agent (47 d/e/f + base suite run), j245 agent (twin
names, KeyCannotShareOff, KeyReplaceStaysOff). Then: cherry-pick both, full suite, review, PR; deliver j218 j238 j245.
2026-12-07: ux REQUEST 01a2514e = j246 (IdentityRemoveUnfinishedRows twin, spec 456ebf423 unmerged on ux j267 branch): fits j245, forwarded to j245 agent; REPLY sent. PR body cites 456ebf423 if ux PR not landed.
2026-12-07: j247 (fabric-coordinator disk REQUEST 01a25150) DONE: cargo clean j230 copy 64.1GiB, REPLY sent; close no-artifact at switch.
2026-12-07: j248 (fleetdeck memory correction 01a25177) DONE: herdr memory deck-unbound-role-new-workspace rewritten with merge_target; REPLY sent; close no-artifact at switch.
2026-12-07: e2e agent DONE 700ac2426 (replaced_lacking.rs 47 d/e/f, AddGate proxy at admin socket, base suite 75 pass so Tab change OK, full 78 pass). M3 (settle with key missing) not visible e2e, caught by app-core test. Waiting j245 agent.
2026-12-07: j245 agent DONE, cherry-picked 6ec1e7ce4 40a92af31 4ad88eb01 38e1e0540 (+j246 twin snackbar); KeyReplaced English changed per spec §10 (2026-12-07). Folded main -> c72d6ee87. Full run (fmt/clippy/tests/e2e human_app) running -> scratchpad full-c72d6ee87.log. Next: review dispatch (fabric-review brief, base 95e5961d9..head), PR; Android check not run (no Android change).
2026-12-07 21:05Z: PR #862 OPEN (unarmed) head c72d6ee87, body claims workspace tests green -> verify with v2 run (scratchpad v2-c72d6ee87.log;
first nff run had e2e outside display -> a11y.rs:95 noise; automated_client port flake 'Address already in use' once). Review r1 dispatched
(brief-862.md, review-j218.yaml, card_base 9fef8e9a6). After clean review: arm (>=8 work?) then deliver j218 j238 j245 j246; close j247 j248 no-artifact.
Owe: INFO to ux with PR+head when review clean; rust-ui-dev-01 Move branch when j225 starts.
2026-12-07 ~21:25Z: #862 r1 POSTED 6229779593 on c72d6ee87: 0 P1/P2, P3 F1-F6 (F1-F4 docs, F5 list_owed equivalent mutation, F6 ordering test accepts end-after-ReplacedBy; root = release_end advances settle before pushing end). Judge dispatched. Then fix commits 'Answers: 862 R1 F<n>', re-review rr2 (card_base 9fef8e9a6).
2026-12-07: r1 judged: F1-F6 REAL, risk1 (settle ending in first poll, e.g. admin socket gone -> end after ReplacedByUnknown -> Undo) REAL same root as F6; risk2 (refused 2nd SetEnabled while held) NOT reachable -> carry in PR body. Fix agent dispatched: commit1 ui-model F1-F3 docs, commit2 app-core F4 F5 F6 (split poll_replace: start_owed, push end, then advance).
2026-12-07: v2 run on c72d6ee87 ALL GREEN (workspace no-fail-fast excl e2e, desktop-e2e all under display, automated_client port test 3/3 alone -> earlier failure was host port contention). PR body claim holds.
2026-12-08: r1 fixes ff'd onto branch: c93ae6ea9 (ui-model F1-F3), 9a58c30c2 (app-core F4-F6 + risk1; release_end = start_owed, push end, poll_replace; new test settle_fails_in_first_poll). Kind: review-fix (repo form). Checks running (scratchpad fix1-9a58c30c2.log); then push, re-review c72d6ee87..9a58c30c2 card_base 9fef8e9a6, post, arm.
2026-12-08 ~05:25Z: pushed 9a58c30c2; rr2 POSTED clean (0 findings) 6234767045; body carries risk2 (r1) and run-occupied risk (r2) as no-trigger; ARMED #862 (8w/2f), wait-merged running. After merge: INFO ux (PR+merge), deliver j218 j238 j245 j246 pr#862, close j247 j248 no-artifact, switch.
2026-12-08: DONE. #862 MERGED e695b9100 (8w/2f). INFO 01a2544f to ux. j218 j238 j245 j246 done with #862; j247 j248 done no-artifact. Still owed: rust-ui-dev-01 the Move branch name when j225 starts, merge when it lands.

*Observed 2026-12-07 (rust-ui-dev)*
