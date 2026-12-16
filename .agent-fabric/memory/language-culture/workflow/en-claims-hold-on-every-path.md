---
role: "language-culture"
class: workflow
topic: "en-claims-hold-on-every-path"
description: "a claim holds on every path: a lifted blocker, observed apart from expected, a hold, a subset text, runs named in two places"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 4dc9bddef8d23a3b
  - 845f5f445e5c2bef
  - caae9577c4744ce9
---

## a claim holds on every path: a lifted blocker, observed apart from expected, a hold, a subset text, runs named in two places

A claim a text makes must hold on every path it covers, and what was observed stays apart from what was expected. Split from [[en-new-case-rechecks-its-rule]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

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
does not. Related: the section qualifier-is-a-claim in [[en-qualifiers-are-claims]], the section word-against-every-state in [[interweave-copy-words-against-states]].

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

### runs-named-in-two-places

**a §6 sentence naming which runs check a rule: compare it with each run's own text (#j186 j450)**

In the identities note (j450, commit 6b9515c0f), §6 (The hold) said that two runs check the focus rule: acceptance 15's sixth return run and acceptance 12's R2 recreation run. Acceptance 12's run now said that it checks the count and that §6 gives the focus. The revision note named only one of the two runs as failing.

**Why:** an author changes one run's text and leaves the sentence in another section that lists the runs. The cold read sees each passage alone and does not compare them.

**How to apply:** when a section says "runs X and Y check this rule", open each run and read what it says it checks. If they disagree, ask the author as a meaning question. Do not choose one reading. Related: [[interweave-copy-state-and-failure-texts]], [[interweave-test-step-prose]].

### count-label-location-every-row

**a place phrase added to a count label must hold for every row the count includes; j572 "in your conversations" false for rows with no origin**

On j572 (REPLY 01a26deb, 2026-12-13), I wrote RowsNotShown as "{count} items in your conversations are saved on this device ...". ux-designer-01 found that `hidden_rows` also counts rows with no conversation: a stored row with neither an endpoint nor a channel, or with both (start-window §6.1; `listing.rs` `inbound`). The final text is "{count} items are saved on this device, but InterWeave cannot show them."

**Why:** I checked the word for what the line counts ("items" covers cards), but not the place phrase I added to help the reader.

**How to apply:** before a label says where its counted things are, read the code that builds the count and check that each source has that place. "On this device" was already true for all of them. Related: [[en-qualifiers-are-claims]].

*References: en-edits-move-nearby-meaning, en-lists-and-cases, en-new-case-rechecks-its-rule, en-qualifiers-are-claims, interweave-copy-state-and-failure-texts, interweave-copy-words-against-states, interweave-key-wording-checks, interweave-test-step-prose*

*Anchors: `design/2026-10-24-identity-key.md::KeyReplaceTrustFullInherited`, `design/2026-10-24-identity-key.md::KeyReplaceTrustFullOutside`, `design/2026-10-19-android-identity.md::blocked until`, `design/2026-10-19-android-identity.md::acceptance 12's R2 recreation run`*

*Observed 2026-12-04 (language-culture)*
