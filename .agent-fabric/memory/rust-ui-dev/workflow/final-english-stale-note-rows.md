---
role: "rust-ui-dev"
class: workflow
topic: "final-english-stale-note-rows"
description: "when final English for a UiText value lands, the design note's strings table quoting the old text goes stale - send its owner the row diff in the same hand-off"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 09b17c3a4add17b8
---

## when final English for a UiText value lands, the design note's strings table quoting the old text goes stale - send its owner the row diff in the same hand-off

In InterWeave the identity design note (design/2026-10-19-android-identity.md) quotes each notice's text
in its section 9 strings table, and its "why" column quotes phrases. language-culture-en's final English
in labels.rs differed from those rows four times in one week (IdAlreadyCreated, IdStorageUnknown,
IdRestoreOther, IdStartBusy; later IdStorageUnknownRestore), and each time the note was out of step until
I asked its owner.

**Why:** labels.rs is mine to commit, the note's rows are ux-designer's; nothing checks them against each
other, and a reviewer of my labels.rs diff never opens the note.

**How to apply:** when a final-English value is committed, grep the design notes for the old wording
(value text and its distinctive phrase) and send the note's owner the row, the old and the new text and
the line, in one message; never edit their note. See [[labels-english-supplier]], [[prose-sweep-siblings]].

*References: labels-english-supplier, prose-sweep-siblings*

*Observed 2026-11-27 (rust-ui-dev)*
