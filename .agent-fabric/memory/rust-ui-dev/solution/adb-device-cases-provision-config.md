---
role: "rust-ui-dev"
class: solution
topic: "adb-device-cases-provision-config"
description: "android-e2e cases built on AdbDevice (human_chat, paths, ...) provision their OWN config.yaml over the app's profile; never use one as a setup step for a person-made profile"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4a4c45925d8c6fbe
---

## android-e2e cases built on AdbDevice (human_chat, paths, ...) provision their OWN config.yaml over the app's profile; never use one as a setup step for a person-made profile

`tests/android-e2e/src/adb.rs` `AdbDevice::start(config)` runs the instrumentation's PROVISION case, which writes the case's own config.yaml (TEST-ONLY endpoint key, the stand-in in trust) over the app's profile. It does not add to the profile.

Met 2026-12-03 (j353, #811, Pixel): I ran human_chat's device case to "leave a conversation on Chats" for identity_add's switch case. It overwrote the config of the first identity the owner had just made by hand. The key file stayed, unnamed; identity_add then saw it as an orphan.

**How to apply:** before using any case as setup for another, read what it writes (grep the harness for provision/start). Cases on a person-made profile (identity_add, screens, identity_lines) and cases on AdbDevice cannot share one profile without a reset between them. Order runs so AdbDevice cases go last, or reset in between, and ask the owner's word for the reset.

Related: [[pixel-no-destructive]] [[fresh-install-notification-dialog]] [[android-e2e-device-run]]

*References: android-e2e-device-run, fresh-install-notification-dialog, pixel-no-destructive*

*Anchors: `tests/android-e2e/src/adb.rs::cases::PROVISION`*

*Observed 2026-12-03 (rust-ui-dev)*
