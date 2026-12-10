---
role: "ux-designer"
class: solution
topic: "j215-key-path-synced"
description: "j215 delivered for/ 75486a372 onto #801 (ADR-0063 d.2 A 2026-11-30 key-path sync lines), REPLY 01a22b0c"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2cca4a4180e165ee
---

## j215 delivered for/ 75486a372 onto #801 (ADR-0063 d.2 A 2026-11-30 key-path sync lines), REPLY 01a22b0c

j215 (architect-cto-01 REQUEST 01a22ad1): design lines for "a key path is emptied once its directory has synced".
Delivered as branch develop-qzapp/ux-designer-01/for/architect-cto-01/j215-key-path-synced, commit 75486a372 on #801 head 7a9ea56cd; REPLY 01a22b0c sent 2026-11-30.

What is true now in the notes: an entry gone (removed or found absent) plus endpoint-keys/ not openable for the sync or not synced = Remove unfinished with IdentityRemoveUnfinished (rows kept, not IdentityPartlyRemoved); on an already partly removed identity it is IdentityRemoveUnfinishedRows (app-core roster.rs `closed` rule). A lookup refused (no search permission) fails the unlink: IdentityChangeFailed. Replace step 5: KeyReplaceUnfinished + Finish replacing; replaces-record discard: KeyReplaceUnknown.
Item 4 decision: IdentityRemoveUnfinished stands for the found-absent case (no new string).
Acceptance method: desktop endpoint-keys/ at 0300 while Remove runs (app-core `a_key_directory_that_cannot_be_synced_ends_unfinished`). It does not work for Replace, because it also stops step 1's seal.
LC pass of these lines not asked; left to architect-cto at the fold.

*Anchors: `design/2026-11-04-identities.md::Its key path`, `crates/human/app-core/src/roster.rs::KeyPathUnsynced`*

*Observed 2026-11-30 (ux-designer)*
