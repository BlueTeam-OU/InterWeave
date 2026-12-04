---
role: "language-culture"
class: solution
topic: "interweave-copy-state-and-failure-texts"
description: "InterWeave labels.rs: state and failure texts, hedges, still, this attempt, changes not saved, nothing saved, taken effect"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 36cbfbf07951555c
  - 6d0d2a02cce99b61
---

## InterWeave labels.rs: state and failure texts, hedges, still, this attempt, changes not saved, nothing saved, taken effect

InterWeave human-client copy (crates/human/ui-model/src/labels.rs): texts that state a state, a refusal or a failure.
- A hedged fact keeps its hedge in the advice too: "may be able to use it" followed by "To keep this key, update" promises what the "may" denied; write "To try to keep" (KeyNewerVersion, #411, 72a314b9, 2026-10-24).
- A case split is written with "if", never "where" ("Where it has not been sent"): a second-language reader can take "where" as a place (KeyNewPending, #411, 8dcd31a3, 2026-10-24).
- "could not be shown" is wrong for a value the app never displayed (CardPhotoNotUsed: the photo is decoded only at Accept); "could not be used" is true for a decode failure and for a size refusal alike (#414, REPLY 01a16df9-200d, 2026-10-24).
- Another admin client is "another program or window on this device", never "another app": transportctl and the command-line client are not apps to a reader. A refusal that does not prove the other change is hedged with "might have changed ... at about the same time", never "may" (read as permission) and never "almost" (there may have been no other write) (the superseded texts, #425, 65295171, 2026-10-24).
- A state line after a change by someone else drops "still": "{peer} is still not trusted" is false when the other change was a revoke of a peer trusted in between (TrustStepSuperseded, #425, 2026-10-24).
- A guard beside a button that stays puts the condition first: "If you still want to trust {peer}, choose Trust again." With "only if ..." after the verb, the cold reader dropped the condition. Repeat {peer} instead of "this peer" next to "this device" (#425, 65295171, 2026-10-24).
- A line that must be about this attempt only, beside an earlier attempt whose result is not known, makes the attempt the subject ("This attempt to add the address saved nothing."), never "The address was not saved" (a stored-state claim); a trailing "this time" is skipped by a second-language reader (AddSuperseded, #425, ad05a91e, 2026-10-24).
- The superseded texts were judged true in the eviction-floor case (desktop, another program writing over 4,096 keys during one call): "might have changed ... at about the same time" claims no cause, and s5.7 counts the floor. A rewording that states the cause ("another program's changes kept this one from being made") was declined (j172, REPLY 01a1713e).
- Session-bound drops (start window, #472, j221, 8338ce6e, 2026-10-27): rows the bound drops are "no longer shown" and "cannot be shown again", never "hidden" (Hide is an action) and never "removed" alone (reads as deleted). A button that shows rows while its effect drops others needs the reason in the text ("makes room for"): three cold reads read Show + "stops showing" as a contradiction. Don't use "earlier" and "earliest" for two different groups of rows in one text. A count line that covers messages and card proposals: "... messages and contact cards: {count}".
- A string placed at a spot a person can reach from either direction (a gap in a conversation, reached by scrolling up or down) names no direction: "more", "not shown yet", never "earlier" or "older". The start-window Earlier… keys keep their names while their texts are direction-free (#488, j225, 6ab24474, 2026-10-27).
Related: [[solution-carried-2026-10-10]]

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[interweave-copy-start-failures]], [[interweave-copy-words-against-states]].

### changes-not-saved-not-the-thing

**A failed save of an edit says "Your changes were not saved", never "Your card was not saved", when an earlier version still stands**

In a failed save of an edit to something that already exists, the subject of the failure line is "Your changes", not the thing itself. "Your card was not saved" on a page titled "Your card" can be read to mean that the card is gone, but the card the person saved before still stands. In the cards spec j207 drafts (cards §10, commit 7da2981c7, 2026-11-28), CardNotSaved, CardNotSavedPhoto and CardNotSavedPhotoSlow all became "Your changes were not saved". The accessible name became "Saving your changes", which matches CardDiscardChanges ("your changes").
A cold read also found "Your changes are still here" vague. "Still on this page" replaced it.
Related: [[interweave-copy-state-and-failure-texts]], the section word-against-every-state in [[interweave-copy-words-against-states]]

### nothing-saved-names-what

**"Nothing was saved" is false where a failed act still kept something; name what was not saved (#815, j501, cc58e4827)**

A failed channel Join can keep posts that arrived while it was in flight (channel join/leave §6.4). So `JoinFailed` and `JoinAgainFailed` changed from "Nothing was saved." to "The join was not saved.", the noun `ChannelNotJoinedReason` already uses ("The join stays saved").

**How to apply:** for every "nothing was saved/changed" in a failure text, ask what the failed act can still have stored (posts, a card, a row) and, if anything, name the thing that was not saved instead. Related: the section word-against-every-state in [[interweave-copy-words-against-states]].

### taken-effect-not-in-force

**InterWeave copy says a setting change "has taken effect", not "is in force"; design prose keeps "in force"**

In person-facing InterWeave copy, a setting change that applies now "has taken effect", and one still pending "has not taken effect yet". "In force" is the design documents' term (design/2026-11-05-unlock-policy-pending.md) and stays in specs and doc comments, never on screen. Delivered for #610's Unlock* keys, REPLY 01a1c43c-4de5-7b42-9f6c-2d0e849e50c4 (2026-11-10).

**Why:** "in force" is legal register and harder for a second-language reader.
**How to apply:** use "taken effect" in any new string about a setting change, and keep "starts" with one meaning beside UnlockTriesAgain (a pending line says "opens"). See [[solution-carried-2026-10-10]].

*References: interweave-copy-start-failures, interweave-copy-state-and-failure-texts, interweave-copy-words-against-states, solution-carried-2026-10-10*

*Anchors: `design/2026-10-21-contact-cards.md::CardNotSaved`, `crates/human/ui-model/src/labels.rs::UnlockApplied`*

*Observed 2026-12-04 (language-culture)*
