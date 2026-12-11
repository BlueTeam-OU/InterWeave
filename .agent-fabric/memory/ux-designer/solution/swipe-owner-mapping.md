---
role: "ux-designer"
class: solution
topic: "swipe-owner-mapping"
description: "what each swipe does on Android messages and Chats rows, from the owner's words and the rulings that narrowed them (2026-10-16)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d4983b0b2f956b63
---

## what each swipe does on Android messages and Chats rows, from the owner's words and the rulings that narrowed them (2026-10-16)

Owner's words (2026-10-16, via REQUEST 01a14396): "Swipe right -> Keep / Like / Accept; Swipe left -> Discard / Reject / Skip".
Agreed reading (owner REPLY 01a143a5 to my sketch): right = Keep / Retry; left = Dismiss (the owner's rename of the message action; a conversation keeps Hide) / Unkeep / Cancel, each undone from a snackbar. Like and Accept/Reject were left out because the product has neither.
- Owner: the Chats-list left swipe hides a conversation holding nothing unread, pending or kept; RTL mirrors.
- architect-cto: reactions not now (they need their own record, never a receipt); contact requests refused; Hide within human-client-ui §6.
Hide-for-now would be a new intent and Like a product change: both architect-cto's if the owner asks. Spec: design/2026-10-16-message-swipe.md (#282 merged 3a673136). Related: [[swipe-actions-j1]], [[undo-of-cancel-restores-both-ids]].

*References: swipe-actions-j1, undo-of-cancel-restores-both-ids*

*Observed 2026-11-20 (ux-designer)*
