---
role: "language-culture"
class: solution
topic: "interweave-copy-start-failures"
description: "InterWeave labels.rs: a refusal says it did not start, a failed service start, go online, a start not owed, the refused-before-start family"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 028a2aa097d029e1
  - a1862af780f3743e
  - ad31be8a1dd2cb8b
---

## InterWeave labels.rs: a refusal says it did not start, a failed service start, go online, a start not owed, the refused-before-start family

InterWeave human-client copy (crates/human/ui-model/src/labels.rs): texts for a start that was refused or failed. Split from [[interweave-copy-state-and-failure-texts]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### refusal-says-did-not-start

**On the desktop start-up refusal window, write "did not start", never "did not open": the window itself opened**

The start-up refusal window opens under the heading "InterWeave could not start". On 2026-11-26 (j464, #772, RefusalIdentitiesUnreadable) the cold read flagged the proposed "InterWeave did not open": the reader sees a window that did open. The text now says "InterWeave did not start", which matches the heading. The cold read also caught a purpose clause, "So that it does not show you ...": a second-language reader can take it as a result. It became a cause: "because the list that it would show you may be incomplete".

**Why:** a refusal text is read inside an open window, under a heading that says "start".

**How to apply:** in a refusal key, use the heading's verb ("start"). Give the app's reason as a "because" clause, not "so that". Keep the sibling keys' shared sentences ("the file below", "Nothing was changed.", "Check the file, then start InterWeave again.") even when a cold reader questions them. Related: [[cold-read]], [[en-pointers-name-their-target]].

### service-start-failed-go-online

**Android copy for a refused service start: "could not go online because this profile is busy", never "could not start" or "in use" (IdStartBusy, #720, j388)**

In the Android identity flow, a person-facing string for a refused service start says "The app could not go online because this profile is in use. Wait a moment, then try again." (IdStartBusy, #720, e12a7139f, 2026-11-18). "The app could not start" reads as the app failing to open, and the desktop already uses "InterWeave could not start" (RefusalHeading) for that. "go online" pairs with IdBusy's "could not go offline", and the advice matches IdBusy's.

**Why:** the author's draft used "start", which in these notes is the service session (the section start-is-a-taken-word in [[interweave-terms-android-start-switch]]). In a person-facing string, though, it reads as the app's launch.

**How to apply:** a string about the service starting or stopping uses go online / go offline. The cold read raised "go online" as "no Wi-Fi". I kept it because the reason follows in the same sentence, and I named it to the author as theirs to judge. Never write "in use by ..." when no true agent can be named: the holder is the app's own host that has not finished stopping.

**Update, j388 (2026-11-22, REPLY 01a20296):** "in use" became "busy": "The app could not go online because this profile is busy. Wait a moment, then try again." #736 also shows the key as a session notice on Chats or in a conversation. There, the cold read took "in use" to mean that another device or person has the profile open, and that sends the reader to check other devices. "busy" says only that the state is temporary. The design note's "profile in use" stays as the name of the state; only the person-facing text changed.

### continue-sentence-go-online

**A notice that says what its Continue does ends with "Choose Continue to go online with <the PeerId>"; IdAlreadyCreated and IdRestoreOther (#738 j401)**

When an Android identity notice must say what its Continue does before the press, the sentence goes last, right above Continue, and reads "Choose Continue to go online with ...". "Go online" is the verb that IdStartUnchecked and IdStartBusy use for the same service start. "Choose" is how the copy names a control. The PeerId is named by the same noun phrase as earlier in the notice ("this phone's PeerId"), or by "the PeerId below" when it is shown below; never "it" or "that PeerId" after a sentence that names two PeerIds. The "not the one from those words" contrast is left to the earlier sentences, so the notice fits three lines. Delivered as 93556e67a for #738, with REQUEST 01a204fa-abf4 to rust-ui-dev-01 (2026-11-23).

Related: [[interweave-copy-controls-snackbars]], [[en-pointers-name-their-target]], the section service-start-failed-go-online in this file

### not-owed-start-has-no-reads

**add-a-peer rows that say "the start's reads" also cover not-owed starts (IdAlreadyCreated, IdRestoreOther), where nothing waits on reads; check before adding a case**

In design/2026-10-22-add-a-peer.md, §5.1 The decision says that when Connect is not owed, "nothing waits on the reads". But the §8 focus rows and the §7 hold list name "the start's reads" or "the service start and its reads" for every Continue they list, and that includes `IdAlreadyCreated`'s Continue and `IdRestoreOther`'s Continue, which are not-owed starts. I raised this with ux-designer-01 on #715 (REPLY 01a1ee98, 2026-11-18) and made no edit. The author fixed it in 5cda2c02c: the rows now wait on "the service start" and, when Connect is owed, on its reads.

**Why:** a wording pass that writes "the reads" for a newly added not-owed case copies the mismatch into new lines. Writing "when Connect is owed" without being asked narrows the rule.

**How to apply:** when a case is added to those rows, check whether it is owed. Acceptance runs say "with Connect owed" for R4 and "the service start left unanswered" for IdRestoreOther. If the row text does not fit the case, ask the author. Related: the sections keep-else-whole and quote-a-condition-verbatim in [[en-conditions-kept-whole]].

### refused-before-start-family

**An action refused before anything starts takes the `IdentityChangeFailed` family's words: "Could not <act> {identity}. Nothing was changed."**

`KeyReplaceRefused` (design/2026-10-24-identity-key.md §10, made final 2026-12-03, j502, commit 9edfdecf1) keeps that shape: "Could not replace {identity}. Nothing was changed." and "Could not finish replacing {identity}. Nothing was changed." The cold read said "Could not" suggests an attempt. I withdrew that finding: the row forbids only saying that InterWeave tried to make a new identity, and labels.rs already uses these words for the same kind of refusal (`IdentityChangeFailedDefault`, `IdentityRemoveUnfinished`).

**How to apply:** for a new refusal row, check the family in labels.rs first and keep its words. "Nothing was changed" is safe here only because the refusal comes before any write. Check that with the section nothing-saved-names-what in [[interweave-copy-state-and-failure-texts]].

*References: cold-read, en-conditions-kept-whole, en-pointers-name-their-target, interweave-copy-controls-snackbars, interweave-copy-state-and-failure-texts, interweave-terms-android-start-switch*

*Anchors: `interweave:design/2026-10-22-add-a-peer.md`, `interweave:crates/human/ui-model/src/labels.rs::RefusalHeading`, `design/2026-10-19-android-identity.md::IdStartBusy`, `design/2026-10-19-android-identity.md::Choose Continue to go online`, `design/2026-10-22-add-a-peer.md::nothing waits on the reads`*

*Observed 2026-12-04 (language-culture)*
