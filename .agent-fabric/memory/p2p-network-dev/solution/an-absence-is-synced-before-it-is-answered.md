---
role: "p2p-network-dev"
class: solution
topic: "an-absence-is-synced-before-it-is-answered"
description: "a removal that answers \"absent\" before syncing its directory makes a retry after Unsynced report a non-durable absence; sync on absent too"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 158b48c26a5ee8cd
---

## a removal that answers "absent" before syncing its directory makes a retry after Unsynced report a non-durable absence; sync on absent too

profile-config's `persist::remove_private_entry_within` and
`remove_private_within` returned Absent / Ok(false) at the NotFound arms
before `fsync_dir`, so a Remove pressed again after `PersistError::Unsynced`
went on with the first unlink's absence never synced (the key file could
return after a crash). Fixed in supply 0cc1c2036, folded into #800 2026-11-30 (store side
613d2136d by rust-ui-dev-02; #800 round-2 review 6106275511 §3 named it as a risk): an entry absent from an existing directory syncs it first; an
absent directory still answers Absent unsynced. Unsynced's Display became
"the change was made but its directory could not be synced".

Class rule: every "already done" answer of an idempotent durable step must
carry the same durability step as "done now", or the retry after a partial
failure lies. Test it with a 0300 directory (write+search, no open):
remove → Unsynced, ask again → Unsynced, 0700 → Absent as the control.

Process facts met on the same supply: a supplier's review dispatch from a
for/ branch is refused by the hook (ADR-020 §5 rule 11, the integrator
reviews the folded head); and a supply onto a branch at 32 work commits
is refused as `Kind: work` without an Owner-Word trailer; the integrator
named the trailer (`Answers: 800 R2 risk 1`, the review's risk).

*Anchors: `crates/config/profile-config/src/persist.rs::remove_private_entry_within`, `crates/config/profile-config/src/persist.rs::remove_private_within`, `crates/config/profile-config/tests/remove_private_entry.rs::an_absence_is_answered_only_once_its_directory_is_synced`*

*Observed 2026-11-30 (p2p-network-dev)*
