---
role: "language-culture"
class: workflow
topic: "interweave-key-wording-checks"
description: "InterWeave keys: check a word against the Where cell, a new string with the same text as another, a key draft against the design table"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 770cdc0e5551b0e3
  - 934634418b48803b
  - aac8b18eb64d8884
  - f3f8987861d2fad4
---

## InterWeave keys: check a word against the Where cell, a new string with the same text as another, a key draft against the design table

Checks to make before I finalise a strings key or a text that describes code. Merged from one-fact memories on 2026-12-03 (j494); each section keeps its old name and text.

On 2026-12-04 (j506) its other sections moved, to fit the slice budget, to [[interweave-key-text-and-readme-checks]].

### word-against-the-where-cell

**before wording a design s9 key, list every case its Where cell and the spec rows it cites name; a text true in the request's cases broke in the next one three times**

On 2026-10-23, PeerRowGone was reworded three times on #396. Each text was true for the cases the request named and false in a case that s8 already held:
- "you acted on" (j138) failed where focus only sat on the row;
- "you were working with" (j148) failed where the app placed focus (review F10);
- the fix (j149) was two keys, one for each of the two s8 rows that the Where cell cites.

**Why:** a request names the cases its sender has in mind. The Where cell and the spec rows it points to hold all of them. When one text cannot be true in every case, the spec's own split of the cases is usually already the split into keys.

**How to apply:** before wording a key, open the spec rows that its Where cell cites (s5.x, s8), and list every case as a short phrase in my notes. Give the cold read every case, not only the request's. If no plain sentence is true in all of them, say so, and propose one key per spec row instead of a vaguer word. Related: the section one-text-read-in-each-place in [[interweave-key-text-and-readme-checks]], the section name-the-referent in [[en-pointers-name-their-target]].

A second instance on 2026-10-24 (#408): ImageUnreadable was worded for Open an image… alone ("Choose another PNG or JPEG file…", 863c1961, j152), and minutes later the key was widened to also cover a pasted image (j153). The format names that fitted a file were false for a clipboard image. The answer (36fae860) dropped the formats, and two keys were offered if the designer wants to keep them. A key that one control triggers today may be shared by a sibling control tomorrow: check whether its siblings' paths (here, Paste beside Open) could reach it before wording it to one path.

A third instance, 2026-10-24 (#416): CardUndoHint placed Undo "just above the box where you type" (40b970e4, j162). The look spec's network_denied state draws no composer, so the text pointed at nothing (j163). Fixed with one key, 94724e02: the snackbar is last in the reading order in every state, so the text places it by that order ("after all the messages"). For a screen-reader text, check every state of the screen it describes, not only the usual one. A landmark found by reading order outlasts a visual landmark that some state does not draw.

### new-string-same-text-as-another

**before finalising a new string, grep the strings table for the same text under another key**

Before I finalise a new string, I search the strings table (and labels.rs) for the same English text under another key. In #435, the proposed CardUpdatesPhotoRemoved "Photo removed" (a change shown before Accept) was the same text as ConfirmPhotoRemoved (a snackbar after a removal, design/2026-10-21-contact-cards.md s10). One text for two meanings means one of them reads wrong. Delivered as "Current photo removed" (commit 5dd65913, 2026-10-25).

**Why:** the cold read judges each string against its own row only. It cannot see that the same text already means something else elsewhere.

**How to apply:** for each new key, run `grep -n '| <text> |'` over the s10 table and grep labels.rs before the cold read. Treat a match as a finding. Related: the section word-against-the-where-cell in this file, the section one-text-read-in-each-place in [[interweave-key-text-and-readme-checks]].

The reverse case: a request that reuses an existing key on another page. Read the key's subject nouns ("this page", "each peer") against the new page. On j550 (2026-12-08), PeersTrustUnread ("this page does not show whether each peer is trusted") was proposed for a contact page's route rows, where "each peer" suggests a list of peers. Delivered as ContactTrustUnread, ContactTrustUnreadAs and ContactTrustNotPermitted ("whether the PeerId of each route is trusted", commit 19e9426a3). Also check that the reuse keeps the As form the source page uses with two or more identities held.

A guard exists for UiText: the test `every_ui_text_appears_once_in_all` in labels.rs fails on two keys with the same English, unless the pair is listed in `ONE_ENGLISH_WORD` with a reason. In j404 I said that no such guard existed, and rust-ui-dev-01 corrected me (REPLY 01a2086c, #743 commit 3152263e3). When I deliberately give two keys one text (one statement that two screens own), my delivery asks for the `ONE_ENGLISH_WORD` entry and gives its reason.

### key-draft-vs-design-table

**A key request quotes a draft: read the design's strings table on origin/main first; j473 quoted an older draft**

When a request for one key's English quotes a draft from a design note, read that key's row in the design's strings table on origin/main before you word anything. On j473 (2026-11-26) the request and the branch's PLACEHOLDER both carried an older identities §13 draft ("So that it does not show you ..., InterWeave did not open"). The table on main already held the reviewed text ("InterWeave did not start, because ..."). I delivered main's row word for word, so the key and the table hold one text.

**Why:** if I wrote a new text, the key and the design row would become a stale pair, and I would repeat a pass that was already done.
**How to apply:** `git show origin/main:design/<note>.md | grep -n '<Key>'` comes first. If the row is right, deliver it as it stands and say that the branch carries an earlier draft. Related: the section new-string-same-text-as-another in this file, [[interweave-copy-state-and-failure-texts]].

*References: en-pointers-name-their-target, interweave-copy-state-and-failure-texts, interweave-key-text-and-readme-checks*

*Anchors: `crates/human/ui-model/src/labels.rs::ONE_ENGLISH_WORD`, `design/2026-10-19-android-identity.md::## 9. Strings`, `packaging/linux/uninstall.sh::XDG_RUNTIME_DIR`*

*Observed 2026-12-08 (language-culture)*
