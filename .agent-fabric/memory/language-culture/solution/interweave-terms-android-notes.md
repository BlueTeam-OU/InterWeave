---
role: "language-culture"
class: solution
topic: "interweave-terms-android-notes"
description: "InterWeave Android spec terms: hold and held, focus, let go, each a taken word or a word with two senses"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 58dff615c7fd79f3
  - "8132734956831882"
---

## InterWeave Android spec terms: hold and held, focus, let go, each a taken word or a word with two senses

Words that have a fixed sense in the Android design notes (identity, add-a-peer). An ordinary use of the same word beside them collides. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[interweave-terms-android-start-switch]], [[interweave-terms-android-read-and-words]].

### held-also-means-stayed-true

**In the identity note "held" is the screen-hold term; "whether that held" and "with nothing held" collide with it (#715 j361)**

In design/2026-10-19-android-identity.md, "held" names a screen whose controls are disabled while an operation runs. The #715 revision note also used it for "stayed true" ("whether that held under the progress state") and "with nothing held". I rewrote them as "whether that was still true" and "with the screen not held" (commit 31813c13b).

**Why:** a builder reads the defined sense first, so "that held" can be read as a control being held.

**How to apply:** in the identity and add-a-peer notes, grep each pass for "held" and keep it for the hold only. Use "still true" for a rule that stays true and "holds" only for the clipboard's content.

The same collision in design/2026-11-04-identities.md (#784 j475, 2026-11-27): run (u) said "the seam held so the ask is not answered", where an identity is "held" and the seam can stay in place. I wrote "the seam delays the answer past the add's wait" (commit b1fa9b6e2). For a seam, name what it does: fails, delays, is lifted. See the section start-is-a-taken-word in [[interweave-terms-android-start-switch]] for the same kind of collision.

### hold-is-the-screen-hold

**In the Android identity and add-a-peer notes, "hold" is the screen hold; a component's lock is "a lock", never "custody's hold"**

In `design/2026-10-19-android-identity.md` and `design/2026-10-22-add-a-peer.md`, "the hold" and "held" mean the time when a screen keeps its controls disabled while a step runs. The author wrote "under custody's own hold" for the reseal's lock. On #720, in commit 5c09161df, I changed it to "under a lock that custody takes for the reseal alone".

**Why:** it was the third sense of "hold" near "the hold ends" and "every held control". See also the section held-also-means-stayed-true in this file and [[en-phrases-read-two-ways]].

**How to apply:** when you pass these notes, grep the new lines for "hold" and "held". Use "lock" for custody or the runtime, and keep "hold" for the screen.

### held-and-waits-read-as-queued

**"Back waits" and "an input the check holds" read as deferred or buffered; write "does nothing until the result"**

In spec prose about a running operation, "Back waits" and "each input the check holds" can be read as a key press that is kept and acted on later. The intended meaning was "does nothing". Write "Back does nothing until the result" and "an input that does nothing while the check runs". Keep "held" for the frozen words only. A test hook "leaves a check unanswered"; it does not "hold" it (#683 j330, commit 57d0a24ee, design/2026-10-19-android-identity.md §7, §8).

**Why:** "wait" and "hold" both carry a queueing sense. A builder could buffer the input and replay it after the result.

**How to apply:** In any "while X runs" rule, check every verb used for an ignored input. Each one should say that the input has no effect, not that it is delayed. Related: the section held-input-not-no-input in this file.

### held-input-not-no-input

**spec prose on input during a blocking step: say "holds input", never "takes no input", beside "never lost"**

Spec prose often describes a blocking step that queues key presses. In
that prose, "the app takes no input" next to "a press is never lost"
reads as a contradiction: the cold read on #642 (j295, b9d2d37d3) took
it as "the press is dropped". Write "holds input and acts on none of
it" instead, and take the wording from the author's commit message when
it says "holds".

**Why:** a second-language reader takes "takes no input" literally, as
input discarded.

**How to apply:** when a spec names a period without input, check
whether input is queued or dropped, and choose the verb to match.
Related: the section name-the-referent in [[en-pointers-name-their-target]], the section workflow-carried-2026-10-10 in [[cold-read]].

### had-focus-not-held-focus

**beside "held" controls (identity §8), a control "had focus", never "held focus"; a fallback named only in history needs "that fallback" after it is stated**

In design/2026-10-19-android-identity.md, "held" is a defined state: a control that does nothing while R2's check runs. So "the control that held it (focus)" and "whatever held focus" read as that state. On #693 (cd0ba9741, 2026-11-16) they became "had focus". The same collision remains outside that diff at §7 ("that held it when Back was pressed"), and I raised it with ux-designer.

**Why:** the cold read named it as the worst word-sense clash on that page.

**How to apply:** when a text defines "held", "hold" or "holds" for a state, write focus as something a control "has". Also: a revision note that says what a rule replaced must first state the rule ("X. Before this revision, that fallback named only Y"). A bare "not only Y" in a spec's body contrasts with text its reader cannot see. Related: the section held-and-waits-read-as-queued in this file, the section word-against-every-state in [[interweave-copy-words-against-states]].

### let-go-has-two-senses

**identity note §6: "lets go of the service" is onStop; a thread releasing the runtime is "finish", not "let go" or "hold" (#738 j400)**

In `design/2026-10-19-android-identity.md` §6 ("Foreground-only Home and a start's answer"), "lets go of the service" already names the Activity's `onStop`, and "holds the screen" names IdStartBusy. A code trace that a thread "holds the runtime" until it "lets go" reused both words in other senses; the j400 pass (e626b632b on #738) wrote "the runtime stays in use" and "the stop waits ... for the thread to finish". Also: a trace text saying a wait "ends" read as completed; for a deadline write "runs out".

**Why:** the cold read found "let go" in two senses six lines apart, and "ends its wait" read as success.

**How to apply:** when a code trace enters a design note, grep the section for hold/held/let go/ends before keeping the developer's verbs; see the section hold-is-the-screen-hold in this file.

*References: cold-read, en-phrases-read-two-ways, en-pointers-name-their-target, interweave-copy-words-against-states, interweave-terms-android-read-and-words, interweave-terms-android-start-switch*

*Anchors: `design/2026-10-19-android-identity.md::with the screen not held`, `design/2026-10-19-android-identity.md::custody takes for the reseal alone`, `design/2026-10-19-android-identity.md::does nothing until the result`, `design/2026-11-04-long-message.md::holds input and acts on none of it`, `design/2026-10-19-android-identity.md::focus stays on the control that had focus`, `design/2026-10-19-android-identity.md::Foreground-only Home and a start's answer`*

*Observed 2026-12-04 (language-culture)*
