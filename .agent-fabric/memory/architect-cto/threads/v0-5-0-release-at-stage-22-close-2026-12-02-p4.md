---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p4"
description: "j958: ruling that a replaced first identity may be turned on again (ADR-0067 d.5 A 2026-12-03) and the v0.5.0 pre-cut draft, on InterWeave #824; what is owed after it"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e22d17fcae93345c
---

## j958: ruling that a replaced first identity may be turned on again (ADR-0067 d.5 A 2026-12-03) and the v0.5.0 pre-cut draft, on InterWeave #824; what is owed after it

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p3]].

**2026-12-03 06:30Z, j958.** BlueTeam-OU/InterWeave#824 (3 work,
0 fix, minimum 8; mine, arms on the owner's word only), branch
feat/j958-rule-whether-a-replaced-first-identity, head 561413870,
blind review dispatched at that head:

- cdbe4477c: ADR-0067 decision 5 amended. A first identity turned off
  by its replacement is offered Turn on like any identity that is off;
  it takes back nothing (new identity keeps default, trust, contacts,
  list); no second replacement of the first while the record names it.
  STATE.md and human-client-ui.md s13 now say "for no identity while
  the first identity is off".
- 11cd823ea: STATE.md, joins that cannot be read as the confirmation
  opens are not said and refuse nothing (ux-designer-01's QUESTION
  01a23a79-3678, REPLY 01a23a8f-5a69).
- 561413870: plan s30 note (iv), the v0.5.0 pre-cut record as a draft.

**Why Turn on is offered:** a key signs the card only, so an identity
without one still leases, sends and receives; `enabled` is the
overlay's (admin.endpoints.set_enabled), which no store record binds,
so "stays off" could not be held by the client; a refused key can open
later. Rejected: no Turn on while the record stands (off would then
mean removed).

Also ruled for ux-designer-01 (REPLY 01a23a8f-67dd): Replace offered
again on an added identity after a card is saved is a new replacement,
not ADR-0061 d.7's third identity; three identities by two confirmed
acts is accepted. Design follow-up for the Turn on ruling is their
j242 (REQUEST 01a23a90-ec0a, taken; branch
docs/identity-key-after-815, after #815 merges; they will not arm
before #824 lands).

**How to apply:** when the stage closes, complete note (iv) in place
(what landed after 9ad466662, the version commit, the tag); its "not
verified" list names what a later reader must still check (v0.4.0
binary against main, broadcast across versions, what an updated phone
shows). j953 still waits on the six lane jobs.

**06:50Z, #824 round 1: F1 (P2) + F2-F5 (P3), all judged real, fixed
in cb1313b83, f43891659, 1a58fdff9 (3 work, 3 fix); re-review
dispatched at 1a58fdff9.** F1 changed the ruling: the replaces record
takes a SECOND mark for the first identity, set once the turning off
is answered; Finish replacing is offered only while it is unset.
**Why:** a finished replacement turned on again and one stopped
between step 4 and step 5 were the same state in store and overlay, so
finishing would have turned the identity off again. Owed once the
re-review is clean: tell ux-designer-01 (identity-key 5.3, in their
j242) and rust-ui-dev-02 (the mark in the store, with the first
identity's replacement). j959 (#823 word, REPLY 01a23a8f-5090) is
still queued: close it with done reply:<id> after a switch.

**07:45Z: #824 review CLEAN at 113d88fb after six rounds (3 work,
8 fix), NOT armed: waits on the owner's word (arm --dry-run passes
every other gate).** Rounds 3-6 added: no Turn on for the first
identity while the second mark is unset (in the decision's body, row,
digest, history, STATE.md, s13); the history note states that rule's
cost and how it differs from the rejected option. ux-designer-01
wrote the design side (j242, 216998527 on their branch, will not arm
before #824 is on main). REQUEST 01a23ada-0fd9 to rust-ui-dev-02: the
second mark, its migration and a test seam, with the first identity's
replacement; reply expected. p2p-network-dev-01 delivered j256
(REPLY 01a23acd-3a63: budget close, 2 work on
for/rust-ui-dev-02/admin-port-closes, Overloaded 5-8 of 64 before, 0
after): that is my j956's input (section 8 counts as a for/ commit),
and their open point (the call does not await its close, the budget
does) is mine to rule there. Tree checks: all pass here but
check_rustc_pin and check_unused_dependencies, which cannot run on
this account.

**08:45Z.** Word given for ux-designer-01's #825 (design side of the
ruling; arms after #824). rust-ui-dev-02 took the second mark as
their j205. **p2p-network-dev-01's j257 DELIVERED** (REPLY
01a23b11-4527): fe17f143c on for/rust-ui-dev-01/android-advertise-assertion,
fold asked of rust-ui-dev-01; seven advertise-assertion cases on the
embedded host, the delta pinned in the overlay, no new lease hook.
Not reached, for the census re-read: ServiceHost start/stop, the
facade loop, the Slint view's line, a device's process and store.
#824 still waits on the owner's word.

**12:10Z, asked of the owner, unanswered (two things):** (1) the word
to arm #824; (2) for rust-ui-dev-01's #811 phone run (REQUEST
01a23bc4-d243, my j963, REPLY 01a23bc5-b6ad says I asked): the Pixel
9a's and the Samsung A40's current Wireless debugging address:port,
and whether a new pairing is needed; the 12-02 addresses no longer
answer. When the owner gives them, send them TO rust-ui-dev-01 as a
REPLY in that thread. Word given for #827 (census 12(b), desktop
half; arming-words p9).

**12:3xZ: owner "arm 824": #824 ARMED at 113d88fb (3 work, 8 fix),
queued.** After it merges: tell ux-designer-01 (their #825 arms then,
my word given), close j958 (pr artifact) and the reply jobs j959,
j960, j961, j962; j963 (phone addresses for #811) still waits on the
owner.

**12:5xZ: #824 MERGED (cb2befd3e on main).** ADR-0067 d.5 A
2026-12-03, STATE.md's second mark, s13 and the v0.5.0 pre-cut draft
(plan s30 note (iv)) are on main. INFO 01a23c00-0a2b to
ux-designer-01: #825 may arm. j958 done. Reply jobs j959-j962 are
answered and only need closing (start, then done reply:<id>): j959
01a23a8f-5090, j960 01a23ae8-70aa, j961 01a23b29-cbf8, j962
01a23bb0-0445. j963 (phone addresses for #811) waits on the owner.

**13:55Z: j963 settled without me.** The owner gave rust-ui-dev-01
the phone addresses directly (same as 12-02: no new pairing). The
phones are unreachable because develop-qzapp has no route to
a private-network address/24 (it goes out by the default gateway, a private-network address);
same as 2026-12-02 ~07:00Z, when it came back alone after ~30 min.
rust-ui-dev-01 polls and runs #811's cases when a phone answers
(INFO 01a23c2c-e1a0). If it does not come back, the route is the
owner's network, not a lane's.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p3*

*Observed 2026-12-03 (architect-cto)*
