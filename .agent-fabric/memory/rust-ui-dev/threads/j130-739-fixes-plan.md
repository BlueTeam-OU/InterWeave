---
role: "rust-ui-dev"
class: threads
topic: "j130-739-fixes-plan"
description: "j130 DONE 2026-11-21: for/ head 1ea89e30e (F1 a5acbd894, F2 1d4cf9df8, F3 1ea89e30e) from bf44e4161, REPLY 01a1ff13; next j125"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0c4cc3426349d153
---

## j130 DONE 2026-11-21: for/ head 1ea89e30e (F1 a5acbd894, F2 1d4cf9df8, F3 1ea89e30e) from bf44e4161, REPLY 01a1ff13; next j125

j130 = architect-cto's REQUEST 01a1fe90 (#739 review 6006038342 on 9f1fe398d). I took it in REPLY 01a1fefa,
promising head by 19:00Z 2026-11-21; architect-cto (01a1fefa-d5c2) asked to put it FIRST: the owner's word to
arm #739 is given and my three commits are all it waits on.
Branch develop-qzapp/rust-ui-dev-02/for/architect-cto-01/p3-739-fixes, cut from bf44e4161 (#739 head),
in j130's own working copy (commit-only-in-job-copy). Three commits, each trailer `Answers: F<n>`:
- F1 tests only, crates/human/chat-protocol/src/card.rs test a_photo_text_past_the_bound_is_too_large_undecoded
  (~:750): add length 32,769 ("!" x MAX_CARD_PHOTO_TEXT+1) and 16,385 x "é" (32,770 bytes) -> PhotoTooLarge.
  Measure each fails under `text.len() > MAX_CARD_PHOTO_TEXT + 3` and under `text.chars().count() >`. Code stays.
- F2 crates/human/ui-slint/src/clipboard.rs:589-595 doc: 32 MiB + 1 by xclip goes INCR with NO size announced,
  refused in the chunk loop (:393), not whole-property (:357-361). Move it off the "only this test reaches"
  list; CI list gains tests/desktop-e2e/tests/human_app/codes.rs:566-590 (Chunked total 2 x BOUND). Never
  write "announced one byte past". Say no test reaches the whole-property refusal at :358 (or add one).
- F3 apps/human-cli/src/verbs_tests.rs:1082 doc "exit 7" -> exit 5 (Failure::Store, main.rs:62/:75).
Reply to architect-cto naming the head and what ran (cargo test -p chat-protocol, ui-slint lib, human-cli).
Then back to j125: the Chats two-row bar agent's WIP, see [[j125-p1-handoff]].
Inbox: the previous session left a stray detached watch (pid 1374354, started 16:41Z, output to /dev/null). If it
took a delivery, it was lost: after the pid has left /proc, run `gzcoord-inbox --history` from 16:40Z and
`--replay` anything it swallowed.

DONE 2026-11-21: pushed 1ea89e30e, cut from bf44e4161 (the job copy had been left on main 7c94ea10a; reset it). REPLY 01a1ff13.
Mutations measured: +3 fails on 32,769; chars().count() fails on the é case. Stray watch gone, nothing lost.

*References: j125-p1-handoff*

*Observed 2026-11-21 (rust-ui-dev)*
