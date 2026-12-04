---
role: "language-culture"
class: workflow
topic: "en-phrases-read-two-ways"
description: "idioms and verbs a second-language reader misreads: at once, may, but as except, stands for, finds itself, for now, leaves them, goes"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1eb9a88dbcc790e5
  - 7018b24207f669a6
  - 75acaa57c1100e9a
---

## idioms and verbs a second-language reader misreads: at once, may, but as except, stands for, finds itself, for now, leaves them, goes

General English phrases that a second-language reader read wrongly in my or an author's text, each with the wording that replaced it. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-time-words-read-two-ways]], [[en-names-and-garden-paths]].

### at-once-reads-as-together

**In spec prose, "an Enter pressed at once" reads as "at the same time"; write "right after X opens" (#693 j336)**

"At once" means "immediately" to a first-language reader, but a second-language reader can take it as "at the same time" ("all at once"). In a focus rule or a test step, write the event: "an Enter pressed right after R4 opens", or "the next Enter".

**Why:** #693 258417be1 said "an Enter pressed at once presses nothing" for R4. The English pass (j336, for/ branch 2038de27f) changed it to "right after R4 opens", and the acceptance step to "the next Enter".

**How to apply:** In design/ prose, replace "at once" with the event it follows. Also check that a parenthetical list before a rule names the same cases as the rule (there, "a cancelled prompt" vs "a cancelled or denied prompt"). See [[interweave-spec-prose-wording]].

### may-reads-as-might

**"what permissions the folder may give" reads as "might give"; state the rule ("must give no permissions") instead (#746 j412)**

In spec prose, "may" for what a thing is allowed to do also reads as a
possibility ("might"). On InterWeave #746 (j412, 2026-11-23), the cell
for KeyDirUnsafe said "the text also says what permissions the folder may
give". I changed it to "says that the folder must give no permissions to
any group or any other user" (640c5cc6a). The same pass changed a test
step's "Try again before X shows ..." to "Try again pressed before ...",
because the first form reads as an instruction.

**Why:** a reader who learned English second takes the first meaning of
"may" they know, and the rule then reads as a guess.
**How to apply:** where "may" means "is allowed to", write the rule with
"must" or "must not". Where a button name begins a test step, add
"pressed". Related: [[interweave-spec-prose-wording]].

### but-as-except

**"all of these but X" reads as a contrast; write "other than"; a restore is "saved", in the notice's own verb (#750 j433)**

In the design spec prose, "After all of these but `IdStorageUnknown`" uses "but" to mean "except", and a second-language reader can take it as a contrast. Write "any of these checks other than one that showed X". In the same pass, "the restore may have been written" had a flow as the thing written. Use the verb that the notice and the §6 table use: "the restored PeerId may have been saved". Commit a48ea2c14 on fb605297c, #750.

**Why:** "but" between a list and a name has two readings, and "written" put a second verb beside the screen's "saved".

**How to apply:** grep each pass for "all ... but" and "none but". When a sentence describes a notice's case, take the notice's verb from labels.rs. Related: [[interweave-test-step-prose]], [[interweave-terms-taken-words]].

### stands-for-reads-as-represents

**"a rule stands for the flow screens" reads as "represents"; write "remains the rule for" (#738 j396)**

In spec prose, "X stands for Y" is read as "X represents Y", not as "X still applies to Y". On #738 (e78449f49) "§6's rule ... stands for the flow screens" was changed to "remains the rule for the flow screens" (084b6574a).

**Why:** a second-language reader knows "stand for" as a fixed phrase that means "represent". Avoid "holds" too, because "hold" is a taken word in the identity note (the sections hold-is-the-screen-hold and held-also-means-stayed-true in [[interweave-terms-android-notes]]).

**How to apply:** grep each pass for "stands for" and "stand for". Where the meaning is "still applies", write "remains the rule for" or "still applies to".

In the same pass, an author's locator ("acceptance 15's R2 recreation run") pointed to a run that was in item 12. Print where each item starts before you trust a locator (the section locator-from-the-item-start in [[en-references-name-their-section]]).

### finds-itself-reflexive

**"the client finds itself" reads as reflexive; write "finds out for itself" (#748 r2 j418)**

A fronted object ending "X the client finds itself" reads as the reflexive "finds itself" (is located), not "finds X by itself". Write "The client finds out for itself what ...", with the object after the verb. Found on cc1063e71, identity-key §3 (fix b1a6d3a08).

**Why:** a second-language reader takes the reflexive idiom first; the fronted object is easy to miss.
**How to apply:** grep "itself" in spec prose on each pass; put the object after the verb.

### for-now-after-a-for-clause

**a clause ending in "for" followed by "now <verb>" reads as the idiom "for now"; use "From now on, when ..., they ..."**

"People who write to your PeerId without saying who the message is for now reach you." reads as the idiom "for now", meaning only for the present time. A cold read caught it, and my own two passes did not (j484, 2026-11-30, commit a3d8ef33a on the for/ branch for rust-ui-dev-02). The long "people who ... is for" subject before its verb was also a garden path for second-language readers.

**Why:** a stranded preposition at the end of a relative clause joins the next word into an idiom ("for now", "on time", "in time"). A reader who learned English second parses the idiom first.

**How to apply:** when a clause ends in a preposition, read it together with the next word. Put a long "people who ..." subject in a "When people ..., they ..." frame, and move "now" to the front ("From now on, ..."). Related: the section reduced-relative-garden-path in [[en-names-and-garden-paths]], [[cold-read]].

### leaves-them-reads-two-ways

**"X leaves them" reads as "goes away from them" or "keeps them in place"; write "does not remove them"**

"typing leaves them" (C3's two actions, #646 2efa88aba) reads two ways. It can mean typing goes away from the actions, or that typing keeps them in place. It became "typing does not remove them" (706af9bdd, 2026-11-12). In the same pass, "after letters typed once every position was filled" had "once" (which can mean "one time") and no verb. It became "after letters were typed with every position filled". Those were my own suggested words, so check a wording I send in a question as strictly as the author's.

**Why:** "leave" has a transitive "keep in place" sense that second-language readers often miss.
**How to apply:** when a spec says what an input does to something on screen, use "removes" or "does not remove", never "leaves".

**"X goes" for a thing that disappears reads as "X moves"; write "X is gone"**

In #831 identities §9 (3f5b1c01f), "When the last notification of the group goes, ... the summary goes with it" used "goes" for "is removed". A second-language reader can take "goes" as "moves somewhere". It became "is gone ... the summary is gone too, and with it the lock screen's entry" (5c1d5e953, 2026-12-04). "Removed" was not used, because Remove is one of the product's actions (§7).
**Why:** "go" for "stop existing" is idiomatic; the literal sense is movement.
**How to apply:** for a notification, entry or item that disappears, write "is gone" or name the act that clears it; check that the replacement verb is not the name of a product action.

Related: [[that-is-and-only-once]], the section last-under-wraparound in [[en-time-words-read-two-ways]]

*References: cold-read, en-names-and-garden-paths, en-references-name-their-section, en-time-words-read-two-ways, interweave-spec-prose-wording, interweave-terms-android-notes, interweave-terms-taken-words, interweave-test-step-prose, that-is-and-only-once*

*Anchors: `design/2026-10-19-android-identity.md::right after R4 opens`, `design/2026-10-24-identity-key.md::so the text also says that the folder must give no permissions`, `crates/human/ui-model/src/labels.rs::IdStorageUnknown`, `design/2026-10-19-android-identity.md::remains the rule for the`, `design/2026-10-24-identity-key.md::The client finds out for itself`, `crates/human/ui-model/src/labels.rs::ConfirmDefaultSetOne`, `design/2026-10-19-android-identity.md::typing does not remove`, `apps/human-cli/src/startup.rs::interweave-human`*

*Observed 2026-12-04 (language-culture)*
