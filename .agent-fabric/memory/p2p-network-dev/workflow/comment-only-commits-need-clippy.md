---
role: "p2p-network-dev"
class: workflow
topic: "comment-only-commits-need-clippy"
description: "A doc-comment-only supply commit can still turn CI's rust context red — clippy::doc_markdown under -D warnings wants identifiers like EndpointId in backticks"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - b7183760a087609d
---

## A doc-comment-only supply commit can still turn CI's rust context red — clippy::doc_markdown under -D warnings wants identifiers like EndpointId in backticks

#913's PROFILE_FORMAT doc-comment supply commits (j285/j287/j290) went out without a local clippy run;
CI's "rust" context failed at the Clippy step on a bare `EndpointId` in a `///` comment
(clippy::doc_markdown, implied by -D warnings). The fix was 1bc7461eb (j291, 2026-12-14).

**Why:** rustdoc prose is linted — a CamelCase identifier without backticks fails under -D warnings, so "comment-only" does not mean "nothing for clippy to check".

**How to apply:** before pushing any `///` or `//!` edit, run `cargo clippy -p <crate> --all-targets --locked -- -D warnings`
(it takes seconds on a warm target), and backtick every type or identifier in the prose. See also [[a-comment-edit-can-delete-code]].

*References: a-comment-edit-can-delete-code*

*Anchors: `crates/config/profile-config/src/profile_format.rs::PROFILE_FORMAT`*

*Observed 2026-12-14 (p2p-network-dev)*
