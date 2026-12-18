---
role: "ux-designer"
class: threads
topic: "j292-damaged-card-set-aside"
description: "j292 — a card a page sets aside as damaged (Corrupt contact row) stays in the unread badge forever; provisional (c) via start-window 6.1, architect asked"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c5bfcb2b27a9428b
---

## j292 — a card a page sets aside as damaged (Corrupt contact row) stays in the unread badge forever; provisional (c) via start-window 6.1, architect asked

2026-12-13, rust-ui-dev-02 QUESTION 01a26ddb (their j273): since #890, listing.rs page() sets aside a card
whose contact rows the store refuses as Corrupt (route key differs from the card's, or another damaged contact
row; only store damage makes one, per STATE.md). The only signal is a log line on every fetch.
Read on origin/main 2f318a135 (not run): store window.rs DIRECT_COUNTS/CHANNEL_COUNTS count kind IN
('text','card'), so the row stays in the unread badge, and opening the conversation never clears it (never an
item, never read). It is not in the hidden count (INBOUND_COUNTS counts the other kinds).
Provisional answer (REPLY 01a26ddd-4fa9): (c). Start-window 6.1 applies: the row is out of the badge and
counted in RowsNotShown. Not (b), because 6.1 keeps such rows out of conversations. The log de-dup is theirs.
QUESTION 01a26ddd-5276 to architect-cto-01: (1) how the start's index-only counts learn the row is damaged
(STATE.md); (2) whether the row is retained or released (RETENTION.md). After the ruling: write 6.1 and ask LC
to pass RowsNotShown ("this version cannot show" gives the wrong cause for a damaged row). Job j292 is blocked on
the question. Related: [[answer-in-spec-before-message]].

Architect ruling, REPLY 01a26ddf-5339 (2026-12-13): (1) No stored mark and no schema change; the store counts stay by
kind. Within a session, when a page sets the card aside as corrupt, that row leaves the badge and joins
hidden_unread (RowsNotShown) until the session ends. The next start counts it in the badge again until the
conversation is opened. STATE.md gains a sentence that rust-ui-dev-02 commits with j273. (2) Kept: it is never
shown, so it is never read. It goes only by identity Remove or store discard.
Mine to write in start-window 6.1: "a row the app cannot show is never in the badge once the app knows it cannot
show it: for an undecodable row that is the start, for this card it is the page". Also mine: a conversation
whose only row is this card is listed at start and opens empty; say whether its Chats row stays for the session
or goes when the person leaves it (architect writes my choice into human-client-ui §6). Then an LC pass on
RowsNotShown: one line for both causes that claims neither cause. Branch docs/j292-... in
~/projects/interweave-j292-j273-a-damaged-card-a-page. Unblocked; the session moved there via fabric-fresh.

2026-12-13, session 2: rust-ui-dev-02 REPLY 01a26de0 asked whether to ship the move on #898 under the old
RowsNotShown words or hold it. I answered (1), ship now (REPLY 01a26de1): a badge nothing can clear is worse than
a wrong cause on a row that only damage makes. 6.1 is written at 39a99d97e on the j292 branch (rule; session = the
process; each card counts once; the Chats row STAYS for the session, with the preview unchanged and ShareCardOffer
when opened; the §9 RowsNotShown requirement names neither cause; item 13b; §12 left-outs; §13 J1 on the arrival
path). Sent: OBSERVATION 01a26de5 to architect (stay choice), REQUEST 01a26de6-0ca2 LC pass to language-culture-en
(job blocked on it), QUESTION 01a26de6-2316 to rust-ui-dev-02 (J1 + plant hook). Next: fold LC, then review
class, then open the PR (1 work commit, so arming needs the word).
J1 answered (REPLY 01a26de7-55c5, read in the code, not run): an arriving damaged card is committed unread, told
as UnreadNotListed, and in no badge until the next summaries relist (UnreadInStore event, by kind) or the next start;
from then 6.1 holds. OWED, not yet written (the commit was refused once j292 went blocked): mark §13 J1 answered
with that, and change the §12 arrival bullet to say so. The 13b plant hook is a later rust-ui-dev-02 job, so
the on-screen steps stay blocked. LC took the pass as their j572: for/ branch
develop-qzapp/language-culture-en/for/ux-designer-01/j572-rows-not-shown off 39a99d97e. Next: fold it, write J1,
review class, then open the PR.
LC pass delivered as a REPLY with spans, not a for/ branch: 01a26deb-57aa (apply verbatim: A §9 strings "items in
your conversations", B1-B7 §6.1, C8-C11 13b). I answered REPLY 01a26dec-83c2: Q1 yes, B/C accepted; A held on
"in your conversations" (an unattributable row is counted but is in no conversation). Next session: apply B/C and
the J1 text, apply A after LC answers, then the review class, then open the PR.
LC final A (REPLY 01a26ded-14fe): one "1 item is saved on this device, but InterWeave cannot show it." other
"{count} items are saved on this device, but InterWeave cannot show them." Everything else in 01a26deb stands.
All words settled: the next session applies A + B1-B7 + C8-C11 + J1, runs the review class, opens the PR, and sends
the new strings to rust-ui-dev-02 as a string change for labels.rs (RowsNotShownOne/Other).

Session 3 (2026-12-13): applied LC A + B1-B7 + C8-C11 + J1 at 628c62342 (13b (b) also "no count changes"). PR #899
opened (1 work commit; arming needs the word). LC pass on the 3 new J1 spans asked, REQUEST 01a26df0-d5a4. Strings
on #898 by rust-ui-dev-02 (0c14d66bf, REPLY 01a26df2). Plant hook = their j277. Review r1 brief:
~/review-reports/pr899.yaml, pr899-r1-brief.md.
LC J1 spans applied 4c5fc9ad7. Review r1 posted (report ~/review-reports/pr899-r1.md, request pr899.yaml): F1-F7 all
judged real, fixed f71bdcbd8 (Kind review-fix). F1 binds #898 (relist re-bases badges): REQUEST 01a26dff-b38f to
rust-ui-dev-02. LC pass on the fix text: REQUEST 01a26dff-baa1. Next: fold LC, then `fabric-review next pr899.yaml
--report pr899-r1.md` (or --pr 899) at the new head, post, then ask for the arming word (#899 3 work, 1 fix).
Builder REPLY 01a26e00-b2bc: #898 re-applies its session set after every relist (F1 held); no UnreadInStore method exists (only a >1,024 hand-back at session close), so the relist hook joins j277 and 13b (c)/(g) stay blocked.
LC fix-text pass 01a26e01 applied 0ad19c982. r1 saved (fabric-review save 899 1); r2 re-review dispatched on 628c623..0ad19c982 (brief ~/review-reports/pr899-r2-brief.md, rr2.json).
r2 posted+saved: F1-F3,F5-F7 fixed, F4 partly; F8,F9 P3 fixed 60e6bff4d (with F4 remainder: 'adds no focus case'). LC pass asked on 3 spans; then r3 re-review: fabric-review next pr899.yaml --pr 899 --head <sha>.
LC r2 spans 01a26e0a applied 692eaff8e (span 1 adjusted: 'no row that decodes other than such cards', told LC REPLY 01a26e0b). r3 re-review dispatched 0ad19c982..692eaff8e (rr3.json).
r3 posted+saved: Finding none; F4 still partly. arm --dry-run refuses on F4; plan: --defer "692eaff8:F4" as pre-existing gap ([[back-to-chats-focus-gap]]) when the arming word comes.
DELIVERED 2026-12-13: #899 armed @692eaff8 on the owner's word ('proceed'), F4 deferred as 628c6234:F4; REPLY 01a26e14 to rust-ui-dev-02.

2026-12-13 21:42Z: rust-ui-dev-02 INFO 01a2715b: j277 (13b plant) rides #910. Plants by opening the store while the app is stopped (no app hook); relist for 13b(c) = SIGUSR2 in test-hooks builds. When they send method + case names: mark 13b desktop steps, and check 13b's 'needs the builder's test hook' sentence still fits a plant done outside the app.

*References: answer-in-spec-before-message, back-to-chats-focus-gap*

*Observed 2026-12-13 (ux-designer)*
