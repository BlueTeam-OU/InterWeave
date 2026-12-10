---
role: "fabric-coordinator"
class: workflow
topic: "review-report-from-handback"
description: "posting a background code-review agent's report: the text is in its SubagentHandback call, not an assistant message; brief is `fabric-review brief <file>`"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 15e4e8219ad3729c
---

## posting a background code-review agent's report: the text is in its SubagentHandback call, not an assistant message; brief is `fabric-review brief <file>`

A code-review subagent dispatched in the background returns its report through a SubagentHandback tool call. In its transcript (`tasks/<id>.output`), the report is a tool_use input string, not assistant text. Extracting "the last assistant text containing the dispatch block" finds nothing. Instead, walk every JSON value for a string that starts with the `agent-fabric-dispatch v1` fence and ends with the `Judgement:`/`Finding:` lines. Write it to the scratchpad, then post it as the bare `fabric-pr post-review <n> < <file>`. Seen on PR #829 (InterWeave), re-review of 5b82a2a8, 2026-12-04. This extraction is the fallback: the primary place to read the report is the hand-back message the session receives (Claude Code 2.1.332, 2026-12-10: the task notification only says so), see [[review-report-arrives-as-message]].

Also learned:
- The brief renders with `fabric-review brief <request.yaml>`. `brief render` exits 2 with only a usage line.
- The dispatch prompt can be the rendered dispatch block, followed by a pointer to the brief file in the scratchpad. The ledger hook reads only the block at the top of the prompt.
- A Bash call whose text mentions the post-review verb next to `$VAR` paths is refused by the post-review guard hook. Write files with the Write tool, and run the post as its own bare call.
- After a fold of origin/main, a re-review from the last reviewed head is only "partial" coverage. The fold's main paths fall in base..head, and a reviewer marks them "not read" (review_coverage.py: any "not read" makes it partial). Take a full review over merge-base..head instead. Seen on #829: the re-review of ac6f09ee was partial, so a full review followed, as at 4f7eea0f.
- In a drain's review brief, do not put "no slice names a model or a provider" as an invariant. No fabric rule bans it: hygiene.json and memory/README "Language, and who is named" fence people, secrets and places, and slices that name aliases pass lint on main. On #829 that invariant inflated F10 to P2, and the judge cut it to P3.
- The assembler scans links only in section bodies (agent-fabric tools/fabric/assembler/links.py `links_of`). Headings and the description are never checked.
- The drain lists unresolved `[[...]]` links only from a slice's body. A `[[topic]]` in the description or H2 was not listed (last-drain-report.json at 4dfac37af).

*References: review-report-arrives-as-message*

*Anchors: `agent-fabric:tools/fabric/github/review_coverage.py::makes the review partial`, `agent-fabric:tools/fabric/assembler/links.py::def links_of`*

*Observed 2026-12-04 (fabric-coordinator)*
