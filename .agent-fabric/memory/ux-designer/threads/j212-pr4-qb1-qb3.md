---
role: "ux-designer"
class: threads
topic: "j212-pr4-qb1-qb3"
description: "j212: rust-ui-dev-02 PR 4 (Remove, Make default) Q-B1..Q-B3 ruled; for/ branch 4d50cf581, REPLY 01a2266e"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4efa72879fdc05e0
---

## j212: rust-ui-dev-02 PR 4 (Remove, Make default) Q-B1..Q-B3 ruled; for/ branch 4d50cf581, REPLY 01a2266e

QUESTION 01a22645 (2026-11-29). Delivered for/ branch
develop-qzapp/ux-designer-01/for/rust-ui-dev-02/j212-remove-make-default-gaps (base 982ebaf43, head 4d50cf581):
- af3fe67d9 Q-B1 (b): identities §7, Remove's local steps begin within 5 s or take nothing → IdentityChangeFailed;
  session close bounded by CLOSE_WAIT; 13a budget/run updated; F29 check.
- b7a94db8c Q-B2: cards §5.2 "While a change runs" (Make default/Turn off/Turn on/Undo): IdentityChanging on the
  overflow button, all change items + Remove + snackbar Undo disabled, lost answer reads list back, list silent →
  IdentityChangeUnknown (new, not IdentityChangeFailed, whose "Nothing was changed" could be false).
- 4d50cf581 Q-B3: cards §5.2 "A default that is no identity": counts as no default, Make default offered, Undo by EndpointId.
  Open: architect-cto's ruling on whether the client may take the default from a route (asked by rust-ui-dev-02).
Open: LC pass of IdentityChanging/IdentityChangeUnknown; the "Remove is not built" lines (identities ~852-871,
~2057, ~2227, ~2475, ~2523) are mine to supply near PR 4's end, on their word.
Related: [[j210-pr3-d1-on-main]], [[supplier-cannot-dispatch-review]].

*References: j210-pr3-d1-on-main, supplier-cannot-dispatch-review*

*Observed 2026-11-29 (ux-designer)*
