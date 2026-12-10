---
role: "p2p-network-dev"
class: solution
topic: "j185-android-first-run-two-forms"
description: "ADR-0067 Android config.yaml has two marker forms moved by three whole-file writes; clients that resolve aliases read no key file"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 43c6be17ccae1d7a
---

## ADR-0067 Android config.yaml has two marker forms moved by three whole-file writes; clients that resolve aliases read no key file

Architect-cto's ruling of 2026-11-21 (REPLY 01a1fe2d-09de, which replaces points 3 and 5 of 01a1fe2a-6087):

- **Two forms.** The Android first-run config.yaml has two forms. Both open with EMBEDDED_DOCUMENT_MARKER.
  - Form 1 has no endpoint entry, no runtime.android.endpoint and no default. `load` accepts it, and the embedded start refuses it as `ConfigError::AndroidNoIdentity`.
  - Form 2 is form 1 plus one entry: `key: <id>.key`, `alias: human`, `advertise: false`, runtime.android.endpoint <id> and default `human`.
- **Three moves.** Each one replaces the whole file, and they are the only config.yaml writes on Android.
  - M1: absent → form 1, by provision_embedded, before Welcome.
  - M2: the earlier release's `- id: human` marker document → form 1. Same call; it reads no key.
  - M3: form 1 → form 2, by provision_identity(paths, &id), after the key is sealed.
  - A document without the marker is never replaced.
- **runtime.android.endpoint** takes an id only and has no default.
- **Ownership.** The writers and load are p2p-network-dev's. The calls and the Keystore mint are rust-ui-dev-01's (j316).

A second ruling (REPLY 01a1fe70, via rust-services-dev-02's j84 REQUEST 01a1fe71 = my j190):
- A client that resolves an alias reads no file under endpoint-keys/ and writes nothing to the profile, not even the overlay's normalising rewrite.
- Hence ProfileConfig::load_document (keyless) and a read-only overlay reader. Header reads and EndpointKeyMismatch belong to the daemon's and the embedded host's load only.

Related: [[j185-adr0067-batch-rulings]]

*References: j185-adr0067-batch-rulings*

*Anchors: `crates/config/profile-config/src/provision.rs::EMBEDDED_DOCUMENT_MARKER`*

*Observed 2026-11-21 (p2p-network-dev)*
