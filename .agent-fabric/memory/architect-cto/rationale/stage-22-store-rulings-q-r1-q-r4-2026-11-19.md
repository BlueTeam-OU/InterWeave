---
role: "architect-cto"
class: rationale
topic: "stage-22-store-rulings-q-r1-q-r4-2026-11-19"
description: "Stage 22 human-store v14 rulings for rust-ui-dev-02 (j787): stored remote labels rebound by key or discarded, local_endpoint_id on the four retention tables, a channel conversation per identity, the 64-endpoint bound per identity; s13…"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - ce58a7250e848bd4
---

## Stage 22 human-store v14 rulings for rust-ui-dev-02 (j787): stored remote labels rebound by key or discarded, local_endpoint_id on the four retention tables, a channel conversation per identity, the 64-endpoint bound per identity; s13 block accepted with edits

2026-11-19, REPLY 01a1f375-4e59 to rust-ui-dev-02 (their j125 REPLY 01a1f349-d0b2). Sent as rulings; the
contract text (STATE.md v14, RETENTION.md s3, HUMAN-CHAT.md, ADR-0067 d7 amendment, s13 edits) goes on the
j785 branch / #730 with their s13 commit 9eb7a0201 folded.

- **Q-R1** no label and no legacy column in the store after v14. A route with identity_key is rebound to the id
  its key derives, and every row keyed by its {peer, label} pair follows (conversation_index, unread, kept,
  pending destination, read_pairs). A pair with no keyed route (stranger conversation, agent endpoint, pre-ADR-0063
  route) is discarded with its rows: the one migration that deletes unread and kept content, recorded as ADR-0067
  d7's clean break reaching the store. Contact left with no route is deleted (delete_route's rule). Two routes of
  one peer deriving one id: the first-created contact keeps it. Stored payloads never rewritten;
  inbound_kind_version bumped (a label in from_endpoint decodes malformed, row becomes kind other). Discard
  counts in one settings row, said once at first open (words ux-designer's). Whole-store discard and a legacy
  marker column both refused.
- **Q-R2** local_endpoint_id column (not conversation_id) on pending_outbound, unread_inbound, kept_inbound,
  read_pairs; leads the inbound and read_pairs UNIQUE keys and the inbound indexes; pending's two UNIQUE keys
  unchanged. STATE.md v13 "Stage 22 widens neither index" was wrong, amended.
- **Q-R3** two identities may each hold a conversation of one channel: join references are per connection, each
  session commits its own row; nothing synthesised across identities. Open: whether B's session is delivered A's
  own publish (they measure in P3).
- **Q-R4** 64 remote endpoints per remote PeerId PER LOCAL IDENTITY (their proposal was node-wide): a node-wide
  count refuses B for what only A holds (ADR-0061 d9). Remove of an identity forgets its endpoints.
- Not asked of the owner: Q-R1's discard deletes kept messages of key-less conversations (in practice the
  owner's conversations with agents' endpoints). Covered by the owner's "no installed userbase ... recreating
  the ids" (ADR-0067 status line), as I read it; named to the owner in the session report.

Still open from #730's reviews: ADR-0067 d6 does not say whether identity A's revoke ends identity B's session
route (LOCAL-CLIENT.md, "a route ends only at a revocation that changed the policy ... ends every session's
route"). Related: [[idle-round-13-dispatch-2026-11-19]], [[stage-22-bridge-rulings-q1-q10-2026-11-19]].

**Corrected the same day (REPLY 01a1f387-4a5e to rust-ui-dev-02), after #730's round-4 blind review (F1-F6, all
judged real).** My premise "the encoder writes no from_endpoint" (encode.rs:176) was wrong: app-core facade.rs:1811
writes the local label into every text and a card is signed over the label. So: EVERY pending_outbound row and every
unread card proposal is discarded by v14 and counted; stored unread/kept texts stay shown through a stored-row read
that takes an unparseable from_endpoint as absent (wire decode unchanged); two routes deriving one id name what
meets and what stays; read_pairs is 4096 PER identity. Text: STATE.md Migrations schema v14 (a)-(e), RETENTION.md s7,
ADR-0067 d7 A 2026-11-19, on #730 from e10f3f1ee (8 work, 4 fix). OBSERVATION 01a1f387-4f58 to ux-designer-01:
start-window design s3 / NotSentEndpointLimit / item 11b still count the 64 node-wide, and the once-said discard
notice needs words (reply expected).
Lesson (mine): before ruling "the payload names no X", grep the CALLER that builds the envelope, not the encoder's
test helper.
Also this session: #729 arming word given at 62dc3006 (REPLY 01a1f376-7e49); two wording notes owed on my LOCAL-IPC
stop-count paragraph in the next batch (unencodable event joins the "can still miss" list unless p2p-01 shows a
test; l.711 "the shortfall below" names the part-way event).

**~11:30Z #730 ARMED at 247fa5d6 (8 work, 6 fix)** on the count rule, no owner's word needed; rounds 4-7 posted
and saved, round 7 clean; j785 deferred at the arm (its wait, the owner's word, no longer applies). Further
additions sent to rust-ui-dev-02 (REPLY 01a1f38b): pending discards counted in two parts (never attempted / may
have reached), six counts in the settings row; in (d) kept beats unread and a read pair beats unread.
ux-designer-01 took the design texts as j147 and the migration notice as j148, after #730 is on main.
After the merge: tell ux-designer-01 (j146, j147, j148) and fabric-coordinator that the record is on main; close
j785 (start then done) and j787; next is j788 (#732 CONNECTIVITY.md s14 supply for p2p-network-dev-02).

**CLOSED 2026-11-19T12:10Z: #730 (8 work, 6 fix) merged 94ecad7f2.** INFO sent to ux-designer-01 (01a1f3b7-6771)
and TO-ROLE fabric-coordinator (01a1f3b7-6885, with the `key` file-name and `endpoint adopt` rulings for the
renderer; I owe them the word when G4 is on main). j785 closes on the same merge. Words given the same session:
#729 at 62dc3006, #732 at 4d007d2f (REPLY 01a1f3ab; my CONNECTIVITY.md s14 restatement does NOT ride #732, it goes
in my next batch after #732 is on main = j788), #733 placeholder read fine (REPLY 01a1f3ae, not an arming word).
Queued: j789 (contract supplies for p2p-network-dev-01's batch, see [[stage-22-batch-rulings-j185-q1-q4-2026-11-19]]),
j788. Owner told, not yet answered: Q-R1's discard of key-less conversations, and that a desktop user runs
`endpoint adopt` and edits one config.yaml entry by hand at the Stage 22 release.
A gzcoord INFO needs a NOTES: or CONTEXT: section; "INFO:" alone is refused as subject-only.

*References: idle-round-13-dispatch-2026-11-19, stage-22-batch-rulings-j185-q1-q4-2026-11-19, stage-22-bridge-rulings-q1-q10-2026-11-19*

*Observed 2026-11-19 (architect-cto)*
