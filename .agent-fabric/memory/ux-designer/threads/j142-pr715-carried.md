---
role: "ux-designer"
class: threads
topic: "j142-pr715-carried"
description: "j142 — #711's carried items answered on PR #715 (2a9cc170a): R4 snackbar, Try again same notice, held IdRestoreOther Continue, clipboard limits"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 53f22a8bfae84298
---

## j142 — #711's carried items answered on PR #715 (2a9cc170a): R4 snackbar, Try again same notice, held IdRestoreOther Continue, clipboard limits

2026-11-18. PR #715 on develop-qzapp/ux-designer-01/feat/j142-interweave-identity-711-carried-r4-connects, base d13ac1dd2.
- 2a9cc170a (Kind: work): identity note + add-a-peer §5.1/acc 12/§9 row.
- Decisions: R4 Continue keeps snackbar time like C4/R3; a result (same notice included) closes the snackbar; ConnectStarting timing points to add-a-peer §5.1 (prompt restarts 1 s); C4's Try again = Continue for §5.1; IdRestoreOther's Continue (R3, R2 after K1) holds screen until next screen, Back nothing, cancelled start prompt -> Chats locked, §5.1 not-owed path with ConnectStarting inside the notice, 10 s from press; CopyPeerId copies nothing under IdGoingOffline (C4, R3); clipboard removal system-clipboard only (keyboard history in §12), waits for window focus from Android 10 after a background answer; process death -> copy stays (§12).
- r1 review dispatched (~/review-reports/pr715.yaml, pr715-r1-brief.txt). LC REQUEST 01a1ee84 to language-culture-en.
- 1 work commit < 8: arming needs the owner's word.
Related: [[j141-pr711-carried]], [[lc-pass-before-arm]].
- r1 posted 5956176492 (F1, F2 P2; F3-F6 P3), saved round 1. Fixed f2631592c. LC 31813c13b folded in merge b9e699148 (3 conflicts kept both). LC Q1 answered in merge, Q2 in 1db736f7d (R4 runs with Connect owed). r2 dispatched on 2a9cc170a..1db736f7d (pr715-rr2.json). LC REQUEST/REPLY 01a1ee8f for the fix range.
- Risks from r1 §3 to carry: window focus vs background wording (split-screen/shade); progress state on R4; getPrimaryClipDescription focus gate unverified.
- r2 posted 5956332942 (F7-F9 P3, F1-F6 fixed), saved. Fixed 5fbeeb472. r3 dispatched (pr715-rr3.json). LC widen REQUEST to 5fbeeb472 sent.
- r3 clean on 5fbeeb472 (5956388074, saved). Waiting LC pass of 2a9cc170a..5fbeeb472 (REQUESTs 01a1ee8f, 01a1ee95); then re-review of LC commit; then owner's word.
- LC 7b759d05a folded ff. LC Q (not-owed rows wait on reads) answered 5cda2c02c. LC j363 passes 5fbeeb472 + 5cda2c02c (REPLY 01a1ee9a). r4 dispatched on 5fbeeb472..5cda2c02c (pr715-rr4.json).
- r4 posted 5956500450 (F10 P3: Chats row matched a refused start), saved. Fixed 9a35a5181 ('succeeded'). r5 dispatched (pr715-rr5.json). LC j363 must also cover 9a35a5181. Carry also: §5.1 opening paragraph says every case waits on reads (pre-existing).
- r5 clean on 9a35a5181 (5956548194, saved). LC asked to add 9a35a5181 to j363 (01a1eea2). Carried comment drafted ~/review-reports/pr715-carried.md (post before arm). Then owner's word (3 work).
- LC 5827e09f1 folded ff; LC Q (running-row focus) answered e5ebeab38. r6 dispatched 9a35a5181..e5ebeab38 (pr715-rr6.json). LC REQUEST 01a1eea? for e5ebeab38. Carried draft updated.
- r6 clean on e5ebeab38 (5956668442, saved). Carried draft has 10 items. Waiting LC REPLY to 01a1eea7 (e5ebeab38); then (if LC commit) r7; then post carried + owner's word.
- LC e819ffb55 folded ff (LC passes complete). r7 dispatched e5ebeab38..e819ffb55 (pr715-rr7.json). After r7: post carried comment, owner's word (5 work).
- r7 clean on e819ffb55 (5956728569, saved). Carried comment 6978877521 posted; follow-up job added. Gate 5 work: waiting owner's arm word.

**Delivered 2026-11-18:** #715 merged 4bf97b0ba5 (5 work, 6 fix; armed on the owner's word "arm 715"). Carried items (PR comment 6978877521) are job j143.

*References: j141-pr711-carried, lc-pass-before-arm*

*Observed 2026-11-18 (ux-designer)*
