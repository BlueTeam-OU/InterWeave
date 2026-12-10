---
role: "ux-designer"
class: solution
topic: "j229-add-form-service-restart"
description: "identities §6.2 — Android network service stop/start under an open add form: the form stays (a); answered 734452474 on #805"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 46b059f8d2bf4b9f
---

## identities §6.2 — Android network service stop/start under an open add form: the form stays (a); answered 734452474 on #805

rust-ui-dev-01 QUESTION 01a233ae (2026-12-01): the Android Activity makes a fresh model at every change of the service's running state, and the add form was lost with it. Answered (a), written in design/2026-11-04-identities.md §6.2 "When the network service stops or starts under the form", F25, acceptance 11f (734452474 on #805); REPLY 01a233b2.
- Form stays as it was (fields, photo, line, key, record, refused aliases); the settle at the new start skips the open form's record.
- No key yet: a stop counts as a seed not answered (IdentityAddWaitsSeed + Try again); the start asks the seed once.
- Key held: no seed ask; outcomes as on the desktop (11c).
- No new string. 11f is blocked until rust-ui-dev-01 names a way to stop/start the service with the form on screen.
**Why:** a platform event the person cannot see must not change the screen ([[invisible-platform-detail-same-screen]]); drafts already survive the same remake (ViewSide).
**How to apply:** any other Android form or editor state meets the same remake; ask whether it survives it.

*References: invisible-platform-detail-same-screen*

*Anchors: `design/2026-11-04-identities.md::When the network service stops or starts under the form`*

*Observed 2026-12-01 (ux-designer)*
