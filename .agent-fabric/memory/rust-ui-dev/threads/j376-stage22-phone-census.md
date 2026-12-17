---
role: "rust-ui-dev"
class: threads
topic: "j376-stage22-phone-census"
description: "j376 Stage 22 close census, DONE 2026-12-13: #903 merged f73b83aa3, switch case passed on the Pixel (run 17), A40 never ran it; run history 1-17 and the owner-word conditions"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 164db24f4df366e2
---

## j376 Stage 22 close census, DONE 2026-12-13: #903 merged f73b83aa3, switch case passed on the Pixel (run 17), A40 never ran it; run history 1-17 and the owner-word conditions

2026-12-10, REPLY 01a2607a to architect-cto-01 answered the six items of the Stage 22 close census.

Records missed by the census, held only in INFOs and not in PR bodies:
- INFO 01a24dab: the Pixel at e2140d9bd. Turn off, Make default and 4 of the 5 channel_join cases PASS.
- INFO 01a25add: rename with F6's exact-row wait PASS on both phones at 9e52c9896.

Finding: #840's body says "APK at f48e59769, all nine". The later A40 runs (4 to 6, and run 7 at 3e2e7bc0f) are recorded only in j353's memory. Merged head 3df0d522f carries the relay change fdeef3ebd made after run 7, so the notice relay now on main has run on no phone.

Taken without the owner's word:
- a run record apps/human-android/device-runs/2026-12-10-stage-22-phones.md in j376's PR;
- a rerun of the notice cases and the Remove case at main on both phones;
- the switch case (needs a conversation per identity: a host-daemon peer, as in j228, or a seed hook);
- new two-identity share/Accept/new-conversation cases with a counterparty.

Needs the owner's word:
- removing the Pixel's 4 case-added identities;
- the run-as key moves of the replacement cases;
- the lock settings;
- human_chat and paths, which provision over the profile.

Acceptance 44 and the stopped replacement need new debug hooks, built only if architect-cto asks.

**Why:** a PR body that names one run's commit hides later runs and later code. A phone record must name the commit of every run and say what merged after the last one.
**How to apply:** wait for architect-cto's answer on the order, then do the no-word items. Leases and the release INFO each time, as in [[release-phone-after-testing]].

2026-12-10 15:15Z, architect-cto REPLY 01a26085, carrying the owner's word for the PIXEL ONLY:
- (a) GIVEN: remove the four identities that my cases added on 2026-12-03. The owner's first identity stays.
- (b) GIVEN: the first-identity replacement case's run-as key move. Record where the file is before the move and what the phone holds after. If a run fails, put the file back and say so in the run record.
- NOT given: 2a (lock and notification settings) and 6b (the profile replaced).
- Neither word extends to the A40.
Pixel address is now a private-network address:45565 (REPLY 01a26083).
Item 4 is carried by the owner on architect-cto's recommendation.
Pixel run 2, after run 1: remove the 4 added identities (scratch repair case, the j359 pattern), then chats_menu, with_one_identity_held and both replace cases.
j377 (drain P3s): my part done 2026-12-10 ~15:30Z (7 descriptions retitled: j311 j315x3 j332 j342 j348; index line j315-step3). j152/j125/j144/j95/j96/j127/fabric-sweep/fabric-review-brief-usage have no source in my account (rust-ui-dev-02's). Close j377 with done when j376 ends (closing it mid-session forces a fresh session).
2026-12-10 16:30Z: build-run1 built OK at db818f244; both phones "no device" (stale addresses). Pixel part rerun at a private-network address:45565 (out a scratch path). A40: IP .6 pings, port closed; QUESTION 01a260c5, architect-cto asked owner (REPLY 01a260c6), sends port later. Items 1+5 cut sent REPLY 01a260c7 (live-app host peer via app's own Add page, no config provisioning; ~700 lines; asked whether add-trust-remove of a host peer is inside owner's word, and C size). Build nothing before its answer.
2026-12-10 16:29Z REPLY 01a260c9 (architect-cto): build A (host peer via app's Add page) + C1 (card share) + C3 (new conversation, source_endpoint at host); NOT C2 (desktop proves it). Host peer under a case-added identity needs no word on either phone, conditions: added identity in front while added/trusted; remove host peer+contact+conversations before removing identity; first identity's trust list/contacts/Chats rows equal before/after. B (switch case conv under row 0) needs owner's word, asked; build B, do not run. If Add page trust leaks to first identity: STOP and tell architect-cto. Measure first: host can dial phone LAN listener, how to read listen port; if not, say so before building C.
2026-12-10 ~21:00 phone time. Run 1 (Pixel, db818f244):
- Pass: Remove, each_identity, dismissed_last, opening_from_shade.
- Fail: 2 flash-line alert cases (Pixel has no flash line), shed (enqueue rate 5.21, summary shed: a real defect), dismissed-child swipe ("null swiped listener").
- INFO 01a260d3. architect-cto REPLY 01a260d4: fix the shed, rerun on both phones, then one REQUEST with plan marks (relay sentence, figure, two runs); retry the swipe slower (gesture only); answer whether the Pixel shows an alert.
Run 2 (Pixel): scratch case removed 9 added identities (4 from 12-03 + 5 left by run 1's failures; rows run in creation order). chats_menu, with_one_held and both replace cases pass. First key file: endpoint-keys/<first>.key, 204 B, mtime 12-04, unchanged. INFO 01a260d7-ish (info2).
Pixel facts:
- alert = events buffer notification_alert [key,buzz,beep,blink,politeness,mute_reason,..]; buzz=1 means alerted.
- App listens 0.0.0.0, port per process (45233 this time), uid 10292 (pm list -U also lists the .test package uid 10293, so match the right line). Port from /proc/net/tcp; the host TCP connect is open.
Uncommitted on the branch: NetworkService.kt spaced{} per notify (lastEnqueueAt), identity_change.rs settled-row swipe over 600 ms. Run 3 builds and runs them (a scratch path).
2026-12-10 17:0xZ:
- architect-cto REPLY 01a260e4: build the Pixel form of the 2 alert cases, reading events-buffer notification_alert by post key (buzz|beep|blink=1 alerted; 0,0,0+mute = considered; no record = fail; "once" = exactly one). The A40 keeps the flash line, and reads both if its buffer has them. Field-order control first on the Pixel (one alerting post, one muted). Own commit (work).
- A40 paired 17:03Z (guid adb-R58NC184E2N). Connect port unknown: mDNS empty from the VM, no open TCP port 30000-49999. Asked architect-cto (REPLY 01a260e9).
- RULE: pairing codes come from the owner in my own session, never by message.
- Item 1/5 build (A + C1 + C3 + B) dispatched to a code-medium worktree agent.
2026-12-10 ~17:30Z:
- Committed 98c252d1b (relay spaces every enqueue, 250 ms) and d76c8e34e (settled-row swipe over 600 ms).
- Run 3 Pixel: 6 pass, shed fixed; the dismissed swipe still fails on the Pixel (INFO 01a260f3).
- Run 3 A40 (a private-network address:38379): 8/9 pass; the silent case's setup focus wait (cards-title) failed and left 1 identity (INFO 01a260fd). The A40's events notification_alert is a 3-number form (not buzz/beep/blink), so it is not read there.
- architect-cto 01a260eb ruled the add route: measure the key-event paste (clipboard kept and restored) on both phones; if it fails on a phone, a debug hook ADD_ADDRESS there (same entry as the Add button, release-excluded, removed at the Slint bump).
- Slint 1.18.1 drops KEYCODE_PASTE but maps CTRL_LEFT to Key::Control, so measure Ctrl+V with `input keycombination 113 50` (no keycombination on API 30; the A40 needs a chord via KeySender).
- E2eCase clip-set/clip-restore rows added, uncommitted.
- Run 4 (a scratch path) on the Pixel: leftover removal, paste measurement, swipe node dump.
- The counterparty scaffolding is in a code-medium worktree agent (the first agent stopped on the Add-page blocker).
2026-12-10 ~17:40Z:
- OWNER'S WORD for B (REPLY 01a26103), both phones: for the switch case's length only, the host peer trusted under the first identity plus one conversation under it, both removed at the end. Read the first identity's trust list, contacts and Chats rows before and after (both reads go in the run record); if the clean-up fails, STOP and wait for architect-cto.
- Paste WORKS on the Pixel: `input keycombination 113 50` into address-field gives note=refused:grammar (empty field gives address-needed). The clip-set row needed loadLibrary made tolerant: with --no-restart the second load throws in clinit, crashing both rows. kept=false on the Pixel, so the owner's clip is overwritten and only cleared.
- A40: no keycombination; KeySender gained a CTRL_LEFT+V chord (uncommitted).
- Pixel swipe: the drag started at x=207, inside the row's alternate_expand_target (42-231) => now starts at node.left (uncommitted).
- The dump caught the owner's other notifications: keep it in scratch, never quote it.
2026-12-10 ~18:10Z. Branch commits after db818f244:
- 98c252d1b relay spacing
- d76c8e34e swipe
- 40b9b4fd2 clip rows + KeySender chord
- 4ed16fddd alert-record form
- 853bbd890..37d4c48c8: 4 counterparty scaffolding commits (cherry-picked from the agent)
- d524f9609 run record
That makes 10 work commits, 0 fixes, no PR yet.
Rulings:
- architect-cto 01a26114: the dismissed case is A40 only; do not dig into the Pixel's SystemUI.
- Route 2 (the hook) was dropped; the paste is the route.
Pixel silent case: both alert windows pass by records (after the restart only the summary is posted, twice, 0,0,0 mute 64). Its clean-up fails on both phones at the cards page focus: j378, queued.
An agent is now wiring add_host_on_phone (paste + trust) and the host card accept, giving the host a contact under the case identity. After it: run C1/C3 on both phones and B (owner's word given; read the first identity's trust, contacts and Chats before and after, and STOP if the clean-up fails). Then the PR.
2026-12-10 ~19:30Z:
- C1 MAIN ASSERTION PASSED on the Pixel: the card shared from the case identity arrived at the host with source_endpoint = that identity alone. Its clean-up failed: after delete_contact the app stays on Contacts (focus contacts-empty), not Chats.
- That left the host's address in the profile-level bootstrap-overlay.json. It was removed via the Peers page's own Remove (run 8 scratch: the overlay held exactly that one entry, Peers had exactly one row, config.yaml unchanged); the overlay now reads peers [].
- Peers are profile-level, trust is per identity.
- FOUND: the counterparty code picked FIRST rows (open_conversation, contact:, accept), which under the owner's first identity could touch the owner's data. An agent is now reworking it to pick by handle difference (handles are stable per item), B to add the address once (row 0 answers add=unchanged), and the clean-up by handle.
- Commits: 684f2f6f2/f0ec19bd2 (paste add, card accept) and 98bfdf9ed (held_handles TAB first). Do NOT run B before that rework lands.
2026-12-10 ~20:40Z:
- C1 + C3 PASS on the Pixel (618 s / 625 s), clean-up included: the first identity's reads are equal, the overlay has no host entry, the clipboard was cleared (kept=false).
- Fixes: 1188cb0ca (act only on the case's own rows, by handle difference) and 862b64e56 (held_handles retries a cycle broken by the snackbar undo).
- The leftover-cleanup tooling is a scratch path (it removes the host's a private-network address entry from bootstrap-overlay via the Peers Remove; config must be unchanged).
- Now: C1/C3 on the A40 (run9). Then B on both phones (owner's word; record the first identity's reads), then the record, then the PR.
2026-12-10 ~21:00Z:
- C1/C3 PASS on the A40 too (866/854 s, clean-up ok, cleared-unseen).
- B FAILED on the Pixel mid-loop: conversation handles are not stable across an identity switch (row 1's conversation:0 was gone, only conversation:1 showed). The clean-up did not run.
- STOPPED per the owner's condition. REPLY 01a261c2 to architect-cto: the phone holds the host in the first identity's trust (endpoint-overlay inbound/outbound), the case identity phone935873 with the host trusted, the host address in bootstrap-overlay, and per the trace a host contact + conversation under EACH identity (store encrypted).
- The proposed clean-up (via UI, rows by name, read back) waits for architect-cto. Do NOT touch the Pixel or run B again until it answers.
- The branch is at 16 work commits: open the PR now. B's fix goes as a review fix or the next branch.

2026-12-11 run 11 (Pixel now a private-network address:34557): row-0 untrust DONE (first identity's lists []), then Chats read EMPTY under front=0 though B's trace shows a row-0 conversation and saved contact; STOPPED. REPLY 01a264d4 to architect-cto asks (a) go on as ruled or (b) desktop check first whether untrust drops a conversation from Chats. Pixel holds: phone935873 trusting host, host Peers entry, row-0 host contact. CI: xtask ci failed only on automated_client flake (passed alone); suites after it unrun; gradle OK. j379 disk: REPLY 01a26232, owe a second figure after cargo clean.
2026-12-11 architect-cto REPLY 01a264d5: (b) then (a). Desktop runs answer 1 untrust drops Chats row? 2 back on re-trust? 3 contact delete removes record? If 1 yes: proceed (a), never re-trust host under row 0; if 3 leaves record say so. If 1 NO: phone read missed a row, do NOT act on Chats/Contacts, settle the read; phone935873 + Peers removal may still go. Answers go in the close record + tell if human-client-ui.md silent. My hypothesis H2: B's row-0 row was only the host's card message, read+accepted, so retention dropped it at relaunch (UiModel::conversations lists only items/stored rows). Background agent running the checks.
2026-12-11 desktop check (app-core scratch, real store, FakeNetwork): untrust NEVER drops a Chats row; relaunch does (accepted card = read, unkept -> mark_read; start listing = shown_conversations only). Contact delete leaves conversation_index + read_pairs rows (cleared only with the identity). human-client-ui.md silent on list place. REPLY 01a26511 asks architect-cto (a') finish row 0 as ruled with that statement, or (b') only phone935873 + Peers now. Scratch source copy in session scratchpad scratch_untrust_chats.rs.
2026-12-11 run 12 (a', 01a26512) PASSED on Pixel: row 0 contact deleted, Contacts/Chats/Trust empty; phone935873 removed; Peers []; config unchanged. REPLY sent. Pixel clean of B except conversation_index+read_pairs rows (unlisted, architect-cto's to rule). B held until it reaches its row-0 conversation without leaving a contact. Next: workspace tests -> PR.
2026-12-11 PR #885 opened at 93bd379e0 (16 work). Suite: 4 failures outside branch files (desktop-e2e human_app x3, pubsub x1, automated_client) all passed alone. Round-1 blind review dispatched (brief a scratch path). Then post-review, arm.
2026-12-11 #885 r1 review posted (review 6299714530): 3 P2 (F1 switch case never untrusts host; F2 no Drop clean-up in counterparty/switch cases; F3 Peers removal unverified) + 7 P3. Adjudication dispatched (brief needs range head..head + card_base b08942eac). F1 is what run 11 had to clean by hand.
2026-12-11 #885 adjudication posted (6299781152): F1-F10 all real at posted severity. Fix agent dispatched (worktree, one commit per finding, Answers: PR 885 review r1 F<n>). Then: cherry/merge its commits onto the branch, re-review 93bd379e0..newhead, post, arm.
2026-12-11 r1 fixes ff'd onto branch, pushed b2e06c87c (10 review-fix commits). Pixel run13: C1+C3 PASS on fixed code (854/866 s), clip line says overwritten, Pixel ends added=0 peers=0. Re-review 93bd379e0..b2e06c87c dispatched. Pixel at a private-network address:34557.
2026-12-11 #885 r2 re-review posted (6303294118) on b2e06c87c: F1-F10 fixed; NEW F11 P1 (Contacts handles are list POSITIONS -- cards.rs:2631 -- so failure clean-up in the switch case can delete an owner contact) + F12 P3 (clean-up 'nothing left' overclaims). Adjudication dispatched. Lesson: contact:<n> is positional, conversation/trust/Peers handles are Handles (stable per launch). Run 12's delete was safe (Contacts held exactly 1 row).
2026-12-11 F11 P1 + F12 P3 judged real (posted 6303341733). Fix agent dispatched: fail-closed rule -- act on contact:<n> only when the identity held no contact before (sole contact); F12 made-not-identified markers. Answers: PR 885 review r2 F11/F12. Then re-review b2e06c87c..new head, post, arm.
2026-12-11 #885 r3 re-review posted (6304331956) on ad70b558b: F11/F12 fixed; new F13 P2 (switch case makes host contact under an identity it already read as holding contacts, then leaves it; consent text stale) + F14/F15 P3. Risks: unread Contacts list reads as empty; no re-read of {h} before delete. Adjudication dispatched. Pixel run14 (C1/C3 at ad70b558b) running.
2026-12-11 F13 P2/F14/F15 P3 judged real (posted 6304370082). Fix agent dispatched (switch case refuses before making anything under an identity holding contacts; consent text fixed; risks 1-2: complete-read proof + re-read {h} before press). Answers: PR 885 review r3 F13.. Then re-review ad70b558b..new head.
2026-12-11 run14 Pixel C1+C3 PASS at ad70b558b (819/833 s); Pixel ends added=0 peers=0.
2026-12-11 pushed 54dfc2421 (F13 x2, F14, F15, risks 1-2; launch-time row-0 contact read added by me). r4 re-review dispatched ad70b558b..54dfc2421.
2026-12-11 F16/F17 P3 judged real (6305278822), fixed 8072509c4/8f6e9b20a, pushed; r5 re-review dispatched 54dfc2421..8f6e9b20a.
2026-12-11 r5 re-review CLEAN on 8f6e9b20a (posted 6305350592). Arm dry-run refused: 1 unresolved thread = CodeQL alert 122 (uid in assert msg, counterparty.rs:130); judging via review class before answering/resolving.
2026-12-11 CodeQL alert 122 judged not real (uid of app package, test assert), thread answered+resolved. #885 ARMED on 8f6e9b20a (16 work, 19 fix); wait-merged running. Next: next branch = run record (C1/C3 both phones, B failure+cleanup runs 11/12, desktop retention check, run13/14), plan-marks REQUEST to architect-cto; B redesign; j378.
2026-12-11 #885 MERGED fe77c9ade 20:47Z. Sent architect-cto: plan-marks REQUEST 01a266de-9097 (relay sentence, 5.21 figure, run 3 both phones), INFO 01a266de-d433 (C1/C3 runs 13/14) + correction INFO 01a266df (run 13 = 823/812 s, not 854/866 which are A40 run 9). New branch develop-qzapp/rust-ui-dev-01/docs/j376-run-record: 5608ab12d run record (1 work, pushed, no PR). Commits here need a 'Kind: work' trailer. Still: B redesign/answer, j378, j379 close, j377.
2026-12-11 architect-cto marked plan 30 (note 2026-12-11 (iii), commit 2007fcd5b on its branch). Its readings: C1/C3 not run as merged (true), silent case clean-up fails both phones (true), Remove first Pixel record = run 1 not run 3 (corrected, REPLY 01a266eb).
2026-12-12 QUESTION 01a2687e to architect-cto: B cannot run as built (Handles::retain drops undrawn keys -> new handles after switch; contacts positional). Options: (a) host sends plain message (no card/contact) + ui-slint keeps handles per held identity across switch; (b) carry B to owner; (c) other. B held, nothing built until answer.
2026-12-12 architect-cto REPLY 01a2687f: (a) go. Close record on #891 carries B as held. View change conditions: 1 behind identity's kept handle resolves to nothing for an act (test); 2 keys go on identity remove/replace and when conversation leaves store list (test); 3 nothing visible/trace changes. B under 01a26103 + 01a261c3 conditions: no card no contact, reads in record, stop on clean-up fail, Pixel first; if plain message not cleared by hide+read-not-kept on phone, STOP before A40.
2026-12-12 redesign landed on run-record branch: 29fd430c0 ui-slint IdentityHandles (handles per identity, stable across switch), 35a820b1e B via plain text (no card/contact). Run 15 script a scratch path: gradle APKs + install -r, Create, B, remove added if pass, relaunch row0 Chats read. Building.
2026-12-12 OWED to ux-designer-01 (REQUEST 01a268f2): at Pixel release, tell them + build debug APK of origin/main (>=3a79fd896) with my debug key (SHA-256 18:F3:9A:B0...B5), send path/commit/signer. REPLY 01a268f4 sent saying I hold the phone.
2026-12-12 ~08:05 run15: Pixel unreachable at a private-network address:34557 (no route); asked owner for new address; INFO 01a26921 to ux-designer-01. Building main APK a2d148513 in a scratch path worktree -> ~/apks/interweave-main-a2d148513-debug.apk for ux-designer; remove worktree after.
2026-12-12 main APK delivered to ux-designer-01 (REPLY 01a26942): A host scratch path, signer 18f39ab0...23b5; worktree removed (6.9G). Still waiting for owner's Pixel address; run15-inner.sh ready (serial inside needs editing if address changes).
2026-12-12 j376 paused (waits Pixel address); j378 active: agent fixing cards-title first focus lost after endpoint-list rebuild, on run-record branch. Branch now: 5608ab12d record, 29fd430c0 ui-slint handles, 35a820b1e B plain text, 49c78906e silent_daemon clock (devex OBSERVATION 01a26944, REPLY 01a26949).
2026-12-12 run15 Pixel: B FAILED at removals (row1 Chats still listed after hide); clean-up left host Peers row (Peers handles not stable: my miss) + phone98459. STOPPED; OBSERVATION 01a26b75 to architect-cto asks word to clean (identity, Peers row, relaunch reads). INFO to ux-designer-01: Pixel released with leftovers.
2026-12-12 run16 STOPPED at (1): my alias regex [a-z]+[0-9]{6} too strict (unique_name = stem + secs%1e6 unpadded -> 1-6 digits; phone98459). Nothing removed. Asked architect-cto (REPLY) to rerun with {1,6} + exact list check.
2026-12-12 run16b PASS: phone98459 removed, host Peers row removed (config same), relaunch row0 chats/contacts/trust empty; overlays: first identity only, peers []. Reads sent REPLY 01a26b7d to architect-cto; Pixel handed to ux-designer-01 (INFO 01a26b7d-9106). Alias check fixed to {1,6} in all scratch scripts. TODO run record: run 15 (both candidates not checked), run 16, six-digit note. B held: find why row1 hidden convo stayed listed + make Peers handles stable.
2026-12-12 reply-only jobs answered, close at j376 end (done each): j379 (REPLY 01a26232+01a264d5), j380 (01a267ac), j381 (01a26942 APK), j382 (01a26b7f adb connect ok), j383 (fold, 01a26b8f-9d2a). j382 note: Pixel connects from my login 18:23:40Z; ux-designer-01's failure is per-login (likely its adb key).
2026-12-12 ~20:10Z HANDOVER to a fresh session (ADR-037 rule 3 blocked the commit here: this session worked j378). Saved as a scratch path (worktree restored clean so switch could run; git apply it): run record gains "Run 15" and "Run 16" sections + the switch-case bullet in "Still on no phone" updated (run 15 at 49c78906e, both candidates not checked; run 16 first attempt stopped on the six-digit check, which guarded only run 12's phone935873 removal; 16b pass). Fresh session: read the diff, commit it as "device-runs: the switch case's second failure and its clean-up" with trailer Kind: work, push. Branch then has 5 work commits, no PR (minimum 8). Next: B's two blockers (why row 1's hidden conversation stayed listed in run 15: second delivery via send_until_taken vs hide not applying; Peers row handle not stable across a switch -- extend IdentityHandles-like keying to Peers), then a Pixel rerun under 01a26103/01a261c3. Close j379-j383 with fabric-jobs done at j376's end. Inbox watch must be re-armed in the fresh session.
2026-12-12 ~21:00Z fresh session: run-record patch committed ad8726496 (Kind: work) and pushed with the main fold 17ca99d20; branch 5 work, no PR. Two worktree agents dispatched: (1) DIAGNOSIS of run 15's hidden-row-still-listed (app-core scratch, real store; inputs in a scratch path: run15-app-trace.txt = interweave lines only, run15-case-output.txt, scratch_untrust_chats.rs). Lead: UiModel::conversations windowed mode lists any conversation the store still holds a row of, hidden or not. (2) FIX: Peers row_handles retain only on a read list (rows are profile-level) + not acting between switch and render; block_handles -> IdentityHandles (per-identity trust, same class as 29fd430c0). After both: cherry-pick, Pixel rerun of B under 01a26103/01a261c3.
2026-12-12 ~21:30Z DIAGNOSED run 15 cause 1: product defect, not the case -- UiModel::conversations windowed loop (model.rs ~1547) ignores hidden; hide_conversation only marks held items; so Hide conversation never leaves Chats in windowed mode (Android always). Repro with no switch/untrust: A scratch path + output. Fix agent dispatched (ui-model session hidden mark, cleared by Undo and arrival). INFO 01a26c02 to architect-cto. Peers handle agent still running.
2026-12-13 ~01:30Z both fix agents had stalled 4.5 h on a Bash heredoc write; stopped, resume failed (worktrees gone); redispatched fresh with their readings: Peers (rows AddressHandles retain-on-read + acting, blocks IdentityHandles, bound MAX_BOOTSTRAP_ADDRESS_ROWS=64) and hide (Summaries.hidden map, cleared by arrived/Undo/re-base, offer guard on store unread/kept).
2026-12-13 ~02:30Z hide fix landed f4fa3fc1a (pushed; agent commit 64978e9be minus its edit of human-client-ui.md 6, which is architect-cto doc): proposed text sent REQUEST 01a26cfc; also flagged list_channels may re-list a hidden channel conversation (unchecked). Single-message hide of last shown message fixed too. Branch 6 work. Peers agent (redo) still running.
2026-12-13 ~02:45Z architect-cto REPLY 01a26cfe: ruled yes; their texts (6 bullet + new 13 bullet) committed as authored ba259a7c4, pushed (7 work). Channel re-listing: theirs says a re-list from joined channels would be my defect, measure; channel-with-no-row listed => question to them with the case. Hide-not-offered-on-evicted: no change. Channel measurement agent dispatched. B condition unchanged: fix, blind review, then run.
2026-12-13 ~03:00Z channel measurement (scratch a scratch path): Hide offered on joined channel with read post, list_channels re-adds it (both modes), snackbar lies; joined channel with no row is listed. QUESTION 01a26d07 to architect-cto: (a) no Hide on joined/configured channel [recommended] or (b) honour mark; does case 2 change bullet clause 1. Build nothing before answer.
2026-12-13 ~03:10Z architect-cto REPLY 01a26d09: case 2 clause committed as authored 08c7c7e1c (pushed, 8 work). Case 1 (Hide on channel) unruled: design 5.3 says (b) today, ux-designer-01 asked with recommendation (a); build neither; name it as open item in the PR body.
2026-12-13 ~03:20Z DECISION 01a26d0b: (a) ruled (ux-designer-01 REPLY 01a26d0a). Whole texts 1+2 committed c522b4214 (pushed, 9 work). PR body must name ux-designer-01 j289 design-note commit as OWED. Code agent dispatched: conversation_hide_offered refuses joined/configured channel, tests both modes, left channel still hides.
2026-12-13 ~03:40Z Peers fix cherry-picked 223e0e719 + 98dff2473 (pushed, 11 work). Design note commit for PR body: b4e428190 on develop-qzapp/ux-designer-01/feat/j291-commit-join-leave-5-3-acceptance (INFO 01a26d0d), not j289. Channel code agent running. Next: fold main? then blind review, then Pixel B.
2026-12-13 ~04:00Z channel commit cherry-picked b15584fb8 (pushed, 12 work; agent bb0d10cc9). Predicate channel_standing(c).is_some_and(!listed_while_held) = Joined/Settings/NotJoinedNow. Left-channel test "leaves list" vacuous (left read-only channel not listed): name in PR. Main not moved. xtask ci running on b15584fb8 -> a scratch path. DO NOT edit tree while it runs. Next: owed-supply, open PR (body: run record, fixes, design b4e428190 owed/followed, open items), blind review, Pixel B.

- 2026-12-13 04:4x: xtask ci on b15584fb8 rc=1, only human_app 7 load timeouts (Undo/clipboard deadlines). Folded origin/main as 15dab2635 (not pushed yet); rerun log a scratch path. Next: push, owed-supply, PR, review, Pixel B.
- 05:5x post-fold human_app: same 5 snackbar-Undo cases fail (+codes clipboard, identities_remove_live); main CI 2f318a13 PASSES them. Control pending: same case on origin/main locally (bu0n7a0b9 runs branch case alone).
- 08:4x devex-tooling asked about 49c78906e (silent_daemon fix) for j426/#893: told them it rides j376 PR; send them the PR number when opened.
- 09:0x PR #903 opened (12 work); review r1 dispatched (brief a scratch path, range 2f318a13..15dab263); host AT-SPI OBSERVATION 01a26e94 to devex; main control FAILED same => host fault.
- 09:3x review r1 posted (6318921136): F1 P2 Peers handle dropped on switch to older-read model (valid, fix agent dispatched: retain only on change under same front); F2 fixed da5cb4798 (local, unpushed); F3 docs in agent. Plan BOTTOM-UP:11478 same stale contact-refusal claim = architect-cto's, tell them. R1/R2 risks to note in PR.
- 2026-12-13: architect-cto's plan fix 56d300f62 (REQUEST 01a26f26, job j386) merged unrebased into the j376 branch as 8d7ec3888, not pushed yet; it goes up with the F1/F3 fix. Close j386 with done once it is pushed, with j377 and j379-j384.
- 12:0x F1/F3 fix pushed 49877d996 (Answers: #903 r1 F1, F3): drawn() keeps keys + last front's list on first render after a switch (bound 2 lists, local), mutations m1-m3 each caught. Agent's draft (no retain on first render) was unbounded across fronts drawing once. r2 re-review dispatched, brief a scratch path (needs card_base + previous_findings in yaml). j387 queued: contact snackbar Undo missing from AT-SPI under load (devex 01a26f2a).
- 12:3x #903 r2 (6319666051: F4/F5 P3 docs, fixed 1d1198688) and r3 (6319681852: clean) posted. Run 17 (Pixel a private-network address:34557, APK 1d1198688) started 12:37Z detached (setsid; a background Bash dies at 10 min), out a scratch path. Found and killed a stray adb server of mine on 5037 from 12-10 18:02 (no device). Record: R1 of r3 -- 'both causes answered' overclaims cause 2 (redelivery); word it from run 17.
- 13:00Z RUN 17 PASS on Pixel (switch 895 s, create 69 s, remove-added 55 s, relaunch chats empty; all reads empty; overlays as before). Record 88bb67e7b pushed (14 work, 3 fix). REPLY 01a26f7b to architect-cto (asks: A40 run before arming, or arm with A40 carried); INFO 01a26f7b-5635 to ux-designer-01 (Pixel free, now 1d1198688 debug APK). r4 re-review of 1d1198688..88bb67e7b dispatched. Detached-run pattern: setsid nohup + background until-grep wait (590 s), re-armed.
- 13:0x A40 unreachable (ping ok, no adb port 30000-49999): carried by name (01a26f7c rule), record f1eff7bdb+c6abd9e26. r4 posted 6319925711 (F6 P3 'during the case' overclaim) -> fixed 67d9ab35c (16 work, 4 fix); r5 dispatched. cargo clean: 102 GiB j376 + 14.8 GiB agent worktree, /home 94->77%; REPLY 01a26f82 to fabric-coordinator (j384). After r5 clean: ask architect-cto for the arming word (they read head + posted review).
- 13:15Z r5 CLEAN posted 6319954599 on 67d9ab35c (16 work, 4 fix). PR body updated (run 17, fixes, snackbar now mine j387). QUESTION 01a26f88 asks architect-cto for the word to arm at 67d9ab35c once CI green (dry-run passes). Pending follow-up for a later branch: identity_add.rs reads() doc says 'Chats again at the end' but reads Chats once (r5 pre-existing note).
- 13:20Z architect-cto AUTHORIZES #903@67d9ab35c (REPLY 01a26f8b-5352-7caf-8afe-70157cf9df6d): arm once required checks green, --authorization that id; this head only. After merge: send architect-cto the merge sha (they restate plan (iii) 'run on no phone since' -> run 17 Pixel pass, no A40).
- 13:45Z #903 ARMED at 67d9ab35c (queued 1; all 5 required + desktop hooked pass; arm said no authorization needed by count rule). wait-merged running. Then: merge sha to architect-cto; fabric-jobs done j376 + j377 j379-j384 j386; switch (j385 / j387 next).
- 2026-12-13 ~14:00Z j376 DONE: #903 merged f73b83aa3 (16 work, 4 fix; 5 review rounds). Side jobs j379-j384, j386 done by reply/PR; j377 stays queued (memory P3s, drains frozen). Merge sha sent to architect-cto (REPLY 01a26fc0-8dd2), clock fix on main told to devex (01a26fc0-f70d). Open from j376: j387 (contact snackbar Undo/AT-SPI), identity_add.rs reads() doc 'Chats again at the end' overclaims (next android-e2e branch), A40 switch case carried by name.

*References: release-phone-after-testing*

*Observed 2026-12-10 (rust-ui-dev)*
