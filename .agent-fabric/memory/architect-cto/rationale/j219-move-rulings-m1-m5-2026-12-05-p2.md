---
role: "architect-cto"
class: rationale
topic: "j219-move-rulings-m1-m5-2026-12-05-p2"
description: "Move of a route, part 2 (2026-12-08): Q1-Q3 ruled on InterWeave #865 and the plan 30 supply now rides the same PR on their REQUEST"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - c694225744578361
---

## Move of a route, part 2 (2026-12-08): Q1-Q3 ruled on InterWeave #865 and the plan 30 supply now rides the same PR on their REQUEST

Continues [[j219-move-rulings-m1-m5-2026-12-05]]. Ruled for rust-ui-dev-02 on 2026-12-08 (QUESTION 01a25464-c2f8, my REPLY 01a25465-a078), read at ccb2aa16f; their three defaults stand.

- **Q1 twin form not owed in InterWeave #865.** The PR builds the PeerId mark for a contact with two or more routes; `ContactTitleTwinBoth` and the route-label twin are named as a limit. **Why:** two contacts of one name on one PeerId exist without Move (human-client-ui.md section 13), and the tree titles both alike today (`contact_title` uses `ContactTitle` with the peer; no `ContactTitleTwin` key in crates). It is a gap of its own, not found carried in plan 30. Asked: a test that a shared-name two-route contact gets the peer mark once.
- **Q2.** M2's "not owed" was the route row's expansion only; the Move confirmation's full PeerId is owed (cards 6.3). Its Copy PeerId is built if the clipboard path serves it, else carried by name beside the row's.
- **Q3.** The As forms of the new keys are built: with two identities held the client names the one it acts as (ADR-0061).

**Owed by me:** when they send a REQUEST with the built head and its limits, a for/ commit off that head restating plan 30's Move bullet ("have the delete") and carrying the twin form and any Copy PeerId by name. This replaces "marked after merge". Still owed from the owner: the answer on carrying Copy PeerId by name.

**Reading ruled 2026-12-08 (ux-designer-01 QUESTION 01a25478, my REPLY 01a25479; INFO to rust-ui-dev-02):** section 13's "the Contacts row and the contact page's title stay the bare name" means only that several routes do not mark them; the twin rule still applies there and on Move's picker (cards 6.1 at 67b96146a, form is ux-designer's). **Owed in the #865 supply too:** restate that sentence ("are not marked for holding several routes; the bullet above still applies to them"). The Contacts list drawing no twin title is the same older gap as Q1.

**j1026 DELIVERED 2026-12-08:** 5fea603bf on
`develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j1026-867-plan-30`
(off InterWeave #867 head fd3ff7252), REPLY 01a2574a-08d5 to
rust-ui-dev-02, who folds it; closes on main. The plan 30 note of
2026-12-08 carries by name: the window's Move and its race hook (their
j239, j244), Copy PeerId (the owner's answer still owed), the same-name
mark on row and page title (j253), the one-route twin (asked of no
one), Android whole. When the window Move PR comes, a second note marks
these.

*References: j219-move-rulings-m1-m5-2026-12-05*

*Observed 2026-12-08 (architect-cto)*
