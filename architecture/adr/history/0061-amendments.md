# ADR-0061 — amendment notes

### Amendment 2026-10-21 — An identity has a signing key of its own

ADR-0063, the same day, gives every user identity an Ed25519 key pair
of its own — generated with the identity from the CSPRNG, never derived
from the node's transport seed, sealed as the store key is (ADR-0060
decision 3), never through the seed's custody seam — carried in
the identity's card and proving it. Decision 1 names it beside the
card. Nothing else moves: the key encrypts nothing and grants no trust
until the layer ADR-0064 proposes is accepted; the node's phrase
restores the node and not the identities, which is why the key is not
derived from the seed.

### Amendment 2026-10-21 — Remove deletes the identity key with the identity (ii)

With ADR-0063 A 2026-10-21: Remove of an added identity deletes
its key file and its Keystore alias beside the endpoint, the
conversations, the contacts and the card, since the key is the
identity's; a counterparty keeps the contact it accepted.

### Amendment 2026-10-28 — An identity's EndpointId is derived from its key, and trust is per identity

ADR-0067, the owner's direction of 2026-10-28: a user identity is an
endpoint whose EndpointId is derived from its own Ed25519 key pair as
the PeerId is from the node's, the same for every endpoint kind, and
trust is per identity. Decision 1 read "a configured EndpointId of the
profile together with the card" and "one trust set"; it now reads a key
pair with a derived id and an admission set the transport derives
from the operator's list and every endpoint's overlay set (its
identities', or any endpoint the operator gave one). Decision 2's "configuring an endpoint" is
generating its key. Decision 7's rename changes the card and the local
alias, never the id, and a new identity on a freed alias has a new key
and id. Decision 8's automated endpoint is a key the deployment mints.
Decision 5's trust sentence — "an identity inherits the node's
trust" — is replaced by the per-identity set; decision 6's export
carries key references and no key; decision 9 (one identity at a
time) is unchanged and the Trust screen is the identity in front's
under it. Propagation: the Status line; decisions 1, 2, 5, 6, 7, 8
and the Security implications; this note; the log row; the digest
entry.

### Amendment 2026-11-04 — The old-contact warning is Remove's, not the add's

Decision 7 read "the client saying before the add that counterparties
may still hold a contact on the old route with the old card's name and
photo". That placement was written when a label was the EndpointId and
a new identity on a freed label took the old route. Since ADR-0067 a
new identity has a new key and a new EndpointId, so nothing the add
does can be confused with a removed identity by a counterparty; what
remains true is a consequence of the removal, and the client keeps no
record of removals from which an add could say it. Decision 7 now
places the sentence in Remove's confirmation and the add carries no
such line (the Stage 22 identities design's §16 Q7 (b), ruled by
architect-cto). Propagation: `human-client-ui.md` §13's Remove and Add
bullets, the plan's §30 exit gate, this note, the log row, the digest
entry.

### Amendment 2026-11-04 — The desktop's one notification form is the redacted one

Decision 9 made the redacted form the lock screen's exception to a
notification that names its identity, written for a phone whose system
redacts on the lock screen. The desktop's freedesktop notification
interface gives the client no lock state, and a notification shown
before the screen locks persists on it, so a desktop notification that
named the identity would name it on a locked screen. Decision 9 now
says that where the platform cannot tell the client a locked screen
apart, the redacted form is the only form — a count, no name, no
content — and the identity is shown after the open (the Stage 22
identities design's §16 Q6, ruled by architect-cto; PR #553's review,
F2). Propagation: `human-client-ui.md` §10 and its preview bullet,
its §13 precedence sentence over the contact-cards design's §5.7.5,
this note, the log row, the digest entry.

### Amendment 2026-11-04 — Opening a notification that has no one identity

Decision 9 said a notification names its identity and opening it
switches to that identity; the lock screen's redacted form named none
and the switch followed the unlock. The Stage 22 identities design
(#552 §9, §16 Q7 (a)) showed the lock screen one entry for every
identity — one group per identity would tell someone holding the
locked phone how many identities have news — and found that such an
entry, the desktop's redacted form (the amendment of the same day) and
a group's summary have no one identity to switch to. Decision 9 now
says: with news in one identity, the switch to it, visibly; with news
in two or more, the switcher over the identity in front's
conversations, naming the identities with news, nothing switched until
the person picks — the alternative, switching to the identity with the
newest message, is an action whose identity is implied by state the
person cannot see, which the decision forbids. Ruled by architect-cto
as the design proposed. Propagation: `human-client-ui.md` §10 and
§13's notification and lock-screen bullets, the plan's §30 exit gate,
this note, the log row, the digest entry.

### Amendment 2026-11-20 — The add, remove and set_advertise methods are IPC 3.0, and a refusal is an answer

Decision 2 said the three administrative methods were p2p-network-dev's
to shape "under ADR-0017's minor rule", written when they were expected
to follow a released major. Stage 22 opened IPC major 3, which has no
production build before the stage's release, so ADR-0017's pre-release
rule applies and what the stage adds is 3.0 (`LOCAL-IPC.md` §Version
negotiation and phases, ruled 2026-11-19 for the trust dimension).
p2p-network-dev-02 proposed the shapes on 2026-11-20 (their j119) and
architect-cto ruled them the same day. Taken as proposed: the add takes
the key file's name and no public key, writes `advertise: false` and two
empty trust sets, needs the file present, and is safe to repeat; the
remove takes added endpoints alone, refuses the default, drops every
overlay member of the id, and leaves the key file to the client;
`set_advertise` syncs the overlay and updates the directory's answer
source before it answers. Changed from the proposal: an add's or a
remove's refusal is a named outcome in the result, as
`admin.peers.add_address`'s is, where the proposal asked for three new
error codes, so the closed error vocabulary stays as it was; the add has
no `enabled` member, so that a repeated add compares the alias and the
client kinds alone; `admin.endpoints.list`'s row gains `alias`, `source`
and `advertise`; add and remove are audited. Propagation: `LOCAL-IPC.md`
§Method catalogue and its capability list, `ENDPOINTS.md` §Configured
endpoint set, ADR-0067 decision 4, this note, the log row, the digest
entries.

This note and its two rows reached `main` after the amendment of
2026-11-24 (ii) below, which corrected decision 2's phrase on `main`
without it; the two agree, and that note's account of the phrase
still standing is of `main` as it was that day.

### Amendment 2026-11-20 — An added identity's alias is renamed by its own method, and the first identity's alias is the configuration's

Decision 7 says a rename changes "the display name on its card and its
local alias", and plan §30 step 1 puts the rename on the admin
connection, but the three administrative methods decision 2 names (add,
remove, set_advertise) give an alias no door: an added entry's alias is
in the endpoint overlay, which the daemon alone writes. Found by
architect-cto while ruling p2p-network-dev-02's shapes of those three
methods (their j119). Ruled: a fourth method of IPC 3.0,
`admin.endpoints.set_alias`, rewrites an added entry's alias with the
add's alias refusals. The first identity's alias is authored in
`config.yaml`, which no program rewrites (ADR-0067 A 2026-11-19), and an
alias delta in the overlay would leave the file's alias and the
effective one disagreeing for every reader of the file, so the method
refuses an authored entry and that identity's rename changes its card
alone. Not yet confirmed by the builders: sent to p2p-network-dev-02 and
rust-ui-dev with the ruling. Propagation: `LOCAL-IPC.md` §Method
catalogue and its capability list, `ENDPOINTS.md`'s alias paragraph,
this note, the log row, the digest entry.

### Amendment 2026-11-21 — On the phone the first identity is the entry the app writes after its key is sealed

Decision 1 named the first identity as the profile's "authored human endpoint (`human-client-ui.md` §2 step 4; `runtime.android.endpoint` on the phone)". Under ADR-0067 that endpoint is named by its key, and on the phone no key exists when the app first writes its profile document, so the document holds no identity until onboarding seals the first key (ADR-0067 A 2026-11-21 has the ruling and what it refused). The parenthesis now says what the phone's first identity is: the entry `runtime.android.endpoint` names in the app's own document, an entry of `config.yaml` as the desktop's is and never one of the overlay's `added`. Nothing of the decision changes; making the first identity an added one was the alternative refused, since decision 7's rule for it (never removed, only turned off) rests on its standing.

### Amendment 2026-11-22 — A removal that is a replacement keeps the list of routes to share the new card with

Decision 7's Remove deletes an added identity's conversations, contacts and card, and (A 2026-11-04) the client keeps no record of removals. ADR-0067 decision 5 removes an added identity whose key is lost once its replacement exists, and the replacement's design needs two records that sentence seemed to forbid: which identity the new one replaces, so that a replacement cut between its steps is finished and never repeated into a third identity, and the list of conversations to share the new card in, whose source rows the Remove deletes. Both are allowed as bounded: the replaces record exists only while both identities do and is deleted with the removed one; the list is remote routes alone, held by the new identity, and the Remove's confirmation says it is kept, since the confirmation is the list of what goes. See ADR-0067's note of the same day for the reason.

### Amendment 2026-11-23 — Remove has one order, and the administrative remove is last

Decision 7 listed what Remove takes and fixed no order. ADR-0063
decision 2 had put the key path first that day, and said a failure
after it leaves the identity listed, to be finished by Remove again.
The second review of InterWeave #751 found that false once the
administrative remove has committed (F7): the endpoint is gone, so the
identity is, and a connection lost after the commit, or a store
deletion that failed after it, left rows or a report of failure for an
identity no list showed. Ruled by architect-cto on ux-designer-01's
proposal: the key path, the platform key, the store's rows, then the
administrative remove last. Every failure before that remove commits
then leaves the endpoint configured, so the identity is listed, the
person is told what was removed, and Remove again completes; the one
state after a commit is a lost answer, which the client reads back
from `admin.endpoints.list`, as the add's is: the id absent is Remove
done, and the id present, or a list that does not answer, is a Remove
that did not finish. A remove of an id no entry holds is the daemon's
`EndpointUnknown` in the method's contract text, read as done once the
list confirms it.

One constraint comes with the order. The endpoint keeps its lease
until the remove commits, so a message could arrive after the store's
rows were deleted; were it stored and the remove then committed, the
store would hold rows of an identity no list shows. So the client
admits nothing to its store for that identity from the deletion until
Remove completes or the client next starts. That also covers ADR-0028's
overlay left ahead of the runtime: the remove is answered `Internal`,
the identity is still served until the next start and gone after it,
and nothing of it is left by then. How the client declines, and what
the sender is answered, is rust-ui-dev's to build inside the
contracts, and theirs to report if no mechanism holds it. Rejected:
the remove before the store's deletion, which leaves rows of an
identity no screen shows whenever the deletion fails. As this was
ruled, Remove was not built and `admin.endpoints.remove` was not on
`main`.

Propagation: decision 7; ADR-0063 decision 2 with its note, log row
and digest entry; this note; the log row; the digest entry. The design
notes (identities section 7 and its acceptance, contact-cards 5.2)
follow on #751.

### Amendment 2026-11-24 — An unfinished Remove needs no special case: rows follow the endpoint and the key

The third review of InterWeave #751 found the amendment of 2026-11-23
wrong in its clause for ADR-0028's overlay left ahead (F10), and
ux-designer-01 showed why in three parts, each read against the tree
before this ruling. The client could not tell that case from a write
that failed: the composition answered `Internal` for both. On the
desktop the client's start is not the daemon's, so a window that ended
"when the client next starts" ended while the daemon still served the
endpoint; rows arrived again, and at the daemon's start the endpoint
went and left rows of an identity no list showed, the state the note
above rejects. And `admin.endpoints.list` answered the runtime's view,
so while the overlay was ahead the read-back found the id present and
Remove again could not complete before the daemon started again.

Ruled by architect-cto on ux-designer-01's four-part proposal, with
one condition added to its third part:

1. The overlay left ahead is no case of its own. Every failure of the
   administrative remove, `Internal` included, is a Remove that did
   not finish.
2. The no-admission window is the running client's: it ends when
   Remove completes, when a list that answered does not hold the id,
   or with the client's process. No mark is stored, so the client
   still keeps no record that a Remove began (A 2026-11-04 for
   removals). After a restart the identity receives as any identity
   whose key is missing does, and part 3 is what leaves nothing.
3. At its start, after every reconnection to the daemon and whenever
   `admin.endpoints.list` answers, the client deletes the store rows
   of an identity whose EndpointId the list does not hold and whose
   key path holds no key file. Nothing is deleted on a list that
   failed. The condition on the key is the addition: rows are deleted
   because the identity cannot come back (an EndpointId is derived
   from its key, ADR-0067 decision 2), not because one list lacked an
   id. An endpoint taken out of the configuration by other hands, its
   key still on disk, can be configured again, and its rows are left.
   Remove takes the key path first, so every Remove this decision
   describes meets the condition.
4. While the overlay is ahead the list still holds the id, and Remove
   again ends not finished each time; the identity goes at the
   daemon's next start, by part 3 with nothing of it left.

The same review asked whether a remove the client stopped waiting for
commits before any later answer or never (F12). It does not, and
neither does the add: `LOCAL-IPC.md` (A 2026-10-23) says a lost admin
write may follow a later read, and the endpoint set's methods are not
ordered by connection. So the id present after a lost answer is a
Remove not known to have finished, and the words shown for it must
stay true if the identity goes a moment later. A remove applied late
is the remove the person confirmed; part 3 takes the identity from
the list at the next answer. What the add leans on instead is its own
refusal: an add applied after the client deleted the key file is
refused `key_missing`.

Rejected: a distinct answer for the overlay left ahead, which would
give the client a state it can do nothing with before the daemon
starts again; a stored mark that a Remove began, which part 3 makes
unnecessary; and deleting rows on the list alone, which turns an
edit of the configuration into the loss of an identity's
conversations while its key still exists. As this was ruled, Remove
was not built and `admin.endpoints.remove` was not on `main`.

The fourth review of #751 found part 4 not carried through (F10,
again). Decision 7's earlier clause still said a Remove that stops
before the remove commits "is finished by Remove again", the digest
entry said "Remove again finishes it", and ADR-0063 decision 2, which
this note had left unchanged, said Remove "stays offered and
completes". Each was true of every failure but the overlay left
ahead, where part 4 says Remove again ends not finished each time.
Each of the three now names that exception and what finishes the
Remove there, the daemon's next start. Nothing in the ruling changed.

Propagation: decision 7; this note; the log row; the digest entry.
ADR-0063 decision 2 was left unchanged as this was first written, and
gained the exception on the fourth review, with its note, log row and
digest entry. `LOCAL-IPC.md`'s remove text, not
on `main`, gains the reading of a remove while the overlay is ahead
and of one applied late, on its own supply. The design notes
(identities sections 1 and 7 and acceptance 13) follow on #751.

### Amendment 2026-11-24 — The add, remove and set_advertise methods are IPC 3.0 methods, not a minor (ii)

Decision 2 said the administrative methods that add a configured
endpoint, remove an added one and set an endpoint's `advertise` come
"under ADR-0017's minor rule". It was written on 2026-10-21, when the
IPC was major 2 and three new methods would have been a minor of it.
ADR-0067 decision 7 then moved the IPC to major 3 in the Stage 22
release, and `LOCAL-IPC.md` §Version negotiation and phases states the
major's rule: no production build speaks major 3 before that release
is tagged, so a method the stage adds is a 3.0 method and
`IPC_MAX_MINOR` is 0 at the release. ADR-0067's note of 2026-11-19
corrected the same phrase for the trust methods' endpoint dimension
and did not reach this record; the review of the Stage 22 batch found
the two texts apart (p2p-network-dev-01, 2026-11-24). Decision 2 now
names IPC 3.0 and the pre-release rule. What follows for a builder:
no client gates the three methods on a minor, a mirror that did would
refuse them to every 3.0 connection, and the release is not tagged
with any of them missing, since a build that spoke 3.0 without them
would leave them to arrive as 3.1. Nothing else a reader was told to
build changes: the methods, their capability and their overlay are as
decided. The history notes of ADR-0028 that call these methods "an
IPC minor under ADR-0017" stand as written, being what was true on
their day. Propagation: decision 2; this note; the log row; this
record's digest entry and ADR-0028's, which carried the same phrase;
plan §30 Activate.

### Amendment 2026-11-24 — The replaces record is written before the add and lives until either identity is removed

The note of 2026-11-22 said "the replaces record exists only while both
identities do and is deleted with the removed one", and decision 7 said
the record "is the store's while both exist". `STATE.md` §Logical
tables, written in the same batch, has the record written before the
administrative add of the new endpoint, for the reason that note itself
gave: a process that ends between the add and a later write would
otherwise leave an added identity nothing ties to the old one, and a
second replacement would make a third. So the record exists before the
new identity does, and after a process that ended before the add it
names an identity not yet added; the two texts disagreed on when it
exists (the Stage 22 batch's review, its finding F4 at 658dd3ee).
`STATE.md` was right, and decision 7 now says what it says: written
before the add, deleted in the transaction that removes either
identity, kept beside a first identity that is turned off and never
removed. What the earlier clause protected is kept, and is the bound
that matters: no row names a removed identity, so no record of a
removal exists (A 2026-11-04). A row whose new identity was never
added names no removed identity either, and no identity the node holds:
the client discards it at the next open and shows the old identity as
before, Replace offered again, so a record alone never shows as
unfinished (`design/2026-10-24-identity-key.md` §5.3; this change's
own review, its finding F3, found the first wording of this note
giving that row the finishing role). Only a record whose add happened
is what the replacement is finished from. So the record leaves in two
ways, with either identity's Remove and by that discard. The 2026-11-22 note stands as written,
being the record of its day; this one corrects its one clause.

Propagation: decision 7; this note; the log row; the digest entry.
`STATE.md` is unchanged; it does not state the discard, which is the
design's until the store change that builds the replacement states it
there.

### Amendment 2026-11-25 — A replaces record whose new identity the list lacks is settled by sending the add again

The note of 2026-11-24 had the client discard, at the next open, a
record "whose new identity was never added", and named no test for
never added. The client's view of what the node holds is
`admin.endpoints.list`, and `LOCAL-IPC.md` has two adds that list does
not show: one that left the overlay ahead of the runtime, answered
`Internal` and loaded at the daemon's next start, and one applied late,
after the client that sent it stopped waiting. A record discarded on
the list alone would in both leave an added identity nothing ties to
the old one, with Replace offered again: the third identity the record
exists to prevent (the review of this change at 29743549, its finding
F5). The key file does not tell the cases apart either, being sealed
before the add in all of them.

So the client reads nothing from the list's silence and sends the same
add again, the one question the contract answers without doubt:
`added` and `unchanged` both mean registered from the answer on, a late
copy of the first add then being `unchanged` too, and the state is the
one the design already has for a replacement stopped after its add,
finished from the record. Only `refused` discards. A refusal writes
nothing, but one of its reasons, `key_missing`, is decided before the
overlay is asked, so an entry left ahead can stand behind it; the
discard therefore empties the new key path and platform key, which
makes any add applied late `key_missing`, sends the administrative
remove, which takes an entry left ahead out of the overlay (`removed`)
and answers `EndpointUnknown` where none holds the id, and deletes the
record with the new identity's rows only on one of those two answers.
Anything else, `Internal` and no answer included, keeps the record for
the next open.

Three sentences close what that order would otherwise leave open (the
review of the first wording of this note at 051c83fb, its finding F7
and two of its risks). Replace pressed on an old identity a record
names settles that record and mints no second key, so two records
never name one old identity. The clean-up rule of 2026-11-24, which
deletes the rows of an identity the list lacks and whose key path is
empty, takes no replaces record and no rows of the new identity a
record names: after a discard that emptied the key path and whose remove did
not answer, that identity can still come back at the daemon's next
start. And no replacement is finished toward a new identity whose key
is missing, whether a discard emptied its path or the key was lost
after the add, which was reachable before this note: the identity is
listed as any whose key is missing is, the person removes it, and the
record goes in that Remove.

The first wording of this note, of the same day, discarded on the
list's silence after undoing the add, and never sent the add again, so
as to leave the old identity as the design shows it after a failure.
It was given up for this one: undoing an add the person asked for
needed every rule above and one more state, where sending it again
needs the contract's two answers. What the person sees changes in one
case, a Replace whose add failed or was cut: at the next open, or on
pressing Replace again, the replacement shows as unfinished with
Finish replacing, where the design's §5.3 shows the old identity as
before; the design's text is its owner's to bring to this
(`design/2026-10-24-identity-key.md` §5.3, unchanged here). The
replacement is not built (`STATE.md` §Logical tables), so no build did
otherwise. The 2026-11-24 note stands as the record of its day; this
one corrects its "discards it at the next open".

Propagation: decision 7; this note; the log row; the digest entry,
its replacement bullet and its Remove bullet's clean-up clause. Two
design texts state the rules this note changes and are their owner's
to bring to it, unchanged here: `design/2026-10-24-identity-key.md`
§5.3 (the discard at the next open, and Finish replacing offered
whatever the new identity's key) and `design/2026-11-04-identities.md`
§7 (the clean-up rule without its exception).
`LOCAL-IPC.md` is unchanged: the answers this leans on are its own
(`added` and `unchanged` registered from the answer on, `key_missing`
for a late add, `removed` for an entry left ahead, `EndpointUnknown`
for an id no entry holds).

### Amendment 2026-11-26 — An add whose outcome is unknown keeps its key under a pending-add record, settled by discard

Decision 7 said how a Remove and a replacement read the endpoint
methods' answers and said nothing of the add a person sends from the
form that creates an identity. The design filled the gap two ways the
contract does not carry (ux-designer's question on
`design/2026-11-04-identities.md` §6.2, from the third review of the
change that brought the design texts to the 2026-11-25 note). It read
the add's `Internal` as nothing created and deleted the key with the
form; and it deleted a key kept after a lost answer once a list that
answered lacked its id. `LOCAL-IPC.md` has an add that leaves the
overlay ahead of the runtime answered `Internal` as a failed write is,
absent from `admin.endpoints.list` and loaded at the daemon's next
start. On both paths that start listed an identity whose key the
client had deleted.

So the add's answers are read as the remove's already were. `added`
and `unchanged` are the identity. `refused` and `InvalidArgument` say
that nothing was created, but only where no earlier add of that key
ended unknown: `key_missing` is decided before the overlay is asked,
so an entry left ahead can stand behind a later refusal. Everything
else, `Internal`, `BackendUnavailable` and no answer included, is an
outcome the client does not know, and the key is kept. The method's
own `BackendUnavailable` says that nothing changed, but a call still
waiting when its connection ends is answered the same code
(`LOCAL-IPC.md` §Close), and the overlay may by then hold the entry.

A kept key is settled by discard and not, as a replaces record is, by
sending the add again. A replacement is finished toward because the
person asked for it and the old identity hangs on it; a form the person
left has nothing hanging on it, and sending its add again would need
its alias and client kinds stored beside the key. The discard is the
one the 2026-11-25 note gave a refused replacement: the key path and
the platform key first, which makes any add applied late `key_missing`;
then the administrative remove, `removed` taking an entry left ahead
out of the overlay and `EndpointUnknown` saying no entry holds the id.
A record whose key path is already empty goes on to the remove whether
its id is listed or not: the daemon may have started, with the entry
ahead, between the unlink and the remove. A form left after a known
refusal with no unknown add before it has nothing in the overlay to
take out, and deletes the key file, the platform key and then the record directly.

What the rule may touch is named by a record and never by absence. The
design recognised a kept key as a key file whose id no list holds; but
`endpoint-keys/` is not the human client's alone, a deployment minting
keys there with no daemon running (ADR-0067 decision 4), so that test
would delete another program's add in progress. The pending-add record
is content-free, names the new EndpointId, is written before the key
it names is sealed and before its platform key is made, and is deleted
when the id is an identity or the discard ends. The first text of this
note ordered the record before the add alone; a process ending between
the seal and the record would then have left a key file no record
names, which this same rule forbids deleting (the review of that text
at cadd2cf47, its finding F1). With the record first, a record whose
key was never sealed is settled as one whose key path is already
empty: nothing to unlink, a platform key made before the process ended
retired as any is, the remove answering `EndpointUnknown`. No alias and no client kinds are stored. A key that
Replace minted is named by no pending-add record, so this rule never
reaches it before or after its replaces record is written; and the
clean-up rule of 2026-11-24, whose test (the list lacks the id, the
key path is empty) a record in the middle of its discard meets, takes
no pending-add record, since the entry it waits to remove can still
come back at the daemon's next start.

Not decided here, and not verified: how the daemon orders an add
applied late against the discard's remove. If an add that had passed
its key check wrote its entry after the remove answered
`EndpointUnknown`, the entry would stand with its key gone and its
record deleted; the identity is then listed as any whose key is
missing is, and removed by the person, as the 2026-11-25 note leaves
the same case of a replacement. As this note was written neither the form
nor the record was built, so no build did otherwise.

Propagation: decision 7; this note; the log row; the digest entry, a
bullet of its own; `STATE.md` §Logical tables, the record. The design
texts that state the rules this note changes are their owner's and
arrive with it in one change: `design/2026-11-04-identities.md` D1
("cannot create an endpoint after the client deleted its key"), §6.2
(the kept key deleted on the list's silence, the form left after a
refusal) and `IdentityAddFailed` shown on `Internal`. How the form
holds the alias of the first add that ended unknown is the design's.
`LOCAL-IPC.md` is unchanged: every answer this leans on is its own.

### Amendment 2026-11-26 — The replaces record is written before the replacement's key is sealed, the pending-add record is bounded, and a store discard takes both (ii)

Seven things. The first is a gap both reviews of the pending-add text at
cadd2cf47 named as standing before it; the next three were owed since
that text landed; the fifth is a gap of the 2026-11-25 note that this
change's own review named; the sixth answers a question the design
asked of the pending-add record after it landed; the seventh settles,
from the daemon's code, the order the 2026-11-26 note left undecided.

**The replaces record's order.** Decision 7 and `STATE.md` had the
record written before the administrative add, and the design's step
had the key sealed before the record. A Replace cut between the seal
and the record left a key file no record names: no settlement reaches
it, the pending-add rule of the same day forbids deleting a key no
record names, and a second Replace, finding no record on the old
identity, minted another. It is the gap the pending-add record had in
its first text, and it takes the same fix: the client generates the
key pair, knows the id from it, writes the record, and only then seals
the key, makes the platform key and sends the add; a record that cannot
be written seals nothing. A record whose key was never sealed needs no
rule of its own. The settlement of 2026-11-25 sends the same add, the
daemon answers `refused` with `key_missing`, and the discard finds the
key path empty, retires a platform key made before the process ended as
any is, and deletes the record on the remove's `EndpointUnknown`; the
old identity stands as before with Replace offered again. The
2026-11-24 note's "written before the add" stands as the record of its
day and is narrowed by this one.

**The pending-add record's bound.** At most 64 rows, the profile's
bound on endpoints, which is also the most identities a profile holds.
A write past it is a record that cannot be written, which the
2026-11-26 note already answers: no seal, no platform key, no add.
Nothing is evicted, because a row is the one thing that names its key
and an evicted row would leave the key file no rule may delete. The
replaces record takes no number of its own: one row at most names an
old identity, so the same 64 bound it.

**A discard of the store.** "Discard" in the two settlements is the
record's: key path, platform key, administrative remove. A discard of
the store (ADR-0060) takes both records with every other row and
deletes no file in `endpoint-keys/`; the one key file it may delete is
the store's own sealed key. No settlement runs before it, and no mark of the
rows is kept outside the store: such a mark would be a second record of
what the store held, surviving the act meant to end it. What follows is
said rather than repaired. An id the endpoint list holds, then or after
the daemon's next start, is an identity whose card is recreated from
its alias, as decision 1 has it for every identity after a store
discard (ADR-0060 decision 6); a replacement in progress is forgotten, and the old identity
and the new stand as two identities, the person removing the one not
wanted; a key whose add never wrote stays in `endpoint-keys/` unused,
and the client does not scan for it, the directory being one a
deployment also mints keys in (ADR-0067 decision 4).

**"Read as that remove is".** The sentence opening the add's rule
followed the replacement's settlement, whose last-named remove is the
discard's, and a reviewer of the design change read it so. It now names
the administrative remove of an identity's Remove, whose failed or lost
answer is an outcome the client does not know, and says that the add is
settled the other way from a replacement's add.

**What "the same add" carries.** The 2026-11-25 note settled a replaces
record by sending the same add again, and the record is content-free,
so after a restart nothing held the alias and the client kinds of the
first add (named by this change's review as standing before it). The
add is the same in its key. Its alias is chosen again as the form that
creates an identity chooses one, from the old identity's card name as
the first was, and its kinds are an identity's. Where
the endpoint list is as it was, that is the first add's alias and an
entry left ahead answers `unchanged`; where it is another, the daemon
refuses the add, and `refused` already discards the record, the
discard's remove taking the entry left ahead out of the overlay. Both
end without a third identity, so the record stays content-free.

**An id a record still names.** The 2026-11-26 note deleted the
pending-add record when the add answered `added` or `unchanged` and did
not say what a failed delete left (ux-designer's question on
`design/2026-11-04-identities.md` §16 Q11, carried from the reviews of
the design change). As that text stood, the record then named a live
identity, and if its key path later emptied the settlement's "key path
already empty, listed or not" case removed it and the clean-up rule
deleted its rows with nothing shown. The id is therefore no identity to
the client until the record is deleted: no data session, no lease,
nothing admitted, the delete tried again at every settlement. A test in
the settlement on whether the id has rows was the alternative, and was
not taken: it would make a discard depend on what the store holds for
an id its record says is not yet an identity. What the form says when
its add succeeded and the delete failed is the design's.

**A late add against a discard's remove.** The 2026-11-26 note left
undecided how the daemon orders an add applied late against a discard's
remove, `LOCAL-IPC.md` not saying that an add past its key check cannot
write after a remove answered `EndpointUnknown`. Asked of the daemon's
owner, answered alike by both its holders from the code, nothing run,
and read on main at 3782a9afb: one driver task holds the endpoint
set and answers one request at a time, every admin session and the
embedded host reaching it through one request channel, and an add's
reading of the key file and its overlay write are one answer, the
file read in that turn and not when the request is accepted
(`crates/transport/composition/src/runtime.rs`, the driver loop;
`runtime/endpoint_set.rs`, `add_endpoint`). The client empties the key
path before it sends the remove, so an add answered before the remove
has its entry in the set when the remove reads it and the remove
answers `removed`, and an add answered after it finds the key path
empty and is refused `key_missing`. `EndpointUnknown` therefore means
that no overlay entry stood and that none is written for that id while
its key file is gone: no late add leaves an entry listed with its key
gone. That is the whole of what the order settles. A remove left ahead
of the runtime, its overlay write installed and its publish and restore
failed, is another residue and stands as the contract's remove bullet
has it: the remove sent again answers `EndpointUnknown`, the record is
deleted, and the list holds the id with its key gone until the daemon's
next start. `LOCAL-IPC.md` now says that the endpoint set's writing methods, and
the two trust methods that write an endpoint's own set into the same
overlay, are answered one at a time, `admin.endpoints.list` being the runtime's view
and ordering nothing. No test sends an add and a remove together or
asserts the one-at-a-time answering, so a daemon change that answered
requests concurrently would fail nothing as this is written; the
interleaving test is asked of p2p-network-dev.

Propagation: decision 7, and decision 1, whose added endpoints now
except an id a pending-add record names; this note; the log row; the
digest entry, its replacement bullet and its pending-add bullet; `STATE.md` §Logical
tables, both records; `LOCAL-IPC.md`, the endpoint methods' one-at-a-time
answering. Four design texts state the order or a case this
note changes and are their owner's to bring to it, unchanged here:
`design/2026-10-24-identity-key.md` §5.3 step 1 ("the key minted and
sealed at the new identity's key path, the record, the add") and
`design/2026-11-04-identities.md` §6.2 ("before or after Replace writes
its replaces record") and its run (g), a Replace stopped between the
seal and the record, which this order leaves no way to reach; and
`design/2026-10-24-identity-key.md` acceptance 24, whose cut "after
the record is written but before the administrative add" now holds two
cases: with the key not yet sealed the record is discarded and the old
identity stands as before, and with the key sealed it ends as written
there. As this note was written neither
record was built, so no build did otherwise.

### Amendment 2026-11-26 — A write of a pending-add record refused at the bound settles the other records and is made once more (iii)

One thing, from the design of the add form
(`design/2026-11-04-identities.md` §6.2, its answer to a review finding
on its own text). The (ii) note bounded the pending-add records at 64
and said "a write past the bound being a record that cannot be written",
and decision 7 settled a record at two moments, "at the client's start
and whenever the list of identities opens". The two together left a form
that stays open with nothing that frees a row: where 64 records stood,
left by forms whose adds ended unknown while the daemon was stopped, a
Create was refused for the bound, the form's "try again" wrote against
the same 64 rows, and it stayed refused after the daemon answered again,
until the person left the form and the list's opening settled them.

Decision 7 now names a third settlement. A form whose write of its own
record is refused at the bound settles every other record, as the
list's opening does, and makes the write once more; only a write
refused again is a record that cannot be written, and then nothing is
sealed and no add is sent, as before. The settlement skips the record
of an open form and no other, and a form that has not yet written holds
none, so this one reaches every row in the store. It is the same
settlement in every branch: a list that fails keeps each record, so with
the daemon stopped the second write is refused as the first was, and
with it answering the records it ends are deleted and the write finds
room. Each Create settles once and writes at most twice, so nothing
repeats without the person.

No row is evicted by this: a record ends by its own settlement, its key
path and platform key emptied and its remove answered, never to make
room for another, which is what the (ii) note refused and still does.

**Alternative named and not taken:** leave the two moments and have the
form's message send the person back to the list. That makes the bound's
refusal a different refusal from every other "nothing created" one,
whose retry is Create, for a state the client can end itself.

The settlement skips the record of a form open in this process; what a
second process of the client holds open is not known to it, here as at
the list's opening, and is not changed by this note.

Propagation: decision 7, both sentences; this note; the log row; the
digest entry's pending-add bullet; `STATE.md` §Logical tables, the
pending-add record. As this note was written neither the record
nor the form was built, so no build did otherwise.

### Amendment 2026-11-27 — An add answered `exists` is not a known refusal, and an add form's closing settles the records

Two corrections to decision 7, both found by rust-ui-dev while planning
the build of the add form against `main`, before any of it was written.

**`exists`.** Decision 7 said that nothing was created "is known only
from `refused` or `InvalidArgument`", and that a form left after a known
refusal deletes its key file. `exists` is one of the add's refusals, and
it is the one that says the opposite: the id is an authored entry's, or
an added one's with another alias or other kinds (`LOCAL-IPC.md`
§Method catalogue, `admin.endpoints.add`). Read as it stood, the text had
a form delete the key of an endpoint an entry holds. The design of the
form (`design/2026-11-04-identities.md` §6.2) already read `exists` the
other way, and the decision now says so: the client reads the endpoint
list; the id listed while its key file is there is the identity, the
record deleted as for any id a list holds; anything else, a list that
failed included, is an add that ended unknown, and the key and the
record are kept for the settlement. This holds for a form's first add
too. Every other reason of `refused` is checked with nothing written and
names no entry holding the id, so those and `InvalidArgument` stay the
known refusals, under the condition the decision already had: no earlier
add of that key ended unknown.

**The closing.** Decision 7 named three settlements: the client's start,
the list of identities opening, and a write refused at the bound. The
design ran the second "right after Back, which opens Your identities".
A person who holds one identity is shown no list
(`design/2026-10-21-contact-cards.md` §5.1), and their first form opens
from the card editor, so after Back nothing opened and the record waited
for the next start. The closing of an add form is now a settlement of
its own, whether or not the list opens: by whichever way the person
leaves the form, after the leaving's own deletions. The end of the
client's process is no closing; its records wait for the start, as
before. It is the same settlement as the other three and skips the
record of a form still open.

**Alternative named and not taken:** show the list to a person with one
identity after a form is left. That changes what a person with one
identity sees in order to give a record its moment.

Propagation: decision 7, three sentences; this note; the log row; the
digest entry's pending-add bullet; `STATE.md` §Logical tables, the
pending-add record. As this note was written no client built the form
or the record, so no build did otherwise.

### Amendment 2026-11-28 — The no-admission window of Remove is the identity's session closed after the rows are deleted

Decision 7 said since 2026-11-23 that the client admits nothing to its
store for an identity "from the deletion until Remove completes", and
since 2026-11-24 when that span ends. It did not say by what. Building
Remove in the desktop client, rust-ui-dev-02 asked (their question of
2026-11-28, the third of four) and proposed: close the identity's
session before its rows are deleted, and hold it again if the deletion
fails. The other way they named, keeping the lease and dropping what
arrives, they rejected themselves. The ruling, judged by the review
class before it was sent and read against the tree at 67cc398c1, keeps
the close as the mechanism and changes its place and its kind.

**After the rows, not before.** As the question was asked, an ordinary
close took only what the daemon had already pushed, so a message
answered `AcceptedV2` and still in the daemon was dropped; a deletion
that then failed left an identity that lived on having lost it. A close
was also terminal for that session, so "hold again" had no path but the
one that adds an identity, which can end not held until a restart. With
the close after the transaction's success, a deletion that fails
touches no session and the design's sentence "the rows stay, and the
identity still receives" holds with no break.

**A close that commits nothing.** What an ordinary close committed it
gave to the view at the next turn, after the rows were gone. The close
of a Remove commits none of what it is handed, gives the view none of
it and drops what the client held for the identity and had not shown.
What the queue still held was accepted at a queue, which `RETENTION.md`
keeps apart from a record the human application committed, and it goes
with the messages the confirmation lists. Since this ruling the
hand-over at a client's close exists (`RETENTION.md` §4, A 2026-11-28)
and every other orderly close commits its remainder; that section
names this close as the one that does not. No read of the session
stands between the transaction and the close, so nothing arrives into
a store whose rows are gone.

**No lease, so `no_route`.** Keeping the lease and dropping arrivals is
rejected on `LOCAL-IPC.md`: for an endpoint that is not leased the
daemon rejects with `no_route` and "does not acknowledge then drop"; a
client that held the lease and dropped would make the same promise and
break it. An id a pending-add record names is already held this way,
with no session and no lease. While the window lasts nothing opens the
session again: no reconnection, no daemon restart, and on Android no
stop and start of the service within one process, where each start
builds its identities anew; where that fact is kept on Android is its
builder's.

**Three things the old wording did not say.** The window is inbound's:
"admitting nothing" is now "admitting nothing a peer sends", and a row
written under the id inside the window is a row of a session that is
down, taken by Remove again. The administrative remove of an endpoint
with no lease answers `removed` with no `revoked_epoch`
(`LOCAL-IPC.md`), so nothing in Remove may wait on a revoke event. And
the row naming the identity last in front is a row that names the
removed id: it goes in the rows' transaction.

**What a reader of the old text did.** Nothing built the window before
this note, so no build did otherwise. A reader of "after a restart the
identity receives as any identity whose key is missing does" still
reads it rightly; a reader who took the same to hold inside the window
is corrected here and in ADR-0063 decision 2.

Propagation: decision 7, one clause; this note; the log row; the
digest entry's Remove bullet; ADR-0063 decision 2 with its own note and
row; `human-client-ui.md` §13, the N-sessions, Remove and key-missing
bullets; `STATE.md`, the last-front row. The design note
(`design/2026-11-04-identities.md`) already showed the span as a
closed session with no lease.

### Amendment 2026-11-30 — An assertion the daemon did not answer is the reconnecting state, and the client says so of an error the daemon answers

Decision 5 said, of the `advertise` assertion the client makes before
every lease: "an assertion that fails refuses the lease and the client
says so, rather than taking a lease the directory could list". That was
one sentence for two outcomes, and since 2026-11-26 the record below it
has told them apart while the decision did not. On the owner's word of
2026-11-30 the decision now carries the reading itself.

What was already decided, and where. `human-client-ui.md` §13
(A 2026-11-26) and plan §30's note of the same date: a daemon that
answers the assertion with an error is the refusal, with a notice and
the person's Try again, and nothing retries it on a timer; a daemon
that is not there to answer is the reconnecting state a lost session
shows, retried at that pace, each attempt asserting before its lease.
Plan §30's note of 2026-11-29, written when rust-ui-dev ran exit gate
(b)'s desktop cases against a served runtime: "made to fail" was two
cases there. A publish the runtime did not take is answered
`BackendUnavailable` (`LOCAL-IPC.md`, the endpoint set's methods, where
the same call sent again is the whole recovery), which is the
reconnecting state, with no notice owed; an overlay write that fails is
answered `Internal`, and that one is the gate's "the client says why".

Why the decision is amended and not left to those notes. A reader of
decision 5 as it stood would have taken every failed assertion for a
refusal the client announces, and would have read the six desktop
cases that landed for gate (b) as missing a notice in the
`BackendUnavailable` pair, or would have built one. The review of the gate's record raised exactly that risk.
The reading belongs where "says so" is written.

What does not change. No lease is taken in either case, so the
invariant the sentence protected, that no listed-and-leased identity
exists, stands as written. No client behaviour changes, and no
contract: this folds in a refinement the decision's own §13 line had
carried for four days. `Overloaded` stays the no-room state of §13,
neither of the two. A failed publish is not turned into the refusal
after some number of attempts (plan §30, 2026-11-29); the cost,
accepted there, is that a missing administrative socket beside a live
data socket reads as reconnecting without end, with no lease taken.

Plan §30's exit gate (b) gains a pointer at its "the client says why"
naming the case it means.

### Amendment 2026-11-30 — A key path is emptied once what was there is gone and its directory has synced

Consequential on ADR-0063's amendment of this date and title, which
has the reasons. Decision 7 ordered Remove "the key path first
(ADR-0063 decision 2)" and had a settlement's discard empty the key
path before its remove, "a path that holds nothing and a platform key
that was never made being emptied already", with "a key path it could
not empty sends no remove". None of these named the directory's
sync, and the second said of a path that holds nothing what is now
true only once the directory that would hold it has synced, or where
that directory is absent. The discard of a replaces record whose key
was never sealed said the same of its key path, "its key path and
platform key emptied already", and carries the same condition. The
clauses now say so: Remove stops
at the key path, not finished and before any later step, while its
directory cannot be opened for the sync or synced, the entry removed
by this Remove or found absent by it; a settlement in that state has a key
path it could not empty, sends no remove and keeps its record to be
settled again. The form left after a known refusal "deletes its key
file and platform key and then the record" and named neither a key
file already absent nor a delete that failed; it now counts a key
path that holds nothing as deleted on the same condition, and keeps
its record on a delete that fails, a directory that exists and cannot
be synced included, to be settled like any other. The order and every
other outcome are unchanged.

### Amendment 2026-12-02 — The clean-up of an old identity a replaces record names takes the record

Decision 7 said, from the amendment of 2026-11-25, that "the clean-up
rule above never takes a replaces record or the rows of the new
identity a record names". The sentence was written for one case: an
endpoint list that lacks the NEW id, which is also what an add left
ahead or applied late looks like, so the record must stay to send the
add again. Read alone it also covered the old identity, and there it
disagreed with the same decision's "deleted in that Remove's
transaction" and with STATE.md's "a removed identity is named by no
row": the store deletes the record with the rows of either identity
it names.

rust-ui-dev-02 found the pair while mapping the replacement onto the
tree (QUESTION 01a237a3-cc32, its Q8; ruled by architect-cto's REPLY
01a237a6-be74). An old identity that the list lacks, with its key
path empty, was removed by other means, and that is a removal. The
body now says that the rule spares the new identity's rows and the
record with them, and does not spare the old identity: where the rule
deletes the old identity's rows the record goes in that transaction,
and the new identity stands as an identity nothing ties to another.
What such a clean-up costs is said in STATE.md: a replacement that
had not yet written its share-again list and its copy of contacts
writes neither, the rows they would be read from being gone.

Not chosen: exempting the old identity while a record names it. The
rows of an identity the node no longer holds would then stay in the
store until a person finished a replacement, and the rule that an
identity which cannot come back leaves no rows would hold only for
identities that were never replaced.

### Amendment 2026-12-02 — The clean-up of an old identity waits for the settlement of a replaces record whose new identity the list lacks (ii)

The amendment above said that where the clean-up rule deletes the
rows of the old identity a replaces record names, the record goes in
that transaction. As written it held whatever the state of the new
identity. ux-designer-01 named the case it did not cover while
bringing the design to the ruling (REPLY 01a237b2-4f0d, on
BlueTeam-OU/InterWeave#815): the new identity's add ended unknown, so
the list lacks the new id, and the same list lacks the old id with
its key path empty. The clean-up then deleted the record, and where
the add never landed the sealed key was a key no row names, which
this decision excludes ("a key the replacement sealed is never a key
no record names").

The body now orders the two: a record whose new identity the list
lacks "is settled before anything else is done with it", and the
clean-up of the old identity is one of the things done with it. While
the list lacks both ids the rule leaves the old identity's rows and
the record. The settlement sends the same add again. If it keeps the
record, the rows wait for a later list. If it registers the new
identity, the next list that answers holds the new id and the rule
takes the old rows and the record, as the amendment above says. If it
discards the record, the new key path is emptied first as in every
discard, and the old identity is then one no record names, cleaned as
any is.

The condition is read from the list the rule already holds: it adds
no read and no stored mark. A new identity that is listed while its
key is missing does not hold the rule back, that identity's key being
gone already and its Remove the person's.

Not chosen: a rule of the discard's shape inside the clean-up
(emptying the new key path, then deleting both). It would decide from
one list that the add is gone, which is what the settlement exists
not to do. Not chosen either: leaving the amendment above as it was
and accepting the key. A file in `endpoint-keys/` that no record
names is never removed by the client, the directory being shared
with a deployment's keys (ADR-0067 decision 4).

### Amendment 2026-12-24 — An identity the list lacks whose key file is kept is not held, and its rows stay

Decision 7's clean-up rule deletes the store rows of an identity
whose EndpointId an answered `admin.endpoints.list` does not hold
and whose key path holds no key file. It said nothing of the other
half: the id not listed and the key file still there. The rows stay,
since the key can name the same EndpointId again (ADR-0067
decision 2). Whether the client still holds that identity was left
to be read, and as this was asked (ux-designer's question from a
review of the design's pull request, 2026-12-24) the build read it
as held: `crates/human/app-core/tests/cleaning.rs` asserted that an
identity whose key file is there stays among the identities.

Decision 1 already decided it. What makes an endpoint an identity
is the endpoint's standing in the profile, the authored human
endpoint or an entry of the overlay's `added`, with the card the
person gives it. Rows and a key file are neither. So an added
identity whose id an answered list lacks, its key file kept, is not
an identity the client holds: its rows are not shown, counted or
notified, and its pending outbound is not attempted. When a list
that answered holds its id again it is held again with the rows it
had, and nothing is said of the return.

The bounds are those the rule already had. A list that failed
un-holds nothing, as it deletes nothing. The first identity is not
un-held: it is turned off and stays listed. The new identity of a
replaces record and the id of a pending-add record are what those
records say they are, a list's silence being no proof that an add
is gone. The old identity a replaces record names stays held while
the record names it, with no lease. That is so while the list lacks
both ids, where the amendment of 2026-12-02 (ii) leaves its rows and
the record to the settlement, and the same where the list holds the
new id and the old key file is kept: the replacement is finished
from the old identity's page and from its rows, so un-holding it
would leave a record nothing can settle and rows the rule cannot
take while that key file is there. The condition is the record and
nothing about the new identity: where the new identity is listed
with its key missing, the record is neither settled nor finished,
and the old identity is held until the person removes either.
When the record ends, by a discard or in the new one's Remove, the old
identity is one no record names, and the next list that answers
without its id un-holds it while its key file is kept, as it
un-holds any. The body first said "while its record is still to be
settled or finished", which read the key-missing state as un-held; a
review of the design's pull request named it, and the body now says
"while the record names it".

Not chosen: holding the old identity after a discard while its key
file is kept. Nothing would then mark it but the memory of a record
the discard deleted, and decision 1 would hold for every unlisted
identity except one that was once being replaced.

Not chosen: holding the identity while its key file is there. The
client would then present, and send as, an identity whose endpoint
the node does not have, with no lease to send on, and a key file
left in `endpoint-keys/` by another program (ADR-0067 decision 4)
would decide what the person is shown.

### Amendment 2026-12-25 — An assertion answered `EndpointUnknown` is not the refusal: no lease, no notice of its own and no Try again, until a list that answered decides

Decision 5 said, since the amendment of 2026-11-30, of the `advertise`
assertion the client makes before every lease: "an error the daemon
answers, `Internal` for an overlay write that failed and a method it
does not speak included, refuses the lease and the client says so,
with its notice and the person's Try again". `human-client-ui.md` §13
(A 2026-11-26) said the same in the person's terms: such a daemon
"leaves the identity not connected, saying that the device could not
make sure it stays unlisted, with Try again". Neither named
`EndpointUnknown`, which `LOCAL-IPC.md` gives every endpoint method
for an id no entry holds, so both texts put it under the refusal.

What was found. rust-ui-dev-02, running the take-out cases of #972:
in 2 of about 10 runs the row of an identity whose endpoint had just
been taken out read, for a moment before the row left, that the device
could not make sure the identity stays unlisted, with Try again. The
assertion had been answered `EndpointUnknown` before a list said the
endpoint was gone. Both halves of the notice were false there: no
endpoint was left that a directory could list, and a Try again would
assert against the same absent entry and be answered the same. The
design note (`design/2026-11-04-identities.md` §7, "Its endpoint gone,
before a list says so") wrote the rule the client should follow, and
rust-ui-dev-02 asked (QUESTION 01a2ad8d-c142-7de3-82ad-c92b202bc3a8)
whether the accepted texts stood against it. They did, as written; the
ruling of 2026-12-25 is that they change.

What the decision now says. An assertion answered `EndpointUnknown` is
not the refusal. The client takes no lease, shows the identity as one
that cannot send or receive right now, which is what it shows after a
lease answered `EndpointUnknown`, with no notice of its own and no Try
again, and retries nothing on a timer. That stands until an
`admin.endpoints.list` that answered decides whether the client still
holds the identity, under decision 7's clean-up rule and its amendment
of 2026-12-24; a list that failed changes nothing.

What does not change. No lease is taken, so no listed-and-leased
identity exists, the invariant the sentence protects. Every other
error the daemon answers, `Internal` and a method it does not speak
included, stays the refusal with its notice and Try again; a daemon
not there to answer stays the reconnecting state; `Overloaded` stays
the no-room state. No contract changes: `set_advertise` answered
`EndpointUnknown` before and does now.

Why an amendment and not a new record. The decision is that an
assertion with no effect takes no lease and that the client says what
is true of it; the 2026-11-30 list of answers did not consider one
whose cause makes the notice's words false. A reader who followed the
old text took no lease, which is still right, and showed a notice for
one answer that now shows none: a refinement of what is shown, inside
the decision.

Propagation: decision 5, two clauses; this note; the log row; the
digest entry's bullet; `human-client-ui.md` §13, the advertise bullet;
plan §30's note of 2026-11-26, a pointer. The client's change is
rust-ui-dev's, in `transport-client`'s `classify_assertion` and its
app-core test, and lands in the pull request that carries this record.

### Amendment 2026-12-26 — A list that answered and names the id enabled acquires an identity left without a lease by `EndpointUnknown` again, once for that list

Decision 5 (A 2026-12-25) said that an identity whose assertion was
answered `EndpointUnknown` takes no lease and reads as one that cannot
send or receive right now "until an `admin.endpoints.list` that
answered decides whether the client still holds the identity". It did
not say what follows when that list says the client does hold it.
ux-designer-01 asked (QUESTION 01a2b051) after measuring the client as
built on #975: an identity whose endpoint was removed and added again
with the same key file, by another client or by `transportctl`, with
no list read between the two, stayed without a lease through a list
that named it enabled, and the person had no control and no way out
short of a restart. An identity that a list first lacked and then held
was already held again; only the one that no list had seen gone was
not.

The body now says it: a list that answered and names the id enabled
acquires the identity again, the assertion first and then the lease.
It happens once for each such list and never on a timer, so an
endpoint that answers `EndpointUnknown` to the new acquisition leaves
the identity as it was until the next list, and the `EndpointUnknown`
answer itself starts no list read: the list is read at the moments
decision 7 already gives. A list that names the id disabled reads the
identity as turned off. A list acquires in this way neither identity
that a Replace running at that moment names, its old or its new: both
are left to that act until it ends, as the client's clean-up rule and
its un-hold leave them, and the first list that answers after it ends
decides as the sentence says. Nothing changes for a list that lacks
the id,
a list that failed, the old identity of a replaces record or an id a
pending-add record names.

A reader who followed the 2026-12-25 text waited for the list and was
not told what to do with one of its answers: a refinement the
decision already implied, since "decides whether the client still
holds the identity" has no meaning if holding it changes nothing.
Not decided here, and not measured: which act of the person reaches a
list read without a restart, and whether a list can name enabled an
id whose assertion answers `EndpointUnknown` for longer than the
window between an overlay write and the runtime taking it; the
once-per-list rule bounds what the client sends in either case.

The clause on a running Replace was added to this amendment before it
landed, on a review finding of the pull request that carries it (#976,
F2): the client as built excluded those two identities and the text
listed four unchanged cases without it. No test of the client pins
that exclusion on its own yet; rust-ui-dev carries it by name.

Propagation: decision 5, one clause; this note; the log row; the
digest entry's bullet; `human-client-ui.md` §13, the advertise bullet.
The design's §7 already names "the identity is held again" as an
outcome. The client's change is rust-ui-dev's, in the roster's reading
of a list, and lands in the pull request that carries this record.

### Amendment 2026-12-26 — A list read while the client's pending-add or replaces records cannot be read deletes no rows, un-holds none and acquires none

Decision 5 (the amendment above) said that a list that answered and
names the id enabled acquires again an identity left without a lease
by `EndpointUnknown`, "once for each list that answered and names it
so", and named what it leaves alone: neither identity of a Replace
then running, the old identity of a replaces record, an id a
pending-add record names. Decision 7 (A 2026-12-24) named the same
records for the un-hold, and its clean-up rule for the rows. Each of
those exceptions is read from the store's pending-add records and
replaces records, and none of the three texts said what the client
does on a list that answered when it cannot read them.

The second review round of the pull request that carried the
amendment above (#976) raised it as a risk, and rust-ui-dev-02 put it
to this role (REPLY 01a2b25b): the client as built reads both records
after it has taken the list's endpoints, default and enabled states,
and where either read fails it stops there for that list
(`roster.rs`, `listed`), so it deleted no rows, un-held no identity
and acquired none. For the rows and the un-hold the client was built
so from the first (the clean-up rule's change, before 2026-12-24); the
acquisition was placed after the same two reads.

The body now says it, in decision 7 where the records' exceptions
stand, and decision 5's list of what "decision 7 has" names the case:
a list that answered while the client cannot read its pending-add
records or its replaces records is taken for what it says of the
endpoints, of the default and of which are enabled, and for nothing a
record could forbid. A record that cannot be read may name the id: an
old identity a replaces record names holds no lease while the record
names it, and an id a pending-add record names is no identity yet, so
acquiring on such a list could take a lease the record forbids, and
deleting or un-holding on it could take what the record keeps. The
next list that answers with both records read does each, so nothing
waits on more than the store being readable again.

It is not "a list that failed": what such a list says of the
endpoints, the default and the enabled states is taken and an identity
it names on after naming it off is opened again, neither of these
reading either record. One un-held this run whose id the list holds is
held again by a hold that reads the pending-add record and not the
replaces record: an id the pending-add record names is not held, so
while that record cannot be read the hold is refused and, where the
client's bounded queue of such holds takes it, tried again at each
later poll, and with nothing else refusing it the identity is held at
the first poll after the record reads again. An unreadable replaces
record does not delay it.

The sentence on the hold was corrected before this amendment landed,
on a review finding of the pull request that carries it (#978, F1): as
first written it said the hold read neither record, and the client as
built reads the pending-add record in it.

A reader who followed the texts above and met an unreadable record had
no sentence to follow; the one the exceptions already implied is the
one written, a refinement and no change of the decision. The
acquisition's half is pinned by a test of the client that lands with
this record
(`a_list_read_while_a_record_cannot_be_read_acquires_nothing_until_one_with_both_read`,
`cleaning.rs`): with an unreadable row in either record a list asserts
and leases nothing, and the next list read with both does. The running
Replace's exclusion of the amendment above still has no test of its
own, for the act's new identity; rust-ui-dev carries it by name. Not
decided here: how long a store may stay unreadable, and what
the client says of it, which are the store's own states (ADR-0060).

Propagation: decision 7, one clause; decision 5, one clause; this
note; the log row; the digest entry's 2026-12-24 bullet;
`human-client-ui.md` §13, the advertise bullet. The comment in
`roster.rs` that cites decision 5 follows in rust-ui-dev's change.
