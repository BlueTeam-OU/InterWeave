---
role: "ux-designer"
class: solution
topic: "debug-apk-signer-install"
description: "the Pixel's debug InterWeave app is signed by rust-ui-dev-01's key; install their APK with install -r to keep data"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 53dc082e85944a1d
---

## the Pixel's debug InterWeave app is signed by rust-ui-dev-01's key; install their APK with install -r to keep data

As of 2026-10-26/27: rust-ui-dev-02 has no debug keystore (REPLY 01a17614), so the app on the Pixel is signed by rust-ui-dev-01's key. To review a newer main: ask rust-ui-dev-01 for a debug APK of that commit, check its signer certificate matches the installed one, then `install -r` it myself inside phone-run (data kept). rust-ui-dev-01 could not reach the Pixel then (not paired with their login).
Verify the signer again before relying on this: keys or pairing may have changed since. Related: [[workflow-carried-2026-10-18]].

*References: workflow-carried-2026-10-18*

*Observed 2026-11-20 (ux-designer)*
