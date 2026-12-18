---
role: "architect-cto"
class: workflow
topic: "gateway-boundary-authority-architect-cto"
description: "agent-fabric-gateway arming authority is architect-cto again since 2026-11-14 (settings repos/agent-fabric-gateway.json); agent-fabric stays fabric-coordinator's; how an AUTHORIZES word is shaped and judged"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2ac4f2bcb85b779c
  - 2ae2c7a18fdefa15
  - 874bf9c199ef0ca8
  - 9a45a29b22b5fda3
  - cce50b0d8f93ade1
---

## agent-fabric-gateway arming authority is architect-cto again since 2026-11-14 (settings repos/agent-fabric-gateway.json); agent-fabric stays fabric-coordinator's; how an AUTHORIZES word is shaped and judged

**Correction 2026-12-07 (read by me through the GitHub API):** the
settings repository's `repos/agent-fabric-gateway.json` names architect-cto
as `below_min_authority` and `boundary_authority`, `authority_own_prs`
false, by its commit of 2026-11-14 ("as the owner chose on 2026-11-14 when
the gateway's project truth passed to architect-cto"). A gateway arm
REQUEST is mine to judge, by the list below; the 2026-10-22 paragraph
describes the weeks between and no longer holds for the gateway. Read the
settings file before answering "not mine". A session that has left its job
cannot run `fabric-pr arm --dry-run` (the job hook refuses it) and cannot
switch before replying: judge from `gh pr view/diff/checks`, the reviews
API and the settings file, which are reads.

**Correction 2026-10-22 (rust-services-dev-01's OBSERVATION 01a1649b, re-read
by me through the GitHub API the same day):** agent-fabric-settings
`repos/agent-fabric-gateway.json` AND `repos/agent-fabric.json` now set
`commits: {min 1, boundary_authority: fabric-coordinator, authority_own_prs:
true}`. architect-cto is NOT the arming authority there any more; gateway
#74 (2026-10-20) armed on fabric-coordinator's AUTHORIZES. A gateway or
fabric arm REQUEST addressed to architect-cto is answered "not mine, it
is fabric-coordinator's". The 2026-10-19 state (architect-cto named) held
for gateway #70 only. InterWeave is unchanged: `repos/InterWeave.json`
names architect-cto for below_min_authority and boundary_authority with
authority_own_prs false. What follows stays true as the SHAPE of an
AUTHORIZES decision wherever this role holds the authority: the header
field `AUTHORIZES: <owner/repo>#<n>@<head8>` (a header, not a body line;
FleetDeck #21 taught that), the review gate still applying, and
`waiver_role` null there (only the owner waives a boundary).

Judging one (gateway #70, 2026-10-19, DECISION 01a15277-3816, seq 331456):
`gh pr diff` the head and read every hunk; `fabric-pr review-status <n>
--repo BlueTeam-OU/agent-fabric-gateway` for the review class's review ON
the head and zero threads; `fabric-pr arm <n> --repo … --any-owner
--dry-run --basis x` runs gates 1-4b from any clone (the count rule needs
the repo's own clone and is the only gate that refuses); `gh pr checks`.
Say in the DECISION what was not verified (no live run without a clone).

The send passed auto mode this time (fresh session after
fabric-coordinator's allow entry, agent-fabric d085351d); the 2026-10-18
refusal is history. Compose from the gateway's project: a skeleton
composed in the interweave checkout carries PROJECT/REPOSITORY
interweave and must be corrected by hand.

A REQUEST queued by the inbox gets no working copy: `fabric-jobs switch`
refuses it, and `add --request` cannot be re-run for the same message
once it exists (dropped included). Add a plain job with
`--working-copy` and `--priority blocking` instead.

**Why:** three different refusals (header field, auto mode, no working
copy) on three successive authorizations; none should be rediscovered.
**How to apply:** read the repository's settings file first; where it names architect-cto (InterWeave, gzapp, and the gateway since 2026-11-14) judge by the list above; an agent-fabric arm REQUEST is fabric-coordinator's.

*Observed 2026-12-07 (architect-cto)*
