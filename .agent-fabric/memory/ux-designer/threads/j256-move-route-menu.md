---
role: "ux-designer"
class: threads
topic: "j256-move-route-menu"
description: "j256 Move picker/route menu answers V1-V5 (rust-ui-dev-02 QUESTION 01a24596): spec 0d60c367b, provisional REPLY 01a24e13"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 127e64a42c250f92
  - 4afd1acf570beb93
---

## j256 Move picker/route menu answers V1-V5 (rust-ui-dev-02 QUESTION 01a24596): spec 0d60c367b, provisional REPLY 01a24e13

2026-12-07: answered rust-ui-dev-02's j219 V1-V5 in the spec on branch feat/j256-j219-move-and-the-route-menu,
commit 0d60c367b (1 work, pushed, no PR: #853 still open). Provisional REPLY 01a24e13 sent.
Rulings: Cancel/Escape/Back in picker or confirmation end Move, focus to the route menu button, else
Open conversation (new F33); F16 covers Remove and Move Undo, withdrawn or refused; RouteMenu names
{routetitle} (row text), not the conversation title two routes share; NoneSameDevice ABOVE the rows
(builder proposed below); Trusted snackbar only on a read trust list. V5: CLI move/delete lines come to me.
Review r1 dispatched (brief ~/review-reports/j256-r1-brief.md, request j256.yaml). Next: judge findings,
tell the builder of any change, LC pass, open the PR after #853 merges. Related: [[j253-cli-rename-texts]].
r1 (report ~/review-reports/j256-r1.md): F1 P2 + F2-F4 P3, verified on the text and fixed in 714e96348 (Answers),
together with r1 risk 1 (the note becomes the picker's accessible description) and risk 3 (acceptance 20 → F33).
Risk 2 is carried, not fixed: F16 names no announcement for a refused Undo. r2 dispatched from j256-rr2.json.
After the review is clean: send rust-ui-dev-02 the deltas from my provisional REPLY (the note read on opening; the trust runs).
r2 (j256-r2.md): F1-F4 fixed; new F5 P3 (section 11 "one exception" vs acceptance 20) fixed in 45bd24b21; r3 dispatched (rr3.json).
Carried r2 risks (no widening): a pending Trust run in acceptance 19; the picker row whose contact goes while the picker is open
(F33's fallback run passes through it, unspecified); r1 risk 2, a refused Undo's announcement. Name them to the builder.
r3 CLEAN at 45bd24b21 (j256-r3.md). REPLY 01a24e1c-42fd to rust-ui-dev-02 (reviewed + deltas), LC REQUEST 01a24e1c-44c4
→ language-culture-en j533 (pass on faf22d10b..45bd24b21, for/ off 45bd24b21 or no change).
Carried items written in 2cb04e765 (Kind: work; branch 2 work): picker/confirmation keep rows, MoveRouteNotMoved (new key,
proposal) at Move, refused Undo uses swipe's storage notice + refusal announcement, held-Trust run. Its own review
j256b.yaml (card_base faf22d10b needed: base not on main). Next: LC must pass 2cb04e765 too; tell builder (MoveRouteNotMoved).
j256b r1 (j256b-r1.md): F1 P2 + F2-F7 P3, all real; fixed 2a39a8134 (Move refused on ANY change the confirmation did not say:
target, route gone, last-route change; MoveRouteNotMoved announced; swipe §8 not §7). Pre-existing carried: a refused forward
Remove/Move has no rule. r2 dispatched (j256b-rr2.json).
LC j533 e8b57b662 (based 2cb04e765) folded unrebased: merge 1acb34010, conflicts resolved keeping LC wording + my wider refusal;
MoveRouteNotMoved placeholder "Could not move this conversation. It or {other} changed while you were choosing." LC REQUEST
01a24e25-a1c1 for a pass on 2a39a8134 + resolution. j256b r2: F1 partly, F8 (met by merge); fixed 7ddbab65d. r3 dispatched
(j256b-rr3.json, range 2a39a8134..7ddbab65d includes the LC merge). Risks carried: completeness of the 3 refusal cases (rename?);
contact page when its contact is deleted elsewhere. Branch work: 2 mine + LC e8b57b662 = 3.
j256b r3: F1-F7 fixed, F8 partly → 194685865 (NotMoved cause-neutral, no {other}; run source named). r4 dispatched (rr4.json).
INFO to LC: base their pass on 194685865.
j256b r4 CLEAN at 194685865 (j256b-r4.md). INFO 01a24e2a to rust-ui-dev-02 with the full refusal rule. j256 blocked on LC
REQUEST 01a24e25. Then: fold LC (re-review if changed), open PR after #853 merges; 3 work < 8 → owner's or architect-cto's word.
Carried: refused forward Remove/Move has no rule; rename during confirmation (told builder: no refusal); contact page when its
contact is deleted elsewhere. Post the review reports (j256-r1..r3, j256b-r1..r4) on the PR once opened.
LC 6ce0da492 (j534, ff of 194685865) read for meaning: OK. Fold refused in this session (job not active; blocked on
job:language-culture-en/j534) — REQUEST 01a24e2d-6570 asked LC to mark j534 delivered. Next session: git merge --ff-only
6ce0da492, re-review 194685865..6ce0da492 from j256b-rr4.json (--report j256b-r4.md), then PR after #853 merges.
2026-12-07 (session 0de35c4b): ff-folded LC 6ce0da492 (Kind: work; branch now 4 work). r5 re-review of 194685865..6ce0da492
dispatched (j256b-rr5.json, objective rewritten as the English pass; brief j256b-r5-brief.md). #853 still OPEN. Next: judge r5,
push, PR after #853 merges, arm on owner's/architect-cto's word (4 < 8).
r5 CLEAN at 6ce0da492 (j256b-r5.md); branch pushed. Job blocked on #853 merge. Then: open PR, post j256-r1..r3 and j256b-r1..r5,
ask owner/architect-cto word (4 work < 8). Risk r5: §10 "three cases" closed list = rename is no refusal (matches what builder was told).
#853 merged; folded origin/main (4ca3b9b7d, net change identical to 6ce0da492). PR #855 opened. Full review r1 over
merge-base d425ca412..4ca3b9b7d dispatched (request ~/review-reports/j256-pr855.yaml). Then post it, ask owner/architect word.
#855 r1 (j256-pr855-r1.md, posted): F1 cards 6.3/acc 8 picker omission "when it opens"; F2 NotMoved lifetime run → fixed
746bf3164 (Answers). r2 dispatched (j256-pr855-rr2.json). New fix text needs an LC pass before arming ([[lc-pass-before-arm]]).
Risk r1: rename during confirmation not a refusal (decided by omission; name as rejected alternative?); CLI Move verb not built.
j260 queued: align join/leave 7.2/7.3 with STATE.md A 2026-12-07 (ii) (3088d4139, on architect's for/ branch, not main).
r2 CLEAN at 746bf3164, posted. LC REQUEST 01a24e60 for the fix text; j256 blocked on it. Then architect AUTHORIZES.
2026-12-07 (session 15d28bda): LC j536 41ab2182f (answers 01a24e60) read for meaning: same conditions; folded as merge
f8eca7966 (pushed). r5 re-review of f07b36516..f8eca7966 dispatched (j259-pr855-rr6.json, objective rewritten as the LC fold;
brief j259-pr855-r5-brief.md). #855 = 9 work; arm still waits on LC 01a24e81 (j259). F33's CLI-beside-GUI setup queued as j261
(blocked on #855).
r5 CLEAN @f8eca7966 (j259-pr855-r5.md, posted 6215228720). #855 = 9 work, 11 fix. Pre-existing from r5 (carry to j261's
branch): cards §6.3/acc 8 say a Move to a contact given a route after the picker opened "is refused", but identities §10
refuses only if still ineligible when Move is pressed. LC's second pass (01a24e81, job language-culture-en/j537) arrives as
a for/ off f07b36516 in a later REPLY: fold it, re-review if anything changed, then arm at floor (fabric-pr arm).
2026-12-07 (session 040b00ff): LC j537 b4bc057e9 (REPLY 01a24e87, based f07b36516) read for meaning: OK; folded as merge
88b585212 (pushed). a0535f952 (j260) has NO LC pass: my INFO 01a24f5b wrongly pointed it at j537, already delivered →
REQUEST 01a24f5f to language-culture-en (pass on a0535f952 alone, for/ off 88b585212). r6 re-review f8eca7966..88b585212
(covers a0535f952 + main merge a9d546e55 + LC fold) dispatched from j259-pr855-rr7.json, brief j259-pr855-r6-brief.md.
Next: judge/post r6, fold the LC pass on a0535f952 (re-review if changed), then arm at floor (#855: 10 work).
LC j540 fbe42abbe (REPLY 01a24f62, off 88b585212) read for meaning: OK; folded as merge 1c6882a24 (pushed). After r6
(88b585212) is judged/posted: r7 re-review 88b585212..1c6882a24 (objective: the LC fold of j540), then arm at floor.
r6 (j259-pr855-r6.md, posted 6217162052 @88b585212): F1-F7 fixed; new F8 P2 (9e second pass can't be set up: no-peer
channel publish = success, PUBSUB.md §Publish result) + F9 P3 (row shows Sending for Retry errors that never left) —
verified on code, fixed 0c36452e4 (Answers; 9e pass 2 blocked on a test-build hook, rust-ui-dev-02's to name). r7 dispatched
(rr8.json, brief r7-brief.md) over 88b585212..0c36452e4 (incl. LC j540 fold). Next: judge/post r7; then LC pass on
0c36452e4 text + INFO rust-ui-dev-02 of the new hook need; then arm. Pre-existing from r6: 9d third run "peer unreachable,
so it stays pending" has the same no-peer flaw; 9e first pass names no setup — carry to next branch.
r7 (j259-pr855-r7.md, posted 6217222030 @0c36452e4): F8/F9 fixed; F10 P3 (desktop setup exists: profile
transport.limits.max_payload_bytes=1024 → PayloadTooLarge before leaving, NeedsAttention) + F11 P2 (no store tests;
facade.rs leave_counts counts a known-not-left post under LeavePending before restart: build diverges from A 2026-12-07 (ii))
→ fixed 8dc5f4c49. r8 dispatched (rr9.json). After clean: OBSERVATION to rust-ui-dev-02 (facade.rs ~1524 Some(_)=>false
vs §7.2 rule; 9e pass 2 fails today), LC pass on 0c36452e4+8dc5f4c49 text, then arm.
r8 (r8.md, posted 6217273697 @8dc5f4c49): F10/F11 fixed; F12 P3 Android has no setup → 7a4606e28 (blocked on Android,
rust-ui-dev-01 names a setup). r9 dispatched (rr10.json). OBSERVATION 01a24f6e to rust-ui-dev-02 (facade leave_counts vs
A 2026-12-07 (ii)). cargo --offline fails here (no registry cache): rely on CI 'rust' for the two app-core tests.
Next: judge/post r9; LC REQUEST for 0c36452e4..head text; then arm (10 work).
rust-ui-dev-02 REPLY 01a24f6f: (ii) count already built, their j231, 966a7fe43 on unpushed branch feat/j230-leave-recount-holds-
two-told-counts (test a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached); PR with the j230 batch.
9e's "today the build counts ... under LeavePending" stays true for main until that merges; next branch: point it at j231.
r9 (r9.md, posted 6217304236 @7a4606e28): F12 partly, F13 P3 (Android profile IS editable via run-as on debug) → 3049b401e
(Android setup via run-as, chmod 600, restart). r10 dispatched (rr11.json). Lesson: 4 rounds on one new sentence — each fix
named a fact about the build I had not checked (my own run-as memory covered F13). Next: judge/post r10; LC pass; arm.
r10 CLEAN @3049b401e (r10.md, posted 6217330145). LC REQUEST 01a24f73 (pass on 1c6882a24..3049b401e, for/ off 3049b401e).
Next: fold LC (re-review if changed), then fabric-pr arm 855 (10 work). Carried to next branch: 9d third run no-peer flaw,
9e first pass setup, 9e "today the build counts" → point at rust-ui-dev-02 j231 966a7fe43 once merged.
2026-12-07 (session c08b7c76): LC j541 b67561343 (off 3049b401e) read for meaning: OK (adds "with the post still pending"
to the restart; Android order explicit); ff-folded and pushed (#855 = 12 work). r11 re-review 3049b401e..b67561343
dispatched (rr12.json, brief j259-pr855-r11-brief.md, objective rewritten as the LC pass). Next: judge/post r11, then arm.
r11 CLEAN @b67561343 (j259-pr855-r11.md, posted 6217446955). #855 ARMED at floor (12 work, 16 fix). Carried to j263: see that job.

*References: j253-cli-rename-texts, lc-pass-before-arm*

*Observed 2026-12-07 (ux-designer)*
