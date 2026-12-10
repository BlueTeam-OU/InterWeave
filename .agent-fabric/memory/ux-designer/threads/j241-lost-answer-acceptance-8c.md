---
role: "ux-designer"
class: threads
topic: "j241-lost-answer-acceptance-8c"
description: "j241 — channel note acceptance 8c (Join whose answer is lost, session open), d74fb3c09 on the j241 branch over j240's a3ada2f52"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8baeb89bc124c3e3
---

## j241 — channel note acceptance 8c (Join whose answer is lost, session open), d74fb3c09 on the j241 branch over j240's a3ada2f52

Written 2026-12-03 as d74fb3c09 (work) on develop-qzapp/ux-designer-01/feat/j241-channel-join-leave-acceptance-item-for (pushed, no PR yet). The branch was fast-forwarded onto j240's branch first, so it holds a3ada2f52 too: it is now THE branch for the one PR promised in REPLY 01a23a92 (j240, j241, j242, F56 mark).
Item 8c (design/2026-12-03-channel-join-leave.md §11) answers r32's pre-existing finding (~/review-reports/pr815-r32.md §2): session made to apply the join, then withhold its answer past the call's time-out → JoinFailed, Join enabled, session holds no join afterwards, no stored join, identity stays connected, restart joins nothing; second pass a taken post stays unread, drawn as 8b. The seam is the builder's, like item 8's store refusal. Session-lost-during-call case left out (Android service stop/start has no method, see [[j229-add-form-service-restart]]).
Next: j242 and the F56 mark as commits on this same branch; PR opens with them; LC pass on KeyReplaceNewUnknown (j240) before arm. Related: [[j240-new-identity-unknown-record]], [[j242-turn-on-after-first-replacement]].

*References: j229-add-form-service-restart, j240-new-identity-unknown-record, j242-turn-on-after-first-replacement*

*Observed 2026-12-03 (ux-designer)*
