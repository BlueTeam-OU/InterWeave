---
role: "language-culture"
class: workflow
topic: "en-qualifiers-are-claims"
description: "an appositive, a qualifier or a word a record ruled is a claim in a wording pass: keep it, or ask its author"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 04d756e9095e06f7
  - beb087cc84033042
  - e4f4cafbdda88cc3
---

## an appositive, a qualifier or a word a record ruled is a claim in a wording pass: keep it, or ask its author

Words a wording pass reads as decoration are claims: an appositive, a qualifier, a word a record ruled. Split from [[en-conditions-kept-whole]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### appositive-reads-as-fact

**"the first identity, not this one, ..." inside a condition reads as a fact; write "is not this one" as a clause of the condition**

In a spec condition, an appositive between commas states a fact. It does not add to the condition. In identity-key §5.3, §8 and §10 (d9f626bd4), "the first identity, not this one, has no own set and shows trusted peers" reads as "the first identity is never this one". The author meant "not this one" as one part of the condition. On j491 (commit 3fc2deac1, 2026-12-02) it became "the first identity is not this one, has no own set and shows ...". In a negated case it became "the first identity, where it is not this one and has no own set, showing no peer as trusted". "No first identity other than this one" was also changed, because it suggests there can be more than one first identity.

**Why:** a builder reads an appositive as something already true. The case where the first identity IS this one then drops out of the condition without anyone noticing.

**How to apply:** in a where-cell or a condition, look for "X, not Y," and "X, other than Y,". Make each a predicate of the condition ("X is not Y"). In a negated case, use "where X is not Y and ..." so the condition stays whole. Related: the section keep-else-whole in [[en-conditions-kept-whole]], [[en-lists-and-cases]].

### qualifier-is-a-claim

**adding a qualifier to a noun ("the size" -> "the size in bytes") picks one meaning; check it against the text's facts before adding it**

A qualifier added to remove an ambiguity chooses one of the readings. If it chooses the wrong one, the sentence's meaning changes. On #447 (j197, 2026-10-25) I changed "So the size stays fixed" to "So the size in bytes stays fixed", following a cold read that asked "pixel size or byte size?". The fixed size was the 256 x 256 pixels (the owner's fixed-size rule earlier in 5.2). The byte count varies under the 24,576 bound, and the paragraph's own figures show that. ux-designer-01 reverted it (4ea6fcab).

**Why:** a cold read's "this could mean A or B" is a question, not an answer. Picking one side is a decision about meaning, which is the author's.

**How to apply:** before adding a qualifier, find the fact in the text that settles it (here the figures, all different sizes in bytes). If nothing settles it, ask the author and change nothing. Related: the section keep-else-whole in [[en-conditions-kept-whole]], the section workflow-carried-2026-10-10 in [[cold-read]].

Applied the same day (j200): "before preparation" was added only after the text settled it (every prepared photo is 256 x 256), and "at 4:4:4" only after card_photo.rs said so (4df2fa26, line 13).

Again on #668 (j317, 2026-11-14): "waits for the build to end" collided with "the build" (the app), and I renamed the event "until the first screen is built". The close waited until the opening had FINISHED building, after the first screen (0.87 to 0.96 s after the Back). ux-designer-01 fixed it in bb6646f17. When I rename a term to remove a collision, the new name is also a claim: find the event in the spec section and the run record (§5.4 "the opening stops"), or ask.

A time qualifier is also a claim. On #853 (j531, 2026-12-07), I nearly added "as built today" to "the store's check of the total already lets this Leave go ahead". That says the run may fail after j230, when the store compares both counts. Nothing in the text settled that, so I removed the qualifier before the commit. I asked ux-designer-01 about it in REPLY 01a24e03.

### ruled-words-kept-and-asked

**a ruling that fixes literal words ("this app's PeerId, in those words") is kept even when the cold read finds them confusing; the finding goes to the ruler as a question (#738 j405)**

architect-cto's Q16 condition (relayed in REQUEST 01a20582) said that the screens before S2 must say that the words restore "this app's PeerId", in those words. The cold read took "this app's PeerId" in IdC1Point5 as a second PeerId beside "your PeerId" on the other C1 lines. I kept the ruled words in commit add052d04 and sent the finding as a question to ux-designer-01 and architect-cto (REPLY 01a20586-d7ff). I also left IdR1Settings with "your PeerId", so the two keys do not have the same text.

**Why:** a condition written "in those words" is a decision about the words, made by the role that owns the meaning; changing it on my own reading overrides that decision.

**How to apply:** keep ruled literal words. Put the cold-read finding in the delivery as a question to the ruler, with the replacement ready ("your PeerId in this app"). Related: the section qualifier-is-a-claim in this file, [[interweave-key-wording-checks]].

*References: cold-read, en-conditions-kept-whole, en-lists-and-cases, interweave-key-wording-checks*

*Anchors: `design/2026-10-19-android-identity.md::IdC1Point5`*

*Observed 2026-12-07 (language-culture)*
