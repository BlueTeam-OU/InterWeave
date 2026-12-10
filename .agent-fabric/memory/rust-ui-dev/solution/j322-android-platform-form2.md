---
role: "rust-ui-dev"
class: solution
topic: "j322-android-platform-form2"
description: "DELIVERED j322 — android-platform host tests start on form 2 via tests/common::provision_first_identity (M3); for/ head 81b5b5adb; clippy fix of 5e9a7590c"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4a7b54fbcf9a1b5d
---

## DELIVERED j322 — android-platform host tests start on form 2 via tests/common::provision_first_identity (M3); for/ head 81b5b5adb; clippy fix of 5e9a7590c

Since j185 (ADR-0067, ruling 2026-11-21) the embedded start refuses form 1
as `AndroidNoIdentity`. A host test that starts the Service must run M3:
`provision_profile` (form 1), `profile_config::endpoint_key::mint_filesystem`,
`provision::provision_identity` (form 2). In crates/human/android-platform
that is `tests/common/mod.rs` `provision_first_identity(dir, profile) -> EndpointId`
(commit 2418c00cf). A case that leases or sends to the human endpoint uses
THAT returned id, not `test_support::endpoint_keys::endpoint_id("human")`;
a test that needs a fixed id writes `embedded_identity_document(profile, &id)`
itself (stop_drain, 81b5b5adb). Endpoint entries are `key: <id>.key` +
`alias:`; `- id:` is refused EndpointIdNotDerived. Form 1 has no
`runtime.android` block, so a test editing that block needs form 2 first.

Lesson: run `cargo clippy --all-features --tests -D warnings` before pushing
a for/ supply — 5e9a7590c shipped an item-after-statements and a
similar-names error that p2p-network-dev-01 had already folded (fixed 3209734e9).

Delivered on develop-qzapp/rust-ui-dev-01/for/p2p-network-dev-01/parse-derived-callers
6f184382d..81b5b5adb, REPLY 01a20593 to p2p-network-dev-01.

For queued j326: language-culture-en REPLY 01a2058a corrects its 01a20589 —
at #738 9b698953a IdC1Point5 is "Your words restore only your PeerId. They do
not restore your contacts, trust, settings, messages or the name and photo of
any identity." (not "this app's PeerId"); IdR1Settings has the same text.

*Anchors: `crates/human/android-platform/tests/common/mod.rs::provision_first_identity`, `crates/config/profile-config/src/provision.rs::provision_identity`*

*Observed 2026-11-22 (rust-ui-dev)*
