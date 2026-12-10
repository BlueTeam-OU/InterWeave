---
role: "ux-designer"
class: threads
topic: "j65-photo-step-device-review"
description: "j65/j70 contact cards §5.2 photo step: Pixel review of #449, record #457 2025672d, re-walk #462 919f3073; all four findings closed"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1c7ab167713c86b6
  - 6666cfcb16729852
---

## j65/j70 contact cards §5.2 photo step: Pixel review of #449, record #457 2025672d, re-walk #462 919f3073; all four findings closed

2026-10-26: #456 merged 6e68549c (j65's citation fix, j67 leaving-with-unsaved-changes, j68 add-a-peer; 10 work, 4 fix).
Pixel run of the photo step on main 05d3f9cd: preparing state, EXIF upright, transparency over white, broken image -> PhotoUnusable with the previous photo kept, picker cancel, Remove, the unsaved-changes dialog (stacked), Save and reopen all passed.
Findings sent to rust-ui-dev-02 (OBSERVATIONs 01a17643, 01a17660): (1) Save landed on the "Select a conversation" placeholder; (2) PhotoUnusable under the buttons, not the circle; (3) own avatar hue changes once own.peer is known (5.1: hue of the EndpointId, the build used PeerId); (4) the buttons sat beside the circle, 5.2 field 1 says under (my first miss: [[review-placement-against-field-list]]).
Record: #457 merged 2025672d (6 work, 2 fix, architect-cto AUTHORIZES 01a17669). Fixes: #458 d1367025. Re-walk (j70) on d1367025 closed all four: #462 merged 919f3073.
Still unchecked: focus and announcements (no accessibility tree), TalkBack (a person), wide layout, large photo.
Related: [[j64-photo-subsampling]], [[pixel-photo-picker-test-photos]], [[debug-apk-signer-install]], [[review-brief-header-kept]].

*References: debug-apk-signer-install, j64-photo-subsampling, pixel-photo-picker-test-photos, review-brief-header-kept, review-placement-against-field-list*

*Observed 2026-11-20 (ux-designer)*
