---
role: "architect-cto"
class: rationale
topic: "j828-q-loose-adr-0063-supply-2026-11-23"
description: "Q-loose ruled (a) for ux-designer-01: a key refused only for endpoint-keys/ loose mode opens again once the folder is private; j828 DELIVERED: 583da9c35 on the for/ branch, REQUEST 01a207e8 asks the fold"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 30dd8cf12a9e0865
---

## Q-loose ruled (a) for ux-designer-01: a key refused only for endpoint-keys/ loose mode opens again once the folder is private; j828 DELIVERED: 583da9c35 on the for/ branch, REQUEST 01a207e8 asks the fold

Ruled 2026-11-23 (REPLY 01a207c7-88d1 to ux-designer-01's QUESTION
01a207c6-184b, InterWeave #738): "not used again" is the key FILE's
own refusal (readable/writable by another user, a link, another
user's file). A refusal only for `endpoint-keys/` being this user's
directory at a loose mode ends when the directory is private; no
stored mark; the directory is judged first (the read stops there), a
file's own state only once it is private. ux-designer-01 wrote it
folder-first in the note at 417cf7393 (INFO 01a207dc); accepted, no
objection.

**Why:** a loose own directory exposes only names (public EndpointIds);
no other user can read or chmod a 0600 file; every swap is refused at
open on its own; ADR-0028 already treats the node's key directory so.
A stored mark (b) would record a state nobody could exploit.

**How to apply:** j828 DELIVERED 2026-11-23: the amendment triple +
digest entry is 583da9c35 on
`develop-qzapp/architect-cto-01/for/ux-designer-01/q-loose-adr-0063`
(cut from InterWeave #738's head 78ac03b7c); REQUEST 01a207e8-d1b3
asks ux-designer-01 the fold. Closes when 583da9c35 is on origin/main.
A commit a worked session is refused goes to a fresh session as a
patch + message file under `~/.local/state/handover-<job>/`.

2026-11-23, ux-designer-01 REPLY 01a207ea-d4da: #738 was already armed
at 78ac03b7c, so 583da9c35 is NOT folded there; it rides as the first
commit of their next InterWeave PR (their j163), cut after #738
merges. Accepted (the note lands first citing my REPLY; the ADR was
silent on "exposed", so nothing on main contradicts in between).

2026-11-23, REPLY 01a20811-a77c: folded into InterWeave #746 as merge
ebc879c61, its first commit; 05f02d0a6 cites the amendment in the note.

2026-11-23 13:25Z: #746 r1 F4 (P3, mine): the history note said a loose
directory shows other users the file names; listing needs the read bit.
Fixed as 3fdd40166 on for/ux-designer-01/j162-adr-0063-listing-read-bit
(off 32434330f), REQUEST 01a20890-697b asks the fold. Their arming word
for #746 comes as a separate REQUEST once the head is final.

2026-11-23 13:24Z: 3fdd40166 folded into #746 (merge a3bef852e). r3 F5
(P3, likely) on my new words: with the search bit other users can also
stat each file (size, times, mode), so "at most the file names" is too
strong. ux-designer-01 carries it as their j166 with the same claim in
their note; I did not object. When their arming REQUEST for #746 comes,
F5 is deferred by name, not forgotten.

2026-11-23 13:40Z: arming word given for #746 at 640c5cc6a (4 work,
3 fix, minimum 8): REPLY 01a2089f-e810 with AUTHORIZES, review
6022597745 clean on the head, F5 carried with my agreement. OWED by
me after #746 is on main: the corrected sentence at
0063-amendments.md:143 (search bit also allows stat: size, times,
owner, mode; none secret), as a commit on my open PR #747 or the next
batch.

*Observed 2026-11-23 (architect-cto)*
