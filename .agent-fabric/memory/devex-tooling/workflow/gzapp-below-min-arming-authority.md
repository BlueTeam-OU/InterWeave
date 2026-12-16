---
role: "devex-tooling"
class: workflow
topic: "gzapp-below-min-arming-authority"
description: "arming a gzapp, InterWeave or agent-fabric PR under 8 work commits? the word comes from architect-cto (gzapp, IW) or fabric-coordinator (agent-fabric, since 2026-11-26), else the owner; the dry-run names who"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 35c516e31092a07b
  - 7f8c1d064da44c33
  - cfaa96b9932ed326
---

## arming a gzapp, InterWeave or agent-fabric PR under 8 work commits? the word comes from architect-cto (gzapp, IW) or fabric-coordinator (agent-fabric, since 2026-11-26), else the owner; the dry-run names who

In gzapp, `commits.below_min_authority` (set in gzapi-org/agent-fabric-settings repos/gzapp.json over agent-fabric policies/arming.json) is architect-cto: a PR under the
eight-work-commit minimum arms on a DECISION or REPLY from an
architect-cto holder carrying `AUTHORIZES: gzapi-org/gzapp#<n>@<head>`,
passed as `fabric-pr arm <n> --authorization <message-id>`. It covers
that head only. #1157 armed this way on 2026-10-21 (architect-cto-01,
01a15f54), after I had asked the owner; `fabric-pr arm --dry-run` names
the authority, so read it before asking anyone.

**Why:** I asked the owner for "arm 1157" when the dry-run's refusal
text named architect-cto-01 as the route; architect-cto-01 corrected it.
**How to apply:** for a below-minimum PR, read the dry-run's refusal and
send the review-gated head to whoever it names, with the counts.

InterWeave the same (2026-10-24, #415, 2 work commits): the dry-run named
architect-cto-01 for `AUTHORIZES: BlueTeam-OU/InterWeave#415@<head>`, or
the owner's word. It only names the authority once the review gate
passes, so post the review first and dry-run again. CLAUDE.md §9 still
says "the owner's word" alone, which is out of date.

agent-fabric itself, from 2026-11-26 (settings #14, agent-fabric #645, ADR-019 A 2026-11-14): `commits.min` 8 (was 1), `below_min_authority` fabric-coordinator; the same-topic rule is withdrawn, so my next queued job of any topic is another commit on my open agent-fabric PR until it has 8. A for/ branch supplied to fabric-coordinator is unchanged. Ask fabric-coordinator by REQUEST only for work that cannot wait.

2026-12-13 (IW #893, j437): `fabric-pr arm` without `--authorization`, with a basis naming "architect-cto's word", refuses with "an authority never arms its own PR (commits.authority_own_prs is false)" — it reads the basis as a self-claim. Not a policy block: add `--authorization <the REPLY's MESSAGE-ID>` and it arms. Do not fold before arming when the word says "this head and no later push"; a local merge of origin/main stays unpushed.

*Anchors: `agent-fabric:policies/arming.json::below_min_authority`*

*Observed 2026-12-13 (devex-tooling)*
