---
role: "rust-ui-dev"
class: solution
topic: "j352-key-row-snapshot"
description: "how the Your identities row's KeyStateRow follows the page (RowKey snapshot, own_view_told); j352/j354 DONE in #804 merged b9b24386a"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 72817db4533e4d47
---

## how the Your identities row's KeyStateRow follows the page (RowKey snapshot, own_view_told); j352/j354 DONE in #804 merged b9b24386a

j352 and j354 are DONE (2026-12-01): #804 merged at b9b24386a. j352 is the KeyStateRow line on a Your identities row; j354 is the Add bound at 64 endpoints.

**The rule.** `FacadeSide.key_row_before` (a `RowKey` snapshot) holds what the row last read while the page has not yet been told a new own view.
- `hold_row_key()` takes the snapshot before any act that changes the key: `key_removed`, and `retry_key` before `open_key`.
- `own_view_told()` releases it at every place that tells the own view: `key_view_due`, `retry_key`, `set_own_card` and `FacadeSide::start`.
- `own_view()` is called only at those four places. A new place that tells the own view must call `own_view_told`, or the row lags the page.

**The roster.** `Roster::start` sets `stale`, so a relist (Android) re-reads the rows. The `stale` docs deliberately do not list who sets it (see [[doc-no-setter-lists]]).

**Tests.** `tests/key_row.rs` has 6 tests, each mutation-checked. A Try-again whose own-view read fails is driven by the test-hooks fault `StoreFaults::set_own_view` together with `FacadeSide::lay_store_faults`.

**Partly removed rows.** ux decided option (a), design 820fcccc9: within the identities §7 span the row shows no key line.

**Merge-queue lesson.** #804 was dropped from the queue twice with green PR checks. The cause was RUSTSEC-2026-0626 (`snow` 0.10.0), published that day, failing `cargo-deny` in the merge_group build only. `fabric-pr wait-merged` reported this as STALLED with "no failed merge_group run" while that run was still in progress. Read the merge_group run's jobs (`gh run list --event merge_group`) before re-arming. The fix was p2p-network-dev-01's #806.

*References: doc-no-setter-lists*

*Anchors: `crates/human/app-core/src/facade.rs::own_view_told`, `crates/human/app-core/src/facade.rs::hold_row_key`*

*Observed 2026-12-01 (rust-ui-dev)*
