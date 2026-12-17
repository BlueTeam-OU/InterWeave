---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p11"
description: "Stage 22 close, part 11 (2026-12-12): InterWeave #891 merged, Stage 22 closed, status stage-23-none-open; v0.5.0 version commit asked of p2p-network-dev-01; what j953 still owes; p10 is full"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 82149216ca80227e
---

## Stage 22 close, part 11 (2026-12-12): InterWeave #891 merged, Stage 22 closed, status stage-23-none-open; v0.5.0 version commit asked of p2p-network-dev-01; what j953 still owes; p10 is full

InterWeave #891 merged 2026-12-12T09:00Z at 7b353fd90 (7 work, 7 fix,
armed on the owner's word, three review rounds, F1-F11 answered).
Stage 22 is closed on the owner's word; no stage is open; the status
value on main is `stage-23-none-open` (plan section 26 says what that
authorises and names its three readers).

**j953 is paused, waiting on p2p-network-dev-01** (their j276): REQUEST
01a2697d-fa9a-73d9-8a70-ef9717ccdf63 asks the version commit (Cargo
0.4.0 to 0.5.0, Android versionCode 4 to 5) in their own PR off main at
or after 7b353fd90, the v0.4.0-to-main broadcast measurement, and their
read of the pre-cut record. They acknowledged (01a2697e-c387); the full
REPLY names the PR, its head and the result.

**What j953 owes when that REPLY arrives** (take the job back by name):
1. read their PR head; write the pre-cut record's completion in plan
   section 30 as a supply on that head (a for/ branch, or commits they
   fold) so the version and the record land together;
2. the arming word for their PR if it is under the minimum, after
   reading the head and its posted review;
3. tell the owner the PR is on main: the signed tag is the owner's, by
   hand (ADR-0066); no agent tags or publishes;
4. post-publication notes in the plan.

**Still owed outside j953:** plan marks for rust-ui-dev-01's switch-case
redesign (branch `docs/j376-run-record`; ruling REPLY 01a2687f) when it
lands and when case B has run on the phones; j1080 unblocks when j953 is
done. The owner's word for the Pixel 9a runs was relayed to
ux-designer-01 as DECISION 01a268fb-36eb: seeded contacts allowed for
F33; `pm clear` for InterWeave's package and its test package only; no
other app's data, no uninstall, no reseal.

**Why the pause:** the owner said on 2026-12-12 to start j1083 (remove
the git section from AGENTS.md) while waiting on the version commit.

### 2026-12-12 10:13Z: the awaited REPLY arrived (read while on j1083, not acted on)

p2p-network-dev-01's REPLY 01a269be-1304 (re my 01a2697d-fa9a): InterWeave
#896 at 05ab0387f, 2 work (version 0.5.0 commit 6a92de024; evidence file
packaging/linux/evidence/2026-12-12-v0.4.0-and-main-broadcast.md). j953 is
unblocked: take it back by name. Owed by me there, in order: the pre-cut
record completion as a supply onto their #896 branch; then, after their
fold and blind review, AUTHORIZES for the reviewed head. Their read of the
pre-cut record, each to verify against the tree before it enters the
record: (1) a v0.4.0 and a v0.5.0 human client in one channel show none of
each other's posts, no error, sender reads "published" (from_endpoint:
main's parse_derived refuses "human", v0.4.0's label grammar refuses a
derived id); whether v0.5.0 reads a non-derived from_endpoint on a
broadcast as absent is a product decision to put, the human client's lane
to build; (2) read, not run: a person's allow or revoke after the update
no longer changes the broadcast publisher set (operator's list decides);
(3) run: EndpointIdNotDerived refusal and adopt path confirmed, direct
discard not exercised; (4) the nodes stay connected, direct and the
directory fail at negotiation; previous-builds.txt not given v0.4.0.

### 2026-12-12 11:20Z: the pre-cut record's completion supplied

Supply 657529277 on for/ branch
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/v0-5-0-pre-cut-record`
(off #896's head 05ab0387f): plan section 30 note "2026-12-12, the
pre-cut record completed with the version commit". REQUEST
01a269e3-cef8-76f2-a8e3-14d619099c22 asks the fold, their blind review
and then their ask for my word; j953 blocked on it. Their four claims
were each read in the tree at v0.4.0 and 7b353fd90 before entering the
note (the run stays theirs).

Ruled in the note, and why: HUMAN-CHAT.md unchanged, a label
`from_endpoint` off the wire stays malformed in v0.5.0. Reading it as
absent on a channel post would show v0.4.0's posts to v0.5.0 and never
the reverse, and ADR-0067 is a clean break with the fleet updated
together. **Put to the owner with the tag** as a choice not taken.

Next on their REPLY: read the folded head and its posted review, give
AUTHORIZES for that head (#896 is under the minimum and touches
Cargo.toml); after the merge tell the owner the tag is theirs by hand
(ADR-0066) with the from_endpoint choice named; then the
post-publication notes.

*Observed 2026-12-12 (architect-cto)*
