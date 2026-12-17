---
role: "language-culture"
class: workflow
topic: "en-pointers-name-their-target"
description: "a this, that or it in my English is replaced by the name of what it points to: that X, that bullet, this bullet, X's run"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 46c696dcff350542
  - 7a6ce13eca84de19
  - d870f03516b89eda
  - de22ae33910cb604
---

## a this, that or it in my English is replaced by the name of what it points to: that X, that bullet, this bullet, X's run

Rules for words that point to something else in the text. Each pointer names its target, because a second-language reader takes the nearest match. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-references-name-their-section]], [[en-ordinals-and-figures-name-targets]].

### name-the-referent

**a "that"/"which"/"it" after two clauses, or before text a screen reader reads next, is replaced by the noun it means**

On 2026-10-23, three drafts in a row had a pointing word with two referents, and the cold read caught each one:
- IdActiveElsewhere (#392): "..., which must not happen. This phone cannot check that." Is it the restore or the shared PeerId that must not happen? It became "One PeerId must never be on two devices, and this phone cannot check whether the identity is still active elsewhere."
- PeerRowGone (j138): "That address ..." is announced just before the next row's label, so "that" binds to the row the reader hears next. It became "The address you acted on ...".
- PeerStateThisDevice (j135): an "it" that could mean the address or the device. It became one subject.

On 2026-10-25, across three passes on #438, my own fix introduced the new pointing word each time: "It is not transitive ... needs it", "Everywhere else" (an unclear scope, from e520aaae), and "The shape key's cost ... It folds". The cold read caught all three. So a fix sentence that opens with "It" after a sentence with two nouns needs the same circling as the text under review.

**Why:** a second-language reader, or a listener with no screen to look back at, resolves "that", "which" or "it" to the nearest thing, and that is often the wrong one. Tightening the length tempts you to bring the pronoun back.

**How to apply:** in the first pass, circle every "that", "which", "it" and "this". Name the noun wherever two candidates precede it, or wherever the next text read aloud could be taken for it. When a length brief pushes back, keep the noun and state the length. Related: the section one-text-read-in-each-place in [[interweave-key-text-and-readme-checks]], the section workflow-carried-2026-10-10 in [[cold-read]].

2026-10-25, #443 (j190): again my own fixes brought new pointing words ("After it", "To undo it"), each with two candidates (Undo, Remove photo). Both caught on my reread before the push. Check every "it" a fix introduces before committing, not only the ones under review.

2026-12-13 (#902, j581, 37377697c): "a channel not joined was listed only because it held an unread post, and opening it read that post" — the second "it" has the post as its nearest noun, and "read" can be read as present or past. My first pass kept it; the cold read caught it. Now "opening the channel read that post". Each new "it" in a clause after a noun of another kind is named.

2026-10-25 (#447, j197): splitting a parenthesis into its own sentence made a new "it" ("which encoder it used": the run or the encoder). A passive ("was used") removes the pointer when the agent does not matter.

### that-x-points-back-one-sentence

**a "that focus" I add points at the nearest "that focus" before it; on #760 j451 it named the opening focus; name the thing instead**

On j451 (2026-11-25, design/2026-10-19-android-identity.md revision note), I changed "both fail until the build keeps the focus" to "keeps that focus". The sentence before it said "§6's rule does not allow that focus", which means the opening focus that the new window gives. So my "that focus" pointed at the wrong focus. The cold read caught it. The fix was to name it: "puts focus on the control that had it" (709672059).

**Why:** a demonstrative points at the nearest noun of the same kind. That noun can be the wrong one even when the paragraph is about the right one.
**How to apply:** before I add a "that X", search the sentence before it for another "that X" or "the X". If there is one, name the thing in full. See the section name-the-referent in this file.

### that-bullet-names-its-title

**A pointer to another bullet names it by its title; 'that bullet' read as this bullet, and 'last paragraph' was not a paragraph (#753 j436)**

On PR #753 r3 (7ed01a104), a sentence in the bullet "The comparison outlasts the bound" said "as that bullet's last paragraph says". It meant the bullet "An answer after the bound". The cold read took "that bullet" to mean the bullet the sentence is in. The "last paragraph" was not a separate paragraph in the Markdown either, because it had no blank line before it. Commit 9b6f6be33 changed it to "as the end of An answer after the bound says".

**Why:** a demonstrative written inside a bullet points first to that same bullet. A structure word such as "paragraph" or "item" is a claim, and the rendered Markdown can make it false.

**How to apply:** name the bullet or section by its title. Before writing "paragraph", check for the blank line in the source. Related: the section name-the-referent in this file, the section bare-section-ref-names-its-spec in [[en-references-name-their-section]].

### this-bullet-in-a-sub-bullet

**inside a sub-bullet, "this bullet" names the sub-bullet; name the thing ("the three moments at which a record is settled") instead (#773 j472)**

In identities 6.2 the sentence "A kept record is settled again at the
next of these three moments" sits in the settle bullet's "Otherwise"
sub-bullet. The cold read said "these three moments" were too far
from the list. My first rewrite was "that the start of this bullet
names". That was wrong: in a sub-bullet, "this bullet" names the
sub-bullet. Commit a69b3bd45 has "the next of the three moments at
which a record is settled".

**Why:** a self-reference to a place in the document depends on the
list level, and a builder reads it at the level where the sentence
sits.
**How to apply:** do not point to a place ("above", "this bullet");
name the thing by what it is. Related: the section that-bullet-names-its-title in this file,
the section name-the-referent in this file.

### possessive-run-reads-as-only-run

**"Acceptance 12's run" reads as if acceptance 12 had one run; name the run (j452)**

In design/ spec prose, "Acceptance N's run" with no other name reads as though acceptance N has only one run. Most acceptances have several. The author's sentence on 121d04905 (identities revision note) said "Acceptance 12's run is still blocked ... as its other R2 runs are". It became "Acceptance 12's R2 recreation run is still blocked on the `unlock` count, like the other R2 runs of acceptance 12" (28fa70cf2, j452). The change also took away the "its" that could mean the acceptance or the run.

**Why:** a possessive with a bare singular noun presupposes uniqueness, and a second-language reader takes it at face value.

**How to apply:** when a sentence names "X's run" or "X's step", check whether X has more than one. If it does, use the name the text uses elsewhere (e.g. "R2 recreation run"). See [[en-new-case-rechecks-its-rule]] and the section name-the-referent in this file.


### a-quoted-rulings-pronoun-is-the-rulings

**a "one" or "it" inside a quoted or cited ruling is resolved in that ruling's source, not in the sentence around the quotation (#835, j519 to j521)**

On #835, a §8 row cited `STATE.md` A 2026-12-04 as "the person is not told one failed". In the row, the nearby case was a settle, so j519 (eb2132b28) wrote "is not told that the settle failed". The author corrected it in 421ebd044: STATE.md's "one" is a replacement, so "is not told that a replacement failed".

**Why:** the sentence around the quotation suggests a referent, but the ruling was written in its own context. A rewrite that names the target can change what the ruling says.

**How to apply:** before naming the target of a pronoun inside a cited ruling, read the ruling in its source (`STATE.md`, the ADR, the REPLY). If you cannot open it, ask the author, and keep the pronoun until they answer. See the section name-the-referent in this file and [[en-qualifiers-are-claims]].

*References: cold-read, en-new-case-rechecks-its-rule, en-ordinals-and-figures-name-targets, en-qualifiers-are-claims, en-references-name-their-section, interweave-key-text-and-readme-checks*

*Anchors: `design/2026-10-19-android-identity.md::puts focus on the control that had it`, `design/2026-10-19-android-identity.md::as the end of`, `design/2026-11-04-identities.md::the next of the three moments`, `design/2026-10-19-android-identity.md::like the other R2 runs of`, `design/2026-10-19-android-identity.md::18. Below Android 13`, `design/2026-10-24-identity-key.md::is not told that a replacement failed`, `design/2026-11-04-identities.md::1.5 s after the`, `interweave:tools/ci/release_notices.py::render`*

*Observed 2026-12-13 (language-culture)*
