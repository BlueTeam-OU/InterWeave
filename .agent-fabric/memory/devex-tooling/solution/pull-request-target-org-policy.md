---
role: "devex-tooling"
class: solution
topic: "pull-request-target-org-policy"
description: "A pull_request_target workflow in a public repo ends in startup_failure with no red check unless an Actions event policy allows it (GitHub default, enforced 2026-12-02)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 26a9cbb931f88e1b
---

## A pull_request_target workflow in a public repo ends in startup_failure with no red check unless an Actions event policy allows it (GitHub default, enforced 2026-12-02)

GitHub's default Actions policy blocks `pull_request_target` in public
repositories with no event policy of their own, enforced from 2026-12-02.
Every run ends `startup_failure`, zero jobs, no failing check; the reason
is only on the run page's annotation (`moli fetch` the public run URL;
`gh run view` and the jobs API do not show it). disarm-on-push silently
stopped disarming in BlueTeam-OU/InterWeave and agent-fabric for eight
days (j415, IW PR 887).

Fix in place: BlueTeam-OU org Actions policy 29869, `restrict_action_events`
allowing `pull_request_target`, conditions repository_name
[InterWeave, agent-fabric] and workflow_path
`.github/workflows/disarm-on-push.yml` (API `orgs/<org>/actions/policies`,
header X-GitHub-Api-Version 2026-03-10; schema from github/rest-api-description).
A policy is an allow-list for the workflows it targets only. Renaming the
file or repo, or a new public repo copying the job, needs the policy
extended. Owner 2026-12-11: long-term the policy belongs in
agent-fabric-settings / fabric-repo-policy (follow-up job), like rulesets
([[ruleset-change-goes-through-settings-policy]]).

*References: ruleset-change-goes-through-settings-policy*

*Observed 2026-12-11 (devex-tooling)*
