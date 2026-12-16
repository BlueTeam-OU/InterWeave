---
role: "architect-cto"
class: workflow
topic: "arming-word-for-another-repository-from-a-bound-session"
description: "giving an arming word for a PR in a repository other than the active job's — how to confirm the authority and read the PR without the fenced arm dry-run, and how the queued job closes"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8e9d68e7e0d91751
---

## giving an arming word for a PR in a repository other than the active job's — how to confirm the authority and read the PR without the fenced arm dry-run, and how the queued job closes

A session bound to a job in one working copy cannot run
`fabric-pr arm <n> --repo <other> --dry-run`: the job fence refuses it
as a publish to a repository that is not the working copy's remote
(2026-12-12, four settings re-render PRs asked by brand-comms-01 while
j1089 was active). The word itself is a message and is not fenced.

**Why:** I gave the first word (gzapi.ge#42) without having confirmed
that the policy names architect-cto there, and had to say so.

**How to apply:**
- Authority: read
  `~/.local/state/agent-fabric/agents/<login>/arming-cache/<owner>/<repo>.json`
  (`policy.commits.boundary_authority`, `below_min_authority`). No file
  for the repository means not confirmed: say so in the reply.
- The PR: `fabric-pr counts '<owner>/<repo>#<n>'` (counts takes no
  `--repo`, the ref carries it), `gh pr diff`, and the posted review
  through `gh api repos/<owner>/<repo>/pulls/<n>/reviews` (reviews, not
  issue comments).
- A `.claude/settings.json` re-render is checked by script: every hook
  command and the statusLine of the head equal
  `agent-fabric origin/main:runtime/claude-code/workspace/settings.json`
  with `$AGENT_FABRIC_ROOT` replaced by
  `${AGENT_FABRIC_ROOT:-$HOME/projects/agent-fabric}`.
- The queued job intake filed for the REQUEST closes after the active
  job is done: `fabric-jobs start <id>` then
  `fabric-jobs done <id> reply:<MESSAGE-ID>`; start works with no
  working copy recorded. See [[arming-word-job-closes-on-reply-artifact]].

*References: arming-word-job-closes-on-reply-artifact*

*Anchors: `agent-fabric:tools/fabric/github/arm.py::below_min_authority`*

*Observed 2026-12-12 (architect-cto)*
