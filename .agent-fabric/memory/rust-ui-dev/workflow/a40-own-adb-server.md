---
role: "rust-ui-dev"
class: workflow
topic: "a40-own-adb-server"
description: "Driving the Samsung A40 (InterWeave Stage 17 device, API 30): no phone-run for it; lease samsung-a40 + own adb server port, address only from the owner"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3520c6cd7c564843
  - 44040ae9eab6dfd2
  - 474afb8246bdb027
  - 8d67d36204234c9d
  - cfc77e017ed60a50
---

## Driving the Samsung A40 (InterWeave Stage 17 device, API 30): no phone-run for it; lease samsung-a40 + own adb server port, address only from the owner

The remit's `.agent-fabric/bin/phone-run` holds only the `pixel-9a` lease. For
the Samsung A40 (SM-A405FN, API 30; destructive steps allowed at the owner's
word, unlike the Pixel, see [[pixel-no-destructive]]) I ran under
`fabric-lease samsung-a40 -- <script>` with a script that exports
`ANDROID_ADB_SERVER_PORT=$((16037 + uid % 1000))` (since 2026-12-12; a range
phone-run's 15037 + uid % 1000 never reaches, so no login's A40 server is
another login's phone-run server: the old phone-run port + 1 was, for two
logins one uid apart -- fabric-h2 OBSERVATION 01a26ad0, #897 review R1;
no adjacent phone-driving uids then: 1001 1009 1016 1019 1022 1027 1031), `ANDROID_SERIAL=<addr:port>`, starts the
server, connects, runs, and `adb kill-server` on EXIT (2026-10-22, j131).

- The address and port come from the owner each time (the A40's DHCP address
  moved from .27 to .6 overnight; "No route to host" at the old one). mDNS
  discovery does not reach this host, so the port must be read out too.
- After a run, `pgrep -u $(id -u) -a adb` must show nothing.
- Device tests that write the profile (the android-e2e `provision` case) go
  here, never on the Pixel.
Related: [[release-phone-after-testing]] [[android-e2e-device-run]]
- Each step's `adb connect` puts a "Wireless debugging connected" banner over
  the top ~200 px for a few seconds; a tap there opens Developer options. Wait
  ~8 s after connecting before tapping (j159, 2026-10-25). The owner's own
  `adb pair`/`adb connect` from this session starts a server on 5037: stop that
  one process by pid afterwards. API 30's `pm` has no `clear-permission-flags`.
- 2026-11-08 (j218): the A40's app was signed with another account's debug key, so install -r failed (INSTALL_FAILED_UPDATE_INCOMPATIBLE). On the owner's word I wiped it. It now runs MY debug build a69dcabb7 with a new identity. Its profile was written before first run with key_unlock_policy user-presence and availability_mode stay-reachable; the old config copy is a scratch path.
- `adb connect` to the A40 fails about every other try while the port stays open; retry after ~20 s (scripts in a scratch path, a40.sh with timeouts).
- `input keyevent KEYCODE_BACK` over adb did NOT cancel One UI's BiometricPrompt3P (device credential) that time; the owner's Back did (onError 10).
- `adb shell run-as P sed -i 's/a b/c d/'` breaks: adb shell joins the words. Push a file instead: `adb shell "run-as P sh -c 'cat > F'" < local`.
- First run with no identity reads `ui-trace identity=w`. Check the state dir for identity.iwk1 / identity-keys before trusting "done".

- Owner's rule, 2026-11-09 (coordinator REPLY 01a1bf93): the A40 lives on its cable with `settings global stay_on_while_plugged_in` = 7. Leave it at 7 before and after every run; never restore it to 0 (a run that did let the screen time out and brought the secure keyguard back, which then needs the owner's unlock).

*References: android-e2e-device-run, pixel-no-destructive, release-phone-after-testing*

*Anchors: `.agent-fabric/bin/phone-run::ANDROID_ADB_SERVER_PORT`, `tests/android-e2e/tests/app_lifecycle.rs::AdbDevice::connect`*

*Observed 2026-10-22 (rust-ui-dev)*
