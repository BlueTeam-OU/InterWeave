---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p6"
description: "j953 Stage 22 close: the census re-read of 2026-12-10 at main 588a7ed18, the two lane REQUESTs, and what the owner is asked to carry; p5 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 28aaadf3c89ef20e
---

## j953 Stage 22 close: the census re-read of 2026-12-10 at main 588a7ed18, the two lane REQUESTs, and what the owner is asked to carry; p5 is full

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p5]].

**2026-12-10 ~17:00Z.** Every lane PR of Stage 22 is merged (last:
BlueTeam-OU/InterWeave#874). Census read again at main 588a7ed18 by
three read-only readers (plan inventory, desktop/CLI/daemon, Android);
read, not run. Plan section 30 note "2026-12-10 (ii)" with four
overtaken marks: commit 6fdc5f0d2 on
feat/j953-stage-22-close-census-and-v0-2, pushed, no PR yet (1 work;
mine, arms on the owner's word only).

**What the note finds open.** Not built: step 2's "card may have left
this device" record (no column; share-again reads card_shared_at and
pending rows), unassigned. Gate (b) clauses with no test found, desktop
and CLI: share/Accept/new conversation at the counterparty with two
identities; the proposal consulting no other identity's contacts and
B's Accept leaving A's unchanged; the other's card not shown; the
64-endpoint add bound through a client against a daemon; Remove's
pending attempted no further at a counterparty; no_route in B's window
and the trust act typed in the window; `identities remove` says nothing
of what counterparties keep; `identities rename` never run as binary.
Android on a phone: the switch case on neither phone; lock screen's
draw on none; Pixel 9a has no record of Remove, Turn off, either
replacement, channel cases, notifications; stopped replacement,
acceptance 44 and Save-then-Replace on no phone; no two-identity
counterparty case on Android at all.

**Ruled in the note:** the command line has no Replace verb by design
(identity-key design s7), so gate (b)'s "every action from a shell" is
read with that exception.

**REQUESTs, replies expected:** rust-ui-dev-02 01a26072-7d93 (seven
desktop/CLI items), rust-ui-dev-01 01a26072-88c4 (six phone items;
told not to change lock-screen settings or move a key file by run-as
without the owner's word).

**Asked of the owner, unanswered:** which of the non-gate items are
carried by name (my recommendation: carry the may-have-left record,
Copy PeerId, the route mark, TalkBack, C-06, the migration notice on a
phone, the #830/#838 review carries, placeholder texts; build or prove
the gate (b) clauses above), and the word for lock-screen settings
changes on a phone.

**Why the clauses are asked of the lanes before the owner answers:**
they are gate (b)'s own words ("by name", "measured at the
counterparty"), so they are owed unless the owner carries them; the
owner's word of 2026-12-03 was "Build", not carry.

**Next:** fold the lanes' answers into the note (second commit), open
the PR, then the close record for the owner, then complete the pre-cut
record (note (iv)). Queued word jobs j1053 and j1054 are moot (both
PRs merged): close them after the next switch.

**2026-12-10 ~15:10Z, rust-ui-dev-01 answered (REPLY 01a2607a, their
j376; my REPLY 01a2607b-8536).** Their records I missed: INFO 01a24dab
(Pixel: Turn off, Make default, four channel cases) and INFO 01a25add
(rename's changed form, both phones); note corrected, second commit on
the j953 branch (2 work, pushed, no PR). Worse than my note: the
notification relay as main holds it (after fdeef3ebd) has run on no
phone. They run now: the run record, the notice cases and the Remove
case on both phones; then the switch case and new two-identity
counterparty cases with a host daemon as peer (cut sent to me first).
Ruled: no new debug hooks for the stopped replacement and acceptance
44 on a phone; both go to the owner as carried. **Four words asked of
the owner, none given:** (a) remove the four case-added identities on
the Pixel; (b) run-as move of the first identity's key file; lock and
notification settings change with the locked-screen observation; the
owner's profile replaced, or a phone set aside, for the earlier device
cases. Each word goes to rust-ui-dev-01 as a REPLY in thread 01a26072-88c4.

**2026-12-10 ~15:20Z, the owner's word and rust-ui-dev-02's answer.**
Owner in session: Pixel debugging address given (sent to rust-ui-dev-01,
REPLY 01a26083-fa12) and "do as you recommend" = my carry
recommendation stands: gate (b) clauses are built or proved; carried
by name are the may-have-left record, the two host-only replacement
cases, and every non-gate item. On my question naming each Pixel act
the owner GAVE (a) remove the four case-added identities and (b) the
run-as key move (sent as REPLY 01a26085-57cc); NOT given: lock-screen
settings change, replacing the owner's profile (release device run
after the cut). The lock screen's draw goes to the owner again in the
close record. rust-ui-dev-02 took all seven desktop/CLI items (REPLY
01a26084-930f, their j262, branch feat/j234-855-a-test-hook-for-join,
REQUEST to me at the built head for the plan marks). Third commit on
the j953 branch (3 work, pushed, no PR). **j953 now waits on their
j262 and rust-ui-dev-01's j376**; then marks, the PR, the close
record, the pre-cut record.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p5*

*Observed 2026-12-10 (architect-cto)*
