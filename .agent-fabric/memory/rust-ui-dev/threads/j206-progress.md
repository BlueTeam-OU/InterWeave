---
role: "rust-ui-dev"
class: threads
topic: "j206-progress"
description: "DONE: #894 MERGED 2f318a135 (8w/9f) — hostile clipboard 4 MiB chunks; j207 j263 j268 closed with it; j272 next"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c9be394c72ec7cd8
---

## DONE: #894 MERGED 2f318a135 (8w/9f) — hostile clipboard 4 MiB chunks; j207 j263 j268 closed with it; j272 next

j206 (2026-12-12): `codes::a_hostile_clipboard_owner_is_given_up_at_the_deadline` count raced the
CLIENT's paste deadline `clipboard::WAIT` (5 s, crates/human/ui-slint/src/clipboard.rs), not a
test clock: 128 KiB owner chunks = 256 INCR round trips to the 32 MiB bound. Fix (test only):
`clipboard::CHUNK` 4 MiB (x11rb enables BIG-REQUESTS on demand; `Owner::hold` asserts the display
takes it). Evidence: CPU burner per core, 4 MiB 3/3 green, 128 KiB control 0/2 (20185088,
23461888); client bound +8 MiB mutation fails (41943040). Commit 18140bc31, PR #894 opened unarmed.

Batch plan: j207 (a11y.rs Bus zbus connections get method_timeout under PATIENCE + a silent-peer
test) dispatched to a code-medium worktree agent from 18140bc31; fast-forward its commit onto the
branch, then more desktop-e2e jobs toward the 8-work-commit floor (j263 is desktop-e2e too), full
suite, blind review, arm. Keep j206 ACTIVE until armed (see [[deliver-after-review-not-at-open]]);
close j207 at merge.

UPDATE 2026-12-12: j207 landed on the branch as 80570ae00 (agent: CALL_TIMEOUT 10 s on both connections,
answered() panics on TimedOut so a silent adapter can't shorten a tree read into an absence pass,
silent-peer test with a mutation) + fb5d27956 (my unit tests for answered(), with a mutation). Pushed. 3 work commits.
j263 read so far: the row was drawn before Leave; leave_ended drops it in the same call as ConfirmLeft, so
a single tree read seeing it points to the model not dropping it (by_row miss -> `continue`), not a render lag.
UPDATE: j263 diagnosis dispatched to code-high worktree agent (candidates: (a) by_row miss on leave_ended `continue`
then re-listing, (b) store Leave as another identity answering Done with nothing cancelled, (c) one-read test race).
Ruled out by reading: re-listing a RELEASED row (outbound() checks released); Outbound updates never create items;
store cancels by stable row_id. Failure tree: ConfirmLeft + "zelinda (=B) has left" + waiting row NeedsAttention.
UPDATE: j263 DIAGNOSED (cause c): the view's leaving row (ui-slint lib.rs leaving_messages, LEAVING 170 ms, app.slint
collapse) stays in the AT-SPI tree while it closes, 2.3-3.5 s under load; model released the row every run. Test now
re-reads until the row goes (e5c1a553d, ff'd + pushed; 4 work commits). Accessibility hiding of a leaving row queued
as j270 (own lane). Close j263 and j207 at #894's merge.
UPDATE 2026-12-12 late: #894 8w + merge cb7a3f5fa (main folded), scans OK, full suite running (scratchpad suite.sh).
j268 relabel landed (5717f54f8 99f5d7db3 e1755506d b1b2f2f2c). Review r1 on cb7a3f5fa: 3 P3 (F1 comment overclaims
deadline race, F2 ONLY labels lack check pointer, F3 application()/listed() swallow timeouts) + R1 partial-read loop end.
r1 NOT POSTABLE (brief passed as a path -> ledger dispatch_id null). Fix agents dispatched (F2 code-low; F1/F3/R1
code-medium); then ONE full review with brief TEXT inline on the new head, post, arm.
UPDATE 18:30Z: fixes cherry-picked (fe8b3bb91 2fc147598 3958fa2ef F2; 999e5781d F1; 29189e457 F3; 8ee82d2d4 R1), pushed:
#894 8w/6f/1m head 8ee82d2d4. Review r1' dispatched WITH brief text inline (dispatch 906c84fd), full range e65325ecc..8ee82d2d4.
Full suite (display, --no-fail-fast) running. Earlier merged-head run: 5 Undo-snackbar failures (moving x3,
removing, replaced_lacking) = pre-existing on this host, NOT #894 (control with pre-branch a11y.rs fails too; main
changed nothing in the app) -> queued j272. CI rust job on cb7a3f5fa was CANCELLED at 51 min mid-compile (no test result).
Agent worktrees of this session removed (37 GB).
UPDATE 2026-12-12 evening: head 0261b335 re-reviewed clean (rr2 posted), CI green, gate MERGEABLE. Full suite: 6 failures,
all Undo/settle family (moving x3 + removing at a11y.rs:359, replaced_lacking settle_at_reconnection :689 and NEW
turn_off_whose_end_settles :472 "settle never ended", KeyReplacing never seen in 12 reads). Log ~/e2e-flakes/2026-12-12-full-0261b335-undo-x6.log.
NOT armed: held for the owner's word since the suite is not green (j272 family).
DONE 2026-12-13: #894 merged 2f318a135; j206 j207 j263 j268 closed; UnreadNotListed repeat carried as its own job; j272 (high) next, add replaced_lacking turn_off case to it.

*References: deliver-after-review-not-at-open*

*Observed 2026-12-12 (rust-ui-dev)*
