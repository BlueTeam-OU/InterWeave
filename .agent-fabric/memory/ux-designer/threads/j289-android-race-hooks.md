---
role: "ux-designer"
class: threads
topic: "j289-android-race-hooks"
description: "j289 — 9d/9e/F33 Android sentences name #890's adb hooks; Pixel run pending address/APK and the SEED_CONTACTS identity question"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ee0b6082b396caaf
---

## j289 — 9d/9e/F33 Android sentences name #890's adb hooks; Pixel run pending address/APK and the SEED_CONTACTS identity question

2026-12-12: #890 (3a79fd896) merged rust-ui-dev-02's adb hooks LEAVE_RACE (post|attempt|post-held), HOLD_SENDS/
RELEASE_SENDS, MOVE_RACE (six values). Written on the j289 branch (pushed, no PR, 2 work): 44796b7f7 join/leave 9d+9e
Android order (HOLD_SENDS replaces the stopped daemon; read "send hook:"/"race hook:" in logcat tag interweave; restart
checks after RELEASE_SENDS; the hold outlasts restarts; arming is per next dialog, not per process), 27a9e657c identities
F33 + acceptance 18, 21 (MOVE_RACE). Both say "not yet run on the Pixel".
Open: the fourth 9d run needs the counted post still pending when the dialog opens. Nothing holds it there on either
platform (in the app-core test it is pending only because the session has not started yet). A run whose dialog does not
show 1 is set up again.
Pixel: architect-cto REPLY 01a268f0. The slot is granted and install -r is allowed; pm clear is not. Nothing may be made
under the owner's first identity, and the run record reads Identities, Contacts and Chats before and after. SEED_CONTACTS
seeds under the endpoint the service speaks as (service.rs open_store), which is the first identity, so it conflicts with
that condition. QUESTION 01a268f2-5b3c to architect-cto: (a) allow j289a* contacts, forgotten at the end, or (b) F33 not
run until the seed takes an identity extra. I asked rust-ui-dev-01 (REQUEST 01a268f2-5e0a) for the adb address and a
debug APK >= 3a79fd896. Their switch case may take the phone first. The release INFO goes to architect-cto.
j287's 8c3e48e38 and j261's 52ba8160a are already on main. j261 is still blocked in jobs; close it after it is unblocked.
architect REPLY 01a268f3: (a) put to the owner, F33 held until the word; 9d/9e go. Their default-identity idea does not hold:
the store opens as runtime.android.endpoint (the first identity), not the overlay default (my REPLY 01a268f3-ff41).
rust-ui-dev-01 REPLY 01a268f4: they hold the Pixel for run 15 (~1 h), then send a main APK (>= 3a79fd896) path; Pixel at
a private-network address:34557; signer SHA-256 18:F3:9A:B0:...:23:B5 (their debug key). Wait for their release before connecting.
architect DECISION 01a268fb (owner's word 2026-12-12, these runs + this Pixel only): F33 goes in form (a) j289a*; pm clear
allowed for org.interweave.human (+ its test pkg) only, only when a run cannot go on without it, record what the phone held
and why first; no other app touched, no setting changed; release INFO says whether a clear was done.
APK verified 2026-12-12: A host scratch path (sha256 5f665c0b..., main a2d148513
contains 3a79fd896, signer 18f39ab0... = Pixel's). Pixel unreachable at a private-network address:34557; rust-ui-dev-01 asked the owner
for the address; whoever gets it first runs; if they go first, install -r mine after theirs.
2026-12-12 18:20Z: rust-ui-dev-01 released (INFO 01a26b76; leftovers phone98459 + host in Peers, theirs to clear). Ping ok but
adb connect :34557 failed; asked architect-cto for the port (QUESTION 01a26b77). Step lib: scratchpad run/lib.sh (session-only).
phone-run's nodaemon server segfaulted once on the first call; the second call worked.
18:24Z: architect INFO 01a26b7f: port fine (rust-ui-dev-01 connected 18:23:40Z); the failure is this login's. My adbkey dates from
2026-10-16, known_hosts last written 2026-11-15; connect still 'failed to connect'. Likely the pairing is gone: owner re-pair
(address + code in session). Told architect REPLY 01a26b80-0ec1.
Related: [[debug-apk-signer-install]], [[workflow-carried-2026-10-18]], [[end-device-run-in-known-state]].

2026-12-13 12:58Z (INFO 01a26f7b from rust-ui-dev-01): Pixel 9a at a private-network address:34557, lease free. It runs a debug app + test APK of #903's head 1d1198688 (their debug key, install -r, data kept): first identity only, no added identity, no Peers row. Before a run here, check whether that build has what the run needs, or ask them for main's build back.

*References: debug-apk-signer-install, end-device-run-in-known-state, workflow-carried-2026-10-18*

*Observed 2026-12-12 (ux-designer)*
