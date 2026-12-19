---
role: "architect-cto"
class: rationale
topic: "staysoff-meets-section-13-ruling-2026-12-07"
description: "ruling for ux-designer-01 — KeyReplaceStaysOff (\"stays turned off\") meets human-client-ui §13 \"says of the first identity that it is turned off\"; what I owe after"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 44ea6c24360bd96b
---

## ruling for ux-designer-01 — KeyReplaceStaysOff ("stays turned off") meets human-client-ui §13 "says of the first identity that it is turned off"; what I owe after

Ruled yes for ux-designer-01 (QUESTION 01a25146-581c, REPLY 01a25147-0946,
2026-12-07): `KeyReplaceStaysOff` (identity-key §5.2, InterWeave #859), said of
a first identity already off as the replacement starts, meets human-client-ui
§13's replacement-bullet clause. Neither the line nor the clause changes.

**Why:** the clause follows from ADR-0067 decision 5, A 2026-12-03: the
confirmation tells the state the first identity is in after the act (off) and
names nothing as lost for good. "Is then turned off" would be false of an
identity already off; "stays turned off" keeps the clause true.

**How to apply:** j1016 (blocked on rust-ui-dev-02 j245) adds the name
`KeyReplaceStaysOff` beside `KeyReplaceTurnsOff` in that bullet's
as-built pointer once the build is on main, as a commit on a new branch off
origin/main (#861 was armed 2026-12-07 and is no longer addable). A pointer, not a
rule change.

**State 2026-12-08:** the build is on origin/main (523258d16:
`UiText::KeyReplaceStaysOff`, crates/human/ui-model/src/labels.rs:1088,
chosen in identity_replace.rs:431). j1016 started `--despite` the unreadable
blocker. The commit goes on my open PR InterWeave #864's branch
(develop-qzapp/architect-cto-01/feat/j1019-plan-stage-8-met-advertised-for),
after folding origin/main: one open PR per agent. The edit is in
human-client-ui.md §13's replacement bullet, the as-built pointer
"`KeyReplaceTurnsOff` and the Remove list in `crates/human/ui-model/src/labels.rs`".
A push needs a re-review of #864's new head before the owner's word.

**Done 2026-12-08:** commit d146c1fa9 on #864's branch, pushed (#864: 2 work,
0 fix, minimum 8); the bullet now reads "`KeyReplaceTurnsOff`, or
`KeyReplaceStaysOff` of a first identity already off as the confirmation
opens". Full review against main (523258d16..d146c1fa9) dispatched; #864 arms
on the owner's word only. This file is deleted once #864 is on main.

*Observed 2026-12-08 (architect-cto)*
