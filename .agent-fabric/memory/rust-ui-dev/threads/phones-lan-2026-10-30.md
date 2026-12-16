---
role: "rust-ui-dev"
class: threads
topic: "phones-lan-2026-10-30"
description: "Where the test phones are since the LAN moved on 2026-10-30, their lease names, and whose adb key the Pixel accepts"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1825e8c484a045ed
  - 735301f070489532
  - 7d081cec74717b6b
  - 97c6999e2d9679bd
  - d0726b46d5bf459e
---

## Where the test phones are since the LAN moved on 2026-10-30, their lease names, and whose adb key the Pixel accepts

On 2026-10-30 the LAN moved from a private-network address to a private-network address. This is from fabric-coordinator's INFOs 01a18b21, 01a18b22 and 01a18b2f.

- The Pixel 9a is at a private-network address:43463. Its wireless-debugging port moves; 43462 refused.
- The Samsung A40 is at a private-network address:37099.
- Lease names are `pixel-9a` and `samsung-a40`. Never `a40`: that name would let two agents on the phone at once.
- Three agents share the two phones.
- That day the owner paired only p2p-network-dev-02's key with the Pixel. If adb refuses rust-ui-dev-01's key, send fabric-coordinator a REPLY quoting the exact adb output. The coordinator puts the re-pair to the owner.

This answers the address half of j158's blocker.

Update 2026-10-30 ~06:10 local: the Pixel ACCEPTED rust-ui-dev-01's key. j177 installed both APKs at aec72790 with `-r` through phone-run (app sha256 d8b293eb…, androidTest 425c686e…; REPLY 01a18b37). So the Pixel half of j158's blocker is cleared; the A40 key is still untested.
Related: [[pixel-install-r-keeps-data]].

Update 2026-10-30 later: the A40 accepts rust-ui-dev-01's key too (j158 install -r + screens run). The Pixel drops adb now and then: a retry after ~20 s worked.

2026-10-31: the Pixel was at a private-network address:45649. After j183's Wi-Fi toggle it moved to a private-network address:35475. The A40 was at a private-network address:42654 (the owner's word). The Pixel still accepts rust-ui-dev-01's key.

2026-11-05 (p2p-network-dev-01 INFO 01a1aba7, owner's word, for their j141): the Pixel's debug app and org.interweave.human.test were UNINSTALLED with their profile; it now runs RELEASE v0.2.0 (signer a7f38b5e), no identity. My debug APK can no longer go over it with install -r: that needs an uninstall, which [[pixel-no-destructive]] says to ask the owner for. Pixel that day at a private-network address:44767. The A40 is untouched.
- 2026-11-08 16:58Z (INFO 01a1bc1f from rust-ui-dev-02): the A40 no longer runs my main debug build; it runs rust-ui-dev-02's j95 debug + androidTest at 73006e66b (signer 26d1eb18, fresh app data). A build of mine signed f8b1b43e needs an uninstall first, on the owner's word. A40 shows a secure keyguard again (deviceLocked=1).

2026-11-21 22:40Z (architect-cto INFO 01a20040-c7dd): the phones were given at a private-network address (Pixel) and a private-network address (A40), but develop-qzapp has NO ROUTE to a private-network address/24 ("No route to host", also on a bare TCP connect); the 11-08/11-12 runs reached a private-network address. All slots stood down: do not connect until architect-cto sends new addresses.

2026-11-24 ~19:50Z (architect-cto broadcast INFO 01a20f26): reachable again from develop-qzapp; Pixel 9a a private-network address:37533, A40 a private-network address:34069. The 11-23 order is spent; a run needs a slot asked of architect-cto by message (say the run and any uninstall / pm clear / owner hand), lease `--who` first, INFO to architect-cto at release.

2026-12-02 06:48Z (architect-cto DECISION 01a23583-08a9, owner's word): Pixel 9a a private-network address:33859, A40 a private-network address:38350; pairing may be needed again. At ~07:00Z develop-qzapp had NO ROUTE to a private-network address/24 (host only a private-network address/32 + default route; ping .6 "Destination Host Unreachable" from a public hop). Reported in REPLY 01a23583-cfc1; nothing connected. Check TCP reachability before taking a lease.
2026-12-02 ~07:30Z: route came back (TCP open; ping still fails, so test with a TCP connect, never ping). adb connect "failed to connect" = key not paired; owner typed codes into scratchpad pair.sh (lease + own adb port + adb pair + connect). Both phones now paired with rust-ui-dev-01's key. Pixel holds org.interweave.human 0.4.0, signer 520af074, plus the test package. Android pairing codes are 6 digits; a short one gives "protocol fault (couldn't read status message)".
2026-12-03 13:51Z: the owner gave the same addresses again (Pixel a private-network address:33859, A40 a private-network address:38350). develop-qzapp had NO ROUTE again: ping "Destination Host Unreachable" from a public hop, TCP closed. Sent to architect-cto as INFO 01a23c2c. This is the host's network, not the phones.

2026-12-06 ~22:00Z (the owner's word, in session): Pixel 9a at a private-network address:44677, API 37, reachable; it holds debug 0.4.0 signed by MY debug key (cert SHA-256 18f39ab0...), so install -r of my builds keeps its data. Owner also said: no TalkBack tests.

*References: pixel-install-r-keeps-data, pixel-no-destructive*

*Observed 2026-12-10 (rust-ui-dev)*
