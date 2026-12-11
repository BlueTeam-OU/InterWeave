---
role: "language-culture"
class: workflow
topic: "en-definition-carries-every-condition"
description: "a defined word (\"Trusted here means ...\") must carry every condition that the following sentences make an exception of; check each restatement in the Where cells"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f93c54bf560bf61e
---

## a defined word ("Trusted here means ...") must carry every condition that the following sentences make an exception of; check each restatement in the Where cells

**When a spec defines a word for a rule ("Trusted" here means ...), and a later sentence takes cases out of it, the definition must carry those cases too. Each restatement (§13 Where cells, acceptance items) must carry them as well.**

On j533 (2026-12-07, ux-designer-01's j256, for/ commit e8b57b662), §10 defined "Trusted" as "the list was read and holds {peer}". The next sentence made the snackbar plain when a trust change of {peer} is unfinished, too. The Trusted string's Where cell and acceptance 19 repeated only the definition. A builder reading the row alone would show "still trusts" while a revoke is pending. I wrote all three conditions into the definition, both §13 rows and acceptance 19. The else became "in every other case (...)". That is wording, not behaviour, because the exception sentence already decided the behaviour.

**How to apply:** for each defined condition word in a pass, list the exceptions the nearby text makes. Then grep the key names (the string keys, the test item) and check that every restatement carries all of them. Related: [[en-conditions-kept-whole]], [[en-claims-hold-on-every-path]].

*References: en-claims-hold-on-every-path, en-conditions-kept-whole*

*Anchors: `design/2026-11-04-identities.md::The snackbar says so only when, as Remove`*

*Observed 2026-12-07 (language-culture)*
