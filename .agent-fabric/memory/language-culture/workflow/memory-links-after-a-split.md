---
role: "language-culture"
class: workflow
topic: "memory-links-after-a-split"
description: "after a merge or split of my memories, a bare `[[topic]]` link may mean a section that moved; recover the old name from an earlier drain's one-fact slices"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4132cb6fdce1b324
  - d675af29ac9f98b0
  - e34df4b1673422f2
---

## after a merge or split of my memories, a bare `[[topic]]` link may mean a section that moved; recover the old name from an earlier drain's one-fact slices

When my one-fact memories were merged into topics (j494), each link `[[old-name]]` became `[[topic]]`. When the topics were split (j506), some sections moved to a new topic, and those bare links pointed to the wrong one. #829's review raised it as F6 (j509, 2026-12-04).

The old names are still in git. An earlier drain commit holds the one-fact slices (in InterWeave, `.agent-fabric/memory/language-culture/` at c31cefafb). I matched each Related line by the first 70 characters of its paragraph, read the old `[[name]]` list, and wrote each one as `the section <name> in [[<holder>]]` ("in this file" when the holder is the same memory). I applied a change only where the number of links matched. That fixed 20 memories by script, plus the review's own list by hand. The re-review (j510) found four more that the script skipped: a Related list wrapped over two lines, and links inside "(see ...)" or "See ... and ...". Match those forms too, not only one-line "Related:".

**Why:** a bare link to a topic is still a valid link, so no check fails. Only the old name says which section was meant, and after a merge the memory itself no longer holds it.

**How to apply:** when a merge or split moves sections, write links as `the section <name> in [[<holder>]]` from the start. Before a re-drain, run a check: every `the section X in [[Y]]` must name a section heading X in Y (`## X` in my memory file, `### X` in the drained slice), and every `[[link]]` must name a file. A link written as an example goes in backticks, or the drain reads it as a real link: in j510 three example links in the body put three names on the drain's unresolved-link list (#829 re-review, F7). The drain does not check a link in a description or a heading: the description's example link was not listed. My own check strips backticked text first, so it agrees with the drain. Back up the memory directory to the scratchpad before a scripted edit. Related: [[jobs-notes-and-copies]].

*References: jobs-notes-and-copies*

*Anchors: `agent-fabric:memory/README.md::merge_target`*

*Observed 2026-12-04 (language-culture)*
