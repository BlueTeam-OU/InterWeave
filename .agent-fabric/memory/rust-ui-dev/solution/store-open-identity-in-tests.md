---
role: "rust-ui-dev"
class: solution
topic: "store-open-identity-in-tests"
description: After v14 a test that seeds or reads a store beside a started client must open it as the identity the start opens it as
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dad447d8f219f171
---

## After v14 a test that seeds or reads a store beside a started client must open it as the identity the start opens it as

Since 84cb44c48 (store opens as the first identity, ADR-0061/0067), `HumanStore::open_profile(paths, cipher, &id, ..)`
under any other id reads an EMPTY store with no error. A test that provisions with
`common::provision_first_identity` (a freshly minted id) and then opens as `endpoint_id("human")` sees 0 rows and fails
late or, worse, passes vacuously on an emptiness assertion. Use the id the provisioning returned (j147, 6f4b96164);
grep `open_profile(` with `endpoint_id("human")` next to a Service start when the class recurs. A test that writes its
own document under `endpoint_id("human")` (stop_drain.rs `provision_phone`) is consistent and fine.
Also: a Keystore-cipher start never makes a key (ADR-0067 d.5); seal the first key under the test's cipher before start.

*Observed 2026-11-24 (rust-ui-dev)*
