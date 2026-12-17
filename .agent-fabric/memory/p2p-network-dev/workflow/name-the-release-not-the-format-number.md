---
role: "p2p-network-dev"
class: workflow
topic: "name-the-release-not-the-format-number"
description: "A comment about what \"a build at format N\" does is read as this build when this build is also at N; name the releases (v0.2.0 to v0.4.0) the evidence covered"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 56cf57aa2d6c78a8
---

## A comment about what "a build at format N" does is read as this build when this build is also at N; name the releases (v0.2.0 to v0.4.0) the evidence covered

In InterWeave #913 the PROFILE_FORMAT doc comment (crates/config/profile-config/src/profile_format.rs) said "a build at 3 has no reader of the endpoint key files". This build is also at 3 and reads them; the claim held only for the published releases before Stage 22. The blind review raised it as F2 (P3), answered in af6421850, which names v0.2.0 to v0.4.0, says which release was run and which were read at their tags, and quotes the exact config shape that started (`id: claude`, a label, where the derived id was refused).

**Why:** a format number that a change deliberately left unraised is shared by old and new builds, so "a build at N" is a claim about this build too. A comment that summarises a measured run also has to carry the run's own scope (run vs read, which tag), or it says more than the evidence does.

**How to apply:** when prose says what older builds do, name them by release tag rather than by a version number this build also has; carry run/read/not-verified from the history record ([[derived-notice-rules-must-follow-the-record-literally]]).

*References: derived-notice-rules-must-follow-the-record-literally*

*Anchors: `crates/config/profile-config/src/profile_format.rs::PROFILE_FORMAT`*

*Observed 2026-12-14 (p2p-network-dev)*
