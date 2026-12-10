---
role: "devex-tooling"
class: solution
topic: "android-pins-edit-costs-host-reinstall"
description: "editing InterWeave's android-toolchain.pins (any key or value)? every host's --check fails until re-installed; PKG_1 required; sdkmanager serves only the newest revision"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d64a9630f5091d3a
---

## editing InterWeave's android-toolchain.pins (any key or value)? every host's --check fails until re-installed; PKG_1 required; sdkmanager serves only the newest revision

tools/host/android/android-toolchain.pins is read by both the CI installer
(tools/ci/android_ci_toolchain.sh: PKG_<n> only) and the host installer
(tools/host/android/android-toolchain.sh: PKG_<n> + HOST_PKG_<n>).

- The host `--check` requires the install's manifest to EQUAL the pins
  (every KEY=VALUE, sorted), so any edit — a renumber, a move between
  PKG and HOST_PKG, a bump — fails every host until the owner re-installs.
- The host script requires `PKG_1` to exist ("has no PKG_1"): renumber
  from 1 after removing a PKG.
- sdkmanager installs only the newest revision Google lists, so a pin is
  good only until Google replaces that revision. platform-tools 37.0.1 →
  37.0.3 on 2026-11-20 reddened both android jobs (run 44738347930).
  Fix (j356, IW #731, 2e4986e4d): platform-tools moved to HOST_PKG_6 at
  37.0.3 — no CI job runs adb/fastboot. Check what's listed:
  https://dl.google.com/android/repository/repository2-3.xml
- Run the CI script on the real pins with a fake SDKMANAGER to see the
  exact `--install` list before pushing.
- Landed: IW #731 merged 2026-11-20 as 5d79108fc; both android jobs green
  on head and in the merge group. Hosts still owe the owner a re-install.
- `fabric-pr wait-merged` gives up after 2400 s; a 20-min android apk plus
  a 37-min CodeQL rust in the merge group outlasts it. Exit 4 with the PR
  queued is not a failure: read mergeQueueEntry, then run it again.

*Anchors: `tools/host/android/android-toolchain.pins::HOST_PKG_6=platform-tools`, `tools/host/android/android-toolchain.sh::PKG_1`*

*Observed 2026-11-20 (devex-tooling)*
