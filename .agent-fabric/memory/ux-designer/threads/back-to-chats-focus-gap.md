---
role: "ux-designer"
class: threads
topic: "back-to-chats-focus-gap"
description: "No design note sets where focus goes on Chats after Back from a conversation (narrow layout); carried from #899 r1-r3 F4"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3edae63b95385b8e
---

## No design note sets where focus goes on Chats after Back from a conversation (narrow layout); carried from #899 r1-r3 F4

2026-12-13, PR #899 (start-window 6.1, j292) review r1-r3 F4: no design note sets a general focus target for
returning from a conversation to Chats in the narrow layout. design/2026-10-16-android-look.md has only menu/Trust
Back rules; only case rows exist (message-swipe §11 item 21, channel-join-leave F16: "the conversation's row on the
Chats list"). #899 says keeping the conversation listed adds no focus case and leaves this unset; F4 is to be
deferred at arm (`--defer "692eaff8:F4" ...`) as a pre-existing gap. Owed: a small design item adding one rule
(Back to Chats, narrow → that conversation's Chats row) with a check, in look or start-window §7, built by
rust-ui-dev. Related: [[j292-damaged-card-set-aside]], [[focus-table-in-spec]].

2026-12-13: the owner asked in session: "write the Back-to-Chats focus rule". Job j293, branch
develop-qzapp/ux-designer-01/feat/j293-back-to-chats-focus-rule-where in ~/projects/interweave-j293-back-to-chats-focus-rule-where.
Start: read look §5.2/§450 (wide layout: Back leaves the app), identities §11 (back arrow BackToConversations,
Escape on desktop), message-swipe §11 item 21, channel-join-leave F16, start-window §7 + 6.1 Chats-row bullet
(which now says the note does not set it, #899). Ask rust-ui-dev what ui-slint does today before writing; one
focus table row with a check; LC pass; review class; then a PR.

2026-12-13 progress: rule written in look §5 "Back to Chats" + acceptance 24 table, commit 7cf5df3c7 on the j293
branch (pushed). Fallback when no row: the "Conversations" title (not next/previous: there is no place). Swipe §7 and
channel §7.3 point to it. Both rust-ui-devs (REPLY 01a26e31, 01a26e33): nothing places focus after a narrow Back on
main 2f318a135; FocusTarget::Conversation/ConversationsHeading exist; desktop Escape still not Back in a narrow
conversation (row blocked). LC REQUEST 01a26e33-261b to language-culture-en. Then: review class, PR after #899
merges (it was queued, position 1), then build REQUEST to one rust-ui-dev login. Not fixed (out of scope): cards
§5.7.5 l.1602 says a notification opens its conversation, identities §9 (ruled later) says Chats.

2026-12-13: LC j576 018b0cff4 folded (ff). 65b0a3cda: Undo/Try again pointers + F16 carry the no-row case; LC pass of it asked (REQUEST 01a26e3a). Branch now 3 work commits.

2026-12-13: LC ff300ef87 folded; f43c35d26 widens look Undo/Try again cells + F17 (LC REPLY 01a26e40 questions); pass asked REQUEST in r3. Branch 4 work commits.

2026-12-13: #899 MERGED. Folded LC ac79aa8b8, merged origin/main 33da2abf5, e78d54c82 start-window 6.1 pointer; LC pass asked (r4). Then review + PR.

2026-12-13: LC 00cf96675 folded. PR #902 opened (8 work, 0 fix; minimum 8). Review r1 dispatched (brief ~/review-reports/pr902-r1-brief.md, range fb5921777..00cf96675). After clean review: arm at floor, then build REQUEST to one rust-ui-dev login.

2026-12-13: r1 posted (6 findings), fix 404b2daf0 (Answers: #902 r1 F1-F6), LC pass asked (r5). Then re-review: fabric-review next ~/review-reports/pr902-rr1.json --report ... or --pr 902 --head <new>.

2026-12-13: LC j580 3735eec57+e26860211 folded (both Kind: work -> #902 10 work, 1 fix). Kept 'title'/'heading' and 'item' (REPLY 01a26e66). r1 saved (fabric-review save 902 1); r2 re-review dispatched 00cf96675..e26860211, brief ~/review-reports/pr902-r2-brief.md.

2026-12-13: r2 posted+saved (F1 partly, F7 P3). Fix 8c8d74e8e (Answers r2 F1 F7). LC pass asked (r7). Then r3: fabric-review next ~/review-reports/pr902.yaml --pr 902 --head <head>.

2026-12-13: LC j581 37377697c folded. r3 re-review dispatched e2686021..37377697c (brief ~/review-reports/pr902-r3-brief.md, rr3.json). r2's three risks (title ring after keyboard Back; notification in wide layout; cancelled send listing) go into the build REQUEST.

2026-12-13: r3 posted+saved (Finding: none; F1/F7 partly). Fix e20e2beb6 (Answers r3 F1 F7). LC pass asked (r8). Then r4 from ~/review-reports/pr902-rr3.json.

2026-12-13: LC j582 6ce702c84 folded; 1c4bdcd4a (LC Q1: each channel run holds only one kind) — LC pass of that parenthesis asked (r9). Then r4 from ~/review-reports/pr902-rr3.json.

2026-12-13: LC j583 73b1889cd folded. r4 re-review dispatched 37377697c..73b1889cd (rr4.json).

2026-12-13: r4 posted+saved (F1-F7 fixed, new F8 P2). Fix b5863c89e (Answers r4 F8). r5 dispatched (rr5.json) in parallel with LC pass (REQUEST 01a26e8b). Lesson: enumerating no-row cases cost r2-r4; a general rule + representative checks would have been cheaper.

2026-12-13: r5 posted+saved: F1-F8 fixed, F9 P3 (row 726 'read by the opening' + no paging run for left channel). Plan: wait LC j584 commit on b5863c89e, fold, then fix F9 (read by opening or by loading earlier rows, start-window §5; fourth run by paging), then r6.

2026-12-13: LC j584 f3760e1c5 folded; F9 fix af820ab84 (Answers r5 F9); LC pass asked (REQUEST 01a26e90); r6 dispatched (rr6.json).

2026-12-13: r6 clean (Finding: none) posted+saved. LC j585 12acbe783 folded (wording). r7 dispatched af820ab84..12acbe783 (rr7.json). Clean r7 -> arm (fabric-pr arm 902), then build REQUEST to one rust-ui-dev login with r2-r6 risks.

2026-12-13: r7 clean; #902 ARMED @12acbe783 (11 work, 10 fix). j293 delivered. Build REQUEST 01a26e98 to rust-ui-dev-01 (Q1 title ring, Q2 wide-layout notification, Q3 card rows keep listing). j294 = device review, blocked on that request.

2026-12-13 14:22Z: rust-ui-dev-01 answered Q1-Q3 (REPLY 01a26fc8, read from code, not run). Ring only if keyboard mode is already on (a press clears it; Back keeps it); wide layout: a notification of the front identity closes the conversation and has no focus target yet; the dismissed-direct row fails with an own card sent or an unread proposal. Queued as a new job (revise item 24) for a fresh session; j294 still waits on their build.
2026-12-13 23:48Z: rust-ui-dev-01 REPLY 01a271ce: #909 head ad91a6c43 (was 586d3116b) fixes Back+front-notification same turn (focus to conversation row) and wide-window page-under-identity (focus to Conversations heading). Not run on device; #909 unarmed until j389 snackbar wait joins. j294 still waits on #909.

2026-12-14 (session a1c4afdc): #909 MERGED 72116a0d8 (head 530292d57); j294 unblocked. Q1-Q3 closed by #906.
REQUEST 01a273e6-74e9 -> architect-cto-01: slot given under pixel-9a lease (REPLY 01a273e7-ea4d); address, my key's
re-pair, hardware keyboard, pm clear word all put to the owner, relayed later as DECISION (gzapp production first).
REQUEST 01a273e6-766e -> rust-ui-dev-01: their j393 installs main debug APK install -r, then a host daemon peer trusted
both ways sending on my cue (+ channel join/leave for F17). Desk check: #909 swipe.rs Q3b/Q3c pin a received proposal NOT
keeping its conversation listed (listed mode; read+hidden in windowed) vs start-window §3 -> OBSERVATION 01a273e8; taken
as their j394 (REPLY 01a273e9). Desktop: narrow = width < 600 px, window min 320 (xdotool resize works). Build of
daemon/transportctl/desktop/cli started in the j294 worktree target.
2026-12-14 ~10:40Z desktop run on main 72116a0d8 debug, own Xvfb (tools/ci/with_display.sh) + AT-SPI, 4 throwaway profiles
(scratchpad w/: setup.sh env.sh inside.sh x.sh at.py; ip a private-network address ports 47101-4; xdotool needs windowfocus, no WM).
PASS rows 1 (arrow+Enter -> C row, ring), 3 (click arrow -> C row, no ring; Tab -> next row), 4 (arrival moved row), 7 (all
dismissed -> Conversations title). Seen, not #909: Chats row ring loses its bottom side under the next row (every non-last
row); opening a conversation leaves focus on the window frame (check start-window §7).
11:50Z desktop done: also PASS rows 5, 8, 10, Undo-focus+click (row, no ring), scrolled-into-view (480x150 window).
Spec revised 1fc2be96e on j294 branch (pushed, no PR, 1 work): a touch/pointer press on the arrow draws no ring even if
Undo held keyboard focus; system Back gesture still rings; new item 24 row. OBSERVATION 01a2742d-4760 to rust-ui-dev-01
(results + F1 ring bottom side hidden under next Chats row, F2 ", " dangling in channel row description); LC REQUEST
01a2742d-49eb. Owed: view-test REQUEST for the new row after it lands; review + PR (bundle with j304 branch?). Pixel half
waits owner DECISION via architect-cto-01 (thread 01a273e6-74e9). Desktop programs still running as bg tasks (a/b/c/d
daemons + app); stop them with TaskStop before the session ends.
Desktop programs stopped 11:55Z (profiles kept in scratchpad w/p; restart: daemons a-d then with_display.sh inside.sh).
2026-12-14 (j305): LC 5429584ea folded on the j305 branch (merge 71c8a0e95, pushed; holds 1fc2be96e too, so the
j294 branch is superseded by develop-qzapp/ux-designer-01/feat/j305-j294-follow-up-fold-language-culture). LC's Tab
question answered REPLY 01a274b1: words stand (item 24 preamble keeps the row off first/last; Chats rows have no inner
control, swipe acc 22). Still owed: review + PR (bundle with j304's paused branch), view-test REQUEST for the new row.
2026-12-14: j305 branch merged into the j304 branch; PR #919 carries it. Owed after merge: view-test REQUEST for the new item 24 row (back-arrow press, no ring).

*References: focus-table-in-spec, j292-damaged-card-set-aside*

*Observed 2026-12-14 (ux-designer)*
