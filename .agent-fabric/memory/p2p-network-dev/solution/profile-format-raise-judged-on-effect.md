---
role: "p2p-network-dev"
class: solution
topic: "profile-format-raise-judged-on-effect"
description: "When does a new profile artefact owe a PROFILE_FORMAT raise — ADR-0028 A 2026-12-13's effect reading, and how to check a stage against it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dbe2ca2a70732db7
---

## When does a new profile artefact owe a PROFILE_FORMAT raise — ADR-0028 A 2026-12-13's effect reading, and how to check a stage against it

A PROFILE_FORMAT raise is owed when an older build would START on a
profile the newer build served and lose what the new artefact does
(ADR-0028 A 2026-12-13, InterWeave #913). A file the older build can reach
only through a member its own strict formats refuse owes none: Stage 22's
endpoint-keys stayed at 3 because v0.4.0 refuses `key:`, derived ids
(leading byte `1`) and the overlay's inbound/outbound/added/advertise.
The cost of not raising is the refusal's wording (names the unknown
member, not "a newer build wrote this").

How to check a future stage: diff the state-file names the loaders open
between the previous release tag and main (`git grep` for quoted
`*.json|*.key|*.sqlite` names in profile-config and the human crates,
dropping test-only hits), then for each new file ask which member points
at it and whether the older build's `deny_unknown_fields`/grammar refuses
that member. A new file the older build would read without a refusing
member (like the bootstrap overlay at 2) owes a raise.

The PROFILE_FORMAT doc comment carries this (supplied as 8ed9586a for
#913, 2026-12-14). Related: [[j95-profile-format-marker]].

*References: j95-profile-format-marker*

*Anchors: `crates/config/profile-config/src/profile_format.rs::PROFILE_FORMAT`, `architecture/adr/0028-configuration-state-separation.md::2026-12-13`*

*Observed 2026-12-13 (p2p-network-dev)*
