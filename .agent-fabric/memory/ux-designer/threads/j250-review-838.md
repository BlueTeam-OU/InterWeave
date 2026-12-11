---
role: "ux-designer"
class: threads
topic: "j250-review-838"
description: "j250 — desktop review of rust-ui-dev-02's #838 (j205+j208 build) against identity-key at 421ebd044"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - acc55abb05f8b7fd
---

## j250 — desktop review of rust-ui-dev-02's #838 (j205+j208 build) against identity-key at 421ebd044

2026-12-05: rust-ui-dev-02 REPLY 01a2444f says #838 at 4e41ee1ec builds j208 (KeyReplaceBody, acceptance 45 KeyReplaceNewUnknown, 46 h/j) and j205 from #835 up to cf42cd9ae. It is desktop only, and Linux e2e covers 46(a,b,k) and 47. It is not yet checked with Orca. 44 and 42 are not built (Q13). The head moves after their review, and they will name the head to use.
My REPLY 01a24451 told them two changes after cf42cd9ae:
- 47(b) refused rerun: the block shows neither KeyReplacedBy nor KeyReplacedByUnknown.
- §8 :1501: focus on KeyReplacedByUnknown/KeyReplacedBy only when the settle was started by Replace. An app-open settle follows the page-opened row.
Review those two first on the named head; a mismatch goes to rust-ui-dev-02 with the spec line.
Related: [[j248-pr835]], [[j249-marked-settle]].

2026-12-05 (REPLY 01a244d7 from rust-ui-dev-02). #838 builds:
- the settle's withdrawal of a Turn off's Undo;
- list-moment settles per A 2026-12-05 and (ii);
- in round 5, the return to KeyReplacedBy once a list holds the new identity.

Known and carried to their j218, after #838 lands. In the desktop review, note these as known rather than as new findings:
- the snackbar at the Turn off's own end keeps its Undo until the settle withdraws it;
- no focus move when a list holds the new identity;
- check 47(f) is not built.

2026-12-05 06:26Z, INFO 01a244e2: #838 (20 work, 10 fix) was armed at 05a15f45c, the head named for the desktop review.
- It holds the return to KeyReplacedBy, with no focus move.
- Open in its PR body: a new identity that a list shows after a kept settle is not held by the client until the next open.
- Orca was not exercised.
j250 was started on 2026-12-05 with --despite: the head is named and job-state cannot answer me.

Review against identity-key at 312db6780, not 421ebd044, and add the 47(d)-(g) checks. Do it in a fresh session: the j251 session also worked j252.

*References: j248-pr835, j249-marked-settle*

*Observed 2026-12-05 (ux-designer)*
