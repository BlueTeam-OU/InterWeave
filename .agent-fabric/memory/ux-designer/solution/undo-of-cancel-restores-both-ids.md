---
role: "ux-designer"
class: solution
topic: "undo-of-cancel-restores-both-ids"
description: Undo of a swiped Cancel restores the cancelled record under both ids with its stored bytes, never a fresh row; snackbar capped at 2 min
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f3b89a56c8f3e09c
---

## Undo of a swiped Cancel restores the cancelled record under both ids with its stored bytes, never a fresh row; snackbar capped at 2 min

architect-cto ruling, 2026-10-16, written into human-client-ui.md §6/§13 and RETENTION.md §2 on #284 (merged d7634b3d; 28efec49, conformance case 16, no new edge):
- Undo of Cancel restores the cancelled record under both the app id and the transport message id, with its stored bytes, never a fresh row, because the receiver dedups by transport id.
- No accepted-while-cancelling case; the Cancel snackbar follows the Cancelled{may_have_reached} label.
- The snackbar is capped at 2 min, under ADR-0019's 5-min dedup window. The attempt count is the sixth restore input (#284 ec8a6d84).
Unkeep and Cancel run at once and Undo is the reverse action ([[undo-by-reverse-not-deferral]]). Related: [[swipe-owner-mapping]].

*References: swipe-owner-mapping, undo-by-reverse-not-deferral*

*Observed 2026-11-20 (ux-designer)*
