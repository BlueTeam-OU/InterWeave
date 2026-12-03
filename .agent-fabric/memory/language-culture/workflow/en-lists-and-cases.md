---
role: "language-culture"
class: workflow
topic: "en-lists-and-cases"
description: "how a list of cases or items is written so each item reads alone: frames, catch-alls, pairs, open lists, one named example, neither/other than"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 5675fb5bd8de9d5e
---

## how a list of cases or items is written so each item reads alone: frames, catch-alls, pairs, open lists, one named example, neither/other than

Rules for lists of cases, items and pairs in spec and copy English. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### mixed-list-frame-last

**in a list where some items share a frame ("a tap on X, on Y, or on Z"), put the other items first; a trailing ", Back and Escape" read as taps (#645 j300)**

In spec prose, a list that mixes items under a shared frame ("a tap on a disabled key, on text ..., or on no control at all") with items outside it (Back, Escape) is ordered so that the items outside the frame come first and the framed items come last. A sentence that follows ("Such a tap ...") then sits next to the framed items it refers to. On #645 (commit ea79c410c), "... or on no control at all, Back and Escape" made the cold read ask whether Back and Escape were things tapped. Reordering a list changes no behaviour, but check that the set of items stays the same ([[en-conditions-kept-whole]]).

**Why:** a reader who learned English as a second language extends the last frame over every item that follows it.

**How to apply:** when a list item gains a long parenthesis, read where the list ends; move items without the frame to the front.

### catch-all-names-its-set

**a "none of the N above" fail case lists its N members; "X or Y, with Z" is written as whole pairs**

On #633 (design/2026-10-19-android-identity.md §10 item 15 step 3, my f8b70ac19), the cold
reader could not tell which four pairs "the pair is none of the four above" meant. The
fourth (connect=deferred with page=conversations) was described in another sentence and
was not called a pair. "connect=settled or connect=not-owed, with page=conversations" also
let the "with" bind to the second value only.

**Why:** a catch-all fail case is only as exact as the set it excludes. A second-language
tester who counts the set wrong passes or fails the wrong outcome.

**How to apply:** when a test step has a catch-all ("none of the N above", "any other"),
list the N members in brackets at the catch-all. Write every pair whole ("A with B, and so
is C with B"), never "A or C, with B". Then ask the cold reader to list every possible
outcome as pass, fail or void. That question found an outcome the text did not decide
(Q4: connect=open on a phone that had entries). Related: [[interweave-test-step-prose]],
[[interweave-copy-state-and-failure-texts]], [[cold-read]].

### pair-each-with-its-row

**Two answers that keep two rows: one clause per pair, never a respectively list (#753 j435)**

"`LockHeld` and a cancelled or denied prompt keep their own rows: the profile-in-use row and the Authentication needed row" left the cold read asking whether there was one row each or one shared row, and which answer went to which row. Write one clause per pair: "`LockHeld` keeps its own row, the profile-in-use row, and a cancelled or denied prompt keeps the Authentication needed row" (commit 0b938a9a5, PR #753).

**Why:** a list that maps to a list by order is "respectively" left unsaid. A second-language reader cannot be sure of the mapping.

**How to apply:** when N items map to N targets, write each pair in its own clause. Related: the section catch-all-names-its-set in this file, [[en-pointers-name-their-target]].

### order-colon-reads-as-the-order

**"rows in X's order: avatar, name" reads as the order being avatar, name; write "in X's order, each with its avatar, name" (j449)**

On j449 (cards §5.7.1, commit 3241b0b4c), an inserted "in §5.1's order" went in just before an existing colon. "rows (56 dp), in §5.1's order: avatar, name, route label" then read as if the order were avatar, name. I fixed it in 08aac6c23: "in §5.1's order, each with its avatar, name, ...".

**Why:** a phrase inserted before a colon becomes the colon's head, so the list that follows seems to spell out the new phrase.

**How to apply:** when a hunk inserts a phrase just before a colon, reread the list after the colon against the new head. See [[en-edits-move-nearby-meaning]] and [[en-edits-move-nearby-meaning]].

### participle-list-reads-as-entries

**A run list like "each of the three entries, the directory empty, and X" was counted as five entries; give each run its own clause (#748 j417)**

In a test step that counts runs, an absolute phrase placed among the list items reads as one more item. On #748 (j417, a89792254), "four runs: each of the same three entries, the directory empty, and a 0700 directory that holds one file" was counted by the cold read as three entries plus two more. The fix was "in three runs, one each of the three entries above, with the directory empty, and in the fourth, a 0700 directory".

**Why:** a comma-separated absolute phrase ("the directory empty") has the same shape as a noun item in a list.

**How to apply:** when a counted list needs a condition on one item, attach it with "with" and give each group of runs its own clause ("in three runs ... in the fourth ..."). See [[interweave-test-step-prose]].

### open-list-summary-says-examples

**an open list needs "For example" in the body and "gives examples of" in its revision note; "names what it can write" read as closed**

On #754 (j442, 2026-11-24), the identity note's §6 listed the writes of a start without network, and the requester asked that the list must not read as closed. The body read as closed until it said "For example, at a first run ...". The revision note that recorded the change also read as closed: it said that §6 "names what it can write". It now says "gives examples of what such a start can write" (a4200de75).

**Why:** a summary of an open list in another place (a revision note, a REPLY, a commit message) closes it again, and nothing in the body warns the reader.
**How to apply:** when a list is made open, grep for each place that summarises it, and check that each one says "examples" or "some of". See [[interweave-key-wording-checks]] and the section catch-all-names-its-set in this file.

### sole-case-reads-as-only-case

**a general rule followed by one named case ("as at 200 % text") reads as the only case; write "for example" (#748 j421 569a07f60)**

When a sentence states a general condition and then names one case, a reader takes that case as the only one. On j421 (identities §12 alternative (a), commit 569a07f60), "breaks a word only when the word is wider than the whole row, as at 200 % text" read as if every word is wider than the row at 200 %. My fix, "which can happen at 200 % text on the 280 px pane", still read to the cold read as the only case.

**Why:** the "only when" just before the named case makes the case read as part of the rule.

**How to apply:** after an "only when X" rule, introduce the case with "for example" (", which can happen, for example, at ..."). Check that the case agrees with any other place that names it. See the section catch-all-names-its-set in this file and [[en-edits-move-nearby-meaning]].

### neither-names-its-acts

**"allows neither" after two results reads as the results; write "neither swap a file nor remove one" (#746 j414)**

A bare "neither" or "that much" takes its referent from the nearest nouns. On identity-key §3 (43a3d4a58), "the write bit without the search bit allows neither" came after two results ("refused at open", "missing"), not after the two acts. "so the search bit alone lists nothing and still gives that much" put "lists nothing" under the "so" as if it followed from the names being public, and the cold read took "that much" to mean the names. Fixed in ed9ab26a2: "lets another user neither swap a file nor remove one", and "they can list nothing, but ... so they can still see each file's size, times, owner and mode".

**Why:** a second-language reader resolves "neither" and "that much" by nearness. A "so" over two clauses makes both of them consequences.

**How to apply:** spell out the pair after "neither". Name what "that much" stands for. Keep a "so" to the one clause it causes. Related: [[en-pointers-name-their-target]], [[en-edits-move-nearby-meaning]].

### exclusion-implies-contrast

**"None of X other than A trusts anyone" suggests A does; name A in a sentence of its own by its role, then say "your other X"**

An exception set apart from a negative claim ("other than", "apart from", "except") suggests the claim is false of what it sets apart. "Apart from {new}, none of your other identities trusts anyone" was read as saying {new} trusts someone (a review of #801). "other than this one and {new}" carries a weaker form of the same reading.

**Why:** where the excluded thing may have the property or may not, the reader takes the contrast as a fact.

**How to apply:** first name the excluded things in their own sentence, by their role and not by the property ("This identity and {new} are the two identities in this replacement."). Then make the claim about "your other ...". A cold read asked "what do you believe about {new}?" then answered "the text does not say" (j489, REPLY 01a232b3, 2026-12-01). Ask the cold read that question explicitly. Related: [[per-identity-trust-strings]], [[cold-read]].

*References: cold-read, en-conditions-kept-whole, en-edits-move-nearby-meaning, en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-key-wording-checks, interweave-test-step-prose, per-identity-trust-strings*

*Anchors: `design/2026-10-19-android-identity.md::Every other input leaves the mode as it was: Back, Escape`, `design/2026-10-19-android-identity.md::none of the four pairs above`, `design/2026-10-19-android-identity.md::keeps the Authentication needed`, `design/2026-10-21-contact-cards.md::in §5.1's order, each`, `design/2026-10-24-identity-key.md::in three runs`, `design/2026-10-19-android-identity.md::gives examples of what such a`, `design/2026-11-04-identities.md::which can happen,`, `design/2026-10-24-identity-key.md::lets another user neither swap a file nor remove one`, `design/2026-10-24-identity-key.md::KeyReplaceTrustFullOutside`*

*Observed 2026-12-03 (language-culture)*
