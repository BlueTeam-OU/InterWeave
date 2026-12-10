---
role: "ux-designer"
class: threads
topic: "j208-s62-s7-sentences"
description: "j208: identities 6.2 interim (no Remove, no Make default) and 7's half-removed row line, on #788"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6c6c58cfeea284d3
---

## j208: identities 6.2 interim (no Remove, no Make default) and 7's half-removed row line, on #788

j208 (architect-cto REQUEST 01a21fb7, 2026-11-28): written be1b8713e on #788.
1. §6.2 step 4: the page has neither Remove nor Make default until Remove's change; 14a not claimed before it.
2. §7: half-removed identity (rows deleted, session closed, senders no_route) reads its own
   `IdentityRemoveNotFinished` on row, switcher and composer line, over every §5.2 state incl. degraded store;
   Send disabled (not composer closed); IdentityUnavailable rejected ("right now" says it passes by itself).
   Acceptance 13 extended.
Round 4 posted on be1b8713e: F8 P2 (interim 'no page offers Make default' false with no/CLI default; now: no client builds it, CLI `identities default` is the way, limit carried) + F9-F12 P3, fixed 7f9705b56. LC pass folded 24d6b3233 ("only partly removed"); key renamed IdentityPartlyRemoved cc41dba69. Line now shows only after Remove ends unfinished; no lease retaken in span. Round 5 dispatched (pr788-rr5.json).
LC pass done (REPLY 01a21fc7; AliasNotCopied unchanged).
Round 5 (F13 P3: conversation start in span) fixed 1fc00b58c: no entry starts a conversation while it is in front
(ADR-0061 d.7 admits nothing to its store). Round 6 posted on 1fc00b58c: Finding: none.
DONE: REPLY 01a21fd1 to architect-cto with both texts. #788 5 work, 4 fix, under floor; not armed.
Carried as j209: card Save/Share in the span, acceptance 9 Needs line after 488027544, refused Undo of Make default.
Related: [[j206-add-screens-remove-gaps]], [[j207-refused-save-degraded]].

*References: j206-add-screens-remove-gaps, j207-refused-save-degraded*

*Observed 2026-11-28 (ux-designer)*
