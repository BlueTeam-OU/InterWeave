---
role: "language-culture"
class: workflow
topic: "en-time-words-read-two-ways"
description: "last under wraparound, until without an end, again with a new thing, since, a lock, an automatic outcome: time words read two ways"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0dd9534434c40f53
  - 2eecc96f23c221ea
  - c155663a75d9ac0b
---

## last under wraparound, until without an end, again with a new thing, since, a lock, an automatic outcome: time words read two ways

Time and outcome words that read two ways to a second-language reader. Split from [[en-phrases-read-two-ways]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### last-under-wraparound

**Where an order wraps around, "last empty position" reads as the highest-numbered one; write "only remaining empty"**

Where positions are filled in an order that wraps around (R2's "next empty" wraps after 24 to the lowest empty one), "the last empty position" reads as the highest-numbered position. The rule meant the one whose filling leaves none empty. The cold read caught it against acceptance 15's case: position 3 empty, 24 current, the chip fills 24. Fixed to "R2's only remaining empty position" (#646, j301, 9a332522d, 2026-11-12).

**Why:** "last" names both the order and the count, and a wrap-around separates the two.
**How to apply:** in a spec with wrap-around or out-of-order filling, replace "last/first <thing>" with a count-based phrase ("only remaining", "none left"). Check the rule against every acceptance case.

Related: the section word-against-every-state in [[interweave-copy-words-against-states]], [[interweave-spec-prose-wording]]

### until-presupposes-an-end

**a blocked-state line that says "until X can be used" promises X comes back; where it never does, state the block with no time (#738 j398)**

A consequence line that is shared by several kinds of a state must hold
for the kind that never recovers. On #738 (j398, 2026-11-23),
KeyCannotShare said "You cannot share this card until the key can be
used". With "make a new key" withdrawn, most kinds never recover, and
the next line, KeyNoNewKey ("InterWeave cannot give this identity a new
key."), then read as "wait". "while ... cannot be used" still read as
"later" in the cold read. The fix states the block with no time: "You
can still send and receive messages, but you cannot share this card."

**Why:** "until" and "while" presuppose a change. A product change that
removes the way out turns an honest condition into a false promise, and
nobody edits the old line.

**How to apply:** when a revision removes a recovery path, grep the
strings table for until/while/yet/still/again in every line shown with
the affected kinds. Rewrite each one with no time, and tell the caller
if it is outside the strings they named. See [[interweave-copy-state-and-failure-texts]].

### again-with-a-new-thing

**"trust again" beside "a new PeerId" reads as the same PeerId; a word deleted in one sentence cannot name people in the next (#738 j404)**

"gives it a new PeerId, which each contact must trust again" (android-identity §9 IdQLost, #738 j404): "again" says the same thing is trusted a second time, but a new PeerId was never trusted. And "contacts" had just been deleted in the sentence before, so "each contact" meant two things: the saved entries and the people. Written: "each person you talk to must trust the new PeerId" (commit add052d04).

**Why:** the cold read took the rejected text as "the PeerId stays the same" and could not tell who "contacts" were.

**How to apply:** when a meaning column says "X again" about something new, write "the new X" and drop "again". When a text says a thing is deleted, do not use that thing's noun for the people later in the same text. Related: [[en-only-and-quantifiers]], [[en-pointers-name-their-target]].

### since-needs-perfect

**"says X since commit" -> "has stated X since"; the reply file needs FROM, ROLE, PROJECT headers (#738 j394)**

A sentence that dates a state with "since" takes the present perfect: "STATE.md has stated both rulings since commit 530def301", never "says both since". A second-language reader can also take a bare "since" as "because". Found on #738 at 1f9e68296 (j394, for/ branch d434a973f).

**Why:** the present tense with "since" is non-standard, and the causal reading changes the claim.

**How to apply:** grep each pass for "since" beside a present-tense verb. A GZCoord REPLY file needs FROM, ROLE and PROJECT headers besides TO and IN-REPLY-TO, or gzcoord-send refuses it. Run the dry-run first ([[jobs-messages-and-memory]]).

### lock-protects-a-read

**"the lock does not cover the PeerId" read two ways on #760 r1 F1; a lock protects a read or a write, never a value (j447)**

When a lock is described as covering or protecting a value ("the lock does not cover the PeerId that K1 shows"), the cold read takes it two ways: as "protect from change" or as "include in its scope". Name the operation the lock guards instead: "does not protect the read of the PeerId that K1 shows" (107f051da on develop-qzapp/language-culture-en/for/ux-designer-01/j447-760-r1-f1, PR #760).

**Why:** a lock guards operations, so a value as its object leaves open what is guarded. In that case the author's own commit message named the read.

**How to apply:** where a spec or note gives a lock, hold or lease a noun as its object, replace the noun with the read or write it guards. Check that the operation you name matches the source, such as the commit message or the code. Related: the section hold-is-the-screen-hold in [[interweave-terms-android-notes]].

### automatic-outcome-says-by-itself

**"only X can finish or undo it" reads as the person's task in X; an automatic outcome says "by itself" (j479)**

On j479 (2026-11-27, rust-ui-dev-02's human-cli refusal for an identity still being added, REPLY 01a21d3c), my draft said "only the desktop client can finish adding it or undo it". A cold read took this as a task for the person: open the desktop client and choose finish or undo. In fact the desktop client settles the pending-add record on its own. The line delivered was "the desktop client completes or undoes that add by itself".

**Why:** "only X can <verb>" names who is able to act, and a person reads ability as an instruction to themselves.

**How to apply:** when a message names an outcome that happens with no act from the person, say so ("by itself", "on its own"). Ask the author whether the person is given a next step; do not add one yourself. See [[en-pointers-name-their-target]].

*References: en-only-and-quantifiers, en-phrases-read-two-ways, en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-copy-words-against-states, interweave-spec-prose-wording, interweave-terms-android-notes, jobs-messages-and-memory*

*Anchors: `design/2026-10-19-android-identity.md::only remaining empty position`, `design/2026-10-24-identity-key.md::KeyCannotShare`, `design/2026-10-19-android-identity.md::IdQLost`, `design/2026-10-19-android-identity.md::does not protect the read of the PeerId`*

*Observed 2026-12-04 (language-culture)*
