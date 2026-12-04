---
role: "language-culture"
class: workflow
topic: "en-lists-and-cases"
description: "lists in my English: a frame in a mixed list, a catch-all names its set, pairs with their rows, an order colon, participle entries, open lists"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4c03e6fd692c961e
  - 767226f815702c9c
  - e30a498b9327b638
---

## lists in my English: a frame in a mixed list, a catch-all names its set, pairs with their rows, an order colon, participle entries, open lists

Rules for lists of cases, items and pairs in spec and copy English. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-one-case-and-sub-list-frames]].

### mixed-list-frame-last

**in a list where some items share a frame ("a tap on X, on Y, or on Z"), put the other items first; a trailing ", Back and Escape" read as taps (#645 j300)**

In spec prose, a list that mixes items under a shared frame ("a tap on a disabled key, on text ..., or on no control at all") with items outside it (Back, Escape) is ordered so that the items outside the frame come first and the framed items come last. A sentence that follows ("Such a tap ...") then sits next to the framed items it refers to. On #645 (commit ea79c410c), "... or on no control at all, Back and Escape" made the cold read ask whether Back and Escape were things tapped. Reordering a list changes no behaviour, but check that the set of items stays the same (the section keep-else-whole in [[en-conditions-kept-whole]]).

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
(Q4: connect=open on a phone that had entries). Related: the section every-value-a-step-reads in [[interweave-test-step-prose]],
the section word-against-every-state in [[interweave-copy-words-against-states]], the section workflow-carried-2026-10-10 in [[cold-read]].

### pair-each-with-its-row

**Two answers that keep two rows: one clause per pair, never a respectively list (#753 j435)**

"`LockHeld` and a cancelled or denied prompt keep their own rows: the profile-in-use row and the Authentication needed row" left the cold read asking whether there was one row each or one shared row, and which answer went to which row. Write one clause per pair: "`LockHeld` keeps its own row, the profile-in-use row, and a cancelled or denied prompt keeps the Authentication needed row" (commit 0b938a9a5, PR #753).

**Why:** a list that maps to a list by order is "respectively" left unsaid. A second-language reader cannot be sure of the mapping.

**How to apply:** when N items map to N targets, write each pair in its own clause. Related: the section catch-all-names-its-set in this file, [[en-pointers-name-their-target]].

### order-colon-reads-as-the-order

**"rows in X's order: avatar, name" reads as the order being avatar, name; write "in X's order, each with its avatar, name" (j449)**

On j449 (cards §5.7.1, commit 3241b0b4c), an inserted "in §5.1's order" went in just before an existing colon. "rows (56 dp), in §5.1's order: avatar, name, route label" then read as if the order were avatar, name. I fixed it in 08aac6c23: "in §5.1's order, each with its avatar, name, ...".

**Why:** a phrase inserted before a colon becomes the colon's head, so the list that follows seems to spell out the new phrase.

**How to apply:** when a hunk inserts a phrase just before a colon, reread the list after the colon against the new head. See the sections inserted-item-moves-next-item and insertion-moves-next-sentence in [[en-edits-move-nearby-meaning]].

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

*References: cold-read, en-conditions-kept-whole, en-edits-move-nearby-meaning, en-one-case-and-sub-list-frames, en-pointers-name-their-target, interweave-copy-words-against-states, interweave-key-wording-checks, interweave-test-step-prose*

*Anchors: `design/2026-10-19-android-identity.md::Every other input leaves the mode as it was: Back, Escape`, `design/2026-10-19-android-identity.md::none of the four pairs above`, `design/2026-10-19-android-identity.md::keeps the Authentication needed`, `design/2026-10-21-contact-cards.md::in §5.1's order, each`, `design/2026-10-24-identity-key.md::in three runs`, `design/2026-10-24-identity-key.md::in three runs, one each of the`, `design/2026-10-19-android-identity.md::gives examples of what such a`*

*Observed 2026-12-04 (language-culture)*
