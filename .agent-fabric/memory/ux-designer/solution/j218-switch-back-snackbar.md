---
role: "ux-designer"
class: solution
topic: "j218-switch-back-snackbar"
description: Switch back over an unsaved card edit, then Continue editing — the snackbar stays gone, focus on the switch
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9f65b2388b1a4891
---

## Switch back over an unsaved card edit, then Continue editing — the snackbar stays gone, focus on the switch

Ruled (a) for rust-ui-dev-02's QUESTION 01a2319a: Switch back closes its snackbar as it is
pressed, before CardDiscardChanges opens; Continue editing does not bring it back; focus
goes to the switch (the build's ask-for-switch already did). It can only happen on a wide
window: the switch snackbar is drawn in Chats' pane, which a card page covers when the
window is narrow. Written into contact-cards s5.2, s5.7.3, the s9 focus row and acceptance 20, commit
85c9d3f95 on for/rust-ui-dev-02/j218-switch-back-snackbar; REQUEST 01a231e1-3907 asks them
to fold it and pin (a) with a test. Related: [[undo-by-reverse-not-deferral]], [[focus-table-in-spec]].

*References: focus-table-in-spec, undo-by-reverse-not-deferral*

*Anchors: `design/2026-10-21-contact-cards.md::Switch back is asked about the same way`, `crates/human/ui-slint/ui/app.slint::ask-for-switch`*

*Observed 2026-12-01 (ux-designer)*
