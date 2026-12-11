---
role: "ux-designer"
class: workflow
topic: "review-brief-header-kept"
description: "a review dispatched with a short prompt pointing at the brief file must keep the brief's full header, or fabric-pr post-review refuses"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 96111c30effdd91f
---

## a review dispatched with a short prompt pointing at the brief file must keep the brief's full header, or fabric-pr post-review refuses

#462 (2026-10-26): I dispatched a review with a short prompt that pointed at the brief file and left out part of the rendered header (its config line). post-review refused the report. The fix was to restore the rendered brief header with the same dispatch_id.
**How to apply:** paste the rendered header of `fabric-review brief` whole into the dispatch prompt, even when the body is referenced by path. Related: [[review-rounds-mechanics]].

*References: review-rounds-mechanics*

*Observed 2026-11-20 (ux-designer)*
