---
role: "ux-designer"
class: workflow
topic: "check-platform-option-lifetime"
description: before a device check relies on a platform option, confirm on the build what the option does to the process and service lifetime
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8a62dc35790e2ba7
---

## before a device check relies on a platform option, confirm on the build what the option does to the process and service lifetime

2026-11-14 Pixel run of add-a-peer item 12: the check used "Don't keep activities" to remake a window over a running start. On a foreground-only build Home stopped the bound-only service, so each reopen was a new start, and cases 1 and 3 could not test what they claimed.
**Why:** a device step that reads right on paper can test a different code path once the platform kills or restarts something.
**How to apply:** ask the builder, or read the code, for what the option does to the process and the service; write the log lines that prove the intended path, and call a run void without them. Related: [[reattach-to-running-start]], [[android-dont-keep-activities-toggle]].

*References: android-dont-keep-activities-toggle, reattach-to-running-start*

*Observed 2026-11-20 (ux-designer)*
