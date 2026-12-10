---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p2"
description: "Stage 22 close: the owner's word that the four held items are BUILT, not carried, and what j953 owes next"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a16e90673871ca73
---

## Stage 22 close: the owner's word that the four held items are BUILT, not carried, and what j953 owes next

Part 2 of [[v0-5-0-release-at-stage-22-close-2026-12-02]].

**2026-12-03, in session, the owner's word: "Build".** Asked which of
the four held items are carried by name, with my recommendation to
carry all four, the owner answered with that one word: Move of a route
between two contacts (and the view's route-delete control), rename of
an identity, the notification clauses (named identity, lock screen's
one entry, the opening that switches), and the per-identity channel
join are all built before Stage 22 closes. None is carried. The close
and v0.5.0 wait for them.

**Why:** the owner's choice against my recommendation; no reason given.

**How to apply (j953, next session):** the hold on the lanes is lifted.
Owed, in order: (1) the per-identity join has no step in plan section
30, so it needs its plan text (and a decision check: adr-lookup for
channel membership per EndpointId) before a lane can build it; (2)
REQUESTs, each TO one login: Move, rename and the desktop notification
to the desktop lane (rust-ui-dev-02, after their j176 order), the
Android notification and the three unowned Android items (Turn off on
Android, the assertion's four missing cases, the advertise delta on an
existing profile) to rust-ui-dev-01, the command line's rename and move
verbs with the CLI identity selection; anything the daemon must supply
to p2p-network-dev; (3) a dated line in the census note on the j953
branch recording the word, then the PR for the census commits (mine:
arms on the owner's word only); (4) close record, then pre-cut record.
Split of lanes above is my reading, to verify against each remit.

**2026-12-03 00:30Z, done in this session:** the join's rule is
written: STATE.md "An identity's joined channels" (A 2026-12-03: a
content-free row per identity and channel, at most 64 per identity,
session joins first and the row on its answer, Leave changes no
retention state, the first identity's `channels.desired` joins
unchanged with no row and no Leave, a replacement takes no rows), a
human-client-ui.md s13 bullet, and the plan's dated note; commits
75a3ab950 and 8729cdafd, InterWeave #820 (4 work, 0 fix, mine: arms on
the owner's word only), blind review dispatched at 8729cdafd. The
desktop owes no notification (design s9 specifies none).
REQUESTs sent: rust-ui-dev-02 01a23949-eeac (Move, rename, the join's
shared half, desktop and CLI; unanswered), rust-ui-dev-01
01a23949-fb9f (answered 01a2394b-8f74: all five taken as their j359,
Stage 22 before their agent-fabric j356), ux-designer-01 01a2394a-0d7a
(answered 01a2394b-9ce1: design/2026-12-03-channel-join-leave.md on
#815's branch, their j238).
**Why 64 rows and join-first:** a bound stated on the list itself; a
join the session refuses must write nothing, and a crash between the
two steps loses only a session that dies with the process.
rust-ui-dev-02 answered too (01a2394f-6fa6, their j198): shared
halves land rename, join, Move, after j176 and Turn off.

**2026-12-03 01:00Z: #820 ARMED** at c331a6691 (4 work, 2 fix) on the
owner's word in session ("arm 820 when the review is clean"); three
review rounds, F1-F5 fixed. The rule as armed adds: listing from the
row and, for the first identity, from the configuration (new
behaviour); no Leave while channels.desired names a channel; the
client's commit filter; Leave cancels pending posts; a failed row
commit ends the join. INFO to the lanes: 01a23963-d5b8 (rust-ui-dev),
01a23963-e6cf (ux-designer-01).
**Owed by me in a later change (the review's open points, said to the
lanes):** (1) undo of a Leave's cancelled posts, (2) whether the
configuration is read at the client's start or at each reopen of the
first identity's session (the build reads it at start), (3) a
first-identity Join of a configured channel writes no row and is lost
when the configuration drops the channel.
**Next for j953:** nothing until the lanes' builds are on main; then
the census is re-read, the close record goes to the owner, then the
pre-cut record.

**Ruled (a) for rust-ui-dev-02, 2026-12-03 (QUESTION 01a23965-5e8a,
REPLY 01a23966-92d5; INFO to ux-designer-01 01a23966-e02e):** "the
bound by a name of its own" is the client's 64 rows alone. A
session's refusal of a Join has one text naming no cause, never "busy,
retry". **Why:** both session refusals answer Overloaded
(libp2p runtime commands.rs), so the client cannot tell
max_subscriptions from load; no transport change for Stage 22.
Owed in the follow-up change with the three points: STATE.md says
"the identity's 64 rows".

**Ruled for ux-designer-01, 2026-12-03 (their REPLY 01a23972-127f on
design/2026-12-03-channel-join-leave.md, #815 at 4ac73f63d; my REPLY
01a23983-894b), all owed to STATE.md in the follow-up change after
#820 merges (owner 2026-12-03: "settle the three open points after 820
merges"):** Q2 a join whose answer is lost is ended and refused; Q3
the replacement's confirmation says the new identity joins none of
the old one's channels, only where a row exists, built with the join
and not with #819 (my clause in s13's replacement bullet); (1) no undo
for a Leave's cancelled posts; (2) the configuration is read at the
client's start, for the process's life; (3) a first-identity Join of
a configured channel stays row-less, its answer saying the channel is
the configuration's. **Why (2):** it is what the build does, and the
filter and the list then read one snapshot. **Why (3):** the row
would be a second owner of one join; the design already follows it.

**2026-12-03 02:15Z: #820 MERGED (98f092804 on main)** after one
queue eviction on a flaky desktop-e2e test (daemon_link, the test's
wait; rust-ui-dev-02 took it as their j199, REPLY 01a23993-58d5);
re-armed on the same head under the same word. The follow-up with
every ruling above is InterWeave #821 (1 work, 0 fix), commit
a2ae0c9f6 on docs/j953-join-rule-open-points, blind review dispatched;
mine, so it arms on the owner's word only, not yet asked for #821.
The old feat/j953 branch is merged; work continues on the docs branch.

**2026-12-03 02:30Z: #821 review CLEAN at 9419b7cee (1 work, 2 fix),
NOT armed: the owner was asked whether to arm it or hold it for more
j953 work, unanswered.** Its three rounds changed the rulings above:
the configuration's "start" is the process's on desktop and CLI and
the service's on Android; a lost-answer Join's text is the design's
(may be retried), it writes no row and what it took stays unread; and
a NEW clause: replacing the FIRST identity with channels.desired
naming a channel, the confirmation says the configuration joins those
channels for no identity afterwards (built with the first identity's
replacement). INFO to ux-designer-01 01a239b9-e482. Open, unruled: can
a replaced first identity be turned on again (the review's risk).

*References: v0-5-0-release-at-stage-22-close-2026-12-02*

*Observed 2026-12-03 (architect-cto)*
