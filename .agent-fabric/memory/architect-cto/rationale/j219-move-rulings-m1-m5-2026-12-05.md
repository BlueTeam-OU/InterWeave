---
role: "architect-cto"
class: rationale
topic: "j219-move-rulings-m1-m5-2026-12-05"
description: "Move of a route (Stage 22, rust-ui-dev-02 j219 item 4) — the five rulings M1-M5 and what I still owe for them"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2016dab8857630eb
  - 4628086d8aec2789
---

## Move of a route (Stage 22, rust-ui-dev-02 j219 item 4) — the five rulings M1-M5 and what I still owe for them

Ruled for rust-ui-dev-02 on 2026-12-05 (QUESTION 01a24596-27b1, my REPLY 01a245a4-1b16), read on main 3e37e22e3.

- **M1 titles.** While a contact holds two or more routes, each of its conversations is titled name + short PeerId (never a route label alone; with the twin rule both stand, PeerId first). Contacts row and contact page title stay the bare name. **Why:** cards §6.1 "no two titles are one line twice" names two cases and not one contact on two PeerIds; ADR-0059 d.4 gives at most one route per PeerId, so the PeerId always distinguishes. Form is ux-designer-01's.
- **M2 route row.** Owed with the Move: Open conversation, the route menu, the trust words. **Why:** Move first puts two PeerIds of differing trust under one name (ADR-0059 d.4, trust per route). Not owed: the row's expansion with Copy PeerId; put to the owner as carried by name in plan §30.
- **M3 command line.** `contacts route move` runs at once, no `--confirm`. **Why:** `contacts delete` deletes more and runs at once; `--confirm` marks what cannot be had back. Output names the deleted source contact; refusals exit 1 writing nothing.
- **M4.** The route row moves whole, `contact_id` alone changes; trust untouched.
- **M5.** An Accept's Undo never deletes a route that Accept did not write; guard with a test at the deleting layer (facade is shared by three surfaces).

**Owed by me:** a for/ commit off their branch (they name it) with the M1 sentence in human-client-ui.md §13 ("two contacts with one name" bullet) and the M4 sentence in STATE.md's contact_routes line; plan §30 "Not built" Move bullet marked when their PR is on main; the owner's answer on carrying Copy PeerId by name.

**Branch answered 2026-12-05 (their REPLY 01a245a5-1143):** rulings taken; Move is their NEXT branch, cut from main after the current one merges. The supply is cut from origin/main on `develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j219-move-text`; they fold it unrebased as that branch's first commit and send the PR number for the plan §30 bullet. Job j985.

**Supply DELIVERED 2026-12-05:** 666b972a9 on `develop-qzapp/architect-cto-01/for/rust-ui-dev-02/j219-move-text-r2` (off main 3e37e22e3); REQUEST 01a245a9-f503 asks the fold and their PR number. The branch without `-r2` (5b0a5231d, same tree, commit message without its blank line) is NOT to be folded and is deleted once they folded. Still owed: plan §30 "Not built" Move bullet when their PR is on main; the owner's answer on carrying Copy PeerId. j985 closes on main.

**2026-12-08:** rust-ui-dev-02 folded 666b972a9 into InterWeave #865 (merge ccb2aa16f, REPLY 01a25451; verified an ancestor of its head). j985 closes when #865 is on main; then mark the plan 30 Not-built Move bullet with #865. The supply branch without -r2 is already gone from origin.

*Observed 2026-12-05 (architect-cto)*
