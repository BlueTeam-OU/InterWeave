---
role: "language-culture"
class: workflow
topic: "en-new-case-rechecks-its-rule"
description: "a case added to or moved in a spec rule: reread the heading, the frame, the catch-all, the reason clause and every claim that must hold for it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - dc9304842a124fc2
---

## a case added to or moved in a spec rule: reread the heading, the frame, the catch-all, the reason clause and every claim that must hold for it

Rules for a spec change that adds a case, moves a case or widens a rule. The words around the rule were written for the old cases. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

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

**How to apply:** in a review where a case changes class, grep for the old class's label (L1, F11, A16 and so on) near the case. A step that checks what a screen shows must name a state in which that screen can show it. Related: [[interweave-key-wording-checks]], [[interweave-test-step-prose]].

### row-trigger-covers-its-cases

**a focus-table row whose result names a case its trigger excludes: widen the trigger and flag it (#784 j474)**

In a focus table (§11 F-rows) or a test run, check the trigger column against every case the result column names. On #784 F25 read "a seed is answered while X has focus" with the result "with focus elsewhere, focus stays", a case that trigger cannot reach; and run 10 (u) opened the form "from Your identities and from the card editor alike", which one run cannot do (two identities vs one).

**Why:** the reader takes the trigger as the scope, so the extra case is either dead or a hidden second trigger.
**How to apply:** make the trigger match the prose section it cites ("while X shows"), or split the run into named variants, and name each such edit in the REPLY as the author's to keep or revert. See [[interweave-copy-state-and-failure-texts]], [[en-only-and-quantifiers]].

### lifted-blocker-grep-the-rest

**a revision lifting a run's blocker: grep for blocked until in every acceptance; #757 j445 found acceptance 15's tenth run stale**

When a design commit says a run is no longer blocked because a PR built
something, grep the whole note for "blocked until" and the built thing's
name. On j445 (3813bdcfb, design/2026-10-19-android-identity.md) acceptance
12's comparison run was lifted, but acceptance 15's tenth return run still
said "is blocked until that comparison exists".

**Why:** the author edits the acceptance the request names; the twin run in
another acceptance is cited "as acceptance 12's comparison run is" and goes
stale silently.

**How to apply:** name the stale line to the author as outside the request,
with the commit that lifted the twin; do not change it (blocker status is the
author's). Related: [[interweave-key-wording-checks]], [[en-edits-move-nearby-meaning]].

### observed-apart-from-expected

**when a text keeps an observed case apart from an expected one, check every sentence nearby for an unconditional claim that merges them again**

On #659 (j307, my 28ae535b8 on 4691e8000), the author's fix split the launcher bullet in §11
into what was observed (the j98 run, Stay reachable, no restart seen) and what is expected
(foreground-only, checked by A16). The same bullet still opened with "and nothing restarts
by itself" for every mode, and line 677 above it said "No restart runs after such a network
grant". Both claims were unconditional, and both merged the two cases again. I dropped the clause
in the passed sentence. Line 677 was outside it, so I sent it to the author as a question,
and they reworded it (901bba35e). The cold read added a second point: "checks that nothing
restarts" states a result after "is expected", so the text became "checks whether anything
restarts".

**Why:** a fix that separates evidence from prediction is only as good as the
least-qualified sentence around it. A reader takes the unconditional sentence as the rule.

**How to apply:** when a request asks to keep "observed" apart from "expected", read the
whole paragraph, not only the changed lines. Mark each claim as observed, expected or
unconditional. Fix the unconditional ones in the passed text, and name the rest to the
author by line. A test "checks whether" something happens; it does not "check that" it
does not. Related: [[en-conditions-kept-whole]], [[interweave-copy-state-and-failure-texts]].

### hold-claims-every-path

**when a "held while X runs" rule is widened to more paths, check each "still works" claim against each path; #711 CopyPeerId hidden under IdAlreadyCreated**

When a spec widens a hold (a disabled-while-running state) to cover more paths, read each claim it makes, such as "`CopyPeerId` still copies", against each path now covered. On #711 (j356, 9045da65f), C4's Seal running hold was widened to cover the service start after Continue while `IdAlreadyCreated` shows. On that path `CopyPeerId` is hidden, so the claim became "copies wherever it shows". The same widening made §8's "a cancelled prompt leaves C4 as it was" contradict §6's cancelled start, which ends on Chats. That was a behaviour question for the author, not a rewording.

**Why:** the cold read caught the first; the second was mine. Each was true for the original path only.
**How to apply:** list the paths the new range covers, then test every "still", "stays" and "leaves as it was" against each one. See [[interweave-copy-state-and-failure-texts]].

### subset-text-truth-not-words

**A new line made of sentences from a final line needs no new cold read, but each kept sentence must be checked as true in the new case**

KeyReplaceTrustFullInherited (j490, REPLY 01a23355 to ux-designer-01, 2026-12-02, #805 at 71e3e45f1) is KeyReplaceTrustFullOutside's first and last sentences. They were already cold-read on j489. The words stood. What needed checking was the truth of each kept sentence in the new case: "full because of trust that was set on it outside this app" against §5.3's R1 branch, where an inherited first identity holds no overlay row.

**Why:** a cold read of the same words adds nothing. A sentence that was true in one branch of "Which line shows" can be false in another, as Outside's "None of your other identities trusts anyone" is under R1.

**How to apply:** for a line made from final sentences, skip the cold read and say why in the reply. Check each kept sentence against the spec branch it is now shown in, and check what the dropped sentences were holding up. Related: [[en-lists-and-cases]], [[interweave-copy-state-and-failure-texts]].

### at-once-frame-with-a-deferred-part

**an "everything ... at once:" frame kept after one listed item became deferred; name the exception or move the item out (#762 j453)**

When an author changes one item in a list to "shows as §N says" and §N lets that item wait, read the frame above the list again. On #762 (j453, 2026-11-25), cards §5.7.3 still said "changes everything shown together, at once:", but the new rows now waited for the store read (identities §5.4). I wrote "everything shown at the same moment, except the new identity's conversations" and moved that item into its own sentence. Because that changes the frame, I asked the author to confirm.

**Why:** the frame still claimed "at once" for an item that no longer happens at once. Reading only the changed item does not show the conflict.

**How to apply:** for each changed list item, check that the frame's "at once / all / each / together" is still true of it. Look also at a "there" or "those" in the sentence after the list, which may point to a different thing once a sentence is moved. Related: [[en-edits-move-nearby-meaning]], [[en-edits-move-nearby-meaning]].

### sub-list-frame-holds-every-item

**A colon frame ("is a Remove that did not finish:") must hold for every sub-item; a lost-answer item that can end done broke it (#751 j423)**

In a spec bullet that ends in a frame and a colon ("A failure ... is a Remove that did not finish:"), each sub-item reads as a case of that frame. On InterWeave #751 (identities §7, j423, commit 9a89c83b3), the last sub-item, a lost answer from the device, can end with Remove done, so the frame made it read as unfinished. The fix was to end the frame with a full stop and say what the items are: "The first four items below say what follows such a failure; the last says how the client reads a lost answer".

The same pass found a second test run described as "the same seam and the remove not applied", although that seam is defined to drop the connection after the remove. A second run that changes when the seam acts gets its own seam description.

**Why:** A frame placed above a list is read as applying to every item, and a run described as "the same" keeps the timing that defined the first one. A builder then tests the wrong case, and nothing in the list shows the mistake.

**How to apply:** When text adds an item under a framed list, check the frame against that item. When a test step says "the same seam" or "the same run", check that what it changes does not contradict how that seam or run was defined. Related: [[en-conditions-kept-whole]], [[en-lists-and-cases]].

### runs-named-in-two-places

**a §6 sentence naming which runs check a rule: compare it with each run's own text (#j186 j450)**

In the identities note (j450, commit 6b9515c0f), §6 (The hold) said that two runs check the focus rule: acceptance 15's sixth return run and acceptance 12's R2 recreation run. Acceptance 12's run now said that it checks the count and that §6 gives the focus. The revision note named only one of the two runs as failing.

**Why:** an author changes one run's text and leaves the sentence in another section that lists the runs. The cold read sees each passage alone and does not compare them.

**How to apply:** when a section says "runs X and Y check this rule", open each run and read what it says it checks. If they disagree, ask the author as a meaning question. Do not choose one reading. Related: [[interweave-copy-state-and-failure-texts]], [[interweave-test-step-prose]].

*References: en-conditions-kept-whole, en-edits-move-nearby-meaning, en-lists-and-cases, en-only-and-quantifiers, interweave-copy-state-and-failure-texts, interweave-key-wording-checks, interweave-test-step-prose*

*Anchors: `design/2026-10-24-identity-key.md::A key file already missing is not a failure of the unlink`, `design/2026-10-24-identity-key.md::does not use any key kept there`, `interweave:design/2026-11-04-identities.md::While two or more`, `design/2026-11-04-identities.md::IdentityAddWaitsSeed`, `design/2026-10-19-android-identity.md::blocked until`, `design/2026-11-05-unlock-policy-pending.md::A network grant that ends the process`, `design/2026-10-24-identity-key.md::KeyReplaceTrustFullInherited`, `design/2026-10-21-contact-cards.md::changes everything shown at the same`, `interweave:design/2026-11-04-identities.md::The first four items below say what follows such a`, `design/2026-10-19-android-identity.md::acceptance 12's R2 recreation run`*

*Observed 2026-12-03 (language-culture)*
