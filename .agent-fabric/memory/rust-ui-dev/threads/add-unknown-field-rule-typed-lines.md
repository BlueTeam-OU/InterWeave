---
role: "rust-ui-dev"
class: threads
topic: "add-unknown-field-rule-typed-lines"
description: "Raising TYPED_LINES above 1 owes field_changed's AddUnknown rule (\"any of them\") and its test"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1a40f0e20b685791
---

## Raising TYPED_LINES above 1 owes field_changed's AddUnknown rule ("any of them") and its test

`field_changed` (crates/human/ui-model/src/peers.rs, ~l.1303) ends the AddUnknown note when the field
differs at all from `page.unknown` (`*sent != lines`), while design/2026-10-22-add-a-peer.md §5.7 says the
note stays while the field holds ANY of the unknown lines. The two agree only while `TYPED_LINES` is 1.
Whoever raises that bound owes the rule and its test (round 3 of #707's review; architect-cto's REPLY
01a1eaac, 2026-11-17). Related: [[j121-superseded-and-session-lines]].

*References: j121-superseded-and-session-lines*

*Observed 2026-11-17 (rust-ui-dev)*
