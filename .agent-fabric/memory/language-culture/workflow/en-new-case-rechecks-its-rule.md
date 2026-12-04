---
role: "language-culture"
class: workflow
topic: "en-new-case-rechecks-its-rule"
description: "a new or moved case: reread the catch-all, the label, the reason clause, the heading, the row trigger and an at-once frame"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 52f3fa8b7ab438f3
  - b03de2debbea7f9c
  - c28483433f270bc4
  - dc9304842a124fc2
---

## a new or moved case: reread the catch-all, the label, the reason clause, the heading, the row trigger and an at-once frame

Rules for a spec change that adds a case, moves a case or widens a rule. The words around the rule were written for the old cases. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[en-claims-hold-on-every-path]].

### new-case-beside-a-catch-all

**a no-op case added beside 'fails for any other reason ... stops' can still fall into the catch-all; check it (#748 j419)**

When a text adds a case where nothing happens ("a path that holds nothing has nothing to take") before a catch-all ("if that unlink fails for any reason other than X, the step stops"), check whether the operation still runs and fails in the new case. On ad262562b an unlink of a missing key file fails (ENOENT), so the catch-all still stopped the step. Commit 7463fc5d0 added "A key file already missing is not a failure of the unlink." In the same pass, "a path that holds nothing" read as an empty directory beside "a directory that holds anything". It became "where nothing is at the path".

**Why:** the author added the case and left the catch-all as it was. They read as two separate sentences, but a builder applies both.

**How to apply:** for each new case, read every "any other / every other / for any reason other than" sentence near it, and ask whether the new case reaches that sentence. Related: [[en-lists-and-cases]], the section new-case-breaks-the-label in this file.

### new-case-breaks-the-label

**a spec change that sends a new case to an existing key: reread the key's text for that case; KeyDirUnsafe 'the key' with no file (#738 j410)**

When a design change sends a new case to a string that already exists, reread the string's final text against that case, even when the request says "no label text changed". On #738 j410, 417cf7393 made a loose `endpoint-keys/` with no key file show `KeyDirUnsafe`, and the string's "does not use the key" became false. It now reads "does not use any key kept there" (78ac03b7c; OBSERVATION 01a207e3-9c56 to rust-ui-dev-02 for labels.rs).

**Why:** the request named only prose lines, but a string written for the earlier cases presupposed a key file.

**How to apply:** for each kind or row whose cases grew, list the new cases ([[interweave-key-wording-checks]], [[interweave-copy-state-and-failure-texts]]), test each one against the key's text, and name any label change in the REPLY.

### reason-clause-per-new-case

**a new case added to a rule: reread its since/because clause for that case; #751 j429**

When an author adds a case to a rule, check that the rule's reason ("since ...", "because ...") is still true for the new case. On #751 (4206484e7, identities §7) a one-left case was added with ConfirmIdentityRemoved. The reason that followed, "since the identity in use never changes without the person being told which one it now is", was false for that case. The fix was commit 45262aafe: the reason was limited to "while two or more identities are left", the one-left rule was stated from cards §5.2, and the author was asked to confirm.

**Why:** the request asked me to keep the conditions whole. A reason clause is not a condition, so a check against the request does not see it go false.

**How to apply:** for each case a commit adds, read every since/because/as clause in the same sentence and the next one. Test each clause against the new case. Related: the section new-case-breaks-the-label in this file, the section new-case-beside-a-catch-all in this file.

### heading-holds-its-cases

**when a spec moves a case to another class, read the heading or row label it sits under; A16 "L1" on #659**

When a design note moves a case from one class to another, read again every heading, lead-in and row label that still files it under the old class. On #659 (j305, 2026-11-13), §11 said that a network grant that ends the process "is not an L1 case". A16 still filed it under "L1, the prompt cancelled after:", and F11 under "§11, L1". I found this only in the second pass, against §11. The author then rewrote A16's lead-in too (4150d1ba1).

Also check the state the test reaches: "The conversation no longer shows the message" came right after a locked launch, and a locked launch shows no conversations. The author placed the check after "Unlock, granted".

**Why:** a heading frames every bullet under it. A tester who reads "L1" expects a prompt that rises by itself, not a launch.

**How to apply:** in a review where a case changes class, grep for the old class's label (L1, F11, A16 and so on) near the case. A step that checks what a screen shows must name a state in which that screen can show it. Related: the section word-against-the-where-cell in [[interweave-key-wording-checks]], the section read-the-cited-section in [[interweave-test-step-prose]].

### row-trigger-covers-its-cases

**a focus-table row whose result names a case its trigger excludes: widen the trigger and flag it (#784 j474)**

In a focus table (§11 F-rows) or a test run, check the trigger column against every case the result column names. On #784 F25 read "a seed is answered while X has focus" with the result "with focus elsewhere, focus stays", a case that trigger cannot reach; and run 10 (u) opened the form "from Your identities and from the card editor alike", which one run cannot do (two identities vs one).

**Why:** the reader takes the trigger as the scope, so the extra case is either dead or a hidden second trigger.
**How to apply:** make the trigger match the prose section it cites ("while X shows"), or split the run into named variants, and name each such edit in the REPLY as the author's to keep or revert. See [[interweave-copy-state-and-failure-texts]], [[en-only-and-quantifiers]].

### at-once-frame-with-a-deferred-part

**an "everything ... at once:" frame kept after one listed item became deferred; name the exception or move the item out (#762 j453)**

When an author changes one item in a list to "shows as §N says" and §N lets that item wait, read the frame above the list again. On #762 (j453, 2026-11-25), cards §5.7.3 still said "changes everything shown together, at once:", but the new rows now waited for the store read (identities §5.4). I wrote "everything shown at the same moment, except the new identity's conversations" and moved that item into its own sentence. Because that changes the frame, I asked the author to confirm.

**Why:** the frame still claimed "at once" for an item that no longer happens at once. Reading only the changed item does not show the conflict.

**How to apply:** for each changed list item, check that the frame's "at once / all / each / together" is still true of it. Look also at a "there" or "those" in the sentence after the list, which may point to a different thing once a sentence is moved. Related: the sections insertion-moves-next-sentence and moved-sentence-before-the-one-exception in [[en-edits-move-nearby-meaning]].

*References: en-claims-hold-on-every-path, en-edits-move-nearby-meaning, en-lists-and-cases, en-only-and-quantifiers, interweave-copy-state-and-failure-texts, interweave-key-wording-checks, interweave-test-step-prose*

*Anchors: `design/2026-10-24-identity-key.md::A key file already missing is not a failure of the unlink`, `design/2026-10-24-identity-key.md::does not use any key kept there`, `interweave:design/2026-11-04-identities.md::While two or more`, `design/2026-11-04-identities.md::IdentityAddWaitsSeed`, `design/2026-11-05-unlock-policy-pending.md::A network grant that ends the process`, `design/2026-10-21-contact-cards.md::changes everything shown at the same`, `interweave:crates/human/ui-model/src/labels.rs`*

*Observed 2026-12-04 (language-culture)*
