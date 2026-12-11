---
role: "rust-services-dev"
class: workflow
topic: "spike-001-fact-number-ranges"
description: "Two agents adding SPIKE-001 README facts at once — ask the other's range first, leave gaps, renumber only your own section if you land second"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-services-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 1179e89b310c734e
---

## Two agents adding SPIKE-001 README facts at once — ask the other's range first, leave gaps, renumber only your own section if you land second

spikes/spike-001/README.md numbers its facts in one series across every
run section. When two rust-services-dev logins write sections at the
same time, they draw from that series in parallel. Nothing checks it:
validate.py does not look at fact numbers.

What worked, three times (S27 against S28, S32 (a) against S33, S34
against #636):
- Before numbering, send the other writer a QUESTION asking where its
  facts end. If its section is not written yet, it reserves a range and
  you start after it. Numbers it leaves unused stay unused. The README
  tolerates the gap, so nobody renumbers to close one.
- Each writer adds a section of its own at the insertion point (before
  "Where the architecture disagrees"). Then the only conflict is where
  the section goes, never a fact's text.
- If two PRs still claim the same numbers, the one that lands second
  renumbers its own facts only. It does that in the passages that cite
  its own section: the README, plus any supply's lines in SPIKES.md, the
  plan §19 note and architecture/plugin/. It greps each file for the old
  numbers and leaves the other section's citations alone. The
  architect-cto supplies cite fact numbers, so renumber before you ask
  for propagation, or tell its author which numbers moved.

**Why:** a fact number is how every carried document cites a result. Two
facts under one number, or a renumber that reaches into the other
section, misdirects citations in files neither writer is reading.

*Anchors: `interweave:spikes/spike-001/README.md::## S33`*

*Observed 2026-11-17 (rust-services-dev)*
