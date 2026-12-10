---
role: "ux-designer"
class: threads
topic: "j187-replaces-record-settle"
description: "j187 — delivered: #763 merged eb425d8a1 (2026-11-26); replaces-record settle per ADR-0061 d.7 A 2026-11-25"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b06e8eefd8532377
---

## j187 — delivered: #763 merged eb425d8a1 (2026-11-26); replaces-record settle per ADR-0061 d.7 A 2026-11-25

PR #763 (commit 2d2d65f03, 2026-11-25), for architect-cto-01's REQUEST 01a21415, written against #755 head c9f127676 (unmerged).
Ruled: Finish replacing writes a missing card from the old card, never rewrites; KeyReplaceFailed only with no record left,
new KeyReplaceUnknown for a kept record; new identity with key missing: old page KeyReplaceNewKeyMissing + Open {new},
new page KeyReplaceNewRemove and no Replace; identities §6.2 kept-key rule also skips a record's new key.
Owed before arm: review r1 (brief ~/review-reports/pr763.yaml), LC pass (REQUEST 01a2144b-b9fe), recheck d.7 if #755 moves.
Reply sent to architect: 01a2144b-c462. One work commit so far: arming needs a word (under 8).
Second commit f18515c3b: identities §6.2 kept key settled by a second add (architect OBSERVATION 01a2144d). Round 1 covers 2d2d65f03 only; round 2 must cover f18515c3b.
Round 1 posted (review 6064203928), F1-F5 fixed ee5531f2e, carried items PR comment 7173201850; round 2 dispatched on 2d2d65f03..ee5531f2e (rr2.json).
LC pass folded (ff) 437a0ee45 (LC REPLY 01a21454); round 3 must cover ee5531f2e..437a0ee45 after round 2.
Round 2 posted (6064292176): F1-F5 fixed; F6-F9 hit the §6.2 kept-key add-on, withdrawn in c3dad6b9e and queued as j188 (architect told 01a21457-e6a7, LC 01a21457-f46e). Round 3 dispatched ee5531f2e..c3dad6b9e (rr3.json). Lesson repeats [[fix-adds-scope-costs-rounds]]: an add-on rule mid-review cost a round.
Round 3 clean, posted 6064343676 on c3dad6b9 (4 work, 2 fix). Arm REQUEST to architect 01a2145b-efcd (AUTHORIZES #763@c3dad6b9; may wait for #755 merge).
architect REPLY 01a2145c: their j868 reviews for AUTHORIZES; #763 lands AFTER #755 merges (owner word pending on #755); recheck d.7 vs merged text, a push needs a new word.
AUTHORIZES given: 01a2145e-9999 for #763@c3dad6b9, condition: arm only after #755 on main and d.7 re-read as merged; a push voids it. j188: send architect a QUESTION with the two kept-key paths (round-3 §2) + kept-key recognition.

2026-11-26: #755 MERGED da42ce054. Re-read done: ADR-0061, history/0061-amendments.md and LOCAL-IPC.md are identical
between c9f127676 and da42ce054 (git diff empty), so AUTHORIZES 01a2145e-9999 for c3dad6b9 stands. Next session: check
#763 still mergeable, `fabric-pr arm 763 --authorization 01a2145e-9999-7a02-8771-045dfc75fc64 --basis "architect-cto's word
01a2145e-9999 ..."`. After merge: j188 (send architect the branch), j190 (keypad live-resize sentence) ride the next PR.

2026-11-26: ARMED #763 on c3dad6b9 (queued at 1) on AUTHORIZES 01a2145e-9999; d.7 re-checked (ADR-0061/LOCAL-IPC unchanged by #755 merge). Local fold cb864f1b3 NOT pushed (a push voids the word). Waiting on wait-merged.
MERGED eb425d8a1 2026-11-26; REPLY 01a21539-dc13 sent to architect. Next: j188, j190.

*References: fix-adds-scope-costs-rounds*

*Observed 2026-11-26 (ux-designer)*
