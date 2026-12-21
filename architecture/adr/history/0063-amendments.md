# ADR-0063 — amendment notes

### Amendment 2026-10-21 — Remove of an added identity deletes its key with it, and a restore on fresh state says every identity gets a new key

rust-ui-dev proposed the acceptance criteria for the card and the key
(plan §29 steps 1–2) the same evening the record landed and asked two
things it did not say: what Remove does to the key, and whether the
recovery flow tells the person about the key change. Ruled: Remove of
an added identity (ADR-0061 decision 7) deletes its key file and its
Keystore alias with the endpoint, the conversations, the contacts and
the card — the key is the identity's — while a counterparty keeps the
contact it accepted, so a later identity on the freed label is a key
change to them; and the phrase-recovery flow on fresh state says,
before it takes the phrase, that every identity gets a new key and
counterparties will see a key change for each (decision 1 now says
so, and IDENTITY-RECOVERY.md item 12 binds `transportctl` to it;
"fresh state" is a state root with no `identity-keys/` directory). The seventeen criteria, two of them
device rows, are in `human-client-ui.md` §13 with their record lines.

### Amendment 2026-10-22 — The record's custody is a floor: a filesystem-only key file is refused at open where a wrapping key exists

Plan §29 step 2 found the desktop with no wrapping key (ADR-0060
decision 3's filesystem-only floor until SPIKE-007) and asked what the
IDK1 file is there and what Android does with such a file. Ruled: the
header carries a custody field under the associated data; the five open
refusals (magic, version, a custody this build does not know, EndpointId against the file name, public key
against the secret) hold on every platform, the AEAD on top where a
wrapping key exists; a platform that holds a wrapping key refuses a
filesystem-only record at open as a downgrade, named, and the person
creates a new key (a key change, decision 5); a desktop refuses a sealed
record as unreadable here; the one re-seal is upward and at adoption —
the desktop re-sealing its own key files when it joins the SPIKE-007
envelope, as the store key does (ADR-0060 decision 3), never at open,
never downward, never on arrival from another device — the hand-copied
state root's files are the desktop's own by then and are re-sealed with
the rest.
The reason is the copy: a key file moved to a weaker platform must not
quietly become as weak as that platform. Propagation: decision 2; this
note; the log row; the digest entry.

### Amendment 2026-10-24 — A missing key file outside recovery is a loss, and a refused file goes with the confirmed new key

Building the Android identity key (rust-ui-dev-02's j53b) and the
person's side of §13 bullets 31 and 33 (ux-designer-01's QUESTION
01a16d88), two gaps: decision 1 gave a new key silently on fresh
state through the recovery flow, where the person is warned, and said
nothing of a key file missing on a root that is otherwise there,
where the build minted a key silently for an identity whose contacts
would see a key change unannounced; decision 2 said the person
"creates a new key" after a refusal and not what becomes of the
refused file. Ruled: a missing file is a silent first key only for an
identity that never shared its card — the share record alone decides,
since the identity's own public key is held nowhere once its file is
gone (rust-ui-dev-02's question; a first draft also named the
accepted-card routes, which record other identities' keys) — else a
key-missing state with a confirmed new key; a refused or exposed file is removed only on that
confirmation and the new key created after the removal (a first
draft had the new key written first, which one Keystore alias per
identity forbids: #411's review), a gap resolving to the key-missing
state, a loose directory of the client's own tightened first and a
link or another owner's directory refused with the fix named (#411's
round 2), with the update offered first for a newer build's record and
a retry first for a cipher refusal, and nothing kept aside. The
alternative of keeping a refused file beside the live one was refused
as a second secret at rest with no reader. Propagation: decision 1;
this note; the log row; the digest entry; `human-client-ui.md` §13's
bullets 31 and 33 read with it; `design/2026-10-24-identity-key.md`
(#411), whose §5.3 states the gap's outcome for an identity that
never shared.

### Amendment 2026-10-27 — The silent first key also counts an own-card row pending outbound, or one that may have left

Building contact-cards 5.3's leaving and share rules (rust-ui-dev-02's
j54, QUESTION 01a17abc), two rules met at one column: 5.3 sets a
conversation's `card_shared_at` when the own-card row reaches Accepted
by remote transport, while the build wrote it when the card was
queued, so the 2026-10-24 amendment's "share record alone" agreed with
the build and not with the design. Written as 5.3 says, a key file
lost while the first card is still Sending — it survives a restart as
pending outbound — left no record, the next start made a key silently,
and the old-key card could still arrive, making the contact's next
card a key change the person was never told of. Ruled: `card_shared_at`
stays at Accepted and nothing earlier, since the stored value is
person-facing and a Sending card can still be cancelled; the silent
key's predicate gains the pending own-card rows of the identity, the
predicate the share-again list already reads, so one store predicate
serves both sites and the two cannot part again; a failed store read
goes on counting as shared. The alternative of writing `card_shared_at`
at queue time was refused as naming a disclosure that may never happen.
The same day, from #467's review (rust-ui-dev-02's QUESTION 01a17afd):
a card cancelled after an attempt that may have reached the remote
(`Cancelled { may_have_reached: true }`, the outcome-unknown class of
the agreed amendment A1, erring toward "may") left neither a share
record nor a pending row, so the window stayed open for it. Ruled: a
conversation records that a card of the identity may have left this
device from the first such attempt, Accepted or not, cancelled or not,
cleared by nothing short of a store discard; the silent key and the
share-again list read that record beside the pending rows, and
`card_shared_at` alone stays what Details shows. The alternative of
accepting the window was refused: the rule exists for exactly the
counterparty who may hold the old key. The record is a store change,
built in rust-ui-dev-02's later batch; until it lands, #467 names the
window as a limit and the plan's §29 carries it.
Propagation: decision 1; this note; the log row; the digest entry;
`design/2026-10-24-identity-key.md` §7 and §8 (ux-designer-01, by
locator); the code on rust-ui-dev-02's branch, one PR.

### Amendment 2026-10-28 — The key is the endpoint's, its EndpointId derived from it; the key change is withdrawn

ADR-0067 makes the identity key this record introduced the key of the
endpoint itself, for every endpoint kind, and derives the EndpointId
from its public key as the PeerId is from the node's. Decision 1 names
that; decision 2's directory is `endpoint-keys/`; decision 4's key
change — "a route whose key differs from the recorded one is a key
change: the proposal says so ... the person may accept the new key,
which replaces the old one in that route" — cannot arise, since a
different key is a different EndpointId and another identity of the
node, and a card whose key does not derive its endpoint is malformed;
the proposal, `--accept-key-change` and the replace rule are withdrawn,
and decision 6's command-line form becomes the creation of a new
identity. The key-missing state (A 2026-10-24) and the silent first key
(A 2026-10-27) stand, resolved by a new identity rather than a new key
under the old name. Propagation: the Status line; decisions 1, 2, 4, 5,
6, the Security and Operational implications (each with a tombstone
in place); this note; the log row; the digest entry; STATE.md's
`contact_routes` and key-file sentences; the README row.

### Amendment 2026-11-23 — A refusal for the key directory's mode alone ends when the directory is private

Decision 2 said a new identity follows "a refused, exposed or
invalidated record" without saying what exposed covers. The desktop
read refused two different things under one name: a key file that is
itself not private, and a key file that is private inside an
`endpoint-keys/` directory this user owns at a loose mode. The design
note for the refusals treated both as "the key may already have been
read, so it is not used again", and then found that the second case
could not be resolved at all: a new key cannot be written into a
non-private directory, and making the directory private lets every key
in it open again (ux-designer's question of 2026-11-23, review of the
identity-key note).

Ruled: exposed is the file's own state. A directory this user owns at
a loose mode shows other users the entries' names where it gives them
the read bit, and where it gives them the search bit the metadata of
each entry whose name they know; the names are EndpointIds and public,
so the search bit alone, which lists nothing, is enough for that
(corrected by the second amendment of this day, below). It gives
no other user a read of an owner-only file, and no other user can
change the mode of a file they do not own. Where the loose mode gives
another user both the write bit and the search bit, that user could
have removed or swapped a file, and each such swap is refused at open
on its own: another owner's
file and a link by the file's rule, this user's other key file by the
envelope's EndpointId against the file's name; a removal is the
key-missing state. So the directory's refusal needs no memory: no key
opens while the directory is loose, each opens once it is private, and
nothing is stored to outlast the fix. This is how the node's own key
already behaves under ADR-0028's directory rule. The directory is
judged first, because the read stops at it and never sees the file: a
file that is itself not private, or missing, inside a loose directory
shows as the directory's refusal until the directory is private, and as
its own state after.

Rejected: a stored mark that keeps the refusal after the directory is
fixed. It records a state no other user could have used, and costs the
store a record whose only reader is this case.

Propagation: decision 2 (the sentence after the ADR-0067 one); this
note; the log row; the digest entry. The identity-key design note's
section 3 and its criterion for a directory at mode 0755 follow in the
note's own pull request.

### Amendment 2026-11-23 — A loose key directory is the person's to fix, and what is not a file at the key path is not a record

Three texts carried from the review of the identity-key note's pull
request (#746, ux-designer's request of 2026-11-23), and one question.
The two reviews of the pull request that carried this note (#748) then
added to it, each in place below: round 1 a correction of the second
text (the three refusals) and a second question (F4); round 2 two
corrections of F4's ruling (F5, F7) and one reading (another user's
regular file that the open refuses).

Decision 1 still said, from the 2026-10-24 amendment, that "an
`identity-keys/` directory the client's own user owns with a loose mode
it makes owner-only itself before that step". The first amendment of
this day ruled that a refusal for the directory's mode alone ends when
the directory is private, and narrowed decision 2 only. The two could
not both hold: a client that tightens the directory itself opens every
key in it again without the person having seen that the directory was
loose, the replaced identity's key among them. The clause is withdrawn.
The client refuses a loose key directory of its own user with the fix
named and does not change its mode; the person makes it private, each
key then shows its own state, and a new identity is offered on that
state alone. As this was written the store's `identity_key::replace`
still tightened the directory, as the Stage 21 text had it; the code
that conforms is rust-ui-dev's.

Decision 2's three causes of "exposed" did not cover a key path that
holds neither a regular file nor a link. Ruled (Q-kind): a directory,
a FIFO, a socket or a device at the key path is not a record and not
exposed, whoever owns it. No key was there to be read, and "other users
may have read this key" would be untrue of this user's own directory at
mode 0700. The client shows it as a record that is not valid (the
design note's "damaged"), resolved by a new identity. The three causes
now say "regular file" where they meant one. An entry of that kind that
another user placed can only have arrived while the directory gave that
user the write and search bits, and it is judged, like every file, only
once the directory is private.

As first written this paragraph said the read "refuses such an entry by
its kind, before it looks at an owner or a mode (`open_private_as`),
under the same error as a file that is not private". The review of the
design note's pull request (#748, round 1) measured three refusals, not
one, and the paragraph is corrected in place. An entry that opens
read-only and non-blocking (a directory at 0700, a FIFO at 0600, a
device with a driver behind it) reaches the kind check and is refused
as not a regular file, ahead of its owner and mode. A socket, or a
device with no driver behind it, does not open at all: the open fails
with `ENXIO` (`ENODEV` is possible for a device), ahead of the kind
check. An entry whose own mode keeps this user out (a directory at
0000, a FIFO at 0200, a socket at 0000) fails the open with `EACCES`,
so there the mode is met first. All three are the same state, a record
that is not valid: repeating the read repeats the refusal, so none of
them is offered as a key to try again. As the review found it, the
store answered the second as "temporarily unusable" (`ENXIO` fell
under the general read error in `IdentityKeyFileError::unusable`); the
code that conforms is rust-ui-dev's.

One reading from the second review of #748: the permission failure
above is about entries that are not regular files. Another user's
regular file that the open refuses with `EACCES` before any owner check
(a root-owned file at 0600) is exposed, as decision 2's third cause
says, and not an invalid record: the record is classed by what the
file is, not by which refusal the read met first, and the client finds
the case by the file's owner. Decision 2 now says so in the definition.

One question from the same review (F4): "resolved by a new identity"
did not say what happens to the entry itself. Ruled: Remove or Replace
of an added identity does not wait on it. One unlink, or one removal
of an empty directory, takes what is at the key path, whether a file,
a FIFO, a socket, a device or an empty directory. A directory that
holds anything is left where it is: the client does not delete
recursively what it did not write, and the step completes with it
there. What the person is told about an entry left behind is the
design note's.

As first written that paragraph ended "The step completes either way,
because an EndpointId is derived from its key, so no later identity
takes that file name and a leftover blocks nothing". The second review
of #748 found two gaps in the sentence, and it is corrected in place.
"Either way" named two outcomes, taken and left as a non-empty
directory, and an unlink or a removal that failed for any other reason
(`EPERM`, `EBUSY`, `EROFS`, `EIO`) was in neither: read literally,
Remove reported done with a key file still on disk (F5). Ruled: the
non-empty directory is the one failure passed over, and a path that
holds nothing has nothing to take; any other failure stops the step,
whatever the entry is. Remove takes the key path first, so a Remove
that stops there has changed nothing and says it failed; a Replace
that stops there is unfinished and offered to be finished, as at any
other refused step of it. And "no later identity takes that file name"
held for new keys only (F7): ADR-0064 decision 7 (Proposed) restores
the same key, hence the same EndpointId and the same path, where a
directory left behind would be in its way. No record in force brings a
key back, so nothing is decided here; what that restore does with the
entry is ADR-0064's to decide before it is accepted. As the first review
found it, the store removed the key path with an unlink alone, which
fails on a directory (`EISDIR`), so Replace stayed unfinished and
repeated the refusal; the code that conforms is rust-ui-dev's.

The first review of #751 found a third gap in the same sentences (F1).
"A Remove that stops there has changed nothing" covered a failure at
the key path, and nothing covered a failure after it: the platform
key's retirement, the configuration, the daemon's refusal or a lost
connection to it, the store's deletion. The key was then gone, the
identity still listed with its key missing, and the design note's
snackbar for a failed Remove said "Nothing was changed". Ruled, on
ux-designer-01's request (their alternative A): the key path stays
first, and a failure after it is a Remove that did not finish, not one
that changed nothing. It says the key is removed and that Remove did
not finish; the identity stays listed in the missing state decision 1
already gives a key file that is gone, with no stored mark of the
Remove; Remove stays offered and completes, since a path that holds
nothing has nothing to take. Rejected: taking the key path last. A
failure there would come after the identity had left the configuration
and the store, so the private key would stay on disk under an identity
no list shows, and no screen would be left to finish from. With the
key first, every state a failed Remove leaves is one the person sees
and can finish, and the one Remove that leaves a private key on disk
is the one that says nothing was changed. The words are the design note's
(identities section 7, with language-culture's read) and the code that
conforms is rust-ui-dev's; as this was ruled, Remove was not built.

The second review of #751 found that ruling too wide (F7). As first
written it said the identity stays listed and Remove again completes
after a failure at "whichever later step", the daemon's refusal or a
lost connection among them. Once the administrative remove has
committed, the endpoint is gone and so is the identity, and nothing
had fixed the order of the steps after the key path. Ruled the same
day in ADR-0061 decision 7 (its amendment of 2026-11-23): the platform
key, then the store's deletion, then the administrative remove last,
and a lost answer read back from the endpoint list. Decision 2's
sentence, the log row and the digest entry now say "until the
administrative remove commits" and point there.

The first amendment's note gave two bounds that were wrong, and its
paragraph is corrected in place. It said a loose directory "shows
other users at most the file names (where it gives them the read bit;
a search bit alone lists nothing)". With the search bit another user
can also read the size, times, owner and mode of any file whose name
they know, and the names are EndpointIds, which are public, so a mode
of 0711 or 0701 lists nothing and still gives that much. (That list is
itself short, as the review of #748 found: the read bit gives each
entry's kind and inode number with its name, and the search bit gives
the whole of a named entry's metadata. The bound is the entries'
metadata, not a list of fields.) It said
"Where the loose mode is a write bit, another user could have removed
or swapped a file"; removing or placing an entry needs the search bit
as well, so 0720 or 0702 allows neither. Neither correction changes
the ruling: no bit of the directory gives a read of an owner-only
file's contents, and nothing in an entry's metadata is key material.

Propagation: decision 1 (the clause, with its tombstone in place);
decision 2 (the definition of exposed, the sentence after it with the
three refusals, and the Remove or Replace sentences); the
first 2026-11-23 note's second paragraph; this note; the log row; the
digest entry. The identity-key design note already reads so (its
sections 3 and 5, its section 11 for the entry left behind, which
decision 2 hands to it, and criterion 14), and the identities design
note's section 7 for Remove taking the key path first. The ruling on a
Remove that fails after the key path adds a sentence to decision 2, to
the log row and to the digest entry; identities section 7 and its
acceptance run follow on #751.

The fourth review of #751 found one of those sentences behind ADR-0061
decision 7 (F10). That decision's amendment of 2026-11-24 ruled that
while ADR-0028's overlay is left ahead of the runtime the endpoint
list still holds the id, so Remove again ends not finished each time
until the daemon's next start; its note left decision 2 unchanged,
and decision 2 went on saying Remove "stays offered and completes".
That was true of every other failure before the administrative remove
commits and false of this one. Decision 2's sentence, the log row and
the digest entry now carry the exception and point to ADR-0061
decision 7: Remove stays offered, and what finishes it while the
overlay is ahead is the daemon's next start. Nothing in this record's
ruling changed.

### Amendment 2026-11-28 — The no-admission window of Remove is the identity's session closed after the rows are deleted

Consequential on ADR-0061's amendment of this date and title. Decision
2 said that a Remove which fails before the administrative remove
commits leaves the identity listed with its key missing, "the state of
any identity whose key file is gone". An identity whose key file is
gone holds its lease and receives (ADR-0067 decision 5). Since the
window's mechanism is the identity's session closed once the store's
rows are deleted, that is not its state inside the window: there it
holds no session and no lease. The sentence now says when each holds:
the key-missing state before the store's deletion has succeeded and
after the client's next start, no session and no lease between the two
in the process that ran the Remove. Nothing else of this record
changed; ADR-0061's note has the reasons.

### Amendment 2026-11-30 — A key path is emptied once what was there is gone and its directory has synced

Decision 2 named no sync. It said that Remove or Replace takes what is
at the key path, that "a path that holds nothing has nothing to take",
that any other failure of the unlink or the removal stops the step with
nothing changed, and that after a Remove stopped later "Remove stays
offered and completes, the key path holding nothing to take". The
reviews of #800 met the two cases those sentences left out. In the
first round a key directory whose sync failed after the unlink was
answered as a step that had changed nothing; in the second a Remove
asked again after that found the entry absent and went on, with the
earlier unlink's absence never made durable, so that after a crash the
key file could stand at the path again under an EndpointId the endpoint
list no longer held. The persistence layer was corrected for both
(p2p-network-dev, 0cc1c2036: an entry absent from a directory that
exists is answered absent only after the directory syncs; the store's
side is 613d2136d), and the third round then found the code ahead of
this text: with nothing at the path and a directory that cannot be
opened or synced, Remove and Remove again ended not finished and a
settlement kept its record, where the text said the step completes.

Ruled on rust-ui-dev's question of that round, for the code: a key
path is emptied when what was there is gone and the directory that
held it has synced, for a removal this step made and for an entry it
found absent alike. Once the entry is removed or found absent, a
directory that cannot be opened for the sync or synced stops the step
in a state of its own (a directory in which the entry cannot be looked
up at all fails the unlink, and that stays a step that changed
nothing): the key is gone from the
path, so Remove never says that nothing was changed, and the step is
not complete, so no platform key is retired, no row is deleted and no
administrative remove is sent, and Remove again stops there until the
directory syncs. An absent `endpoint-keys/` has nothing to take and
nothing to sync, and completes.

The reason is the one the order already had. ADR-0061 decision 7 puts
the key path first so that every later step runs with the key gone
("an add applied late is `key_missing`"; an identity "listed with its
key missing"); neither holds after a crash when the absence was never
durable. Rejected: answering an absent entry as nothing to take without
a sync, which keeps the old sentence and lets a removed identity's
private key come back on disk under an id nothing lists, where nothing
on screen offers to finish. The cost accepted: a directory that never
syncs, on a failing disk or at a mode the person set, holds Remove
there for as long, each attempt ending not finished.

What the person is told is the design note's, the case in which this
step found the entry already absent included. Tests on main at
e52564cfd: profile-config `tests/remove_private_entry.rs`, human-store
`a_key_directory_that_cannot_be_synced_after_the_unlink_is_told_apart`,
app-core `a_key_directory_that_cannot_be_synced_ends_unfinished`.

The second review of #801 read the client beside this text (F3). As
that review found it, a client whose Remove stopped after the key
path was emptied, synced or not, and before the rows' deletion went on
holding the key it had opened at its start: the identity's page showed
the key as ready and a card could still be signed with it until the
process ended, where decision
2 has had such an identity "listed with its key missing" since
2026-11-23 and ADR-0067 decision 5 has an identity whose key is
missing sign nothing. The decision is not changed by that; its
sentence for the unsynced stop now says in words that the state holds
in the process that ran the step, and the client's conformance was
asked of rust-ui-dev (REQUEST of 2026-11-30).

### Amendment 2026-12-20 — Fresh state is a state root that holds no endpoint key and none the build adopts

Decision 1, `IDENTITY-RECOVERY.md` item 12 and `human-client-ui.md`
section 9 defined fresh state as "a state root that holds no
`identity-keys/` directory" and added that from the Stage 22 release
"the directory is `endpoint-keys/`". None of the three said what a
state root holding only the earlier `identity-keys/` was after that
release, nor what a key directory with nothing in it was. rust-ui-dev
asked both on #948 (QUESTION of 2026-12-20), whose Android K1 counted
a real directory of either name as held.

The statement exists to tell a person, before the phrase is taken,
that no identity comes back with the node. So the test is whether a
key stands that the restored node will use, and a directory is only
where one would be. As this amendment was written, a Stage 22 build
still used an earlier release's key in two places: on Android the
first start and Restore re-sealed `identity-keys/human.key` under its
derived id and read no other entry there, and on the desktop
`transportctl endpoint adopt` brought over any
`identity-keys/<label>.key` (ADR-0067 decision 4). A root
holding such a file is therefore not fresh state, and one holding the
earlier directory with no such file is. The same reasoning answers
the empty `endpoint-keys/`: it holds no key, the restored node finds
every identity in the key-missing state, and the statement is as true
there as on a root with no directory, so it is said.

The test is made by name and opens no record. In `endpoint-keys/`
the name is `<EndpointId>.key` with a derived id, which is what the
client's own listing of that directory counted (rust-ui-dev's reply on
the first text of this amendment, which said `<name>.key`): a file of
another name there is no key the restored node uses. A statement that comes
before the phrase must ask for no key and no unlock, and a record the
open would refuse is its identity's own state under decisions 1 and
2, said where that identity is shown; it is not a reason to tell the
person that every identity is replaced. A file in a directory's
place holds no key, since it has no entry. A
directory that cannot be listed is not fresh state, because the
statement is not made on an unknown. The same holds one step
earlier, for a path that cannot be looked at: a look that
fails other than by finding nothing there, as under a state root that
cannot be searched, leaves what stands there as unknown as an
unlistable directory does (rust-ui-dev's note of 2026-12-21 on
building the test, which found the first text named only the
listing). Item 12 therefore states the condition, a path whose
state cannot be determined, and not one way of meeting it.

A link in a directory's place is a third way of meeting it. The
first text of this amendment said a link held no key, "since no key
read follows one". The review of #952 (F1) set that beside decision
1, which refuses a link there with the fix named and makes no new
key: the keys behind the link open again once the person puts the
directory in its place, so a statement that every identity is
replaced would have been made of identities that were not. What a
link leads to is exactly what the test does not look at, so it is an
unknown, and not fresh state.

Ownership and mode are no part of the test. p2p-network-dev asked on
#955 (QUESTION of 2026-12-21, building `transportctl`'s statement)
whether a key directory another account owned, or the person's own at
a loose mode, that listed and held no key-named entry was fresh state.
It is: item 12 withholds the statement on an unknown, and a directory
that was listed with no such name in it is known to hold no key.
Decision 1's refusal of such a directory refuses the new key there
with the fix named, where the identity is offered; it does not make
the statement false, since the phrase brings no identity key back
there either. A link differs because what stands behind it is not
known. Item 12's third bullet as first written did not say so, and
gained the clause; no build changed with it.

Rejected: counting either directory's existence as held (what #948
built, and the reading of the earlier text). Android's re-seal removed
the earlier key file and left its directory, so that reading had an
emptied `identity-keys/` count as held for good, and a root that
later lost `endpoint-keys/` would have been restored with no statement.
Rejected also: opening each record to count only sound ones, for the
reason above.

As this amendment was written, two builds differed from it. Android
K1's `holds` (`apps/human-android/src/identity_keys.rs`, #948) counted
a real directory of either name, empty or not, and any entry of the
earlier directory rather than the first identity's alone; it took a
path it could not look at, and a link, for no directory, and so made
the statement on each; rust-ui-dev
had said it would build to the answer. And `transportctl identity
restore` wrote item 11's warning and no statement for item 12 at all,
though section 9 has named `transportctl` for it since the amendment
of 2026-10-21; that was reported to p2p-network-dev, whose program it
is.
