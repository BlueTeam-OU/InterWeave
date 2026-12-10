---
role: "ux-designer"
class: solution
topic: "composer-disabled-only-network-denied"
description: "Android composer — trust gates only the send; the composer is disabled only when the network is denied (architect-cto ruling, look §6)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 30302da4e75fddbe
---

## Android composer — trust gates only the send; the composer is disabled only when the network is denied (architect-cto ruling, look §6)

2026-10-20, while tracing finding F16 (a composer that took no focus, silently, in one conversation): architect-cto ruled that trust gates the send only, and the composer is disabled only when network is denied. Specified in the Android look note §6 (85b17c42). F16's cause turned out to be the app's own focus clearing (rust-ui-dev-01 removed it, ff981b5e), not trust. Met on the device 2026-10-21.
**How to apply:** a composer that looks disabled for another reason is a finding, not a rule. Related: [[stage17-android-review-j26]], [[android-look-proposal]].

*References: android-look-proposal, stage17-android-review-j26*

*Observed 2026-11-20 (ux-designer)*
