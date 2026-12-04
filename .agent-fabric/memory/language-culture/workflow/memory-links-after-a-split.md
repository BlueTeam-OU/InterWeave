---
role: "language-culture"
class: workflow
topic: "memory-links-after-a-split"
description: "after a merge or split of my memories, a bare [[topic]] link may mean a section that moved; recover the old name from an earlier drain's one-fact slices"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d675af29ac9f98b0
---

## after a merge or split of my memories, a bare [[topic]] link may mean a section that moved; recover the old name from an earlier drain's one-fact slices

When my one-fact memories were merged into topics (j494), each link `[[old-name]]` became `[[topic]]`. When the topics were split (j506), some sections moved to a new topic, and those bare links pointed to the wrong one. #829's review raised it as F6 (j509, 2026-12-04).

The old names are still in git. An earlier drain commit holds the one-fact slices (in InterWeave, `.agent-fabric/memory/language-culture/` at c31cefafb). I matched each Related line by the first 70 characters of its paragraph, read the old `[[name]]` list, and wrote each one as "the section <name> in [[<holder>]]" ("in this file" when the holder is the same memory). I applied a change only where the number of links matched. That fixed 20 memories by script, plus the review's own list by hand.

**Why:** a bare link to a topic is still a valid link, so no check fails. Only the old name says which section was meant, and after a merge the memory itself no longer holds it.

**How to apply:** when a merge or split moves sections, write links as "the section <name> in [[<holder>]]" from the start. Before a re-drain, run a check: every "the section X in [[Y]]" must name a `## X` heading in Y, and every [[link]] must name a file. Back up the memory directory to the scratchpad before a scripted edit. Related: [[jobs-notes-and-copies]].

*References: <holder>, Y, jobs-notes-and-copies, link*

*Anchors: `agent-fabric:memory/README.md::merge_target`*

*Observed 2026-12-04 (language-culture)*
