---
role: "rust-ui-dev"
class: threads
topic: "j174-notice-plan"
description: "DONE — #807 MERGED 8b5c78775 (15w/14f, owner word); j174 j178 j179 done; P3s F7-F9 + closed-front risk are j180"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a96be33306f21b81
---

## DONE — #807 MERGED 8b5c78775 (15w/14f, owner word); j174 j178 j179 done; P3s F7-F9 + closed-front risk are j180

2026-12-01, branch develop-qzapp/rust-ui-dev-02/feat/j136-migration-notice-acceptance-9-a-hook
(base 96404577e: j136 hook 7a40b6697..be603687c + j178 test 96404577e).

- Step A (code-high agent, worktree): labels (§7 words are language-culture-en's final, j386,
  merge 78de150ff -> Supplier-Review trailer), ui-model counts + lines + ack intent held for the
  session across front switches, app-core Start carries discarded_at_v14, Command to forget,
  facade calls forget_discarded_at_v14; tests over a real v13->v14 store + refuse_writes hook.
- Step B (after A): ui-slint banner in the once-notice slot (after session notice and offline
  line), Details -> dialog, Escape/Back keep, OK acks; design §6 focus table; views tests;
  desktop-e2e acceptance 6/7/9 via SIGUSR1 hook.
- Then: one PR; send its number to ux-designer-01 for j136 and j178; REPLY to architect-cto
  01a230be naming branch; §13 + STATE.md tests named; Android store_hook survives a failed start
  (carry to review). Device runs unproved unless architect-cto orders a phone.

Related: [[j136-write-refusal-hook-plan]].

2026-12-01 later: step A ON BRANCH 9b000b514 6e14bb3d9 0d5bd670c + my doc fix 0ed4ea2a7 (pushed).
API: UiModel::migrated_banner/migrated_lines, Intent::AcknowledgeMigrated, Command::ForgetMigrated,
session state in model_side RootFacts. Carried risk: a ModelSide made again (Android Activity
recreate) after a REFUSED delete forgets the ack -> banner back in that process. Step B dispatched.

2026-12-01 evening: step B merged on branch (1d36977c6 ui-slint, ed1a50de3 e2e, #[ignore]d hooked
build like opening.rs); main folded 7874994ee; PR #807 OPEN (12 work commits), not armed.
Sent: REPLY 01a23277 to architect-cto (branch), REPLY 01a232f4 to ux-designer-01 (#807 for
j136/j178/j174 + Q: wide-window slot = right pane like discard notice?). Next: workspace suite
(bg), fabric-review brief -> code-review, post-review, arm; deliver j178 in fabric-jobs.
2026-12-01 night: suite passed on 7874994ee; clippy red on human_chat.rs large_stack_arrays (my UiModel
growth) -> boxed model 6d341c81f; folded ux for/ j224-notice-slot (56869e3dd, 94b58c405) at 24625c01f,
pushed. Blind review dispatched on 441f9e939..24625c01f (yaml in scratchpad review-807.yaml).
j178/j179 still queued: deliver them (commit + pr:807) after j174 is delivered (one active job).
Round 1 review POSTED on 24625c01f (review 6139033548): F1 P2 android re-made ModelSide re-shows acked
notice (ack per FacadeSide only; fix: roster/hub-wide ack), F2 P3 android store_hook after refused
start, F3 P3 desktop test-hooks never built in CI (idea: self dev-dep with test-hooks like store),
F4 P3 no test OK under action-less notice, F5 P3 failed v14 read not logged, F6 P3 release.rs:678
stale comment. Judgement dispatched; fix after verdicts; main moved 66 commits: fold before re-review.
All F1-F6 + relist race judged REAL. Folded main at 953238970 (conflict: Start identity binding).
Fixer agent dispatched on 953238970 (Kind: fix commits). After: suite, re-review (mode re-review,
card_base 441f9e939, from review-807.yaml via fabric-review next), post, arm (13 work).
Fixes ON BRANCH 3cce44128..096829775 (14 review-fix, Answers: #807 review round 1 Fn), pushed. F3 final
= cfg(any(test, feature)) + store test-hooks dev-dep (binary checked hook-free); 13a4d04ba's self
dev-dep reverted. Suite2 running; then FULL mode: review over merge-base..096829775 (fold in range).
OWNER 2026-12-01: "arm 807 when green". Round-2 FULL review dispatched on c3aa9508e..096829775
(review-807-r2.yaml); suite2 running. Arm with fabric-pr arm 807 --basis once suite green + review
posted with no P1/P2 open (15 work, 14 fix).
2026-12-01 late: round-2 review POSTED 6141179915 on 096829775: no P1/P2, F1-F6 fixed; F7-F9 P3 deferred
to j180 (+ closed front identity risk). #807 ARMED (15w/14f, owner's word "arm 807 when green"),
queued at 1; wait-merged running. After merge: deliver j174, j178, j179 against #807; tell
architect-cto (01a230be thread) the merge sha + STATE.md sentence; tell ux-designer-01.

*References: j136-write-refusal-hook-plan*

*Observed 2026-12-01 (rust-ui-dev)*
