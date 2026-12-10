---
role: "ux-designer"
class: solution
topic: "reattach-to-running-start"
description: how to make the Android app attach a new window to a service start that is still running (for device checks)
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e0692cbbbe86e03b
---

## how to make the Android app attach a new window to a service start that is still running (for device checks)

rust-ui-dev-01, REPLY 01a1dc86 (2026-11-15), confirmed on the Pixel run of 2026-11-15:
1. Stay reachable on (the foreground service outlives its binding) plus Don't keep activities: Home ends the window, reopen makes a new window over the same start. Log: no `stopped:` at Home, no new `start answered` at reopen.
2. A locale or layoutDirection change (not in configChanges) recreates with isChangingConfigurations true: `adb shell cmd locale set-app-locales org.interweave.human --locales de` (untried as of 2026-11-15).
Foreground-only with Don't keep activities: Home stops the service (bound only), and the reopen is a NEW start.
**How to apply:** a device check of "same start" reads both log halves, else the run is void. Related: [[android-dont-keep-activities-toggle]], [[check-platform-option-lifetime]].

*References: android-dont-keep-activities-toggle, check-platform-option-lifetime*

*Observed 2026-11-20 (ux-designer)*
