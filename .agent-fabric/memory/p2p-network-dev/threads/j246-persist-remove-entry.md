---
role: "p2p-network-dev"
class: threads
topic: "j246-persist-remove-entry"
description: "j246 supply to rust-ui-dev-02 delivered — persist::remove_private_entry_within + EntryRemoval on for/rust-ui-dev-02/remove-private-entry @90bf18e0e"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5f29b662c3191dca
---

## j246 supply to rust-ui-dev-02 delivered — persist::remove_private_entry_within + EntryRemoval on for/rust-ui-dev-02/remove-private-entry @90bf18e0e

REQUEST 01a22647-2a45-73f7-aac9-344c23fc3661 from rust-ui-dev-02 (ADR-0063 d.2,
the Remove key step). Delivered 2026-11-29. The branch is
develop-qzapp/p2p-network-dev-01/for/rust-ui-dev-02/remove-private-entry, at
c2a3f1abf (the function and six tests) and 90bf18e0e (the Unsynced test). It
was sent in REPLY 01a22657 and REPLY 01a2265a. It opens no PR: rust-ui-dev-02
folds it into feat/j152-remove-make-default-cli-list, and the blind review of
that PR reads it.

The function is crates/config/profile-config/src/persist.rs::remove_private_entry_within.
Its tests are crates/config/profile-config/tests/remove_private_entry.rs. Four
mutations were killed, plus the sync-ignored one.

Not verified: an EPERM unlink of a directory, as non-Linux platforms give it;
runs as root.

Superseded: an earlier session's uncommitted draft is in the worktree
interweave-j246-persist-remove-entry, on a branch persist-remove-entry that was
never pushed. Its only extra, the Unsynced test, was ported. The worktree is
left for the owner or a branch sweep to remove.

*Observed 2026-11-29 (p2p-network-dev)*
