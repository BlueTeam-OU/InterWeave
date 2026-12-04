---
role: "language-culture"
class: solution
topic: "interweave-terms-android-read-and-words"
description: "InterWeave Android spec terms: read back is an operation, words means phrase words, below collides with a list, a PeerId is derived"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0968cdf6712dca95
  - 234fa9639fcc4957
---

## InterWeave Android spec terms: read back is an operation, words means phrase words, below collides with a list, a PeerId is derived

InterWeave Android spec terms that collide with an operation or a list: read back, words, below, derived. Split from [[interweave-terms-android-notes]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### read-back-is-an-operation

**in the Android identity spec "read back" is the app reopening the record after a write; a person "reads each word", never "reads the words back"**

In `design/2026-10-19-android-identity.md`, "read back" and "read-back" name an operation: after a refused write, the app reopens the record with `unlock` (§6 rows, `IdStorageUnknown`; after K1, a Try again is "a write or a read back"). On #693, r3 added "a user who waits can read the words back" to the same §8 bullet. It became "can move through the grid and read each word" (9e485315b, j334).

**Why:** the cold read did not flag this. The collision showed up only on a check of the spec's own term against the new sentence.
**How to apply:** for a person's reading in that spec, write "read each word" or "read the words". Grep `read back` before using it in a new sentence. Related: the section test-step-words-that-collide in [[interweave-test-step-results-and-logs]], the section start-is-a-taken-word in [[interweave-terms-android-start-switch]].

### words-means-phrase-words

**In the identity note "words" means the recovery phrase's words; quoted into another design note it must say "the phrase's words"**

In `design/2026-10-19-android-identity.md`, "words" is a term: the recovery
phrase's 24 words (its §2: "`FLAG_SECURE` for as long as words are shown or
entered"). Another design note that cites that rule reads "words" as any
text, and every screen shows text (C4 shows the PeerId and a line). So a
sentence carrying the rule into another note says "the phrase's words", and
keeps both halves, "shown or entered", when it argues the rule does not
apply. Found on the add-a-peer §5.1 FLAG_SECURE sentence, commit 03c75cb18
(PR #642, j294).

Related: the section qualifier-is-a-claim in [[en-qualifiers-are-claims]], the section bare-section-ref-names-its-spec in [[en-references-name-their-section]].

### below-list-collides

**"the list below" in the Android identity note collides with "the full list" screen; say "the focus rules below"**

In design/2026-10-19-android-identity.md, "the full list" is a screen (§4 item 4). So "as the list below says" in §8 can be read as pointing at that screen. On PR #645 (j299, a83cdc253) it was changed to "as the focus rules below say". The same pass replaced "Return" with "Enter", which is what the rest of the note calls that key.

**Why:** a defined noun of the product turns a generic word into a second referent, the same kind of collision as "keep" beside Keep.

**How to apply:** in a spec that defines "list", "row", "stop" or "chip" as a thing, name a run of bullets by its subject ("the focus rules below"), never as "the list". See [[en-pointers-name-their-target]] and [[cold-read]].

### peerid-derived-not-unlocked

**a start unlocks the node's seed; the PeerId is derived from it. "unlocks no node identity" -> "does not unlock the node's seed" (j440)**

On 2026-11-24 (j440, 46683b043), identities note §6 said that a start without network "unlocks no node identity (no seed, no PeerId)". "Node identity" is used nowhere else in the tree. My first rewrite said "unlocks neither the node's seed nor its PeerId", and the cold read pointed out that a PeerId is derived, not unlocked. The text now reads "does not unlock the node's seed, so it has no PeerId to compare", and later "the next start ... that unlocks the node's seed".

**Why:** since Stage 22 a bare "identity" reads as a user identity ([[interweave-terms-taken-words]]), and a verb that does not fit its second object makes a reader doubt the first.
**How to apply:** for the transport side, name the node's seed (ADR-0061 decision 1: "one PeerId and key, one recovery phrase"). Pair "unlock" with the seed and "derive" or "have" with the PeerId.

*References: cold-read, en-pointers-name-their-target, en-qualifiers-are-claims, en-references-name-their-section, interweave-terms-android-notes, interweave-terms-android-start-switch, interweave-terms-taken-words, interweave-test-step-results-and-logs*

*Anchors: `design/2026-10-19-android-identity.md::move through the grid and read`, `design/2026-10-19-android-identity.md::for as long as words are shown or entered`, `design/2026-10-19-android-identity.md::as the focus rules below say`, `design/2026-10-19-android-identity.md::does not unlock the node's seed, so it has no PeerId to compare`*

*Observed 2026-12-04 (language-culture)*
