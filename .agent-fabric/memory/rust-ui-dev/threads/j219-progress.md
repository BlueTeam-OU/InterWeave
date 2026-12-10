---
role: "rust-ui-dev"
class: threads
topic: "j219-progress"
description: "j219 (j198 items 2-7) progress: Rename read as CLI verb only; QUESTION 01a24521 to architect-cto; what is built where"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8c0c8661ffd32137
---

## j219 (j198 items 2-7) progress: Rename read as CLI verb only; QUESTION 01a24521 to architect-cto; what is built where

j219 = j198 items 2-7 (architect-cto REQUEST 01a23949-eeac-7c79-970c-2c6e9ad16908). Branch
develop-qzapp/rust-ui-dev-02/feat/j219-j198-items-2-7-2-rename, copy interweave-j219-j198-items-2-7-2-rename, base 3e37e22e3.

Item 2 Rename, as read 2026-12-05 on main 3e37e22e3: desktop rename = card editor (SetOwnCard run per identity by the
roster), no GUI alias control (design 2026-11-04-identities.md "The alias"; LOCAL-IPC set_alias: first identity's alias
is config.yaml's). ipc-client has set_alias; CLI has no rename verb. So no shared-crate half; desktop owes e2e only (put in
item 5's harness); CLI owes `identities rename <identity> <name> [<surname>] [--alias <a>]` / `--alias` alone.
Default built meanwhile: set_alias first (refusals by name, nothing written), then card; card failure after renamed told
apart; first identity + --alias refused authored before writing; unknown outcome read via list, no retry.
QUESTION 01a24521-f8f4-73e2-8ced-1c3ab2167f6f to architect-cto (Q1-Q4; also told shared halves now Join then Move).

Related: [[j198-progress]], [[stage22-census-j192]], [[join-facade-agreement]]

RULED 2026-12-05 (architect-cto REPLY 01a24522-f90c): Q1 yes; shape stands; name half writes exactly SetOwnCard's rows;
first identity + --alias is SENT, daemon's `authored` told (no client-side authored check); unknown alias outcome -> card
NOT written, said so; list upgrades to renamed only when it shows the new alias, otherwise "not known", never "not renamed";
"alias renamed, card not written" own exit. Texts are placeholders: ux-designer places, language-culture reads.
CLI verb dispatched to a code-medium worktree agent (rulings relayed).
2026-12-05: branch commits: 840c8d0e8 fold of p2p join supply a044cf5ac (j203; transport-client tests green), fc6dff08a CLI
identities rename (exit 9 AliasOnly new, exit 8 widened; list-verified renamed after unknown DOES write card — say in PR body),
5d8d9fdda app-core Replace/Turn docs (cto OBS 01a24529), 98593762c banner. ux REQUEST 01a2453e for rename texts.
Join plan agent (code-plan) running on 840c8d0e8. Worktree agent-ae217989 (rename) can be removed.
2026-12-05: item 7 DONE b5cca8804 (labels.rs release words from language-culture 3afd82972, Supplier-Review trailer). Plan §30 stale bullet on labels.rs is architect-cto's to mark.
2026-12-05: 390dc0af4 CLI speak_as (added identity gets no channels.desired; mutation checked). Fabric-coordinator j212 Q
answered (REPLY 01a2457b). Join plan (code-plan) saved in session scratchpad join-plan.txt (v18 channel_joins, batch 1 shared
crates S1.. then batch 2 desktop/CLI). Questions out: p2p-network-dev-02 REQUEST 01a2457d (F1 join_again for refused row,
F2 leave settles pending?, F3 two stale docs); architect-cto QUESTION 01a2457e-4ec0 (A1 STATE v18 text, Q2 left vs never held,
Q3 joined_at column, Q4 on-wire post at Leave, Q5 counts/recount/CLI, Q7 verbs without selection); ux-designer-01 QUESTION
01a2457e-999a (U1-U9). Plan corrections: Refused->JoinRefusedSession, Lost/commit fail->JoinFailed (design 6.3/6.4), not same.
RULED join (architect-cto REPLY 01a24580-3694): A1 STATE v18 text as supply develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j219-join-text
(queued behind #839; REQUEST to fold will come). Q2 nothing of a Leave kept; "left" only in the process that ran it; after
restart/CLI = not joined (ux to restate 6.4/acc 9). Q3 joined_at column OK (local time of own Join at commit, order only;
configured channel's place = design's). Q4 like Cancel: no attempt -> deleted; may-have-reached -> deleted + shown as a Cancel's.
Q5 (a) unreadable counts -> no dialog, Leave refused; (b) recount in txn, refuse if MORE pending than told; (c) CLI: run without
--confirm prints count + changes nothing; confirming run carries confirmed count, refused if higher; no pending = no count asked.
Q7 NO: join verbs take the identity from first commit: two held + none named -> refused; one held -> it. p2p took F1+F3 as
their j158 (branch develop-qzapp/p2p-network-dev-02/for/rust-ui-dev-02/join-again off a044cf5ac), F2 answered at delivery.
Move plan agent (code-plan) running.
2026-12-05: j220 = fold cto STATE v18 text 1990d48fb -> merge 581528458, REPLY sent; close j220 at switch with the PR. Store agent (code-high) building S1+S2 on base 390dc0af4 (cherry-pick onto 581528458).
Move plan done (summary in session scratchpad move-plan-summary.md: 13 commits, store move_route/undo + route undo, ui-model,
app-core, ui-slint route row Open conversation + menu + picker, CLI `contacts route move`, desktop-e2e needs 3 daemons).
Questions: architect-cto QUESTION 01a24596-27b1 (M1 titles after Move, M2 trust words/Copy PeerId scope, M3 CLI move of only
route: at once or --confirm, M4 row moves whole, M5 Accept-undo guard); ux-designer-01 QUESTION 01a24596-8fc5 (V1-V5).
Branch size: Join batch + Move (13) exceed 16 -> Move likely on a second branch after this PR merges.
2026-12-05: p2p F1 join_again + F3 delivered (REPLY 01a2459c; for/ join-again 68975bf4e), folded as 310c00965. F2 NO: app-core calls cancel(row) for each pending row Leave's txn deleted, BEFORE the next tick. JoinError::NotARow new variant. p2p could not blind-review a supply; my PR review covers it, findings go back to them. Close j203 with the PR.
RULED Move (architect-cto REPLY 01a245a4-1b16): M1 contact with >=2 routes -> every conversation titled with short PeerId beside
name (twin rule too: PeerId first, as ContactTitleTwinBoth); Contacts row + contact page title stay bare name; key/form ux's.
M2 owed: Open conversation, route menu, trust words ContactRouteTrusted/NotTrusted (new keys). NOT owed: row's full PeerId +
Copy PeerId (cto put to owner as carried). M3 CLI move at once, no --confirm; prints move + own line "<contact> deleted",
--json field; refusals exit 1 nothing written (target holds PeerId, route not in source, same contact, other identity).
M4 row moves whole, only contact_id changes; Undo puts same row back + deleted contact with values and sources. M5 guard:
an Accept's Undo never deletes a route that Accept did not write; Created contact now holding another route -> answered as a
withdrawn Undo, writes nothing; test at the deleting layer. cto supplies M1/M4 text: asked to cut from main for my Move branch
(REPLY 01a245b?); send PR number for plan 30 bullet when merged.
j221 = fold cto Move text 666b972a9 (branch develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j219-move-text-r2; NOT 5b0a5231d) as FIRST commit of Move branch cut from main; tell cto fold commit + PR number.
2026-12-05: store S1 10660b11c + S2 22768fab2 cherry-picked (25 mutations caught; 3 tests' max_pages 64->96 because v18 fills
a 64-page test quota; production sets no quota). Branch pushed. This branch = batch 1 (S1-S9: store, ui-model, app-core,
docs) ~16 work. Batch 2 (ui-slint U1-U2, desktop U3, CLI K2, e2e E1, docs E2) + Move on later branches.
PR #841 OPENED (not armed) head 45d00d2e8 (20 work, main folded 5589faaf7; full suite 7002 + e2e 141 green). Blind review dispatched on brief scratchpad/brief-841.md (request review-841.yaml). Next: post-review, judge findings, arm. Then next branch: app-core S5-S8 (Leave-cancelled rows released in model, no model.cancelled()), S9 docs, ui-slint, desktop, CLI verbs, e2e; then Move (j221 fold 666b972a9 first).
#841 review posted (1xP2 F1, 5xP3). Judged: F1 not-real (doc note, p2p), F2 real (p2p doc), F3-F6 real mine, Risk1 latent (p2p). Fix agent for F3-F6 (Answers: #841 F<n>) running. REQUEST 01a24730 to p2p-network-dev-02: F2 + Risk1 as for/ off 68975bf4e, folded on NEXT branch; arm #841 with --defer for F2/Risk1 (raising head 45d00d2e). Then re-review fix range.
p2p-network-dev-02 took F1/F2/Risk1 as their j159 on for/rust-ui-dev-02/join-reopen off 68975bf4e; delivery REPLY will name head; fold on next branch.
p2p delivered join-reopen head 141737b36 (ecbc61a35 F2, b1b16ebe2 Risk1 fix: join_committed(channel, now) now takes now; 141737b36 F1 doc). FOLDED ON #841 as 2007d3e7a (not next branch) -> no deferral needed. Remaining: cherry-pick F3-F6 fixes, suite, re-review range 45d00d2e..new head, arm.
F3-F6 fixes cherry-picked: f391254e4 F3, bd62463b9 F4, d943a91d1 F5, 219a0e131 F6 (head 219a0e131, unpushed while suite runs). Next: push, re-review 45d00d2e8..head via fabric-review next review-841.yaml --pr 841 --head <sha>, post, arm. Noted pre-existing: remove_token dead "unreachable" arm (not this PR).
#841 ARMED 2026-12-05 on 219a0e131 (23 work, 4 fix, 5 merge); re-review posted (none new); F1 deferred "45d00d2e:F1" to p2p REQUEST 01a24770-5df3 -> their j160 (close-time drop test + call-site comment, for/ off 141737b36, fold on NEXT branch). OBSERVATION 01a24770-5e95 to ux-designer-01: design 7.3/F10 lacks MorePending case. wait-merged running. After merge: fabric-jobs (close j219 batch1? j220, j203), next branch app-core S5-S8 with join_committed(channel, now).
p2p j160 DELIVERED: for/rust-ui-dev-02/join-lost-at-close head f75610344 (879c5dbb7 test+comment, f75610344 doc), parent 141737b36. Fold FIRST on next branch (after #841 merges), with j221 Move text later on the Move branch.
#841 MERGED 70e15d6ce 2026-12-05. j220+j203 still queued (one active job at a time): close at next switch with pr:BlueTeam-OU/InterWeave#841. NEXT BRANCH develop-qzapp/rust-ui-dev-02/feat/j219-channel-join-app-core (same copy) from 70e15d6ce: e27f77297 fold of p2p join-lost-at-close f75610344. app-core S5-S8 agent (code-high) dispatched on e27f77297. Then S9 docs, then batch 2 (U1-U3, K2, E1, E2) on this branch if room (floor 8).
S5-S8 landed on the branch by fast-forward: 1d2b26857 S5, 84bcc1c2c S6, ba00acbc5 S7, d4e4f66f9 S8 (4 work; 3 test-only ChannelsStart::default() literals in android-platform, rust-ui-dev-01 told). S9 = no commit: the plan §30 notes are architect-cto's (Fabric-Role on every recent plan commit); grep for the old prose found nothing stale in my lane; send cto the facts with the PR. Batch 2 rides THIS branch: two code-high agents dispatched on d4e4f66f9 in parallel (U1-U3 ui-slint+desktop; K1+K2 human-cli). Then E1 e2e (needs both), suite, PR, review, arm.
j222: run fabric-branches --sweep in InterWeave clone AFTER batch-2 agents end; REPLY to develop-qzapp/user (01a2480f-8474) with 3 groups: deleted count, kept worktree-agent-* with reason, decision on 2 '+' branches (worktree-agent-a1e45c58..., a47d7177...). Timing REPLY sent.
K1-K2 agent: 8aeb3be13 K1 (stored joins + with_configured_channels; D6 already fixed on main by 390dc0af4), d83b5bd90 listing, 0b9b7f47c join, e5f09d5ba leave. Sent back: --confirm leave --pending <n> (my ruling; more-pending token) and refuse the 3 channel verbs without --endpoint when 2+ held (STATE.md A 2026-12-05; my brief's Q7 was wrong). Open for later: identities remove listing 'channels joined' has no key/text (design §12); conversations --json last_id null to announce (fabric-coordinator/v0.5.0). origin/main +6 since 70e15d6ce: fold before PR.
CLI fixes done: 5af551c12 (--pending, more-pending), 2de12e542 (3 verbs refuse w/o --endpoint with 2 held). CLI branch worktree-agent-a3fa0a34e553418eb = 6 work commits on d4e4f66f9, apps/human-cli only. NOT yet merged into my branch: wait for suite bjrqw788k to end (version test pins HEAD), then ff/merge.
suite on d4e4f66f9: 7154 passed, only desktop-e2e failed (ran outside with_display; exclude name is interweave-desktop-e2e-tests). dcutr 3/3 alone = load flake. CLI 6 commits ff'd onto branch (head 2de12e542, 10 work).
j222 sweep DONE + REPLY 01a248b0-e8e1 sent (32 branches, 11 worktrees, + branches deleted). Close j222 at next switch (start then done). Desktop U1-U3 cherry-picked: 20039c3d9 U1, 915045a91 U2a, cd857ecf9 U2b, ee9e85e13 U3 (14 work). origin/main folded 2883fb1de. Next: E1 e2e agent, then suite + e2e under with_display, PR.
j223 disk DONE: j205 target cargo-cleaned (109G), tidy 86.9G, /home 62%; REPLY 01a248c6 sent. Undertook: cargo clean j219 target once its PR lands. Close j222+j223 at next switch.
E1 DONE on worktree-agent-a701b59b1004c99e4: 65a9311ed (desktop e2e channels.rs, 8 cases), 3c5fbfd7e (human_cli 2 cases). 2 desktop cases fail on head: DEFECT app.rs pump drains take_identity_change_acts BEFORE side.turn(), but Leave acts are made in turn (model_side 2352-2430) -> quiet window never sends. Fix agent dispatched (drain after turn too + one-pump test). Order on branch: fix commit, then E1's two. Android activity.rs:832 same order (latent; Android sends no Channels yet) -> OBSERVATION to rust-ui-dev-01. CLI drains after turn (ok). Branch at 18-19 work: land after this, nothing more but review fixes.
Branch: cc1a2ad48 pump fix, 61a1f0210 + d26efa091 E1, fold c48c63234 (19 work). Final suite+e2e running be8ip0khl. OBSERVATION 01a2490d-ecc4 to rust-ui-dev-01 (Android drain order). Next: push, open PR, review.
rust-ui-dev-01 REPLY 01a2490e: Android drain-after-turn comes with their j359 item 5 (Join/Leave on Android); name as limit in PR (done in pr-body-2.md).
PR #844 OPENED 2026-12-06 head c48c63234 (19 work, 0 fix, 3 merge), not armed. Final: 7102 passed, e2e 151 passed. Blind review dispatched on scratchpad/brief-844.md (request review-844.yaml, range 54f730b0c..c48c63234). Next: save + post-review, judge findings, fix, re-review, arm. After merge: send cto §30 facts; cargo clean j219 target (promised j223); close j220 j203 j222 j223 at switch; tell fabric-coordinator conversations --json last_id null.
#844 review round 1 POSTED (review 6207935189; saved round-1): F1 P2 leave_counts reads pending_outbound one page (>256 rows anywhere -> no Leave); F2 F3 F4 F5 P3 comments/log. Judgement agent dispatched on all five. Then fix commits 'Answers: #844 F<n>', re-review via fabric-review next review-844.yaml --pr 844 --head <sha>.
#844 judgement: F1-F5 all REAL (F4 extra: HoldRefused::Store doc roster.rs:238; F5 tests exist but uncited). Fix agent dispatched on c48c63234: F1 store payload-free channel pending read + app-core leave_counts use it (>256 rows test); F2-F5 docs/log. Answers: #844 F<n> trailers.
#844 fixes ff'd: e5720c335 128e1e2da (F1) 4a0371baf (F2) ce6a46f40 (F3) 4f1bfe688 23748d825 eff1a555a (F4) ffc702fd0 (F5). FOLLOW-UP next branch: same one-page pending_outbound() class in human-cli identities.rs:806 pending_counts (identities remove) and store.rs:118 (pre-existing, ae3b61ea1).
j224 BLOCKING (fabric-coordinator OBSERVATION 01a24996): interweave-human 0.4.0 listen --json --input --consume --endpoint fabric-control on develop-qzapp/user at ~75% CPU, ~28 store passes/s, wedged by agentd -> fleet control failing. REPLY 01a249a5 sent (mine; don't move store aside yet). Diagnosis agent dispatched (on origin/main + 1b2858449). Fix = NEW branch from main (not #844), then release question for the pin. #844 continues in parallel (suite ba57ngx83 running; rr brief next).
#844 fix head ffc702fd0 PUSHED (suite 7104 pass, e2e 151 pass). Re-review round 2 dispatched on brief-844-rr2.md (request review-844-rr2.json). Next: save 844 2, post-review, arm (fabric-pr arm 844 --basis ...).
#844 ARMED 2026-12-06 on ffc702fd0 (19 work, 8 fix, 3 merge); rr2 posted clean (6208612869). wait-merged running. After merge: cto §30 facts, cargo clean j219 target, close j220 j203 j222 j223, tell fabric-coordinator conversations --json last_id null; next branch carries identities.rs:806/store.rs:118 one-page read. j224 diagnosis still running (blocking).
2026-12-06: #844 MERGED 62b658961 (19w/8f/3m). cto told the §30 cases (INFO 01a249ec-0269); fabric-coordinator told conversations --json last_id null (INFO 01a249ec-03bf). j219 target cleaned (128 GiB). Closed j220 j203 (pr #841), j222, j223. j219 PAUSED for blocking j224. j219 REMAINS: item 4 Move (j221 fold 666b972a9 FIRST on the Move branch), item 5 two-identity desktop e2e (census 7 8 9 12c 12d 12a 10), item 6 CLI identity selection (every verb refused without --endpoint when 2+ held; channel verbs already do), carry identities.rs:806 one-page pending_outbound in identities remove counts (store health one is in j224). Open in #844 limits: identities remove "channels joined" line awaits design §12 key.
2026-12-06: j219 closed on #844 (start then done); remaining items 4-7 + identities.rs one-page pending_counts carried as job j225 (queued, normal).

UPDATE 2026-12-06 22:19Z: ux-designer-01 REPLY 01a24d70 (to my 01a2453e): rename texts queued as their j253; placed texts come in a later REPLY; ship placeholders until then.

UPDATE 22:19Z: ux REPLY 01a24d70-580c: join/leave U1-U9 = their j254 (with cto j255, my OBS 01a24770); REPLY 01a24d70-72fd: Move/route menu V1-V5 = their j256. Build proposals as placeholders until answered.

UPDATE 2026-12-06 23:48Z: ux REPLY 01a24dc1 (j253): rename texts PLACED (success unchanged; refusal sentences per token authored/alias_invalid/alias_taken, unknown endpoint, admin unusable); language-culture pass next, then my commit. Full text: fabric-history --thread 01a24dc1-9e51-7577-911a-a353ea3d503d --full. alias_invalid grammar: build from endpoint_alias.rs constant or pin by test.

UPDATE 2026-12-07: ux REQUEST 01a24ddd (U1-U9 answered in design/2026-12-03-channel-join-leave.md on #853) queued as j229: build changes 1-6 after #853 merges (non-space code points named, list time max(post, joined_at), LeaveFailedMorePending, Leave cancels hide at once, focus on header during snackbar Leave, no Leave while one runs). Answered REPLY 01a24de2: new branch after #853 + #850; U9 CLI lines owed at j229 start. Full text: scratchpad req-01a24ddd.txt / fabric-history --thread 01a24ddd-b32d-77ad-ae5d-4ec36d3db817 --full.

UPDATE: architect-cto REQUEST 01a24de9 = j230: fold for/ j1008-leave-recount-split (da55833d2 recount holds total AND with-attempt counts; 447fdde02 left told in process only); build store leave_channel two counts, app-core/ui-model carry both, human-cli flag + README, tests+mutation; check Join/config start ends ChannelLeftLine/Tag. REPLY 01a24de2.. sent: new branch after #850 armed; j229 rides it if #853 merged. Full: scratchpad req-01a24de9.txt.

UPDATE: ux REPLY 01a24df6 (j229 adds, #853 head b53aad473, LC pending): LeaveFailedMorePending text "Could not leave {channel}, because the posts waiting to be sent have changed. Nothing was changed." for more total OR more with attempt (j230 split); Try again after store refusal carries both counts; "Left" ends on Join again or service start whose config names it (acceptance 9g = j230 item 3). Coming from ux: channel-post keys for CancelledMayHaveBeenReceived + 2 others ("peer" wording). Earlier item 4 vs channel_acts.rs:813 test asserting may-have-reached row shown after Leave.

UPDATE 2026-12-07 01:18Z: ux REPLY 01a24e13 (PROVISIONAL, spec 0d60c367b on their branch, under review, PR after #853): Move/route menu V1-V5 answered (V1 Cancel/Esc/Back end Move, focus route menu button else Open conversation F33; V2 TrustedAs snackbar only with trust list read + holds peer; V3 RouteMenu "Options for {routetitle}"; V4 picker rows like Contacts list, MoveRouteNoneSameDevice above rows; V5 in full text). Full: fabric-history --thread 01a24e13-f9e7-7476-a20c-3f4f7c3f9209 --full. For j225 item 4.

UPDATE 01:27Z: ux REPLY 01a24e1c: V1-V5 REVIEWED binding at 45bd24b21 (branch feat/j256-j219-move-and-the-route-menu; English pending LC). Deltas: MoveRouteNoneSameDevice = picker accessible description; acceptance 19 seam runs (read held, read failed, revoke held -> plain ConfirmRouteRemoved), acceptance 18 picker rows checks, F33 run (target deleted by CLI while picker open, Cancel -> Open conversation). Unsettled: picker row whose contact goes (keep row, confirmation refuses; tell ux what I build), refused-Undo feedback, held Trust in 19.

UPDATE 01:42Z: ux INFO 01a24e2a: Move carried items written, reviewed clean at 194685865 (branch feat/j256-j219-move-and-the-route-menu; LC pending). Picker rows + confirmation frozen while shown; on Move press nothing moves if confirmation no longer holds (contact deleted / now holds route of this PeerId / route left contact / last-route flip) -> confirmation closes, MoveRouteNotMoved snackbar no Undo (placeholder "Could not move this conversation, because your contacts changed while you were choosing."). Focus F33: route menu button, else Open conversation, else page title. Refused Undo of Remove/Move: nothing changes, snackbar closes, storage notice + refusal announcement, focus page title (F16). Acceptance 18/19 runs incl. held Trust. Still open: refused forward Remove/Move display; rename during confirmation does NOT refuse; contact page when contact deleted elsewhere.

*References: j198-progress, join-facade-agreement, stage22-census-j192*

*Observed 2026-12-05 (rust-ui-dev)*
