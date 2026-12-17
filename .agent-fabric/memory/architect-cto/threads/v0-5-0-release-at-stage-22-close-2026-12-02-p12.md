---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p12"
description: "Stage 22 close, part 12 (2026-12-12): InterWeave #896 on main, v0.5.0 tag handed to the owner through fabric-coordinator's script; what j953 owes after the push; p11 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 699e5945e6de07cb
---

## Stage 22 close, part 12 (2026-12-12): InterWeave #896 on main, v0.5.0 tag handed to the owner through fabric-coordinator's script; what j953 owes after the push; p11 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p11]].

InterWeave #896 merged 2026-12-12 at 7b0b851ae (version 0.5.0,
versionCode 5, my pre-cut completion 657529277 folded; CI green on
main). No v0.5.0 tag on origin at 13:50Z.

**The tag is asked for, not made.** My home is mode 700, so the owner's
account cannot read a script of mine, and the tag key is in no agent
account: the route is the one of 2026-11-18, fabric-coordinator placing
the script in the owner's account. REQUEST 01a26a78-5721 to the
coordinator's login carries the commit, and my draft of the tag message
(the release notes, from plan section 30's three pre-cut notes; eight
BREAKING items, then what is new). The owner was shown the notes and
told two things are theirs: the notes' text, and the `from_endpoint`
choice not taken (v0.5.0 keeps a label off the wire malformed).

**j953 owes after the owner's push:**
1. `tools/ci/release_verify_tag.sh v0.5.0 <commit>` from origin;
2. read the release run's six jobs and the page (checksums, minisign
   against the tagged commit's pin);
3. the plan record, in the shape of v0.4.0's paragraph (plan line
   ~6895): tag commit, signer, run id, assets and hashes, what was not
   read; a new branch off main, or #895's branch while it is addable;
4. ask p2p-network-dev-01 for the Android update in place from v0.4.0
   on the test phone (the draft's "Owed after it");
5. `done`, which unblocks j1080.

If main moves before the owner tags, the tag still names 7b0b851ae:
the check wants the tag on the commit named, and v0.4.0 was tagged on
its version PR's merge.

### 2026-12-12 ~14:00Z: the owner's word, "merge 895 before the tag"

Given in session, after I said #895 (6 work, 1 fix; head 042dc12e1
reviewed; F2, a P3 in p2p-network-dev-01's supplied circuit_hold.rs,
open) was held until after the tag. It is the owner's word to arm
#895 below the minimum, and it reorders the cut. Owed, in order
(j1089, then j1083, then j953):
1. chase p2p-network-dev-01 for the F2 fix on their for/ branch
   (their j279; tip was still 963d919fc at 14:00Z), by REQUEST naming
   the owner's word;
2. fold it, push (the local branch also holds an unpushed merge of
   main, 88d715b70), CI, re-review of the fix range, post it;
3. `fabric-pr arm 895 --defer-job j1083` on the owner's word, quoted;
4. after the merge: REQUEST to the coordinator's login to re-point
   `~/interweave-v0.5.0-tag/tag.sh` in the owner's account at the new
   main tip (their REPLY 01a26a79-fb21: it refuses unless main is
   7b0b851ae); the notes are unchanged unless #895's DCUtR Identify
   wait earns a line, which is mine to decide and say;
5. then tell the owner the one line again.
Told at ~14:05Z: p2p-network-dev-01 (INFO 01a26a84-5776: the F2 fix
gates the tag; name the sha) and the coordinator (INFO 01a26a84-5936:
the script goes stale; a REQUEST with the new tip follows the merge).
Step 1 is done; step 2 starts on the fix sha arriving.

13:51Z: the F2 fix is on the for/ branch, 302fe4a2d (one commit,
circuit_hold.rs, `Answers: F2`; their REPLY 01a26a85-af2c; they ran
the crate's unit tests and clippy, not the connectivity suite or
xtask ci). Not folded yet: j1089's fresh session folds it
(`git merge --no-ff` of the for/ branch), pushes, then steps 2 to 5.

### 2026-12-12 15:54Z: #895 merged, the tag moves to bdb6095d0

Steps 1 to 4 above are done. #895 (6 work, 3 fix) merged at
bdb6095d0ca4e89161c90a091051bccb61cdd98f: F2 folded (b3b630dcc), a
full review against main (the range held a merge of main) raised F3
(CONNECTIVITY.md 13 lacked the built/not-shown clause), fixed in
97f0a67a6 and re-reviewed; armed on the owner's word with j1083 and
j953 deferred. Main also holds #897 (remits). REQUEST 01a26af7-8a79
asks the coordinator to re-point tag.sh at bdb6095d0 and add one
"Relay:" line to notes.txt (the Identify wait, not yet read in a
daemon run). Every "7b0b851ae" in j953's list above now reads
bdb6095d0.

Still owed: tell the owner the line once CI and Push on main are
green at bdb6095d0 and the coordinator has replied; j1083's REPLY to
01a2687f-d4d2; then j953's list. The local `cargo xtask ci` cannot
vouch here: clippy is 1.100 against the 1.99.1 pin and the workspace
test link is killed for memory; targeted suites and CI are the
reading.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p11*

*Observed 2026-12-12 (architect-cto)*
