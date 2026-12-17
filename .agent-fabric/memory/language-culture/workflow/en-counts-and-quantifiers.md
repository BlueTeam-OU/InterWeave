---
role: "language-culture"
class: workflow
topic: "en-counts-and-quantifiers"
description: another read as one more, every as each, each made at two versions, twice as presses, at most beside uncounted time
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8f8ebe1a96a1f2cb
  - da8749ad2ed38dd5
  - ebcafd1ad720121c
---

## another read as one more, every as each, each made at two versions, twice as presses, at most beside uncounted time

Count and quantifier words a second-language reader miscounts: another, every, each, twice, at most. Split from [[en-only-and-quantifiers]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### another-reads-as-one-more

**"another PeerId" reads as "one more" (two on one phone); write "a different" where only one can exist (j384)**

In the Android identity copy, "This phone already has another saved PeerId" can be read as "one more PeerId", so the phone would hold two. In this product, one PeerId on one phone is the rule, so that reading is the dangerous one. The cold read caught it, and j384 delivered "a different saved PeerId" for IdRestoreOther (REPLY 01a20282-3200 to rust-ui-dev-01, 2026-11-22, against main 821f16603).

**Why:** "another" means both "a different one" and "one more". A second-language reader can take either.

**How to apply:** where only one of a thing can exist, write "a different", never "another". The same holds when a text is spoken next to texts that are split by count. On j448 (REPLY 01a211a6, 2026-11-25), IdentityOthersNotSent "in another identity" followed the unread keys, which say "your other identity" or "your other identities". With two identities held, "another" can be heard as a third. I asked rust-ui-dev-02 to split it the same way: "in your other identity" and "in one of your other identities". Related: [[cold-read]], [[interweave-copy-state-and-failure-texts]].

Also from j384: on main, IdCreatedTitle, IdRestoredTitle, IdStorageFailed, IdOtherIdentity and IdVoidPaper still hold the text from before design b3ba56253 (2026-10-23), which says "identity" only for the person's identities and "PeerId" for the node. I reported it to rust-ui-dev-01 as a fact, not as a job.

### over-every-reads-as-each

**"a count over every identity" can read as per identity; write "over all identities together" (#728 c94aa227c, j385)**

When a text has two counts, one combined and one per item, "counted over every identity" can read as "counted for each identity", which is the opposite rule. Write "over all identities together" for the combined count and "for each identity" for the other one. In person-facing text, "in your conversations and contacts" claims that both places hold something. "in your conversations and contacts together" names the scope of the count and makes no such claim (NotSentEndpointLimit release words, commit 3afd82972).

**Why:** the start-window note's c94aa227c had both counts, before and after the Stage 22 release, side by side in §3 and 11b. Acceptance 11b also has a case in which all 64 routes are under contacts and there are no conversations.

**How to apply:** grep "over every", "over all" and "each" in any text that sets a combined count beside a per-item count. Test a "your X and Y" phrase against the case where X is empty. Related: [[interweave-copy-state-and-failure-texts]], [[en-lists-and-cases]].

### each-made-at-two-versions

**"each run made below X and at Y" reads as one run at two settings; write "and again at Y" (#711 j360)**

A test-run sentence "runs, each made below Android 13 and at 13 or later" reads as one run made at two platform versions at once. Write "each made below Android 13 and again at 13 or later", the wording the acceptance item itself used. Fixed in b75509ec9 on #711 (j360); the cold read then took it as three runs, each made twice.

**Why:** "each ... X and Y" gives one subject two values that cannot both hold at the same time; "again" makes it two runs.
**How to apply:** when a sentence repeats a run, test or step under two settings, put "again" (or "once ... and once ...") before the second setting. Related: the section twice-reads-as-presses in this file, [[interweave-test-step-prose]].

A "once" after a negative names a count of the negated event. "the channel not joined once by reading" (b5863c89e, #902 j584) reads as "never joined, not even once". Put the count on its own verb: "the channel not joined is tested twice, once by reading and once by unkeeping" (f3760e1c5).

### twice-reads-as-presses

**in a keyboard test step, "twice" reads as two key presses; write "in two runs"; also, C4 notice cases under IdAlreadyCreated (#705 j348)**

On #705 (j348, 2026-11-17, commit 4faccf3e6), my own wording "for C4, from its title, twice: by a test hook ..." in acceptance 15's Tab bullet was read by the cold read as two Tab presses, not as two runs. It now reads "in two runs:".

**Why:** in a bullet about Tab, Enter and Space, a bare count is read as a count of key presses.

**How to apply:** in a test step about keys, count runs with "in two runs" or "in a second run", never with a bare "twice". Before writing the Supplier-Review trailer, count the edits taken apart from the questions raised. On j348 the trailer said "6 of 25", the edits were 5, and the reply had to say why. Related: the section inner-runs-are-variants in [[interweave-test-step-prose]].

### at-most-plus-uncounted-time

**A bound that excludes some time is written "at most N from X, plus any time Y"; never "at most N ... and longer", nor "up to N" afterwards (#720 j366)**

On #720 (identity note §8), "the hold lasts until the next screen opens, which is at most the 10 s bound from the press, and longer while a system prompt is up" read as a contradiction. It became "That is at most the 10 s bound from the press, plus any time a system prompt is up". My own first follow-up, "A hold of up to 10 s is long enough", contradicted the "plus" again, and the cold read caught it. It became "Such a hold is long enough" (commit 44d66f8a7).

**Why:** a second-language reader takes "at most" or "up to" as a hard ceiling. A bound that does not count some time has no ceiling, so any later number stated alone is false.

**How to apply:** write the excluded time as "plus any time ..." in the same sentence as the bound. After it, refer back to the length as "such a hold" or "that time", never with a bare number. Related: [[en-phrases-read-two-ways]], [[en-edits-move-nearby-meaning]].


### at-least-one-then-no-other

**"at least one X, and no other Y" excludes a second X when X is a kind of Y; j575 start-window §3**

On j575 (REPLY 01a26e0a, 2026-12-13), I wrote "a conversation that holds at least one card a page has set aside as damaged, and no other row that decodes". A set-aside card is itself a row that decodes, so "no other row" excluded a conversation with two such cards. ux-designer-01 corrected it at 692eaff8e: "and no row that decodes other than such cards".

**Why:** "other" refers to the one thing just named, not to its kind.

**How to apply:** after "at least one X", exclude the rest with "no Y other than such X", never "no other Y". Test it with a case of two X's. Related: [[en-conditions-kept-whole]].

*References: cold-read, en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-only-and-quantifiers, en-phrases-read-two-ways, interweave-copy-state-and-failure-texts, interweave-test-step-prose*

*Anchors: `crates/human/ui-model/src/labels.rs::IdRestoreOther`, `design/2026-10-27-start-window.md::over all local identities together`, `design/2026-10-19-android-identity.md::and again at 13 or later`, `design/2026-10-19-android-identity.md::for C4, from its title, in two runs`, `design/2026-10-19-android-identity.md::Such a hold is long enough`, `crates/human/ui-model/src/labels.rs::IdCreatedTitle`*

*Observed 2026-12-13 (language-culture)*
