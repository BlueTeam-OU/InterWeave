---
role: "p2p-network-dev"
class: solution
topic: "j198-label-keyed-overlay-carry"
description: "Pre-Stage-22 endpoint-overlay.json is keyed by label; how the Stage 22 upgrade must carry it (architect-cto rulings 01a20151/01a20153, 2026-11-22)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0d2b7c745e3164fc
---

## Pre-Stage-22 endpoint-overlay.json is keyed by label; how the Stage 22 upgrade must carry it (architect-cto rulings 01a20151/01a20153, 2026-11-22)

Releases before Stage 22 wrote `<state>/endpoint-overlay.json` keyed by endpoint LABEL (`{"enabled":{"claude":false}}`, frozen in test-data/upgrade/d3a193e9). On j185's c63a9db5b the transitional label path parsed it and normalise dropped it, so the operator's disable was lost with no warning.

Ruled by architect-cto (01a20151, 01a20153):
- The loader judges keys by `parse_derived`. A label member equal to a configured entry's alias is REFUSED, naming the command. A label member matching no alias is dropped and reported.
- `transportctl endpoint adopt|init --alias L` carries `enabled.L` and `default L` to the id.
  - adopt: the carry goes after the read-back and before the old file is removed.
  - init: a pending key file found by the alias, then the carry, then the rename, so a rerun mints nothing.
  - An entry already written by hand with that alias: carry to its id.
- Android M3 (`provision_identity`) carries `human` in process. No release v0.1.0–v0.4.0 could have written either member on a phone, so it is vacuous there.
- The trust overlay is peer-only, so there is nothing to carry. `human.sqlite` is rust-ui-dev-02's v14.
- release.rs belongs to rust-ui-dev-01 whole (architect 01a2014f).

Class to remember: any state file a previous release keyed by label needs a carry or a named refusal. Never a silent drop (a dropped `false` re-enables something).

*Anchors: `crates/config/profile-config/src/endpoint_overlay.rs::unique_entries`, `apps/transportctl/src/endpoint.rs::fn adopt`*

*Observed 2026-11-22 (p2p-network-dev)*
