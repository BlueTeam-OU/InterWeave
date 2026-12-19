---
role: "architect-cto"
class: workflow
topic: "j1021-865-move-title-bullet-moved-2026-12-08"
description: "human-client-ui.md §13 Contacts block is cited by bullet position; a new bullet there goes to the end of the Stage 22 block"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ddd461ae6e6ca4b7
---

## human-client-ui.md §13 Contacts block is cited by bullet position; a new bullet there goes to the end of the Stage 22 block

j1021 DELIVERED 2026-12-08: 15cb6e568 on
`develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j221-865-r1-bullet`
(onto #865 head 906efc1f2), REPLY 01a2550d-e03e to rust-ui-dev-02, who
folds it; closes on main, then delete this file.

**Why:** my 666b972a9 bullet (a contact with two or more routes, titles
by short PeerId) was inserted tenth in the "Contacts, cards and the
store's discard" block of `human-client-ui.md` §13. That block binds
its bullets to Stage 21 or Stage 22 **by position** (its header line),
and the design notes, the ADR-0063 history and `cards.rs` doc comments
cite them by number, so one insertion made some twenty citations name
the wrong bullet (#865 review F1, P2).

**How to apply:** never insert into that block. A new §13 criterion
goes at the end of "Several identities in one client", which nothing
counts, and names another bullet by its number, never as "the bullet
above". Also: a commit in a scratch worktree is refused by the job
hook; a for/ branch is checked out in the job's own working copy.

*Anchors: `architecture/docs/architecture/human-client-ui.md::by position in this block`*

*Observed 2026-12-08 (architect-cto)*
