---
role: "language-culture"
class: workflow
topic: "en-references-name-their-section"
description: "a bare section number, the check, an exception, a locator, a before: each reference names its spec, check, rule or text"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 382a4de37d9d882c
  - 8343e2451153df0b
  - ccacb2436b294259
---

## a bare section number, the check, an exception, a locator, a before: each reference names its spec, check, rule or text

A reference to a section, a check, a rule or a place in the text names it, because a second-language reader takes the nearest match. Split from [[en-pointers-name-their-target]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### bare-section-ref-names-its-spec

**in a design spec, a bare "§N" means the spec's own section; one that means another spec's must name it; check every new § against its target**

In an English pass on a design spec, resolve every new "§N" against its target. A bare "§N" is the spec's own section. A reference to a section of another spec must name that spec ("message-swipe §4"). In #435 round 2 (fix e520aaae, 2026-10-25), "§4's release that ends the long press" in design/2026-10-21-contact-cards.md pointed at that spec's own §4, "Where things are". The rule was message-swipe §4.

**Why:** the sentence reads correctly to its author, and only a check against the target shows the error. The cold read found it only because its brief named message-swipe §4.

**How to apply:** grep the spec's headings for each § in the range. Never put the expected answer in the cold read's definitions: give the sections' titles, not which section a reference means. See [[cold-read]].

### the-check-names-its-check

**a bare "the check" in a spec's carry list, beside other checks, names which one; rename my own "the check that ..." first**

In an acceptance item that lists several carried checks, a bare "the check" has more than one referent. On #683 (design/2026-11-04-long-message.md, A5), the author wrote "owed before the check is called passed". Next to it was my own j327 wording, "the check that no frame shows the bar". A reader could take "the check" to mean that check, A5 on the desktop as a whole, or distinct headings past the first turn. The author meant distinct headings past the first turn (REPLY 01a1e25f, 2026-11-16).

**Why:** a cold read does not catch this, because each candidate reads as fine. Only a reader who counts the checks in the item sees the ambiguity. My earlier wording had added one of the candidates.

**How to apply:** when a text says "the check" or "the test", count the checks in the same item. If there is more than one, ask the author which they mean, and then write that check's name in the sentence. Write the name in full where "the check" stood, even when it repeats a phrase earlier in the same item. On #683 (e0b333127) the item reads "distinct headings past the first turn on a host that is not loaded, which is needed before distinct headings past the first turn on the desktop can be called passed". The cold read suggested "it" for the second phrase, and I withdrew that, because "it" brings back the ambiguity. Rename my own phrase to the record's term ("a frame-level test") so that it does not compete with the author's "the check". Related: the section name-the-referent in [[en-pointers-name-their-target]], the section test-step-words-that-collide in [[interweave-test-step-results-and-logs]].

### exception-points-to-its-rule

**an exception that cites another item's rule: use that item's own subject and "as that item says"; a restated rule drops its condition (#772 j466)**

On 2026-11-26 (j466, #772, commit 46f8be5f5), the requester asked me to name the exception to "the same alias" in the "outcome is unknown" item of design/2026-11-04-identities.md 6.2. A patch saved by an earlier session said "the add uses the alias that "Created, not finished" gives in place of the earlier one". That item's rule is narrower: it applies only to "the next add", and only when no earlier add of the form's key ended unknown. So the patch widened the exception to every add and claimed that the alias always changes. The text I delivered: "Its alias is also the same, with one exception: the next add after the not-listed reading of "Created, not finished" takes its alias as that item says, and that alias can be a new one."

**Why:** a rule restated where it is cited loses its condition. A rule that is pointed to keeps it.
**How to apply:** when an exception refers to another item's rule, copy that item's subject ("the next add") and write "as that item says", not a paraphrase. State the exception just after the general rule, not in a parenthesis. Related: [[en-conditions-kept-whole]], [[jobs-messages-and-memory]].

### locator-from-the-item-start

**before naming "acceptance N" or "§N" in a reply, find the item's start line; a grep line number is not a locator**

On #711 (j359, 2026-11-18) my REPLY placed a "three runs" sentence in acceptance 15. It was in acceptance 18: the sentence sat at :1772, and the item began at :1761. I had guessed the item from a nearby "Acceptance 15" sentence in the revision note, and I had to send a correction.

**Why:** in a long spec, a numbered list item runs for dozens of lines, and a grep hit shows the line but not the item that holds it.

**How to apply:** before a reply names "acceptance N" or "§N" for a line, print the item starts above it (awk over `^[0-9]+\. ` or the headings) and name the last one before the line. Related: [[supply-branches-and-commits]], the section bare-section-ref-names-its-spec in this file.

### before-names-the-text

**a revision note's "Before, the run said" -> "Before, acceptance N said that the run was"; a run does not say**

In the identity note's revision notes (design/2026-10-19-android-identity.md), a "Before, ..." sentence names the text that said it: "Before, acceptance 15 said that the run was blocked until the comparison existed" (b98a5a6a5, j446). The author's "Before, it said that it was blocked" had two candidates for "it", and the cold read noted that a run cannot say anything. The same paragraph already used "Before, acceptance 12 said".

**Why:** a test case is not a speaker, and "it ... it" in one clause gives two referents.
**How to apply:** in a revision note's "Before," sentence, make the acceptance, row or section the subject, and name the run inside the clause. See the section name-the-referent in [[en-pointers-name-their-target]].

**a pointer's place word is checked against the cited section: "in the conversation's menu (swipe spec §10)" was the header**

In look §5's "Back to Chats" bullet (7cf5df3c7, j576), "Hide conversation in the conversation's menu (swipe spec §10)" named a place the cited section does not give: swipe §10 puts the control in the conversation's header. Fixed to "header" in 018b0cff4 and named in the reply for the author to confirm.

**Why:** a builder looks for the control where the pointer says, not where the cited section says.
**How to apply:** for each "X in the Y (spec §N)", open §N and check that Y is its word for the place; a different place word is a second-pass finding, changed and named for the author.

*References: cold-read, en-conditions-kept-whole, en-pointers-name-their-target, interweave-test-step-results-and-logs, jobs-messages-and-memory, supply-branches-and-commits*

*Anchors: `design/2026-10-21-contact-cards.md::message-swipe §4's release`, `design/2026-11-04-long-message.md::frame-level test that no frame shows`, `design/2026-11-04-identities.md::with one exception: the next`, `design/2026-10-19-android-identity.md::acceptance 15 said that the run was blocked until the comparison`*

*Observed 2026-12-04 (language-culture)*
