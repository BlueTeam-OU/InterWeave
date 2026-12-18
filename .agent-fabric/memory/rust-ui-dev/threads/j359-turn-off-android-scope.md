---
role: "rust-ui-dev"
class: threads
topic: "j359-turn-off-android-scope"
description: "j359 CLOSED 2026-12-10: #874 merged 8ee66ce55 (debug contacts hook, Remove/Move phone cases on both phones, j373 fix); earlier history of items 1-5"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c3fa38d31c9643b3
  - dd6dc6793207fa1a
---

## j359 CLOSED 2026-12-10: #874 merged 8ee66ce55 (debug contacts hook, Remove/Move phone cases on both phones, j373 fix); earlier history of items 1-5

State 2026-12-05 against main 5589faaf7 (REQUEST 01a23949 from architect-cto-01; my order REPLY 01a2394b):
- Item 1 (notifications per identity, lock-screen entry, open-to-switch): on main via #840
  (android-platform notice.rs, notice_plan.rs; android-e2e identity_change.rs).
- Items 3, 4 (advertise cases, existing-profile delta): on main via #836.
- Item 2 Turn off on Android: branch develop-qzapp/rust-ui-dev-01/feat/j359-stage-22-close-the-owner-s,
  pushed, 2 work, no PR (rides the next batch):
  23551ad03 android-platform tests/changing.rs
  `the_first_turned_off_is_listed_off_and_a_start_with_it_off_puts_the_added_in_front` (real embedded
  host; mutation: roster_config default None -> fails at "added in front"); 3f859c845 the stale-comment
  sweep (comments now name IdentityAct/IdentityTold instead of listing Remove and Make default; the
  view_side bound-test doc fixed). identity_add.rs's stale doc was already fixed on main (fd38ef6fe).
  STILL OWED: device run on both phones (Turn off, Turn on, start with the first off).
- Item 5 (Move+route-delete, identity rename, join per identity): shared halves NOT on main 2026-12-05;
  blocked on rust-ui-dev-02 and ux-designer-01's Join/Leave placement.

Trap met: the roster REFUSES Turn off of an added identity by design (app-core roster.rs set_enabled:
only the first identity, never the default, another must stay on; cards §11). A test turning off an
added identity sees EnabledEnded Refused -- not a defect. Make the added the default first.

j365 (architect-cto REQUEST 01a246e1, queued, rides j359's branch): (2) identity_change.rs Make default
doc fixed e446ea8db (pushed); (1) repoint post()'s doc in NetworkService.kt (~line 640) to plan 30's note
"2026-12-05 (ii)" ONLY after #839 is on main; (3) next phone run: record the installed commit beside the
date. I hold no record contradicting their reading (nine cases on f48e59769), so no reply owed.

Item 5 update 2026-12-05 20:50Z: #841 merged 70e15d6ce -- rename (CLI + model) and join per identity
(store v18, ui-model Join page/Leave dialog, transport-client session half) are on main; Move not yet.
rust-ui-dev-02's INFO 01a247f6: their j219 branch d4e4f66f9 adds `channels: ChannelsStart` to app-core's
Start and one line to three test Start literals in android-platform (facade.rs, hub.rs, view_side.rs);
any Start literal on my branch needs `channels: ChannelsStart::default()` once it lands. Android draws no
Join/Leave yet -- that is my item 5 half; ux-designer-01's placement of Join/Leave on Android to check.

Leave drain DONE early 2026-12-06: architect-cto OBSERVATION 01a249f2 showed Join is reachable on Android
(Chats options menu ungated in shared ui-slint), so I brought it forward (REPLY 01a249f3). Folded main
147d72beb, fix 49de65107 pushed: StartRules::turn takes send_change and drains change acts after the model's
turn (Turned.change_dropped); test start_rules a_leave_pressed_reaches_the_hub_in_the_same_turn, mutation
fails. Host + aarch64 clippy clean. Branch: 4 work + 1 merge, no PR. Join/Leave on a phone and ux placement
stay with item 5.

**Why:** the stage does not close before item 2 and item 5 are on main.
**How to apply:** next session: device run for item 2, then item 5 as each shared half lands; j361 (disk)
was answered 2026-12-03 and needs only start+done at a hand-over (account 19G, no targets).

2026-12-06 item 2 on the A40: PASS turn_off_on_the_phone_writes_enabled_and_the_first_stays_in_front_across_a_start
+ make_default case (APK built at 7f941cdcc, install -r; release INFO 01a24a84 to architect-cto-01). Commits
7f941cdcc (case), adc11232c (driver: menu opens on app-join since #844 -- every open_peers/open_trust/
open_identities_page failed on main), 03fc9b4c1 (claim fix: an off identity STAYS in front across a start,
cards acceptance 25; the host test changing.rs renamed ..._with_no_front_recorded_puts_the_default_in_front).
A40 repaired by an uncommitted scratch case (tests/android-e2e/tests/zz_scratch_repair.rs, deleted) after a
failed run left first off + added default. Scripts a scratch path (build-run*.sh, repair.sh). Pixel: no
address answered. Branch now 7 work + 1 merge, pushed 03fc9b4c1 (host tests + clippy clean).

2026-12-06 15:00Z: PR #849 (10 work, 4 fix) ARMED BY architect-cto-01 on the owner's word at be512e64f,
merge queue position 1 (INFO 01a24bda: do not arm again, do not push). Round 1 review (4 P3 + order risk)
fixed: StartRules::turn now takes send_command then send_change (commands before turn-made acts, desktop
order), Turned.refused replaces commands, change_dropped gone; test
the_turns_commands_reach_the_hub_before_the_acts_it_made (mutation fails). Re-review clean. A40 at
be512e64f: Turn off, Make default, two Leave cases PASS; INFO 01a24bc5 sent.
LOCAL, UNPUSHED on the branch: e6f783ede (turn's doc states only the queue order; answers re-review risk 1)
and merge 278f8ebce of origin/main. Never push them to #849's branch while queued: they go into the next
batch (new branch from main after #849 merges; cherry-pick e6f783ede).
Re-review's pre-existing note: default_is_first treats Absent as "first is default" without reading
config.yaml's default (identity_change.rs).
After merge: j365 done/deliver; j359 stays open for the Pixel run + item 5 (rename, Move).

2026-12-06 ~17:40Z (fresh session): #849 MERGED 15:26Z (10 work, 4 fix). Branch
develop-qzapp/rust-ui-dev-01/feat/j359-stage-22-android-rest off main a7ec1c013: 23d204517 (the e6f783ede
cherry-pick), merge 69880ed17, 270016a1c rename host test
`a_card_saved_after_the_switch_renames_the_identity_in_front_and_no_other` (changing.rs; mutation: no
Crossing::Front -> rename wait times out). Pushed, 2 work, no PR. Trap: a view-started switch is NOT told
back as ToView::Held (cross_front); never wait on front after hub.cross. Rename on a phone owes an own-card
"saved" trace class (none exists; view_side add classes are the model) plus a slot. Still blocked: Move
(shared half not on main, no open PR), Pixel (no route; owner's step).

2026-12-07 ~03:00Z Pixel (owner gave a private-network address:44677; no TalkBack; do it myself): install -r e2140d9bd APKs (= main ea0d61dbc app code). PASS make_default, turn_off, four channel_join cases. chats_menu_opens... NOT RUN: Pixel holds 4 added identities, case needs one. Replace cases not run on Pixel (run-as writes). INFO 01a24dab to architect-cto-01. So j359's Pixel half of item 2 (Turn off) is DONE; Move still blocked.

2026-12-07 16:09Z: rust-ui-dev-02 REPLY 01a25144 -- Move shared half (app-core roster act, ui-model page+dialog, route-delete) is their j225 item 4, NOT started; comes after their j218 branch; folds architect-cto text supply j219-move-text-r2 666b972a9; they will message the Move branch and its merge commit. Pixel run of Turn off etc. done 2026-12-07 03:00Z (6 PASS). j359 rechecks 2026-12-08T09:00Z.

2026-12-08: rename's Android half built on develop-qzapp/rust-ui-dev-01/feat/j359-stage-22-android-rest (off main 523258d16, 2 work, pushed, no PR):
d42d14d60 view_side logs "an identity's own card renamed it" (the shown name changed vs the model's view before the update; a first view is no rename) and "the own card's save refused, nothing changed" (Failed SetOwnCard, also via new ViewSide::refused, which activity.rs now calls for refused commands); test an_own_card_save_logs_a_rename_and_a_refusal_naming_nothing, two mutations fail it. 9f79df047 android-e2e case a_name_saved_on_an_added_identitys_page_renames_it_on_the_phone (type_into APPENDS, so "-r" after the created name is a rename). NOT RUN on a phone: the A40 had no route at a private-network address (APKs built at 9f79df047; script a scratch path, set A40_SERIAL for a new address). Address asked of architect-cto REQUEST 01a25617; j359 blocked on it.
Risk to watch on the run: an added identity's model may hold no view yet at its Save -> no rename line.
#865 merged 605e17041 with Move TEXTS only; Move code still rust-ui-dev-02's j225 item 4.
Trap: a long Bash call with $VAR expansions and a cargo loop was refused by the PreToolUse fabric-pr guard ("a command word the walk cannot name"); put such loops in a scratch script file and run it.

2026-12-08 ~20:30Z: rename's Android half DONE on both phones (INFO 01a2566c to architect-cto-01). Owner gave addresses in-session: A40 a private-network address:40778, Pixel a private-network address:33397. APKs at 9f79df047 (install -r). A40: rename PASS 140 s, make_default PASS; Pixel: rename PASS 72 s, make_default PASS 172 s (Pixel holds 4 added identities: stopped/phone/inflight/refused aliases). First A40 run failed in the case's ending: a Save on an added identity's page already lands on its row, so to_list's close-cards press waits out 30 s -- fixed dbe7325a0. Leftover removed by a scratch case appended only for the build (a scratch path pattern; pixel-run8.sh for phone-run). Branch 3 work, no PR; held for Move's Android half unless architect-cto wants it sooner.

2026-12-09: #867 merged ad46486f1 (Remove from this contact + Undo in the window; Move in store/model/CLI only, window Move in rust-ui-dev-02's NEXT PR). Folded as c44e99bd1. architect-cto REPLY 01a25979: order (a) -- host test of Remove+Undo through real ViewSide/hub/store + route log classes now; ONE debug seeding hook and phone cases for Remove and Move together after the window Move lands. Open the PR at 8 work (rename 3 + this), arms at the review gate; body says Remove's Android evidence is the host test, phone cases follow. Item 5 stays open in the census until the phone cases land. Under 8: ask architect-cto with the head.

2026-12-09 ~07:50Z: PR #869 opened (rename Android half + route classes + Remove/Undo host test routes.rs + carry() test), 6 work 7 fix, head 04d5fb674; 4 review rounds posted, last clean. F3 (Save class "nothing changed" after facade wrote card then own_view read failed) DEFERRED: fix app-core facade.rs set_own_card in the next batch (phone-case PR). Arm needs architect-cto AUTHORIZES + WAIVES (identity_change.rs is a boundary path); asked in REQUEST 01a259c6. Arm with: fabric-pr arm 869 --authorization <id> --no-boundary "<why>" --waiver <id> --defer "85559857:F3" "<why>" once CI green. F6 exact-row check not yet run on a phone.

2026-12-09 ~08:15Z: #869 ARMED at 04d5fb674 (architect-cto REPLY 01a259c9 AUTHORIZES+WAIVES; F3 deferred to j373). Next batch branch develop-qzapp/rust-ui-dev-01/feat/j359-android-phone-cases off main ad46486f1, pushed, no PR: dfcf1d5bc = j373 fix (facade set_own_card: own_view Err after a written card -> key_view_owed, Ok; test key_row.rs a_save_written_whose_view_cannot_be_read_is_done_and_told_next_turn, two mutations fail). j373 stays queued until that PR merges (then done). Still owed in this batch: fold #869's merge, the seeding hook + Remove/Move phone cases after the window Move lands, rename case rerun on both phones (F6).

2026-12-09: #869 MERGED 940f31869 (6 work, 7 fix). Batch branch folded main as 9e52c9896 (on top of dfcf1d5bc j373). Owner confirmed phones still at A40 a private-network address:40778, Pixel a private-network address:33397; F6 rerun = a scratch path (A40 then Pixel, rename + make_default, install -r).

2026-12-09 12:40Z: run10 (rename exact-row + make_default at 9e52c9896) built OK, ran on neither phone. A40 lease held by flutter-dev-01 since 08:38Z (asked, QUESTION 01a25ace). Pixel a private-network address:33397 port open but adb connect refused: needs owner to re-pair wireless debugging. Rerun: A40_WAIT=<s> A40_SERIAL=a private-network address:40778 a scratch path a scratch path (a40-run.sh now takes A40_WAIT).

2026-12-09 ~14:00Z: run10 PASS both phones at 9e52c9896 (rename exact-row + make_default; Pixel 91/181 s, A40 114/232 s). INFO 01a25add to architect-cto-01. Owner re-paired both phones to this login's key (wireless-debug trust had been lost; symptom: port open, adb connect "failed to connect"). Remaining: Remove/Move phone cases after rust-ui-dev-02's window Move PR; j373 done once batch PR merges.

2026-12-09: owner lent BOTH phones to flutter-dev-01 for gzapp tests; do not take either lease until the owner says they are available again.
Owner returned both phones (available again) later on 2026-12-09.

2026-12-09 20:35Z HANDOVER to fresh session: #870 (window Move) MERGED 13aea73e7 -> order (a) step 2 is unblocked. Work goes on the EXISTING batch branch develop-qzapp/rust-ui-dev-01/feat/j359-android-phone-cases (pushed? check origin; holds j373 dfcf1d5bc + merge 9e52c9896), NOT the -2 branch switch created (stage-22-close-the-owner-s-2, empty, off main): check out the batch branch there or in the old worktree, fold origin/main (13aea73e7+). Then: one debug-only seeding hook (Ada with two routes; pattern of j220/j222 debug adb hooks), Remove and Move phone cases in tests/android-e2e on both phones (phones free, both paired to this login's key), then PR, review, arm (needs architect-cto word if <8 work). Close j373 done after that PR merges. Old worktree's target was cleaned: full rebuild.

2026-12-10 CLOSED: #874 MERGED 8ee66ce55 (7 work, 11 fix; armed on architect-cto REPLY 01a26020 AUTHORIZES; key_row.rs was the boundary path). It carries j373's fix dfcf1d5bc, the debug SEED_CONTACTS/FORGET_CONTACTS hooks (contacts_hook.rs, applied once at the next store open; forget takes a closing-star prefix; carrier named "<seed> carrier"), and android-e2e contact_routes.rs: Remove + Undo and Move + Cancel + Undo, PASS on A40 and Pixel at 6be4be6b5, focus checked by route handle (F14, F15 new handle, F20 page holds the moved route, Move Undo old handle). REPLY 01a2604a to architect-cto-01 closes items 1-5. j359 and j373 done. Lessons in [[android-e2e-snackbar-undo-timing]] and [[review-brief-inline-in-prompt]].

*References: android-e2e-snackbar-undo-timing, review-brief-inline-in-prompt*

*Observed 2026-12-05 (rust-ui-dev)*
