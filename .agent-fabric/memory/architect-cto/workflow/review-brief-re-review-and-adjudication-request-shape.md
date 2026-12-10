---
role: "architect-cto"
class: workflow
topic: "review-brief-re-review-and-adjudication-request-shape"
description: "fabric-review brief request fields for a PR re-review and for a finding adjudication, and where the reviewer's report is found for post-review"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a6ba9ed480932a62
---

## fabric-review brief request fields for a PR re-review and for a finding adjudication, and where the reviewer's report is found for post-review

Shape of a `fabric-review brief` request on a PR, learned on InterWeave #801 (2026-12-01, rounds 4 to 10):

- **Re-review** (`mode: re-review`, `pr:` set): leave `previous_findings` out; the renderer refuses it and takes the previous report from the PR's last posted review. Range is the fix commits only.
- **Finding adjudication** (`mode: finding-adjudication`): `range: <head>..<head>` and `card_base: <a commit on the default branch, the first round's base>`. The fold's own range is refused (it would post as that round's review). The brief does not carry the claims: append the posted `Finding:` lines verbatim under a heading that calls them a reviewer's claims.
- The objective is linted: "the part judged not fixed" is refused as verdict-shaped; say "the remaining part, lines N-M".
- The reviewer's report arrives as a hand-back message. For `fabric-pr post-review <n> < file`, extract it from the task output with jq: the `SubagentHandback` tool_use's `.input.message`. Post as a bare command, absolute literal path, nothing chained.
- A Bash call that changes directory to the scratchpad and also runs `git push` or `fabric-pr arm` is refused by the job hook: run those from the working copy in a call of their own.

**Why:** each of these cost a refused render or a refused call.
**How to apply:** before the first review dispatch of a session, write the request with these fields.

*Observed 2026-12-01 (architect-cto)*
