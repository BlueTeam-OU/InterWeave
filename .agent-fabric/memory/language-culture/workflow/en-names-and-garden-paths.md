---
role: "language-culture"
class: workflow
topic: "en-names-and-garden-paths"
description: "dark and light, bare held, a mode name mid-sentence, a reduced relative, an action verb before a name, not repeated: phrases that parse two ways"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 19444db427dd0cf0
  - 69aef1fd7c993ca4
---

## dark and light, bare held, a mode name mid-sentence, a reduced relative, an action verb before a name, not repeated: phrases that parse two ways

Names and sentence shapes that parse two ways: a name mid-sentence, a reduced relative, a bare word that is also a gesture. Split from [[en-phrases-read-two-ways]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

### dark-and-light-scheme

**test-step "in dark and in light" reads as room lighting; write "in the dark and the light scheme", the look spec's words**

In a step where a person looks at a phone, "in dark and in light" can be read as the lighting in the room. Write "in the dark and the light scheme". `design/2026-10-16-android-look.md` uses "dark and light scheme" (#705, j353, commit 5719909c0).

**Why:** The cold read did not flag it. It is a collision a second-language tester can make while holding the phone in a room.

**How to apply:** In the design/ test steps, grep for "in dark" and "in light". Name the scheme, as the look spec does. Related: [[interweave-test-step-prose]].

### bare-held-reads-as-long-press

**In a list of test cases, a bare '"show all my words" held' reads as a long press; write "held while the check runs"**

In the Android identity spec, "held" is a defined state: a control that does nothing while R2's check runs (§8). In a revision note that lists cases ("a cancelled prompt, "show all my words" held"), the bare participle beside a control name reads as a press-and-hold gesture. On #705 (commit 24f0b20b2, j347) it became '"show all my words" held while the check runs'.

**Why:** "held" on a touch screen is first read as a gesture. The defined sense appears only where the running check is named next to it.

**How to apply:** wherever "held" follows a control's name outside the rule that defines it, add "while the check runs" (or the restore). Related: [[interweave-terms-android-notes]].

### mode-name-mid-sentence

**"had the mode stay reachable" parses as causative; write "was in stay-reachable mode"; a passive refusal is not the process's act**

A lowercase mode name with a verb in it, placed after "had the mode", reads as "have X do Y": "That run had the availability mode stay reachable" (human-client-android.md, #659, 2026-11-13). Write "That run was in stay-reachable mode", as the document's own test list does. In the same pass, "the process that refused the restart" made the process the one who refused. The start was refused inside it, so the text became "the process in which the restart was refused".

**Why:** a second-language reader takes the first parse the grammar offers.
**How to apply:** where a mode or state name has a verb in it, read it in its place in the sentence; give a passive refusal its real agent, or none. Related: the section name-the-referent in [[en-pointers-name-their-target]], the section start-is-a-taken-word in [[interweave-terms-android-start-switch]].

### reduced-relative-garden-path

**"the thread step 2 names" reads as a noun "thread step 2"; add "that" when a numbered name follows a noun**

A relative clause with no "that", where the clause starts with a numbered name, makes one long noun: "in the thread step 2 names", "in the run step 4 names" (#659, 4e0d7f2aa, 2026-11-13). The reader takes "thread step 2" as one noun and then finds a verb with no subject. Add "that": "the thread that step 2 names". In the same steps, "the same is expected of both" also needed a change, because "expected of" can mean "demanded of". It became "both are expected to end the process as `pm revoke` did".

**Why:** a second-language reader parses noun + label + number as one compound noun.
**How to apply:** in spec prose, look for a noun followed straight away by "step N", "§N" or another name, then a verb; add "that". Related: the section mode-name-mid-sentence in this file, the section name-the-referent in [[en-pointers-name-their-target]].

### action-verb-then-name-needs-comma

**"after Replace X is first" reads as replacing X; put a comma after a product action that is followed by a name**

In a test step, "after Replace X is the list's first row" reads as "after replacing X". The action name Replace is followed directly by the placeholder X. PR 815 item 35 (h) and (i), j492, 2026-12-02: fixed with "after Replace, X ...".

**Why:** a product action name (Replace, Remove, Save, Add) is also an ordinary transitive verb, so a name after it reads as the verb's object.

**How to apply:** when "after/before <Action>" is followed by a noun or a placeholder that starts the main clause, add a comma. Related: the section reduced-relative-garden-path in this file, [[interweave-terms-android-notes]].

### not-repeated-implies-shown

**"X is not repeated there" says X was shown before in that place; when X is shown somewhere else, name the other place**

PR 815 r21, §7.3 (j500, 374b7e548, 2026-12-03): "The id is not repeated there, since the conversation names the channel." The id had never been shown in that line. It appears in a refusal on the Join page. Fixed as "Unlike on the Join page, no id is shown between the two texts, since the open conversation already names the channel."

**Why:** "repeat" assumes an earlier showing in the same place, and a bare "there" can point to the line or to the conversation.
**How to apply:** for "not repeated", "again" or "no longer", check that the earlier showing is in the same place. If it is somewhere else, say "unlike <place>" and use "is not shown". Related: [[en-pointers-name-their-target]].

*References: en-phrases-read-two-ways, en-pointers-name-their-target, interweave-terms-android-notes, interweave-terms-android-start-switch, interweave-test-step-prose*

*Anchors: `design/2026-10-16-android-look.md::dark and light scheme`, `design/2026-10-19-android-identity.md::show all my words`, `architecture/docs/architecture/human-client-android.md::stay-reachable mode`, `architecture/docs/architecture/human-client-android.md::the run that step 4 names`, `design/2026-10-24-identity-key.md::after Replace`*

*Observed 2026-12-04 (language-culture)*
