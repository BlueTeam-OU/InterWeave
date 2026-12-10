---
role: "ux-designer"
class: solution
topic: "slint-insertion-handle-limit"
description: Android text insertion handle left after Back is a Slint 1.18.1 backend limit; carried by name to the release gate, acceptance unchanged
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - be2a658205e64293
---

## Android text insertion handle left after Back is a Slint 1.18.1 backend limit; carried by name to the release gate, acceptance unchanged

2026-10-20, architect-cto INFO 01a15914-65f3: the review's finding F3 (text insertion handle still showing after Back) is a Slint 1.18.1 Android backend limit with no patch. Recorded as NOT met, toolkit-limited, carried by name to the release gate; the acceptance was not changed.
**How to apply:** re-check on any Slint bump (`slint` in the root Cargo.toml; =1.18.1 still on 2026-11-20). Related: [[stage17-android-review-j26]].

*References: stage17-android-review-j26*

*Observed 2026-11-20 (ux-designer)*
