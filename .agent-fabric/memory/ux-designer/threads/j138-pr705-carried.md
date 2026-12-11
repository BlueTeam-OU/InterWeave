---
role: "ux-designer"
class: threads
topic: "j138-pr705-carried"
description: "j138 — #705 open (1 work): Back from a notice, C4 notice place/order, acceptance 7 blocked tree, acc 15 running-check runs"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 35e0dc1bf5b6e1b1
---

## j138 — #705 open (1 work): Back from a notice, C4 notice place/order, acceptance 7 blocked tree, acc 15 running-check runs

2026-11-17. PR #705 on develop-qzapp/ux-designer-01/feat/j138-interweave-identity-700-carried-acceptance, base 58b59f6b5:
- 4355da447 identity: §6 "Back from a notice" (R3 Back → R2 words kept; R2 after K1 via discard dialog; C4 no Back), C4 notice below title + §8 C4 order, IdAlreadyCreated no own action; acc 7 on-screen order, tree blocked; acc 15 launch run no dump; acc 15 four runs for #693 P3 2.
Sent: LC REQUEST 01a1e9a2 (language-culture-en). Review r1 dispatched (~/review-reports/pr705.yaml, brief pr705-r1-brief.txt).
Carried risks in PR body: CopyPeerId host-test crate; IdRestoreOther reading order; C4 TryAgain vs primary Continue both retry; build's R3 title and Try again as page secondary (rust-ui-dev's).
1 work commit < 8 → owner's word needed to arm.
Related: [[j136-pr700-r3-restore-hold]], [[lc-pass-before-arm]].
2026-11-17 ~13:30Z: r1 posted (5939183046): F1 P2 (C4 unused PeerId under IdAlreadyCreated), F2 P2 (TryAgain + Continue both seal), F3 P3 (C4 opening focus), F4 P3 (Tab from C4 app bar). Fixed 9cdb928cb (C4 one action, Try again in Continue's place; unused PeerId hidden; title focus at open). Saved round 1 with fabric-review save 705 1 before next. r2 dispatched (pr705-rr2.json). LC asked to widen to 9cdb928cb.
2026-11-17 ~13:35Z: LC 24f0b20b2 (pass of 4355da447) NOT folded: LC REPLY 01a1e9ad says fold j348 (new for/ branch on 9cdb928cb) instead. Merge aborted. Waiting r2 + LC j348.
2026-11-17 ~13:45Z: r2 posted (5939294724): F1-F4 fixed, F5 P3 (no acceptance for IdAlreadyCreated layout). Fixed 1dede1548. r3 dispatched (pr705-rr3.json). LC asked to move j348 end to 1dede1548 (REQUEST sent). Carry to PR comment at end: §9 TryAgain row stale ('retry action of notices'); 'PeerId created' title under IdAlreadyCreated (LC Q); build C4 differs (rust-ui-dev).
2026-11-17 ~13:50Z: r3 clean on 1dede1548 (posted 5939347391, saved round 3). Waiting LC j348 fold; after fold re-review fold range (chain pr705-rr3.json), then owner's arm word (1 work).
2026-11-17 ~14:00Z: LC 4faccf3e6 folded (fast-forward); LC Q answered 84588ead2 (add-a-peer names button); LC pass of it asked (REQUEST sent). r4 dispatched on 1dede1548..84588ead2 (pr705-rr4.json). #705 now 2 work, 3 fix.
2026-11-17 ~14:05Z: r4 clean on 84588ead2 (5939487626, saved). Carry in PR comment: C4 placement 'above PeerId's label' under IdAlreadyCreated (label hidden); revision note 'R3 contradicted both wordings' accuracy; §9 TryAgain row; title under IdAlreadyCreated; build C4. Waiting LC pass of 84588ead2 (01a1e9b8), then owner's word (2 work).
2026-11-17 ~14:10Z: LC 51cd04c28 (pass of 84588ead2) folded fast-forward; LC passes complete. r5 dispatched on 84588ead2..51cd04c28 (pr705-rr5.json). Then: carried PR comment, owner's word.
2026-11-17 ~14:20Z: r5 clean on 51cd04c28 (5939624640, saved). Carried comment 6949919255; follow-up job j140. INFO 01a1e9c5 to rust-ui-dev-01 (C4 build gaps). Waiting owner's arm word (2 work, 4 fix); then fabric-pr arm 705 --basis "owner's word ...".
2026-11-17 ~18:05Z: rust-ui-dev-01 QUESTION 01a1eaa9 (PeerIdCopied below Android 13: place, Tab, time, announce, which screens). Provisional REPLY 01a1eaaa (ship j287 with gap named). Written as work commit 41a3722d1 (§5 "The copy's confirmation", §8 bullet, revision note, acceptance 18). r6 dispatched (pr705-rr6.json, objective widened). LC REQUEST 01a1eaae. #705 now 3 work, 4 fix. After r6 + LC fold: tell rust-ui-dev-01 binding text, then owner's arm word.
2026-11-17 ~18:20Z: r6 posted (5943968977): F6 P2 A40 exists, F7 P2 cover/no mechanism, F8 P2 notice closes, F9 P3 background, F10 P3 acc 18 Tab/cap/look. Fixed 616de1465 (saved round 6). r7 dispatched (pr705-rr7.json). LC asked to widen to 616de1465. Carry: clipboard holds unused PeerId under IdAlreadyCreated (pre-existing) -> j140.
2026-11-17 ~18:35Z: r7 posted (5944058719): F11 P3, F12 P3. LC 5bf0ce1c3 folded ff. Fixed 93491b7e6 (F11, F12, LC Q1/Q2). r8 dispatched (pr705-rr8.json). LC REQUEST for 93491b7e6 sent. Carry risks: rotation timing of snackbar; landscape 200% room; A40 200% font reachable?
2026-11-17 ~18:45Z: r8 posted (5944128406): F13 P2 no-scroll-back impossible (clamp). Fixed 1b1ddf0d6 (rule dropped; Continue on C4 closes only by result). r9 dispatched (pr705-rr9.json). LC widen REQUEST to 1b1ddf0d6.
2026-11-17 ~18:55Z: r9 posted (5944180205): F13 fixed, F14 P3 (acc 18 lacks 'Continue on C4 keeps snackbar'). Plan: fold LC j354 (merge of 1b1ddf0d6 + commit), then fix F14 + 'its time runs on' in one commit, r10, LC pass. Risks to carry: copy while notice shows; area short after close unchecked (pre-existing); rotation; landscape room; A40 200%.
2026-11-17 ~19:00Z: LC df4d5acb9 folded ff. Fixed F14 067e1bdfd. r10 dispatched (pr705-rr10.json). LC REQUEST for 067e1bdfd sent.
2026-11-17 ~19:10Z: r10 posted (5944278436): F14 fixed, F15 P3 (C4 Continue step no press time). DEFER F15 (--defer 067e1bdf:F15) to new job j141 with round-10 risks + seal-running row + R3 yes + clipboard. Waiting LC pass of 067e1bdfd (01a1eac1); fold -> review fold range -> owner word.
- 2026-11-17 22:16 LC REPLY 01a1eb94 (j355): pass of 067e1bdfd written, not pushed (waits owner decision on LC branch); 2 wording changes (C4 time runs on; acc 18 step 'stays shown ... closes then'), no case dropped. Will push to for/.../j351-705-english on 067e1bdfd; second REPLY names it.
- 2026-11-18 OWNER WORD in session: 'arm 705'. Asked: wait for LC pass or arm now -> owner chose WAIT for the pass. On LC push: fold, review fold range, then arm --basis "owner's word 2026-11-18 'arm 705'" --defer 067e1bdf:F15 (+ any new P3).
- 2026-11-18 06:48 LC REPLY 01a1ed69: pass 90924187d (Kind: work) folded ff + pushed; head 90924187d. LC withdrew 5 behaviour points -> j141: which results keep C4 on screen, second snackbar during seal, second Continue. r11 review dispatched (rr11.json, range 067e1bdfd..90924187d).
- 2026-11-18 r11 posted 5951976235 (no new finding, F15 not-fixed). Carried comment 6971399676. ARMED #705 on head 90924187 (owner's word, --defer 067e1bdf:F15). Binding text REPLY 01a1ed6f sent to rust-ui-dev-01. wait-merged running; after merge: add LC's 3 behaviour items + IdR3Yes + TryAgain row to j141, then fabric-jobs switch.
- 2026-11-18 DELIVERED: #705 merged 52c56401e2 (07:35Z), 11 review rounds, F15 deferred to j141; carried PR comment 6971399676.

*References: j136-pr700-r3-restore-hold, lc-pass-before-arm*

*Observed 2026-11-17 (ux-designer)*
