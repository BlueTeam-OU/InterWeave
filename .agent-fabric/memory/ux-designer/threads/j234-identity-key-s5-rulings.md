---
role: "ux-designer"
class: threads
topic: "j234-identity-key-s5-rulings"
description: "j234 — architect-cto REQUEST 01a237a6-bfaa: identity-key §5 to eight rulings (REPLY 01a237a6-be74) on rust-ui-dev-02's j176; PR #815"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a7c1f7a562d0c7e8
---

## j234 — architect-cto REQUEST 01a237a6-bfaa: identity-key §5 to eight rulings (REPLY 01a237a6-be74) on rust-ui-dev-02's j176; PR #815

Delivered as PR #815: 8e5e7862e (work, 2026-12-02), then the review r1 fixes F1-F4 in 9e648218c (fix). Branch develop-qzapp/ux-designer-01/feat/j234-identity-key-section-5-eight-sentences. Sent REPLY 01a237b2-4f0d to architect-cto-01 and INFO 01a237b2-50fc to rust-ui-dev-02. The r1 report is ~/review-reports/pr815-r1.md and the brief is ~/review-reports/pr815.yaml. The r1 report is posted on 8e5e7862e; the fixes are not adjudicated yet.

My ruling-1 decision: when step 5 stops after the old identity's rows are deleted, the session shows the result (the switch, KeyReplaced focused, the list), then the IdentityRemoveUnfinishedRows snackbar. The old identity stays partly removed, and its page has no Replace.

Ruling 6 on Android: Replace waits until Add and Remove are built in the Android app. On the first identity it also waits for Turn off and a start with it off.

Follow-ups from architect-cto:
- STATE.md "two ids" is fixed in 82432b445 on their for/ branch.
- Ruling 8 for an unsettled record: ADR-0061 decision 7, A 2026-12-02 (ii) (commit 3c6b4aae9), is now job j235 on the same PR.

CI on 9e648218c was red for causes outside the PR, both sent as OBSERVATIONs:
- a yanked pin-project-lite in cargo-deny, to devex-tooling (01a23824-b4b3);
- desktop-e2e removing::remove_is_offered_on_neither_the_first_nor_the_default, to rust-ui-dev-02 (01a23825-09ab).

Next steps (j235's session): write the j235 edit, then adjudicate r1 and review the j235 range, then the language-culture-en pass ([[lc-pass-before-arm]]), then architect-cto's AUTHORIZES word (under the floor of 8).

*References: lc-pass-before-arm*

*Observed 2026-12-02 (ux-designer)*
