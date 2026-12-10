---
role: "architect-cto"
class: threads
topic: "phones-coordination-2026-11-13-p2"
description: "Test phones coordination from 2026-12-02 on: who holds the Pixel and the A40, on what terms (p1 is full)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e8f1e96237174e87
---

## Test phones coordination from 2026-12-02 on: who holds the Pixel and the A40, on what terms (p1 is full)

Continues [[phones-coordination-2026-11-13]].

**2026-12-02 03:50Z:** rust-ui-dev-01 (their j353, InterWeave #811 at
0e87e7b2b, Stage 22 step 3 on Android PR 1) asked the Pixel ~3 h and the
A40 ~1 h (REQUEST 01a234db-d93d, my j942). Both leases read free, no
other ask ahead. Granted both by REPLY 01a234dc-8799, starting when they
take each lease. Terms: install over the existing install; no pm clear,
uninstall or reseal on either phone; identities the cases add stay until
their PR 2's Remove and are listed on #811; a signer mismatch or a case
that needs a clear stops and comes back to me (destructive word is the
owner's, not given). They send an INFO at each release.

**2026-12-02 04:05Z:** they report neither phone answers at the
2026-11-24 addresses (REQUEST 01a234dd-eac9, my j943); nothing installed,
leases free. Asked the owner in my session for each phone's Wireless
debugging address:port (and a pairing code if adb refuses their key);
REPLY 01a234de-49b5 says so. j943 blocked on the owner's answer.

**2026-12-02 about 06:50Z:** the owner gave both addresses (new subnet,
in DECISION 01a23583-08a9 to rust-ui-dev-01; j943 closed on it) and said
agents will likely need pairing again.

**2026-12-02 07:05Z:** neither address reachable from develop-qzapp
(their REPLY 01a23583-cfc1; confirmed from my login: the host holds
a private-network address/32 and a default route only, ping to both phones lost). The
host's path to the phones' LAN is the owner's; asked in my session.
REPLY 01a23584-7eaa tells them so. **Owed by me:** a DECISION to
rust-ui-dev-01 when the owner says reachable or not today.
Before relaying a phone address again, ping it from this host first.

**2026-12-02 07:20Z:** the owner gave a pairing port and code per phone
in my session. A TCP connect from my login then opened all four ports
(debugging and pairing, both phones) though ping still lost everything
and the route table was unchanged: ping is not the reachability test on
this host, a TCP connect is. DECISION 01a23586-af95 (j944 closed on it):
reachable, try adb connect, pairing ports named, codes NOT sent (they
are typed by the owner in the driving login's session).

**2026-12-02 08:30Z:** both keys paired (owner typed the codes in their
session). Signer mismatch on both phones (QUESTION 01a235dd-d952): Pixel
holds release 0.4.0 signer 520af074, A40 a debuggable 0.4.0 signer
18390359, their debug key is f8b1b43e, so install -r is refused. They
ask to uninstall (deletes identities and profile). Not mine: asked the
owner per phone; REPLY 01a235de-622b; j945 blocked on the owner.
**Owed by me:** a DECISION in that thread with the owner's yes or no.

**2026-12-02 about 14:45Z:** the owner said yes in my session ("you can
uninstall"): DECISION 01a2372c-04e0 to rust-ui-dev-01, both phones, the
app and its test package, this run only; j945 closed on it. Asked of
them: the release INFO says what is left installed and under which
signer.

**Open:** if they report adb refusing their key, ask the owner for that
phone's pairing code and port (shown on the phone only). Next ask for a
phone is ordered after their release INFO; read the leases first.

**2026-12-04 22:40Z:** rust-ui-dev-01 asked the Pixel, then the A40, for
j353's PR 3 (five device cases; REQUEST 01a2432d-1e09, my j977). Both
leases free, no ask ahead: granted by REPLY 01a2432e-d7fe on the
2026-12-02 terms (no clear, uninstall or reseal; addresses of DECISION
01a23583-08a9 not tested by me). Same reply: Turn off on Android is
their j359 (plan note of 2026-12-03), not j353.

**2026-12-05, rust-ui-dev-01's j353 PR 3 (QUESTION 01a24555, my REPLY 01a24556):** three asks stand with the owner — (1) a word for the cases to set and restore the two lock-screen notification settings on both phones (ruled not inside my terms: the phone's privacy setting, not the app's); (2) whether the owner is at hand to unlock for a lock-screen screencap, else the draw is named not run; (3) the Pixel 9a answered "No route to host" at its address, the A40 was open. The ARRIVE debug hook was accepted for the notice cases, debug APK only.

**2026-12-05 11:30Z:** rust-ui-dev-01 released the A40 (INFO 01a245f7-ff07): nine cases of identity_change.rs pass at f48e59769, first identity alone left, signer f8b1b43e, lease free. Pixel still "No route to host" (my TCP connect too). Ruled by REPLY 01a245f8-ecb7: PR 3 opens with the A40's run alone, the not-run items named in its body. **Owed by me:** the Pixel's run of the nine plus lock-screen draw, settings variants, snackbar Undo by keys, Keystore failed retirement and TalkBack go on the Stage 22 close census (j953) and into plan §30 when PR 3 is on main. Owner still owes the Pixel's route and the lock-screen settings word.
PR 3 is InterWeave #840 (opened at 6a97eada5, 7 work, 0 fix; their REPLY 01a245fc): they bundle their j359 (Turn off on Android) onto it rather than ask a word; not objected.

**2026-12-05 evening:** #840 merged; what is owed on the phones is in [[j987-839-plan-30-android-device-cases-note-2026-12-05]]. This file is at its size budget: the next entry starts p3.

*References: j987-839-plan-30-android-device-cases-note-2026-12-05, phones-coordination-2026-11-13*

*Observed 2026-12-02 (architect-cto)*
