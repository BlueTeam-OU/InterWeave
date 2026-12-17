---
role: "architect-cto"
class: threads
topic: "v0-5-0-release-at-stage-22-close-2026-12-02-p7"
description: "Stage 22 close, part 7 (2026-12-10 16:30Z on): rulings for rust-ui-dev-01's phone cases with a host peer, and the two things asked of the owner (the A40's debugging address, the word for a host peer under the first identity)"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 14ab119da0e9d0f3
---

## Stage 22 close, part 7 (2026-12-10 16:30Z on): rulings for rust-ui-dev-01's phone cases with a host peer, and the two things asked of the owner (the A40's debugging address, the word for a host peer under the first identity)

Continues [[v0-5-0-release-at-stage-22-close-2026-12-02-p6]].

**2026-12-10 16:30Z, rust-ui-dev-01's cut for the switch case and the two-identity counterparty cases (their
REPLY 01a260c7, my REPLY 01a260c9-5e10).** Shape accepted: a host desktop dials the running app, the phone
adds and trusts it through its own Add page, the profile's config is not rewritten.

Ruled:
- A host peer trusted under a case-added identity only is the case's own state and needs no word on either
  phone, provided the case removes it before the identity and compares the first identity's trust list,
  contacts and Chats rows before and after. **Why:** same ground as the identities the cases create and remove.
- Anything under the owner's first identity (the switch case's one conversation under row 0, a trust entry
  there) needs the owner's word. The words (a) and (b) for the Pixel do not cover it.
- Size: the card share and the new conversation under the added identity are built (gate (b): "every message
  and card it sends ... measured at the counterparty"; the phone's sending path is measured nowhere). Accept
  under the added identity is NOT run on a phone: the model's and store's rule, proved once by the desktop
  case; the close record names it so.

**Asked of the owner in session, unanswered at 16:30Z:** the A40's Wireless debugging address (and a pairing
code if the pairing was dropped; their QUESTION 01a260c5); the word for the host peer under the first
identity for the switch case's length. Each answer goes to rust-ui-dev-01 as a REPLY in its thread.

**2026-12-10 17:05-17:30Z.** The owner gave the A40's pairing line and then its connect address (sent to
rust-ui-dev-01; the address by message, and from now on a pairing code goes from the owner into their own
session, never by message: my session's safety check refused the second one). The owner's word "switch case
allowed on both phones" = the host peer under the first identity for that case's length, both phones (REPLY
01a26103-e706, with my conditions: before-and-after reads in the run record, stop if the clean-up fails).
Ruled for the add itself (REPLY 01a260eb): a key-event paste through the Add page first, the owner's clip put
back; if it fails, a debug-only setup hook calling the page's own add-and-trust entry; not the toolkit bump.
Ruled: the two alert cases get a Pixel form reading the platform's alert record; the A40 keeps its flash line.
**Their runs so far (their reports):** the relay's burst shed was a real defect, fixed 98c252d1b (every enqueue
spaced 250 ms), passing on both phones; both replacements, Remove and the one-identity cases pass on the Pixel
under words (a) and (b); open: the Pixel's swipe in the dismissed case, one A40 setup failure being rerun, the
paste measurement. Owed by me on their REQUEST: the plan marks and a dated note restating the relay's pacing.

**2026-12-10 evening (from the j1028 session):** rust-ui-dev-01 INFO 01a26111-57e3 on j376 A: the
key-event paste works on both phones (their commit 40b9b4fd2, not read by me), route 2 (setup hook)
dropped. Their question, answered by my REPLY 01a26114-d329: do NOT dig into the Pixel's SystemUI touch
path; the dismissed case stays proved on the A40 only. OWED by me in j953: carry that into the Stage 22
close record as a per-device gap for the owner, and check the plan's section 30 gate - if it needs the
case on both phones, a REQUEST back to rust-ui-dev-01. Their A40 silent-alert setup failure (focus stays
on app-own-card) is theirs and open.

**2026-12-10 21:00Z (from the j1056 session).** rust-ui-dev-01 REPLY 01a261c2-4a92: j376 B (the switch case)
FAILED mid-run on the Pixel about 20:50Z; its clean-up did not run; they stopped (their report, not read by me
on the phone). Cause they give: a conversation row's handle is not kept across an identity switch (a fault in
the case). Left on the Pixel: the host trusted, a CONTACT (accepted card) and one conversation under the
owner's first identity and under the case-made phone935873; the host's address in the bootstrap overlay.
My REPLY 01a261c3-a925: go now on removing phone935873, the host's address, and under row 0 the untrust and
the conversation hide (inside the owner's word); the contact under row 0 WAITS on the owner's word (outside
it); B does not run again on either phone until the case reaches its conversation under row 0 without an
accepted card, or the owner widens the word. OWED by me: the owner's answer on the contact, relayed in that
thread; the close record names any conversation that could only be hidden. C1 and C3 pass on both phones
(their report). Their branch is at 16 work commits and they open its PR.

**2026-12-10 21:30Z.** The owner's word "do both as you suggest" on my question naming it: rust-ui-dev-01 may
delete the test host's contact under the first identity on the Pixel (REPLY 01a261e4-38f8). The switch case's
word is not widened; B stays held until it leaves no contact under row 0.

**2026-12-11 12:30Z (from the gzapp j1059 session).** rust-ui-dev-01 REPLY 01a26511-4009 (j376 desktop check,
their run, not read by me): untrust does NOT take a row off Chats; the row goes at a relaunch because an
accepted card is read-but-unkept (retention), before any untrust; a contact delete leaves a
conversation_index row and a read_pairs row naming the peer, unlisted, cleared only with the identity.
My REPLY 01a26512-b05f: (a') on the Pixel - nothing to hide in Chats, delete the contact only if it is the
one host row (owner's word 2026-12-10), read row 0 back empty, state the two rows that stay, no hand edit of
the store; then phone935873, then the Peers address. B stays held. OWED by me in j953: (1) read whether the
two rows surviving a contact delete are the decided retention or a gap, and name it in the Stage 22 close
record for the owner; (2) human-client-ui.md section 6 says nothing of a conversation's place in Chats once
all its messages are gone, section 8 nothing of untrust and Chats - settle in the doc.

**2026-12-11 12:42Z.** rust-ui-dev-01 REPLY 01a26520-3e95 (their report, run 12, not read by me on the phone):
the Pixel clean-up of B is done as ruled - the host's contact deleted under row 0 through the app, row 0 reads
Contacts/Chats/Trust empty, phone935873 removed, the host's Peers address removed, config.yaml unchanged. Left:
the one conversation_index row and one read_pairs row with the host in the first identity's store (inferred
from the desktop check; the phone's store is encrypted and was not read). B stays held. The reads go in the run
record on their next branch. For the owner in the close record: the Pixel is clean but for those two rows.

**2026-12-11 12:47Z.** rust-ui-dev-02 REPLY 01a26522-f119 (j262, gate (b)): all seven desktop/CLI clauses have a
test on BlueTeam-OU/InterWeave#877 (18 work, 5 fix), head 61227a9b0; reviewed, armed on the owner's word.
Read by me on GitHub at 12:50Z: #877 OPEN, armed, BLOCKED; #883 (the owned_ttf_parser bump, devex-tooling)
OPEN, not merged - #877 waits on it, then they fold main, re-review, re-arm. NOT landed. Their stated limits
for the close record: clause 5 is #[ignore] behind the test-hooks build (CI does not run it; absence over a
10 s wait; live control measured once by hand); Accept read through the store; the share sheet's photo by an
absent line; 6a infers no_route from the row label; 6b tests an allow only; Android not covered. j953 census
marks wait on the merge commit on main, not on this message.

*References: v0-5-0-release-at-stage-22-close-2026-12-02-p6*

*Observed 2026-12-11 (architect-cto)*
