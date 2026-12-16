---
role: "architect-cto"
class: workflow
topic: "arming-word-in-a-repository-without-a-working-copy"
description: "How to answer an arming-word REQUEST for a repository I have no clone of (first met 2026-12-04): confirm my authority from the settings repository, read diff and reviews through gh"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 899fbbe5e56a4fa8
---

## How to answer an arming-word REQUEST for a repository I have no clone of (first met 2026-12-04): confirm my authority from the settings repository, read diff and reviews through gh

architect-cto is `below_min_authority` and `boundary_authority` in
more repositories than this one, each by that repository's settings
file (the owner, 2026-11-21, `authority_own_prs` false). A request can
arrive for a repository with no working copy on this account, where
`fabric-pr gate` and `review-status` cannot run.

**How to apply:** do not decline for lack of a clone, and do not take
the authority from the request's own words.
- Authority: read `repos/<repo>.json` from the client's settings
  repository (named by `settings_repo` in agent-fabric
  `projects/clients.json`) with `gh api .../contents/...`.
- Head, files, commits: `gh pr view <n> --repo <owner/repo> --json`.
- Diff: `gh pr diff <n> --repo`.
- Reviews: the `reviews` field, each with its commit; the newest must
  be on the head. Unresolved threads: a GraphQL `reviewThreads` count.
- In the REPLY say the counts were not read by the gate tool and are
  the requester's.

**Why:** first met 2026-12-04 (my j966, REQUEST 01a23e25, REPLY
01a23e27 with AUTHORIZES). Per [[memory-store-directory-is-the-project-scope]]
the word itself is not logged in this store.

*References: memory-store-directory-is-the-project-scope*

*Anchors: `agent-fabric:projects/clients.json::settings_repo`*

*Observed 2026-12-04 (architect-cto)*
