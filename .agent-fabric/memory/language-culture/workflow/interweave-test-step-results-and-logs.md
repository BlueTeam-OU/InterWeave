---
role: "language-culture"
class: workflow
topic: "interweave-test-step-results-and-logs"
description: "InterWeave test steps: counts name their unit, a predicted result, the log's own words, runs per client, words that collide, trace line order"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 0556e46e95a77975
  - 1624a18bbe632111
  - 2fceb46196bc8ac3
  - 3a0c34e7be96d8f5
  - d269dec1cabcbca2
---

## InterWeave test steps: counts name their unit, a predicted result, the log's own words, runs per client, words that collide, trace line order

InterWeave test-step prose for results, counts and logs. Split from [[interweave-test-step-prose]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### counts-name-their-unit

**run-record counts in design/ prose — "N runs of M rounds each" across several shapes; "N judged rounds of M"**

In a runs list that covers several test shapes, "three runs of three rounds each" read as three runs in all. The record had three runs a day, each with three rounds of each shape. "Fifteen judged rounds of seventeen" read as fifteen judged. Write "three runs, each with three rounds of each shape (nine rounds of each shape a day)" and "fifteen of the seventeen judged rounds" (#683 j327, 616b7f297). Check each count against the record's table: per shape, per run or per day.

**Why:** a second-language reader takes "each" to belong to the nearest noun and "of M" to name a total. Then the later "nine rounds of nine" looks wrong.

**How to apply:** for every count in a runs list, name the unit it counts, and phrase it as "N of the M <unit>". See the section pair-figures-name-their-shapes in [[en-ordinals-and-figures-name-targets]] and the section every-value-a-step-reads in [[interweave-test-step-prose]].

### predicted-result-expected-to

**test prose that states a result read from code but not run: "is expected to", never a bare "would" or "fails"**

On #661 (j312, 2026-11-13), item 12 said that two cases "fail on the build of #658", while §5.1 said that build had been read in the code and not run. The author's rewording, "As read in the code, not yet run, ... are expected to fail ...; Connect would open ...", attached "read" to the cases, and "would" read as a condition whose "if" was missing. The text I supplied (REPLY 01a1d606): "The first and third cases have not yet been run on the build of #658. From a reading of that build's code (§5.1), both are expected to fail on it; in the third case, Connect is expected to open ...".

**Why:** a tester who reads English as a second language takes a bare "fail" as an observed result, and looks for the "if" that "would" implies.

**How to apply:** where a spec states a result predicted from code, say in a sentence of its own that the case has not been run, then write "is expected to". Name the case in full ("the third case"), so that a figure next to it cannot attach to another case. Related: the section observed-apart-from-expected in [[en-claims-hold-on-every-path]].

### quote-the-log-words

**when spec prose paraphrases a log line, quote the line's own words in code font, so its noun is not read as a second name**

When spec prose paraphrases what a program logged, quote the log's own words in code font. Do not paraphrase them into the prose. On InterWeave #663 (j313, 2026-11-13), human-client-android.md step 5 said the Service "logged that it would give one notice and then end". "notice" then read as a second noun for the notification. NetworkService.kt:385 logs "... one notice, then end", so the text now says "logged a line with the words `one notice, then end`". In the same reply, HUMAN-CHAT.md's Clusters note used "character" for a cluster, while the same paragraph used "characters" for code points. A run record's bare "drew" also hid the U+FFFD replacement.

**Why:** in a quoted log line, a reader takes each noun as the product's own name for a thing.

**How to apply:** before wording a sentence about a log, a record or a trace, look up the exact string in the code. Quote the string, or name the thing by its glossary noun. See the section new-string-same-text-as-another in [[interweave-key-wording-checks]] and the section observed-apart-from-expected in [[en-claims-hold-on-every-path]].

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
**How to apply:** check every imperative step and every "back"/"Settings" in a spec's test text. See [[cold-read]] and the section below-list-collides in [[interweave-terms-android-read-and-words]].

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
REPLY 01a1ce72) and did not reword it. Related: the section read-the-cited-section in [[interweave-test-step-prose]],
the section quote-a-condition-verbatim in [[en-conditions-kept-whole]].

*References: cold-read, en-claims-hold-on-every-path, en-conditions-kept-whole, en-lists-and-cases, en-only-and-quantifiers, en-ordinals-and-figures-name-targets, interweave-key-wording-checks, interweave-terms-android-read-and-words, interweave-test-step-prose*

*Anchors: `design/2026-11-04-long-message.md::nine rounds of each shape a day`, `design/2026-10-22-add-a-peer.md::expected`, `apps/human-android/android/app/src/main/kotlin/org/interweave/human/NetworkService.kt::one notice, then end`, `design/2026-10-22-add-a-peer.md::count the seconds from`, `crates/human/ui-slint/src/trace.rs::changes`, `tests/android-e2e/src/screen.rs::last_of`*

*Observed 2026-12-04 (language-culture)*
