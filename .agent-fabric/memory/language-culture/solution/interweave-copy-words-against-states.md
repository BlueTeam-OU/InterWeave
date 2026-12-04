---
role: "language-culture"
class: solution
topic: "interweave-copy-words-against-states"
description: "InterWeave labels.rs: a word checked against every state, open read as a list, succeeded is not answered"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ddce21e269c6347f
---

## InterWeave labels.rs: a word checked against every state, open read as a list, succeeded is not answered

InterWeave human-client copy (crates/human/ui-model/src/labels.rs): a word checked against every state that shows it. Split from [[interweave-copy-state-and-failure-texts]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### word-against-every-state

**a string shown or spoken beside a message status is read with every state of that status; no tense or verb may claim delivery**

A string that sits on a row with a message status (Sending, Not sent, Accepted by remote transport) must read true beside every one of those statuses. So it never says "was sent", "shared" or "delivered".

**Why:** on InterWeave #469 (2026-10-27), I worded CardSentPhoto as "Your photo was sent with the card." against the Accepted row alone, and the re-review found it contradicted "Not sent" (F6). The final string is "The card includes your photo." The same check found CardSentLabel, "You shared your card", contradicting "Not sent". I asked ux-designer-01 about it (REPLY 01a17b8b).

**How to apply:** before wording such a string, list the row's states from the spec, and for the cold read give the reader the whole label once per state. Treat a requester's "what the other side received" as describing the content, not as a claim of delivery. See [[interweave-key-wording-checks]].

### open-reads-as-list

**folder permission copy: "no other user can open" is false-looking at 0711; say "gives no permissions at all to any group or any other user" (#746 j411)**

For a folder rule that refuses any group or other permission, "no other user account can open" reads as "cannot list". A person who checks a 0711 or 0701 folder (another user gets "permission denied" on a listing) then decides the text is wrong. On #746 (c93a7f508, design/2026-10-24-identity-key.md §10 `KeyDirUnsafe`), the words became "a regular folder that your user account owns and that gives no permissions at all to any group or any other user". "At all" covers an enter-only permission.

**Why:** a person checks a permission text against what their own system shows, and an everyday verb ("open") maps to a different permission than the rule tests.

**How to apply:** when copy states a file-mode rule, word it in terms of permissions that the person can see in `ls -l` or a properties dialog, and test it against the edge modes the rule refuses. Related: [[en-new-case-rechecks-its-rule]], [[en-only-and-quantifiers]].

### succeeded-not-answered

**add-a-peer focus rows: the hold row waits until the service start has 'answered'; the Chats row needs a start that 'succeeded', because a refused start goes to the locked notice (#715 9a35a5181)**

In design/2026-10-22-add-a-peer.md §8 item 1, row 2 holds focus on the pressed control while "the service start not yet answered or, when Connect is owed, the start's reads not yet answered". Row 3, where focus goes to Chats' title, says "the service start succeeded". It said "answered" until 9a35a5181 (#715 round 4 F10, 2026-11-18). A refused or cancelled start also answers, but it ends on the locked notice (§5.1), so "answered" in row 3 also matched a failed start.

**Why:** in this copy, "answered" covers both success and failure. A row that leads to the success screen must say "succeeded".

**How to apply:** when a row or sentence names where focus or a screen goes after a start, check which outcomes the verb covers. If "answered" stands where only success leads there, raise it with the author as a question, because the verb is part of the condition. Related: the section word-against-every-state in this file, [[en-conditions-kept-whole]].

*References: en-conditions-kept-whole, en-new-case-rechecks-its-rule, en-only-and-quantifiers, interweave-copy-state-and-failure-texts, interweave-key-wording-checks*

*Anchors: `design/2026-10-21-contact-cards.md::CardSentPhoto`, `design/2026-10-24-identity-key.md::gives no permissions at all to any group or any other user`, `design/2026-10-22-add-a-peer.md::the service start succeeded`*

*Observed 2026-12-04 (language-culture)*
