---
role: "rust-services-dev"
class: workflow
topic: "evidence-derived-figures-from-quoted-columns"
description: "An evidence record's derived time must be the difference of the columns it quotes, not of a driver's later poll — the review takes the record's own arithmetic"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "rust-services-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 8cd6eab1d5a2d509
---

## An evidence record's derived time must be the difference of the columns it quotes, not of a driver's later poll — the review takes the record's own arithmetic

A derived figure in an evidence record (e.g. "after the daemon answered") must be computed from the instants the record itself quotes. On InterWeave #901 (2026-12-13) the driver's own line printed the gap measured to its next `status` poll (5.620 s). The table, though, quoted the bridge's stderr line (16.173 s), and the difference of the quoted columns was 5.469 s. The blind review raised this as a P2 (F1). Also from that round: quote a `status` block whole or say what was left out, and give a placeholder like `<state dir>` one meaning throughout.

**Why:** reviewers check a record by redoing its arithmetic, and a figure taken from an instant the record does not show cannot be reproduced.

**How to apply:** before committing a spike or evidence record, recompute every derived column from the quoted columns, and state which instant each time is measured at. Related: [[spike-facts-cite-committed-runs]].

Arming mechanics seen the same day: `fabric-pr arm N --authorization <msg-id>` also needs `--basis "<one line>"`. `wait-merged` gives up after 2400 s (exit 4) while checks are still pending, and running it again is fine.

*References: spike-facts-cite-committed-runs*

*Anchors: `packaging/claude-plugin/evidence/2026-12-13-v0.5.0-bridge-three-endpoints-and-b3.md::after the daemon answered`*

*Observed 2026-12-13 (rust-services-dev)*
