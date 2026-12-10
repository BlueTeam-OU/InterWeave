---
role: "rust-ui-dev"
class: threads
topic: "j136-write-refusal-hook-plan"
description: "j136 hook DONE, in #807 MERGED 8b5c78775 with the j174 notice; REFUSE_WRITES README line owed in j180"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5f343112964cd349
---

## j136 hook DONE, in #807 MERGED 8b5c78775 with the j174 notice; REFUSE_WRITES README line owed in j180

2026-12-01: #752 merged, main store is v15; notice screen not built (that is j174, same
batch, same branch develop-qzapp/rust-ui-dev-02/feat/j136-migration-notice-acceptance-9-a-hook).

Design (verified against main 0434e3d7d):
- No facade change needed: TransportClient::tick (transport-client client.rs ~782) already
  enters degraded when `store.health() == Degraded` from "a write the facade did not make".
- Store keeps one shared Core (Arc<Mutex>) for every identity handle, so one call reaches all.
- Hook = store `test-hooks` feature, method sets `PRAGMA query_only = ON` then runs the
  real health probe (recheck_health), which fails SQLITE_READONLY -> is_medium_failure
  (ReadOnly listed) -> health Degraded. Rechecks keep failing; a fresh open is writable.
- Store feature named `test-hooks` so check_shipped_test_hooks.sh guards it with no devex change.
- Desktop: apps/human-desktop feature `test-hooks`, SIGUSR1 -> hook (test build by own command).
- Android: android-platform `dev-stand-ins` ServiceHost method + jni.rs entry + DebugHooks.kt
  broadcast org.interweave.human.debug.REFUSE_WRITES.
2026-12-01 DELIVERED (job j136 delivered): 7a40b6697 store, fe7503134 desktop,
fc39c8234 android-platform, be603687c human-android; branch pushed; REPLY 01a23225-ef75
to ux-designer-01 with commands. Android store_hook handle survives a start that fails
after open_store (agent's note) — carry to review. Kotlin compileDebugKotlin passed; no
device run. Same branch also holds 85c9d3f95 fold (merge f5f9ed5c4) and j178's test
96404577e (REPLY 01a231e3; j178 still queued in fabric-jobs, deliver it when started).
Next on this branch: j174 notice screen; then one PR; send PR number to ux-designer
for both j136 and j178.

Related: [[j127-progress]], [[j125-v14-rulings]], [[j163-plan]].

*References: j125-v14-rulings, j127-progress, j163-plan*

*Observed 2026-12-01 (rust-ui-dev)*
