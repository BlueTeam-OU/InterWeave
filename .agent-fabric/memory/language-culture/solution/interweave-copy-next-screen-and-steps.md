---
role: "language-culture"
class: solution
topic: "interweave-copy-next-screen-and-steps"
description: "InterWeave labels.rs: name the next screen by what it asks, the place a step deletes, a placeholder name against the shown name"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 6d46e25db35b0cf6
---

## InterWeave labels.rs: name the next screen by what it asks, the place a step deletes, a placeholder name against the shown name

InterWeave human-client copy (crates/human/ui-model/src/labels.rs): naming the next screen, the place a step deletes, and a placeholder name. Split from [[interweave-copy-controls-snackbars]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### name-next-screen-by-its-ask

**a hint string about a later screen names it by what it asks ("if the app then asks for your recovery phrase"), so a variant of that screen gets no false promise (#728 j383)**

When a string tells the person what to do on a screen that may come next,
name that screen by what it asks the person for. Do not name the internal
condition that leads to it ("if this PeerId cannot be opened"). On #728 (j383,
commit 7a322e877) IdStorageUnknownRestore became "If the app then asks for your
recovery phrase, enter the phrase you just wrote down. It restores this PeerId."
K1 has a variant that cannot restore (IdQTitleNoPath). The conditional asks
nothing of the person there, so it promises nothing there.

**Why:** the internal condition is not a word the person knows. A promise
attached to it is false in the screen's variants.

**How to apply:** check every variant of the screen that comes next (its
title keys in §9). Check the ruling's conditions for the string as well as
the §9 rule column: Q15 required "the phrase restores it", which the rule
column did not say. See [[interweave-copy-state-and-failure-texts]].

### place-a-step-deletes

**a string that sends the person to a place: check that no step deletes it; KeyReplaceKeepsList's "share there" (#738 j402)**

A string that points the person to a place ("there", "in these conversations") must point to a place that still exists when they act. On #738 (j402, commit a07aed163), KeyReplaceKeepsList said "so you can share the new card there". The "there" was the old identity's conversations, which §5.3 step 5 deletes. The cold read caught it. The text now says "with the same people".

**Why:** the author writes the string from the list's point of view. A later step in the flow removes the place it names, and only a reading of the steps shows that.

**How to apply:** for each "there", "here" or "in these ..." in a flow's string, find the step that creates the named place and every step that removes it. Also check a list's predicate against the string that describes it: on the same row, "where you shared this card" left out the withdrawn and pending rows (fix: "or tried to share it"). Related: [[interweave-copy-state-and-failure-texts]], [[en-pointers-name-their-target]].

### placeholder-name-vs-shown-name

**A string that tells the person to look for {identity} in a list: check which name the list shows then (#751 j427)**

In a snackbar that says "If {identity} is still listed", {identity} was the name that the Remove dialog showed. But after the identity's rows (its card) were deleted, the list names it by its alias. A person who looks for the name does not find it and thinks it is gone. I wrote "If this identity is still listed" instead (design/2026-11-04-identities.md §13, commit 88e026a4c, #751).

**Why:** a placeholder holds the name from one moment; a list on screen shows the name at a later moment, and the two can be different.

**How to apply:** when a string points the person to a list or a screen by a placeholder name, check in the spec which name that place shows in every state where the string is shown. If they can differ, point by "this identity" (or the place), not by the name. Related: [[interweave-copy-state-and-failure-texts]], [[en-pointers-name-their-target]].

*References: en-pointers-name-their-target, interweave-copy-controls-snackbars, interweave-copy-state-and-failure-texts*

*Anchors: `design/2026-10-19-android-identity.md::IdStorageUnknownRestore`, `design/2026-10-24-identity-key.md::KeyReplaceKeepsList`, `design/2026-11-04-identities.md::If this identity is still listed`*

*Observed 2026-12-04 (language-culture)*
