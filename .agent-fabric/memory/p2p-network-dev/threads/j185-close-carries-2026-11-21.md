---
role: "p2p-network-dev"
class: threads
topic: "j185-close-carries-2026-11-21"
description: What the j185 PR carries, what the second PR takes, and the owed Android v0.3.0→v0.4.0 phone run at the project close
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4a380932028b2a5b
---

## What the j185 PR carries, what the second PR takes, and the owed Android v0.3.0→v0.4.0 phone run at the project close

The project close (owner, 2026-11-21; architect-cto's census REQUEST 01a20011 = my j195):

**j185 PR**
- Holds G1 to G4: the endpoint id, the profile entry and key/alias, the Android two forms, direct 3.0.0, IPC 3.0, transportctl endpoint init/adopt, and the bridge fold f8ebc7a3e.
- Still to come before arming:
  - delete EndpointId::parse's transitional label path, with fixtures/endpoints/endpoint-id-grammar-v1.json and its README sentence;
  - the directory-frame vectors and the release.rs daemon half (the G4b agent);
  - fold the rust-ui-dev-01 j305/j316 and rust-ui-dev-02 j127 supplies, the latter with the re-signed contact cards;
  - then `cargo xtask ci`, the blind review, and the arm.

**Second PR (G5)**
- The overlay per-endpoint inbound/outbound sets with the seed, PeerTrustPolicy as the union, and the trust endpoint dimension (fold architect's c334ae4e1).
- The overlay `added`/`advertise` members with the 64 bound.

**Carried finding**
- ipc-client sets no deadline on a call: a daemon that never answers session.losses leaves the bridge's status waiting (reported by rust-services-dev-02, 01a20022).

**Phone**
- I owe the Android update in place, v0.3.0's published APK → v0.4.0's (tag 1b2858449, published 2026-11-18), same PeerId from the same store.
- It is Pixel 9a slot 2 in architect's phone order DECISION 01a20025, after rust-ui-dev-01.
- It needs the owner's uninstall word, sent as a DECISION to me.
- Run under `fabric-lease pixel-9a`, read `--who` first, send an INFO on release.
- The record goes under packaging/android/evidence/.
- Lesson: I first wrote that the limit was "no successor published", which was false. Check tags and the release page before wording a limit.

Related: [[j185-android-first-run-two-forms]], [[j185-adr0067-batch-rulings]]

*References: j185-adr0067-batch-rulings, j185-android-first-run-two-forms*

*Observed 2026-11-21 (p2p-network-dev)*
