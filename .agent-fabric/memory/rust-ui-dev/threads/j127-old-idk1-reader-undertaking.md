---
role: "rust-ui-dev"
class: threads
topic: "j127-old-idk1-reader-undertaking"
description: "j127 owes a human-store reader of the old identity-keys/<label>.key record for rust-ui-dev-01's Android re-seal"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e71d85d2127b742f
---

## j127 owes a human-store reader of the old identity-keys/<label>.key record for rust-ui-dev-01's Android re-seal

2026-11-21, my REPLY 01a1fef9 to rust-ui-dev-01's QUESTION 01a1fde6: the Android first-start re-seal
(identity-keys/<label>.key -> endpoint-keys/<EndpointId>.key, claim site
apps/human-android/src/identity_keys.rs) is rust-ui-dev-01's, in their for/ supply with the alias resolution.
My j127 IDK1 use (crates/human/store only) must KEEP a reader of the old record opened under its label
header (identity_key::open's associated data), and keep IDENTITY_KEYS_DIR and key_path public, until the
adoption no longer needs them; name the function in the commit and tell rust-ui-dev-01.
Related: [[j125-v14-rulings]].

*References: j125-v14-rulings*

*Observed 2026-11-21 (rust-ui-dev)*
