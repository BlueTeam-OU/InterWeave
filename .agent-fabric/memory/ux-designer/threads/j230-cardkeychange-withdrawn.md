---
role: "ux-designer"
class: threads
topic: "j230-cardkeychange-withdrawn"
description: "j230 — design lines naming the withdrawn key-change proposal (CardKeyChange) fixed on #805"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ec452f8a1209448d
---

## j230 — design lines naming the withdrawn key-change proposal (CardKeyChange) fixed on #805

j230 (REQUEST 01a23452 from rust-ui-dev-02, their j146 removes ADR-0067 d.5's
withdrawn key-change proposal from the client, head b9734f1af): delivered on
#805 as 45a52fe61 (2026-12-02). identity-key.md §(new key) drops the
`CardKeyChange` name and says withdrawn; start-window.md's "what a proposal
reads from the store" list drops "a key change". The fingerprint-row line in
identity-key §11 stays: it already says withdrawn, and the fingerprint row's
design (ADR-0063) is still owed. REPLY 01a23456 sent.
The new English on #805 needs language-culture's pass before arming
([[lc-pass-before-arm]]). Updated [[stage21-design-backlog]] too.

*References: lc-pass-before-arm, stage21-design-backlog*

*Observed 2026-12-02 (ux-designer)*
