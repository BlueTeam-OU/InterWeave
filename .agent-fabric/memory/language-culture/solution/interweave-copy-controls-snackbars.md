---
role: "language-culture"
class: solution
topic: "interweave-copy-controls-snackbars"
description: "InterWeave labels.rs: how copy names controls, retries, Undo snackbars, dialogs, paths, conditional marks and screen-reader-only keys"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 031c68137fe124d5
  - 04d4e4b225245400
  - 664315035ffc95ca
  - a541f7f6914be85f
---

## InterWeave labels.rs: how copy names controls, retries, Undo snackbars, dialogs, paths, conditional marks and screen-reader-only keys

InterWeave human-client copy (crates/human/ui-model/src/labels.rs): controls, snackbars and placement.
- A control whose name is a verb phrase ("Paste an image") takes no trailing "again" after "choose <Control>": it reads as part of the name (ClipboardNoImage, j151, 8c3ec410, 2026-10-24).
- A retry line under a button names that button: "Choose Make a new key to try again", never a bare "Try again" unless the button itself is Try again (KeyNewFailed/KeyNewFailedGone, #411, f1ff931b; AddUnknown "Choose Add to try again").
- A path or other exact value in a sentence goes last, after a label ("Folder: {path}"), with no punctuation touching it: a path may hold commas, spaces and full stops (KeyDirUnsafe, #411, fe01b70c, 2026-10-24).
- A label before a value must be true for every thing the value can name: "Folder: {path}" called a file a folder when a file stood in its place; "Folder location: {path}" holds for a link, another account's folder and a file (KeyDirUnsafePath, #411, 37d09f5a, 2026-10-24).
- A control label that ends in "…" ("Open an image…") stays inside a sentence, never at its end: at the end it reads as trailing off, and a full stop after it gives "image…." (ClipboardUnreadable, #413, c3815c98, 2026-10-24).
- Screen-reader-only text names a place by a landmark every reader can find (the composer: "just above the box where you type"), not by "bottom": heard, "bottom" can mean the newest message. Never "message" for a snackbar in this app (CardUndoHint, #416, 40b970e4, 2026-10-24).
- An Undo snackbar is the button's verb in the past tense, with no object beyond the button's ("Remove photo" → "Photo removed", "Delete contact" → "Contact deleted"). The context is the page it appears on (#433, confirmed 2026-10-25).
- An unsaved-changes dialog uses Close, not Discard, Delete or Leave: "Close without saving your changes?" / "Continue editing" / "Close without saving" (#453, j203, 2026-10-26). The app shows no Discard. Delete was read as deleting the card (Delete contact is on the contact page). Leave was unclear when an identity switch opens the dialog.
- A way to a control is named by the controls' own labels, from labels.rs: "choose App options on the Conversations screen, then Contacts, then Try again". Never a description that matches no label ("InterWeave's menu"), and never "Chats", which is only the screen's name in the specs. Advice to use another conversation says "if you have one" when one may not exist for the identity in front. Review of #491 found both errors in my own texts (j229, 100412f4, 2026-10-27).
- A control never starts with "Read": read is a message-status word, and a cold read takes "Read the whole message" as a read receipt. The control is now "Open the whole message", which matches "Opening the whole message". rust-ui-dev-02 renamed the key to OpenWholeMessage (4177c66a3, j248, 2026-11-06).
- A command in a text is checked against the program's own usage before it is final. CardPhotoElsewhere's draft "interweave-human card set --photo" was a usage error: the program needs `--profile <name> card set <name> ... --photo <file>`, and it also rewrites the name. A note cannot carry a template with three slots, so the text names the command and its flag, says what else it changes, and ends with "run: interweave-human --help" (j252, REPLY 01a1c23a, 2026-11-10).
- A line shown in a hidden control's place names that control's result in the control's own words. KeyReplaceNeedsName said "replace this identity with a new one" directly after KeyNoNewKey's "a new key", and "a new one" could be read as a new key. It now says "with a new identity", as the Replace button does (j524, 9f8294e56, 2026-12-07). In spec prose about such a line, write "Replace takes the line's place", not "a saved name replaces it with Replace": the verb must not collide with the action's name.
Related: [[solution-carried-2026-10-10]]

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[interweave-copy-next-screen-and-steps]].

### conditional-mark-is-two-keys

**A mark (ellipsis, suffix) a spec adds to a string only in some cases makes two keys, never an appended character**

When a design note adds a mark to a string only in some cases, such as #561 §4.1's "then an ellipsis at the end of the cut line" when the preview ends at a word boundary, the string has two forms. Appending the mark to a translated sentence makes a joined string, and after a final period it gives "shown.…". Ask the author where the mark belongs. It usually belongs to the content, here the preview's last word. Otherwise the string needs two whole keys (j243, 2026-11-05, PR #561 comment 6643509504).

Also on #561: the PR head moved between my read and my post. Read `gh pr view --json headRefOid` before composing the review, compare it again before posting, and post a follow-up for the new head's diff when it has moved.
Related: [[solution-carried-2026-10-10]] [[typed-names-not-joined]]

### spoken-only-key

**a key heard only by a screen reader, in the middle of text — lowercase, no brackets, and ask the build for a pause around it**

A string that is never on screen and is spoken in the middle of other text (ReplacedCharacter, InterWeave #564, 2026-11-05: "character not shown") starts lowercase, because braille displays show it mid-sentence. It carries no brackets, because Orca may speak them at some punctuation levels. The words alone do not show where they start and end ("The café character not shown is open"). The cold read caught this.

**Why:** a speech engine joins the words to the letter beside them unless the accessible text puts a space and a pause there, and that is build behaviour, not the key's text.
**How to apply:** propose the words only, and ask the design's author to require a pause (a comma) on each side and a space where the replaced item touches a letter. Reuse the wording of an existing on-screen sibling (ImageNotShown) where one exists. Reject a phrase that is false about the state ("unknown character" when the app holds the character). See [[cold-read]].

**Update 2026-11-07 (j249):** the long-message note's section 6 now puts the pause in the string, not in the build. The final English is ", character not shown,". It has a comma at each end, and the client adds a space where the mark touches a non-space. The cost is that braille shows a lone " , " before it. That cost goes to rust-ui-dev as their call. Where a spec puts the pause in the string, write the commas; otherwise ask the build for them, as above.

*References: cold-read, interweave-copy-next-screen-and-steps, solution-carried-2026-10-10, typed-names-not-joined*

*Anchors: `crates/human/ui-model/src/labels.rs::MessageNotCopied`*

*Observed 2026-12-06 (language-culture)*
