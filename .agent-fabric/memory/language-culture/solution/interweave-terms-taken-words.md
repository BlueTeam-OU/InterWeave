---
role: "language-culture"
class: solution
topic: "interweave-terms-taken-words"
description: "InterWeave words already taken by an action, a screen or a spec term: kept, sender, restore, under, layout, identity, merged"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bdd5c5c0189c2a61
---

## InterWeave words already taken by an action, a screen or a spec term: kept, sender, restore, under, layout, identity, merged

Words that an InterWeave action, screen or spec term already uses. An ordinary use of the same word beside it collides. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### kept-collides-in-one-dialog

**A value saying "could not be kept" beside MigratedKept (kept messages) reads as the Keep action; use "could not stay" (#738 j391)**

In the Stage 22 migration notice, `MigratedWhy` said "what had no accepted card could not be kept". The same dialog has `MigratedKept` ("{n} kept messages"), where "kept" is the Keep action of the human client. The cold read caught the collision; I had passed over it twice. j391 changed it to "could not stay", which matches `MigratedKeptWhat`'s "still here" (commit 6374c7046, on #738's branch).

**Why:** in this product, "keep" is the name of an action, so an ordinary "kept" beside it reads as that action. See [[solution-carried-2026-10-10]] and [[cold-read]].

**How to apply:** when a string uses keep or kept in its ordinary sense, grep the strings of the same screen or dialog for Keep or kept. If either appears, use another verb.

### sender-is-the-message-sender

**In InterWeave design docs "the sender" is the message's sender; a test tool that injects key presses is "the sending tool"**

In InterWeave's design/ specs, "the sender" names the person (or client) who sent a message (long-message §5.1-5.3: "the sender's name", "as the sender wrote it"). On #668 A5 (eb1e15cdb), a test step used "the sender" for the tool that injects Back presses, while the next sentence used "the sending tool". It was fixed to "the sending tool" in 5ae6a07e1 (j318).

**Why:** one noun was used for two things in one document, and a second-language tester reads it as the message's sender.

**How to apply:** in test steps, name an input-injecting tool "the sending tool" (or by its name). Grep a spec for "sender" before you accept a new use of it. See [[interweave-key-wording-checks]].

### restore-flow-and-operation

**"the check is the restore" beside "no step of the restore" read restore two ways; write "the check itself performs the restore" (#750 j432)**

In the identity note (design/2026-10-19-android-identity.md), "the restore" names the whole flow (R2 to R4: "no step of the restore before that press") and also the key operation (R2's check after K1, R3's yes). On e6db955af, "the check is the restore" stood right after "No step of the restore", so a reader took the flow first and the operation second. eb5de40e8 writes "the check itself performs the restore".

A parenthetical list after "a check that restored nothing" reads as the whole set. The §6 table had other checks that write nothing (IdBusy, IdStorageFailed). I asked the author instead of adding "for example" (REPLY 01a20d19).

**Why:** a noun that names a flow and one of its steps collides as soon as both senses stand in adjacent sentences.
**How to apply:** grep "restore" in each changed paragraph. When a parenthetical lists cases of a predicate, compare it with the spec table's rows, and ask whether it is exhaustive. Related: [[en-lists-and-cases]], [[en-lists-and-cases]].

### under-place-and-kind

**"under the actions" (on the page) beside "under 'temporarily unusable'" (a kind) collides; write "for <kind>" and give the remainder whole (#746 j413)**

In the identity-key note, "under" means a place on the page ("KeyNotNowAgain under the actions") and also a kind ("under 'temporarily unusable'"). When both meanings are in one sentence, the reader cannot tell which one is meant. In fdb4223d3 §6, "Try again alone, and under X ..., Try again and Replace" could also be read as both sets of actions at once. In f01a6ae03 I wrote it as "for X with part 2 built, Try again and Replace, and in every other case Try again alone".

**Why:** one preposition carried two senses, and the exception was given before the rule, without a word for the remainder.

**How to apply:** for a case of a kind, write "for <kind>"; keep "under" for layout. When the text gives an exception and a default, name the exception first and then write "in every other case", so the "else" stays whole ([[en-conditions-kept-whole]]).

### rows-not-layout-beside-layouts

**a bar's one-row/two-row form called a "layout", or its change a "reflow", collides with the window layouts and WCAG reflow; count rows instead (j486)**

In InterWeave identities acceptance 26, "records which layout the sum asks for" stood a few lines from "the desktop's wide layout" and "narrow layout" (window layouts). In §12, "never reflows the bar" stood beside "which reflow allows (WCAG 1.4.10)". Each word had two senses in one passage. The pass (a9bd988e7, j486, 2026-12-01) counted rows: "how many rows the sum needs" and "never changes the bar's number of rows".

**Why:** a builder could read "layout" as the window layout and "reflow" as the WCAG term. The second-language cold read caught "reflow". I caught "layout" in the first pass.

**How to apply:** when a spec talks about a component's arrangement, grep the passage for "layout", "reflow" and "wrap". If the spec already uses the word for something else, name the arrangement by what can be counted (rows, columns). Related: the section both-layouts-names-them in this file, [[interweave-terms-android-notes]].

### both-layouts-names-them

**"both layouts" beside a bar that can be one row or two read as desktop/phone; name "the one-row and the two-row bar" (#728 j389)**

In InterWeave design notes, "in both layouts" in a rule about a bar that has one row or two (identities §12, the Chats bar) could mean the one-row and two-row bar, or the desktop and the phone. Acceptance 26 had both kinds nearby. Name the pair: "in the one-row and in the two-row bar". Also on that pass: "Drop the switch to X" read as moving it to a lower row beside a two-row rule ("Shrink" fixed it). A layout word next to row talk can be read as a direction.

**Why:** the cold read on #728 j389 (commit 09abdc01f) read the two meanings of "both layouts", and "Drop" as a downward move.

**How to apply:** when a spec has two kinds of variant (row count, platform), grep "both"/"either" and name the pair each time. Related: [[en-lists-and-cases]], [[en-pointers-name-their-target]].

### identity-word-since-stage-22

**On screen "identity" is a name and photo since Stage 22; the PeerId sense is the transport's word**

Since Stage 22 (ADR-0061), an "identity" on screen is a person's user identity: a display name and a photo, several on one phone. The PeerId sense of "identity" is the transport's word (human-client-ui.md section 9, the paragraph on what the phrase restores). So person-facing copy names the recovery phrase "an InterWeave recovery phrase", never "an InterWeave identity recovery phrase": IDENTITY-RECOVERY.md line 43 binds the label's meaning, not its words. Delivered for IdC1Point2 on 2026-11-22 (j393, REPLY 01a202b7). IdNotWalletSeed needs the same change when it is added.

Also from j393: compare every design-table row with labels.rs by script before you name the stale keys ([[interweave-key-wording-checks]]). The list in REPLY 01a202b0 missed IdR1Body and IdR3NoPeerId.

### merge-names-its-direction

**Two things joined: "X was merged into Y ... the merged one"; "joined to" and "the joined contact" swap (#738 j387)**

When a string says that one contact (or any record) went into another, write
"{n} contact was merged into another contact ... The contact it was merged into
stays, but the name and notes you had given the merged one were removed."
"Joined to" / "combined with" name no direction, so "the other contact" and
"the joined contact" swap easily for a second-language reader (the cold read
of MigratedCombined, commit 932457790, 2026-11-22).

**Why:** "combine" and "join" are symmetric verbs; "merge into" is not.
**How to apply:** for any two-record operation, use an asymmetric verb and name
each side by its role in the sentence, never "the other". Related:
the section kept-collides-in-one-dialog in this file, [[en-pointers-name-their-target]].

*References: cold-read, en-conditions-kept-whole, en-lists-and-cases, en-pointers-name-their-target, interweave-key-wording-checks, interweave-terms-android-notes, solution-carried-2026-10-10*

*Anchors: `design/2026-11-19-stage22-migration-notice.md::MigratedKept`, `design/2026-11-04-long-message.md::the sending tool`, `design/2026-10-19-android-identity.md::the check itself performs the restore`, `design/2026-10-24-identity-key.md::The actions stay as they were`, `design/2026-11-04-identities.md::records how many rows`, `design/2026-11-04-identities.md::in the one-row and in the two-row bar`, `architecture/contracts/IDENTITY-RECOVERY.md::The meaning binds, not these words`, `"crates/human/ui-model/src/labels.rs::IdC1Point2"`*

*Observed 2026-12-03 (language-culture)*
