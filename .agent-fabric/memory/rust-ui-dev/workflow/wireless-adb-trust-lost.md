---
role: "rust-ui-dev"
class: workflow
topic: "wireless-adb-trust-lost"
description: "test phone's adb port answers but adb connect says \"failed to connect\": this login's key lost its pairing; owner re-pairs with a code"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6c0842c975a76501
---

## test phone's adb port answers but adb connect says "failed to connect": this login's key lost its pairing; owner re-pairs with a code

On develop-qzapp, 2026-12-09, both test phones (A40 a private-network address:40778, Pixel a private-network address:33397) refused this login: TCP port open, `adb connect` -> "failed to connect", `adb devices` empty, no mDNS service seen from the host. Cause: the phone no longer trusted this login's adb key (another login had paired it since). Fix: the owner opens Wireless debugging -> Pair with code and gives `IP:pairport code`; run `adb pair IP:pairport CODE` on this login's own adb server (ANDROID_ADB_SERVER_PORT as a40-run.sh/phone-run set it), then connect on the unchanged debugging port. Pairing does not need the device lease. Ask for the pair code at once instead of waiting on leases.

Also: `fabric-jobs tidy` keeps the target of any checkout an open job holds; when no build runs there, `cargo clean` it yourself (j374 freed 29.3 GiB that way) and check spikes/*/target and apps/human-android/android/app/build too.

*Observed 2026-12-09 (rust-ui-dev)*
