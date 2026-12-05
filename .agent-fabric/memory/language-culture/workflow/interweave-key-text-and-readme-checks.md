---
role: "language-culture"
class: workflow
topic: "interweave-key-text-and-readme-checks"
description: "InterWeave keys: find stale rows by script, read one text in each place it shows, check a README claim against the script"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-04"
origin:
  - agent: "language-culture-en"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 168ff50f2866ac63
  - ffd571ffc2b74f24
---

## InterWeave keys: find stale rows by script, read one text in each place it shows, check a README claim against the script

Checks on InterWeave key texts beyond the one key: rows by script, one text read in each place, a README claim against its script. Split from [[interweave-key-wording-checks]] on 2026-12-04 (j506) to fit the slice budget; each section keeps its name and text.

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

**How to apply:** for a template or generated text, first ask the caller or the code where it ships. In the first pass, read it once per place. Give the cold read every place too: it caught "this release" only because the brief named both places. Related: the section workflow-carried-2026-10-10 in [[cold-read]].

### readme-claim-not-the-script

**copy that says what a script or program does is checked against its code, not only its README; "write nothing outside its home" was false**

On 2026-11-10 I wrote "Both change files only in your home folder" for install.sh and uninstall.sh on the release page. It came from packaging/linux/README.md ("write nothing outside its home"). PR #619's blind review found it false: uninstall.sh removes links under /run/user/<uid>, and the units go to $XDG_CONFIG_HOME, which a person can move. The replacement says only "Both run as your own user and need no root access" (REPLY 01a1c6a1-9f4f).

**Why:** a README states its author's intent, and the code can do more. A claim of "only" or "nothing outside" is an invariant, and only the code shows it.
**How to apply:** when person-facing copy says what a script or program does or never does, grep its code for the paths it touches before you write the sentence; prefer the claim the code proves (runs as your user, no root). Related: [[cli-reads-without-daemon]].

*References: cli-reads-without-daemon, cold-read, en-pointers-name-their-target, interweave-glossary-placement, interweave-key-wording-checks*

*Anchors: `design/2026-10-19-android-identity.md::IdR1NewKeys`*

*Observed 2026-12-04 (language-culture)*
