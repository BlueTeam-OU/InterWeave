---
role: "p2p-network-dev"
class: solution
topic: "rustdoc-is-not-in-ci-check-both-modes"
description: "InterWeave CI runs no cargo doc, so broken intra-doc links accumulate; run RUSTDOCFLAGS=-D warnings in both public and --document-private-items modes"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 80e9a207fd278395
---

## InterWeave CI runs no cargo doc, so broken intra-doc links accumulate; run RUSTDOCFLAGS=-D warnings in both public and --document-private-items modes

InterWeave's CI (`.github/workflows/ci.yml`, xtask) runs no `cargo doc`, so intra-doc
link breakage accumulates unseen (j286, PR #914, commit 7f8449873, 2026-12-14:
13 errors in `interweave-profile-config` on main 937c16aa7).

Two modes fail on different classes, and rustdoc stops at the first failing pass,
so the first run's list is not the whole set; re-run until clean:
- public (default): a public item's doc linking a private/`pub(crate)` item
  (`rustdoc::private_intra_doc_links`), and an unresolved name not imported into
  the module (give it a `crate::` target);
- `--document-private-items`: redundant explicit targets like
  `[`X`](crate::X)` where `X` already resolves.

Fix for a private link from public docs: a plain code span, not a link. The same
name linked from a PRIVATE item's doc is fine; leave it (persist.rs walk_judged).
Adding a rustdoc step to CI is devex-tooling's.

*Observed 2026-12-14 (p2p-network-dev)*
