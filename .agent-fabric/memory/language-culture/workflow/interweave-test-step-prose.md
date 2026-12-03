---
role: "language-culture"
class: workflow
topic: "interweave-test-step-prose"
description: "wording of test steps and run records in InterWeave design/ specs: checks, runs, counts, predicted results, log and trace lines, cited sections"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bebefded7520d914
---

## wording of test steps and run records in InterWeave design/ specs: checks, runs, counts, predicted results, log and trace lines, cited sections

Rules for test steps, acceptance runs and run records in design/ specs. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### blocked-check-not-place

**test-step prose: a check is blocked, never the thing it measures; a substitute check names what it measures (#700 j345)**

In design/ acceptance steps, "Its place in the accessibility tree is blocked" says the place is blocked. Write "The check of its place ... is blocked, not passed". When another run stands in for the blocked check, name what that run measures ("acceptance 15's Tab runs check R3's Tab order", not "R3's order is checked"), so a reader does not think the substitute measures the blocked thing. "as seen on the screen" becomes "the tester checks that place by looking at the screen". Delivered in 99e58940c (#700, 2026-11-17).

**Why:** a second-language tester takes the subject of "is blocked" literally, and a bare "order" right after a tree-order sentence reads as tree order.
**How to apply:** in any "blocked, not passed" sentence, make the subject "the check of X", and give each substitute check its own measure. Related: [[en-pointers-name-their-target]], the section checked-beside-the-check in this file.

### checked-beside-the-check

**where a spec's "check" is a flow step, a test step says "runs in a host test", not "is checked"; "until the result replaces it" is false for a cancel**

In design/2026-10-19-android-identity.md "the check" is R2's verification of the words. On #683 (j331, commit 5d139e912), acceptance 15 said "this part is checked by the host test", next to "the check". The cold read found the collision, and the text now says "These two steps run in a host test, not on the phone". In the same pass, "a notice stays until the result replaces it" was false for one result, a cancelled prompt, which leaves R2 as it was. It became "stays on the screen while the check runs".

**Why:** when a domain noun is also an ordinary verb, a reader takes the two senses as one. And a verb such as "replaces" makes a claim about every result.

**How to apply:** where a spec defines a word as a product step, use other verbs for testing ("runs in", "is tested by"). Before you keep an "until X does Y", test it against every result (see [[interweave-copy-state-and-failure-texts]], [[en-pointers-name-their-target]]).

### counts-name-their-unit

**run-record counts in design/ prose — "N runs of M rounds each" across several shapes; "N judged rounds of M"**

In a runs list that covers several test shapes, "three runs of three rounds each" read as three runs in all. The record had three runs a day, each with three rounds of each shape. "Fifteen judged rounds of seventeen" read as fifteen judged. Write "three runs, each with three rounds of each shape (nine rounds of each shape a day)" and "fifteen of the seventeen judged rounds" (#683 j327, 616b7f297). Check each count against the record's table: per shape, per run or per day.

**Why:** a second-language reader takes "each" to belong to the nearest noun and "of M" to name a total. Then the later "nine rounds of nine" looks wrong.

**How to apply:** for every count in a runs list, name the unit it counts, and phrase it as "N of the M <unit>". See [[en-pointers-name-their-target]] and the section every-value-a-step-reads in this file.

### every-value-a-step-reads

**a test step that judges by a trace token: list every value the code can write for it and check each is a pass, fail or void**

When a design note's test step decides by a trace token (`connect=…`, `page=…`), read the enum that writes it and list every value. Check that the step's text makes each value a pass, a fail or a void. On #633 (bbe34daad, j286), step 3 named open, settled, deferred and owed. `ConnectPhase` in `crates/human/ui-slint/src/trace.rs` also writes `not-owed`. That value is reachable after a restore when the connect-owed marker write fails (`apps/human-android/src/onboard.rs` logs the failure and goes on). The gap went to the author as Q3, with the text unchanged.

**Why:** the cold read sees only the words, so it cannot see a value that the words leave out. Only the code shows the missing case.

**How to apply:** in the second pass, grep for the token's enum and its match arm. Each uncovered value is a question for the author, never an edit (see [[en-conditions-kept-whole]], the section trace-line-order in this file).

### inner-runs-are-variants

**a run nested in a numbered run list: call its cases variants, never 'a second run' (j439)**

Acceptance 12 of design/2026-10-19-android-identity.md numbers its runs straight through, from first to seventh. On j439 (commit 96ebead04), the seventh run held "In a second run" and "In a third run". Those were the same words as acceptance 12's own second and third runs, and add-a-peer §8 item 1 cited them as "the seventh run and its second run". I renamed them "the seventh run has three variants ... the second variant ...", and changed the citations in the same commit.

**Why:** a count inside a numbered list reads as a number in that list.
**How to apply:** when a test item numbers its runs, check every ordinal inside one run against the outer numbers, and grep other notes for citations of it. See the section counts-name-their-unit in this file and the section run-count-per-client in this file.

### predicted-result-expected-to

**test prose that states a result read from code but not run: "is expected to", never a bare "would" or "fails"**

On #661 (j312, 2026-11-13), item 12 said that two cases "fail on the build of #658", while §5.1 said that build had been read in the code and not run. The author's rewording, "As read in the code, not yet run, ... are expected to fail ...; Connect would open ...", attached "read" to the cases, and "would" read as a condition whose "if" was missing. The text I supplied (REPLY 01a1d606): "The first and third cases have not yet been run on the build of #658. From a reading of that build's code (§5.1), both are expected to fail on it; in the third case, Connect is expected to open ...".

**Why:** a tester who reads English as a second language takes a bare "fail" as an observed result, and looks for the "if" that "would" implies.

**How to apply:** where a spec states a result predicted from code, say in a sentence of its own that the case has not been run, then write "is expected to". Name the case in full ("the third case"), so that a figure next to it cannot attach to another case. Related: [[en-new-case-rechecks-its-rule]].

### quote-the-log-words

**when spec prose paraphrases a log line, quote the line's own words in code font, so its noun is not read as a second name**

When spec prose paraphrases what a program logged, quote the log's own words in code font. Do not paraphrase them into the prose. On InterWeave #663 (j313, 2026-11-13), human-client-android.md step 5 said the Service "logged that it would give one notice and then end". "notice" then read as a second noun for the notification. NetworkService.kt:385 logs "... one notice, then end", so the text now says "logged a line with the words `one notice, then end`". In the same reply, HUMAN-CHAT.md's Clusters note used "character" for a cluster, while the same paragraph used "characters" for code points. A run record's bare "drew" also hid the U+FFFD replacement.

**Why:** in a quoted log line, a reader takes each noun as the product's own name for a thing.

**How to apply:** before wording a sentence about a log, a record or a trace, look up the exact string in the code. Quote the string, or name the thing by its glossary noun. See [[interweave-key-wording-checks]] and [[en-new-case-rechecks-its-rule]].

### read-the-cited-section

**a test step that cites another spec's section is read against that section; #633 step 3 said "after Chats" where add-a-peer §5.1 said Connect opens in place of Chats**

In an English pass on a design/ test step that cites another spec's
section, read the cited section in the second pass and compare what the
step says happens with what that section says. On #633 (identity note
§10 item 15, Kept-K1 step 3, d4bbf2456) the step said Connect to
someone "shows after Chats" and cited add-a-peer §4. §4 said "before
Chats", and §5.1, the rule, said R4's Continue opens Connect in place of
Chats. The step's condition ("knows no peer") was also narrower in words
than §5.1's ("no address and no peer").

**Why:** a wording that is clear in its own file can still disagree
with its source. Only the second pass sees that, and the disagreement is
about meaning. The author's answer (REPLY 01a1ce66) changed the step's
behaviour: §5.1 is cited, Chats may show first, otherwise Chats stays.

**How to apply:** ask the author, with each section's words quoted, and
change nothing about the meaning until they answer. Then word their
answer and quote the source condition exactly ([[en-conditions-kept-whole]],
[[en-pointers-name-their-target]]).

### run-count-per-client

**"in two runs (one at X, and on Android one at Y)" is false for the desktop; count runs per client (#751 j422)**

A test step that counts runs across both clients must count them per client. On #751, "in two runs (one at the device's administrative remove, and on Android one at the Keystore alias's retirement)" was false for the desktop, which has one run. Even "in one run on each client ..., and on Android in a second run" read as ambiguous to the cold read. The wording that held: "in one run on each client at X and, on Android only, in one more run at Y".

**Why:** a tester on one client reads the total as theirs.

**How to apply:** when a run list has a client-only item, write "on <client> only" after that item, and use "one more run", never a total. Related: [[en-only-and-quantifiers]], [[en-lists-and-cases]].

### test-step-words-that-collide

**In InterWeave Android test steps, "time from", "put back", "in Settings", "A run without X checked" read wrongly (#676 j322)**

In device-run steps of design/ specs (add-a-peer s8 item 12, PR #676, commit b09b16202), four phrasings read two ways:
- "time from the first line" (imperative "time" reads as a noun) -> "count the seconds from".
- "put the mode back" sits beside the Back key -> "set the mode to its earlier value". Do not write "set it to what it was after that run": that reads as the value after the run.
- "in Settings" is the app's Settings page -> "the phone's own settings" for the system.
- "A run without both halves checked no window" (participle garden path) -> "A run that does not show both halves has checked no window".
Also, when a list loses an item in the author's edit, check the "and" before the last item that is left.

**Why:** found in the first pass and by the cold read on #676. A second-language reader takes the wrong meaning.
**How to apply:** check every imperative step and every "back"/"Settings" in a spec's test text. See [[cold-read]] and [[interweave-terms-android-notes]].

### trace-line-order

**before wording "X followed by Y" over ui-trace lines, check the order trace.rs writes them in**

The human client's ui-trace writes one line per changed part, in a fixed
order inside one render: `page=` before `connect=`
(`crates/human/ui-slint/src/trace.rs`, `changes`). So when Connect opens,
`page=connect` comes before `connect=open`. The e2e driver reads the last
line of each kind (`tests/android-e2e/src/screen.rs`, `last_of`). The
first `connect=` line after a C4/R4 continue is `connect=owed`.
On #633 (def7feafd, 2026-11-12) the spec said "connect=open followed by
page=connect", which a correct build fails. I asked the author (Q1/Q2 in
REPLY 01a1ce72) and did not reword it. Related: the section read-the-cited-section in this file,
[[en-conditions-kept-whole]].

### before-or-after-a-multipart-step

**Cases split as "X deleted" / "before X was deleted": X is several rows; ask whether the step is atomic (#751 j424)**

A spec that splits a failure into "if its rows were deleted before the
failure" and "if Remove failed before its rows were deleted" leaves a
third case when the step deletes several things (conversations,
contacts, trusted set, card): a failure part way through. The cold read
on #751 j424 (identities §7, commit e34d245ef) found it; no sentence in
the spec said the rows go in one transaction.

**Why:** two cases worded as opposites read as whole, but they are
only whole when the step between them is all-or-nothing.

**How to apply:** when a case split turns on whether a step "was done",
check the step deletes or writes one thing or many. If many, and the
text does not say they go together, ask the author as a question (the
meaning is theirs); do not add a case yourself. Also keep one verb for
the event: "the failure" beside "Remove stopped" read as a cancel, so
use the item's own word ("failed"). See [[en-conditions-kept-whole]] and
[[interweave-copy-state-and-failure-texts]].

*References: cold-read, en-conditions-kept-whole, en-lists-and-cases, en-new-case-rechecks-its-rule, en-only-and-quantifiers, en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-key-wording-checks, interweave-terms-android-notes*

*Anchors: `design/2026-10-19-android-identity.md::The check of its place in the accessibility tree`, `design/2026-10-19-android-identity.md::These two steps run in a host test`, `design/2026-11-04-long-message.md::nine rounds of each shape a day`, `crates/human/ui-slint/src/trace.rs::ConnectPhase::NotOwed`, `design/2026-10-19-android-identity.md::The seventh run has three variants`, `design/2026-10-22-add-a-peer.md::expected`, `apps/human-android/android/app/src/main/kotlin/org/interweave/human/NetworkService.kt::one notice`, `design/2026-10-22-add-a-peer.md::Onboarding's third step`, `design/2026-10-22-add-a-peer.md::count the seconds from`, `crates/human/ui-slint/src/trace.rs::changes`, `tests/android-e2e/src/screen.rs::last_of`, `interweave:design/2026-11-04-identities.md::If Remove failed`*

*Observed 2026-12-03 (language-culture)*
