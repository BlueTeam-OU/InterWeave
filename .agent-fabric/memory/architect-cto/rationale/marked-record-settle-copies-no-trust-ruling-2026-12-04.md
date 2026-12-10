---
role: "architect-cto"
class: rationale
topic: "marked-record-settle-copies-no-trust-ruling-2026-12-04"
description: "replacement record with the second mark set, new identity removed outside the client and re-added by the settle — is the old identity's trust copied again"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5cd12d96a0392a55
---

## replacement record with the second mark set, new identity removed outside the client and re-added by the settle — is the old identity's trust copied again

Ruled (a) for ux-designer-01 on 2026-12-04 (QUESTION 01a2420b-83c1, REPLY 01a2420d-c52b; InterWeave #835, blind review r5 F8): a settle of a marked replaces record that answers `added` copies no trust. The new identity comes back with the empty set the add writes.

**Why:** ADR-0067 decision 5 allows the copy "because the replacement is the person's own confirmed act and its confirmation says each part", and a settle has no confirmation; `admin.endpoints.remove` deleting the overlay sets is the operator's act on trust, which the client does not undo unasked; the old identity's set may have changed since the confirmation (A 2026-12-03, turned on again); a silent act ends at less trust, never more.

**How to apply:** trust only — the contacts copy and the share-again list at this settle are not ruled. j976 DELIVERED: the STATE.md sentence (A 2026-12-04 (ii)) is 5073ded4a on the branch `develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j205-second-mark-text`; REQUEST 01a24212-ec49 asks rust-ui-dev-02 the fold and whether the built settle already copies nothing (not read by me); closes on main. Related: [[j970-j205-second-mark-rulings-2026-12-04]].

*References: j970-j205-second-mark-rulings-2026-12-04*

*Observed 2026-12-04 (architect-cto)*
