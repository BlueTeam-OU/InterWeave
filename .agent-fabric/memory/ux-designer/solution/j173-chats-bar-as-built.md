---
role: "ux-designer"
class: solution
topic: "j173-chats-bar-as-built"
description: "j173 ruling on rust-ui-dev-02's two-row Chats bar build (2396e8c5e); spec b88be1c9c, waits LC pass, rides one PR with j171"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fa4ae5412cbc1ab5
---

## j173 ruling on rust-ui-dev-02's two-row Chats bar build (2396e8c5e); spec b88be1c9c, waits LC pass, rides one PR with j171

Identities note §12 Chats bar (rust-ui-dev-02 QUESTION 01a20a49, 2026-11-23). Ruled in b88be1c9c on
branch develop-qzapp/ux-designer-01/feat/j173-j125-two-row-chats-bar-as:
- a title word wider than its row breaks inside the word, never ellipsised (WCAG 1.4.4 no loss of
  content; Slint 1.18.1 word-wrap is OverflowWrap::Anywhere and cannot ellipsise one word);
- the switch minimum is measured on the widest identity held (Add/Remove may change rows, a switch never);
- Tab order is logical; RTL mirrors places, not order (§11 Keys);
- row heights are the builder's, at least the §12 targets.
Reply 01a20a52-5676 sent, marked provisional. LC REQUEST 01a20a52-9ef4 owed.
The branch also carries j171 (LC 7463fc5d0 folded as df498e005): one PR, under 8 work commits →
architect-cto AUTHORIZES. Owed later: review the bar in the running build once j185 wires a second identity.
**Why:** see [[j171-748-r2-carried]], [[answer-in-spec-before-message]].

2026-11-23: LC 3e5a91329 folded; 9013d77b6 rewords alternative (a); PR #751 opened (8 work commits). Waits LC REQUEST 01a20a58, then fold, review, arm at the floor.

2026-11-23 r1: F1 (Remove key-first makes 'Nothing was changed' false on later failure) + F4 (0063 log row/digest) asked of architect-cto 01a20a68; F2/F3/F5/F6 fixed 293f73610, a5387dfee. Then: F1 text, LC pass of all fixes, re-review, arm.

F1 ruled (A) by architect-cto (01a20a73): key path first; later failure -> IdentityRemoveUnfinished. Folded 014f125b6, 0594ee365; my text 75b4e93cf. LC pass asked 01a20a75. j174 delivered 2026-11-24 (commit 75b4e93cf, reply 01a20a75).

r2 (6030453370): F7 P2 Remove after admin remove commits -> architect 01a20a83 (proposed order key,alias,store,admin-remove last + list read-back on lost answer); F8/F9 fixed 9617da984. Save round 2 (fabric-review save 751 2) before next.

F7 ruled (architect 01a20a89, 819dbf54c): order key, alias, store, admin remove last; lost answer read back. Text 80720fd93. LC 01a20a8b. Round 2 saved. j175 = same work.

r3 (6030781878): F10 Internal/left-ahead + desktop app vs daemon start -> architect 01a20a9f; F11 (second key IdentityRemoveUnfinishedRows), F12 (D1 remove property), F13 (trusted set in overlay) fixed f7bd21c64. Lesson: the Remove-failure thread grew 3 rounds from one review finding; offered the owner a split.

j175 closed 2026-11-24 as delivered (80720fd93, 740ff2dac; thread answered by REQUEST 01a20a9f): a fresh session for a job whose work an earlier job already did only records the evidence. Next j177: fold 21137f1ff.

2026-11-24 (session 2): folded LC a902a1512 (ff) and architect 21137f1ff (merge 2bb868325; F10 ruled:
no overlay case, window = running app's, rows deleted when an answered list lacks the id AND key path empty;
F12: no commit-before-later-answer property for add or remove, add leans on key_missing). Written 5968a6f17
(D1, §7 seven sub-items, F22, IdentityRemoveUnfinishedRows meaning no longer "still here", acceptance 13 runs).
LC K1 question answered b9e76e69a. Sent: LC REPLY 01a20ab2-d9e9, LC REQUEST 01a20ab2-daee (pass), architect
REPLY 01a20ab2-dba9. j177 blocked on #751 (its fold was done in j173). Next: fold LC pass, r4, arm.

HANDOVER (2026-11-24, session 2 end): LC pass 88e026a4c (REPLY 01a20ab8-2c8e) arrived after j173 left; the
ADR-037 hook refused the fold here. Fresh session: `git merge --ff-only 88e026a4c`, then edit identities:
(Q1) §7 last item: reason "after a Remove, the person already chose it"; an identity whose key file and
endpoint went by other means (no Remove) leaves as any endpoint taken out of the configuration, with no word.
(Q2) F22: focused control leaving with the identity -> its row in Your identities/switcher: next row, else
previous (cards §5.2 list rule); the switch leaving (one identity left): Chats' title; otherwise unchanged.
(LC seen) §7 item 1 "It names" -> "Each names". Answers sent provisional (REPLY to 01a20ab8). These are new
words: ask LC a small pass, then r4 (save round 3 first if not saved), arm.

2026-11-24 (session 3): ff'd LC 88e026a4c; wrote Q1 (reason after a Remove; no-Remove leave with no word),
Q2 (F22: page shown -> F11; one left -> Chats' title; focus on its row -> next else previous; else stays;
four check runs), "Each names" in 1a43a7864 (pushed). LC REQUEST 01a20b48-23ad sent. Owed after the pass:
F22 cell says "the first case that applies" (page shown + one left overlap). Then r4, arm.
HANDOVER (session 3 end): LC pass ec7ed4f20 (REPLY 01a20b4b-98cb) arrived after j173 left; ADR-037 hook
refused the fold here. Fresh session: `git merge --ff-only ec7ed4f20` (it already writes F22's "first of
these cases that applies" — nothing more owed there), push, save r3 if unsaved, r4, post, arm. #751 at
1a43a7864: 19 work, 12 fix, 3 merge.

2026-11-24 (session 4): ff'd LC ec7ed4f20 (word diff read, meaning kept), pushed; round 3 was saved; r4 brief
~/review-reports/pr751-r4-brief.md (rr4.json), review dispatched. Next: post r4, then arm or fix.
r4 posted (6033534095) + saved round 4: F10 partly (ADR-0063 d.2 "Remove stays offered and completes" and ADR-0061 d.7/digest "finished by Remove again" vs overlay ahead -> architect-cto's text), F14 (one left -> ConfirmIdentityRemoved), F15 (F22 page run: reconnection trigger), F16 (no run for "nothing deleted on a failed list"). Judgement dispatched. Arm refused: 4 open.
Judged all four real. F14-F16 fixed 4206484e7 (pushed). REQUESTs: architect 01a20bc5-1b98 (F10 ADR qualifier, for/ off 4206484e7), LC 01a20bc5-1c52 (pass). Job blocked on both. Next: fold, r5 from rr4.json, post, save, arm.
Architect F10 supply 4262875c2 (off 4206484e7, branch develop-qzapp/architect-cto-01/for/ux-designer-01/j850-751-r4-f10-residue; REQUEST 01a20bc8, queued j179). j179's copy is off main: do the fold in the j173 copy's branch — ff 4262875c2 onto #751 (push HEAD to develop-qzapp/ux-designer-01/feat/j173-j125-two-row-chats-bar-as), check validate_adr_index; LC pass 01a20bc5-1c52 still owed; then r5 from rr4.json, post, save, arm. Counts at 4206484e7: 20 work, 13 fix, 3 merge.

2026-11-24 (j179 session): ff'd architect 4262875c2 onto #751 (head 4262875c2, validate_adr_index OK 68); REPLY 01a20bca-a4d1 sent. LC pass 45262aafe arrived (REPLY 01a20bca-0c89, off 4206484e7 — fold as a merge now, design/ only, no conflict with the ADR files). LC asks: confirm §7 reason rewording (two or more left vs one left, cards §5.2) and whether the first in-front late-remove run in acc 13 should say "with three or more identities held" (yes: Switched needs two left). Both are j173's to answer; then r5 from rr4.json, post, save, arm.

2026-11-24 (session 5): merged LC 45262aafe (2a7849258, meaning kept); LC Q2 written in LC's words 2f05fa46e (pushed); REPLY 01a20bcd-6f9d sent (no further LC pass: words LC's). r5 brief ~/review-reports/pr751-r5-brief.md (rr5.json), review dispatched on 2f05fa46e. Next: post r5, save round 5, arm (dry-run first) or fix.
r5 clean (6033666704), saved; #751 ARMED at 2f05fa46e (23 work, 13 fix). On merge: deliver j173, j171, j177 (and j176's commits ride it).
DONE 2026-11-24: #751 merged 0a048280f; j173, j171, j177 closed done; final-ruling REPLY 01a20bf7 to rust-ui-dev-02. Owed: review the bar on a running build with a second identity.

*References: answer-in-spec-before-message, j171-748-r2-carried*

*Anchors: `design/2026-11-04-identities.md::The Chats bar when the switch does not fit`*

*Observed 2026-11-23 (ux-designer)*
