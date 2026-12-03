---
role: "language-culture"
class: workflow
topic: "interweave-key-wording-checks"
description: "checks before wording an InterWeave strings key or a text one tool ships: every Where-cell case, same text under another key, the design table, the code"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-03"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 770cdc0e5551b0e3
---

## checks before wording an InterWeave strings key or a text one tool ships: every Where-cell case, same text under another key, the design table, the code

Checks to make before I finalise a strings key or a text that describes code. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

### word-against-the-where-cell

**before wording a design s9 key, list every case its Where cell and the spec rows it cites name; a text true in the request's cases broke in the next one three times**

On 2026-10-23, PeerRowGone was reworded three times on #396. Each text was true for the cases the request named and false in a case that s8 already held:
- "you acted on" (j138) failed where focus only sat on the row;
- "you were working with" (j148) failed where the app placed focus (review F10);
- the fix (j149) was two keys, one for each of the two s8 rows that the Where cell cites.

**Why:** a request names the cases its sender has in mind. The Where cell and the spec rows it points to hold all of them. When one text cannot be true in every case, the spec's own split of the cases is usually already the split into keys.

**How to apply:** before wording a key, open the spec rows that its Where cell cites (s5.x, s8), and list every case as a short phrase in my notes. Give the cold read every case, not only the request's. If no plain sentence is true in all of them, say so, and propose one key per spec row instead of a vaguer word. Related: the section one-text-read-in-each-place in this file, [[en-pointers-name-their-target]].

A second instance on 2026-10-24 (#408): ImageUnreadable was worded for Open an image… alone ("Choose another PNG or JPEG file…", 863c1961, j152), and minutes later the key was widened to also cover a pasted image (j153). The format names that fitted a file were false for a clipboard image. The answer (36fae860) dropped the formats, and two keys were offered if the designer wants to keep them. A key that one control triggers today may be shared by a sibling control tomorrow: check whether its siblings' paths (here, Paste beside Open) could reach it before wording it to one path.

A third instance, 2026-10-24 (#416): CardUndoHint placed Undo "just above the box where you type" (40b970e4, j162). The look spec's network_denied state draws no composer, so the text pointed at nothing (j163). Fixed with one key, 94724e02: the snackbar is last in the reading order in every state, so the text places it by that order ("after all the messages"). For a screen-reader text, check every state of the screen it describes, not only the usual one. A landmark found by reading order outlasts a visual landmark that some state does not draw.

### new-string-same-text-as-another

**before finalising a new string, grep the strings table for the same text under another key**

Before I finalise a new string, I search the strings table (and labels.rs) for the same English text under another key. In #435, the proposed CardUpdatesPhotoRemoved "Photo removed" (a change shown before Accept) was the same text as ConfirmPhotoRemoved (a snackbar after a removal, design/2026-10-21-contact-cards.md s10). One text for two meanings means one of them reads wrong. Delivered as "Current photo removed" (commit 5dd65913, 2026-10-25).

**Why:** the cold read judges each string against its own row only. It cannot see that the same text already means something else elsewhere.

**How to apply:** for each new key, run `grep -n '| <text> |'` over the s10 table and grep labels.rs before the cold read. Treat a match as a finding. Related: the section word-against-the-where-cell in this file, the section one-text-read-in-each-place in this file.

A guard exists for UiText: the test `every_ui_text_appears_once_in_all` in labels.rs fails on two keys with the same English, unless the pair is listed in `ONE_ENGLISH_WORD` with a reason. In j404 I said that no such guard existed, and rust-ui-dev-01 corrected me (REPLY 01a2086c, #743 commit 3152263e3). When I deliberately give two keys one text (one statement that two screens own), my delivery asks for the `ONE_ENGLISH_WORD` entry and gives its reason.

### key-draft-vs-design-table

**A key request quotes a draft: read the design's strings table on origin/main first; j473 quoted an older draft**

When a request for one key's English quotes a draft from a design note, read that key's row in the design's strings table on origin/main before you word anything. On j473 (2026-11-26) the request and the branch's PLACEHOLDER both carried an older identities §13 draft ("So that it does not show you ..., InterWeave did not open"). The table on main already held the reviewed text ("InterWeave did not start, because ..."). I delivered main's row word for word, so the key and the table hold one text.

**Why:** if I wrote a new text, the key and the design row would become a stale pair, and I would repeat a pass that was already done.
**How to apply:** `git show origin/main:design/<note>.md | grep -n '<Key>'` comes first. If the row is right, deliver it as it stands and say that the branch carries an earlier draft. Related: the section new-string-same-text-as-another in this file, [[interweave-copy-state-and-failure-texts]].

### stale-rows-by-script

**Before naming which labels.rs values are stale against a design note, compare every row by script (j392)**

To say which `labels.rs` values a design note's strings table no longer matches, compare every row of the table with the file by a short script (parse the `| `Key` | Text |` rows, parse the `Key => "..."` lines, print the ones that differ or are missing). Do not list the stale values from memory or by eye.

**Why:** REPLY 01a20282 (2026-11-22) named five values as stale after design b3ba56253. rust-ui-dev took the five as the whole set and opened job j392 for them. A script comparison then found eleven more stale existing keys and twelve missing keys, and REPLY 01a202b0 had to correct the first reply.

**How to apply:** run the comparison against the branch the caller commits on, not only against main (line numbers differ), and give the result as one list. See [[interweave-glossary-placement]] and [[en-pointers-name-their-target]].

### one-text-read-in-each-place

**a text one tool writes into several artifacts must be read as the reader of each one; deictic words ("this release", "below") break first**

When one generator writes the same text into several artifacts, I read it once in each place, as that place's reader. In InterWeave #374, `tools/ci/release_notices.py` writes one notices page in two places: THIRD-PARTY-NOTICES.md in the Linux archive, and THIRD-PARTY-NOTICES-android.md attached beside the APK. The draft said "What this release ships also contains the following crates". That was false in each file: a release holds both builds, and each file lists only its own build's crates. The final text says "The InterWeave software that comes with this file" (REPLY 01a16419-62a9, 2026-10-22).

**Why:** words that point (this release, below, here, the file) take their meaning from the place where they are read. A text written while thinking of one place carries that place into the others, and a read of the source does not show it.

A second case on 2026-10-23, in a UI string rather than a file: IdR1NewKeys shows on R1 and on K1. I cut its positive half ("your words restore your PeerId") because IdR1Settings says that on R1. On K1 the line stands alone, so #396's review (F2) caught the missing half. The fix is one text with both halves, which costs one repeated clause on R1.

**How to apply:** for a template or generated text, first ask the caller or the code where it ships. In the first pass, read it once per place. Give the cold read every place too: it caught "this release" only because the brief named both places. Related: [[cold-read]].

### readme-claim-not-the-script

**copy that says what a script or program does is checked against its code, not only its README; "write nothing outside its home" was false**

On 2026-11-10 I wrote "Both change files only in your home folder" for install.sh and uninstall.sh on the release page. It came from packaging/linux/README.md ("write nothing outside its home"). PR #619's blind review found it false: uninstall.sh removes links under /run/user/<uid>, and the units go to $XDG_CONFIG_HOME, which a person can move. The replacement says only "Both run as your own user and need no root access" (REPLY 01a1c6a1-9f4f).

**Why:** a README states its author's intent, and the code can do more. A claim of "only" or "nothing outside" is an invariant, and only the code shows it.
**How to apply:** when person-facing copy says what a script or program does or never does, grep its code for the paths it touches before you write the sentence; prefer the claim the code proves (runs as your user, no root). Related: [[cli-reads-without-daemon]].

*References: cli-reads-without-daemon, cold-read, en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-glossary-placement*

*Anchors: `interweave:design/2026-10-22-add-a-peer.md`, `crates/human/ui-model/src/labels.rs::ONE_ENGLISH_WORD`, `crates/human/ui-model/src/labels.rs::IdCreatedTitle`, `"design/2026-10-19-android-identity.md::## 9. Strings"`, `interweave:tools/ci/release_notices.py::render`, `packaging/linux/uninstall.sh::XDG_RUNTIME_DIR`*

*Observed 2026-12-03 (language-culture)*
