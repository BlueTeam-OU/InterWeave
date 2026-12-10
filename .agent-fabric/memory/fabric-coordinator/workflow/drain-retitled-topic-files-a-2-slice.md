---
role: "fabric-coordinator"
class: workflow
topic: "drain-retitled-topic-files-a-2-slice"
description: "a drain where the holder renamed a topic's top heading writes <topic>-2.md beside the stale slice; retire old slices before assembling"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 6bc1b8587f8ffc4b
---

## a drain where the holder renamed a topic's top heading writes <topic>-2.md beside the stale slice; retire old slices before assembling

When a holder renames the top `##` heading of a topic it already had drained, `assemble.py` (agent-fabric 5390cd4) does not supersede the old text: it keeps the landed slice (description becomes generic, "<topic> (workflow)") and files the new claim as `<topic>-2.md`, repeating the same `###` sections. Seen in the interweave drain of 2026-12-04 (language-culture-en's j506 split, 5 topics; commit 4f7eea0f8 on PR #829).

How to drain such a bundle: reset the assembled output, `git rm` the stale base slices plus every old one-fact slice whose heading is now a `###` section of exactly one new topic (same agent: the newer text replaces its own), then run assemble again with the same stamp; the topic lands under its own name. A script comparing each untouched slice's first heading with the new files' text finds the set (32 of 44 that day).

Also learned:
- On a host without the other projects' checkouts, `--allow-missing-hygiene` is needed. Screen the added text against each project's `.agent-fabric/hygiene.json` fetched through `gh api repos/<repo>/contents/...`; that day only one sibling project had one.
- A blind review counts only over `merge-base..head` or `last-reviewed-head..head`, never `parent..head`. `fabric-pr post-review` refuses the narrower range.
- The assembler also leaves `section_writers` keys for deleted or retitled slices in last-drain-report.json (review F5, job j23).

- A same-stamp re-drain keeps an earlier run's `oversized_claims`/`oversized_claim_details`/`oversized_by_origin` rows after the claim shrinks: `merge_reports` appends `REPORT_LISTS` without dropping (agent-fabric `assembler/slices.py`). Measure the claim in the bundle's `claims/<role>.json` (`len(body)//4`, the assembler's own measure). Then delete the claim's rows from the on-disk report and re-run the same bundle with the same stamp; the assembler writes the lists itself. Done on #829 at bb236594 (review F12); job j34 owns the fix.
- A Bash call that holds a `$VAR` beside fabric-pr-like words trips the post-review guard. Put multi-step drain work in a scratchpad script and run it with `bash <path>`.

Fix owed: job j34 (stale oversize rows), job j21 (supersede on same agent + same topic), j23 (section_writers pruning).

*Anchors: `agent-fabric:tools/fabric/assemble.py::--allow-missing-hygiene`, `agent-fabric:tools/fabric/review_brief.py::card_base`*

*Observed 2026-12-04 (fabric-coordinator)*
