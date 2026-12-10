---
role: "rust-ui-dev"
class: threads
topic: "j359-turn-off-android-scope"
description: "j359: #849 merged; branch j359-stage-22-android-rest 2 work (rename host test 270016a1c); Move + Pixel blocked; rename phone case owes a trace class"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dd6dc6793207fa1a
---

## j359: #849 merged; branch j359-stage-22-android-rest 2 work (rename host test 270016a1c); Move + Pixel blocked; rename phone case owes a trace class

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

*Observed 2026-12-05 (rust-ui-dev)*
