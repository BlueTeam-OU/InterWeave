# An identity whose key cannot be used, and a new key — desktop and Android

Status: proposal, 2026-10-24. Its two product rules, what happens to
the refused file and when a missing file is a loss, are architect-cto's
DECISION 01a16d8a (§12), which amends ADR-0063 decision 1.

Revised 2026-11-22 for ADR-0067 decision 5 (architect-cto's REQUEST
01a202c7, job j159), in two parts. **Part 1, this revision, is the
interim for the first Stage 22 batch**: a key is the identity, since
the EndpointId derives from it, so no key can be made under an
identity that exists, and the build's store answers every new key
with a refusal. From the Stage 22 release no kind of §3's table offers
Make a new key; each keeps its explanation, and the screen says in
its place that this identity cannot get a new key (`KeyNoNewKey`). A
missing key file is always the "missing" state: the silent first key
is withdrawn (§7). The key folder is `endpoint-keys/` (ADR-0067
decision 3). **Part 2**, the replacement of such an identity by a new
one (plan §30 steps 1–3), is the new §5; its four questions are
ruled by architect-cto (REPLY 01a20525, §12), and its two bounds are
answered (§12, Q-bound, 2026-12-01); it is built once an
identity can be created and removed, and until then part 1 stands.

What part 1 adds, changes and retires (§10):

- added: `KeyNoNewKey`;
- changed: `KeyNewerVersion` (no "if you make a new key"),
  `KeyCannotShare` and `KeyCannotShareHere` (no time when the key
  works again; language-culture-en's pass, 6257df7c8), `KeyDirUnsafe`
  (it asks for a folder that gives no permissions at all to any group
  or any other user, and it says InterWeave does not use any key kept there,
  not "the key", since the folder may hold none; 2026-11-23), `KeyNotNowAgain`
  (not "the key", for the same reason; 2026-11-23), and, in
  `design/2026-10-19-android-identity.md`, `IdR1NewKeys` (a new
  identity, not a changed key);
- retired from the build, with §5 (withdrawn): `KeyMakeNew`,
  `KeyNewTitle`, `KeyNewBody`, `KeyNewOld`, `KeyNewOldNewer`,
  `KeyNewPending`, `KeyNewConfirm`, `KeyMaking`, `KeyMade`,
  `KeyShareAgainTitle`, `KeyNewFailed`, `KeyNewFailedGone`.

What part 2 adds and changes (§10): added `KeyReplace`,
`KeyReplaceTitle`, `KeyReplaceBody`, `KeyReplaceRemoves`,
`KeyReplaceCarries`, `KeyReplaceKeepsList`, `KeyReplaceTurnsOff`,
`KeyReplaceListOver`, `KeyReplaceOldNewer`, `KeyReplacePending`,
`KeyReplaceChannels`, `KeyReplaceDesired`, `KeyReplaceConfirm`,
`KeyReplacing`, `KeyReplaced`, `KeyReplacedTrustNotCarried`, `KeyReplacedBy`, `KeyReplacedByUnknown`, `KeyReplaceFailed`,
`KeyReplaceUnfinished`, `KeyReplaceTrustFull`, `KeyReplaceTrustFullRemove`,
`KeyReplaceTrustFullOutside`, `KeyReplaceTrustFullInherited`, `KeyReplaceFinish`,
`KeyReplaceFinishTitle`, `KeyReplaceUnknown`, `KeyReplaceNewKeyMissing`, `KeyReplaceOpenNew`,
`KeyReplaceNewRemove`, `KeyReplaceNewUnknown`, `KeyReplaceRefused`, `KeyReplaceNeedsName`, `KeyReplaceStaysOff`, `KeyCannotShareOff`, `KeyShareAgainDone`; brought back changed: `KeyShareAgainTitle`; reused
unchanged from `design/2026-11-04-identities.md` §7: `IdentityRemoveLoses`,
`IdentityRemoveKey`, `IdentityRemoveMayHaveReached`,
`IdentityRemoveOthersKeep`. The other retired keys stay retired.

Asked by rust-ui-dev-02 (REQUEST 01a16d84, job j51), for the two
criteria of `human-client-ui.md` §13 that have no person-facing design:

> a key file whose custody field says `filesystem-only`, opened where a
> wrapping key exists, is refused at open as a downgrade, named, the
> client offering to create a new key; a sealed record on a desktop is
> refused as unreadable here […]

> a device row: with the wrapping key removed (a Keystore
> invalidation), the client says the identity has no key and offers to
> create one, and after creation the counterparty sees a key change
> (ADR-0063 decisions 2 and 5)

Read here as: whenever an identity's key file is refused at open, for
any of ADR-0063 decision 2's reasons, the person is told which kind of
refusal it is, what it stops, and what they can do; and making a new
key is one confirmed action that says, before it is taken, that their
contacts will see a key change. (That second half held until the
Stage 22 release; from it no new key is made under an identity, see the
revision above.)

Owner of the design: ux-designer. The words are language-culture's:
§10 names each string, where it shows and what it must say, its text
language-culture-en's English. Built by rust-ui-dev
in `crates/human/` and the apps. It extends
`design/2026-10-21-contact-cards.md` (called "cards" below): the
identity's card page (cards §5.2), the list of identities (cards §5.1),
the share sheet (cards §5.3) and that note's §8 conventions (focus,
reading order, TalkBack's blocked precondition) apply unchanged unless
this note says otherwise.

## 1. What the key does today, and so what its loss stops

The identity key signs the identity's card and nothing else (ADR-0063
decision 5): it encrypts nothing, authenticates no message and grants
no trust. So an identity without a usable key can still send, receive
and read every conversation; what it cannot do is **share its card**.
That is the only thing this state blocks, and the design says so,
plainly and without alarm: a person who reads "your key cannot be used"
must not think their messages stopped or became unsafe.

A new key matters to other people. Until the Stage 22 release, a
contact who accepted this identity's card held its old key; the next
card they received carried the new one, and their client showed it as
a key change — "this might be someone else". ADR-0067 decision 5
withdrew that key-change proposal.

From the Stage 22 release (ADR-0067 decision 5) the key is the
identity: the identity's EndpointId derives from its public key, so a
different key is a different identity, which a contact sees as another
identity of this person's device, never as a changed key. A key that
cannot be used is therefore never replaced under the same identity.
The way out is a new identity, whose card the person shares again
(§5, part 2); until that is built, the state offers nothing beyond
Try again where Try again can help (§3).

## 2. The person's goal

To share their card again — or to understand why they cannot, and
whether doing something about it costs anything. They did not cause
the state and may not know a key exists; most never will, until this.

## 3. The state: a key that cannot be used

The client checks an identity's key when it opens it: at start for the
identity in front, and for every held identity when the list of
identities (cards §5.1) is shown or the identity comes in front.
Opening asks the person nothing (ADR-0063 d. 2: the Android wrapping
key is `background-compatible`). A refusal puts that identity in this
state until a key opens. Nothing is shown before a
refusal: an identity whose key opens has no line about it.

Each refusal is named by its kind, in the person's terms, never by the
error's name. A refusal comes from one of two places: the file read
(`IdentityKeyFileError::Read`, from `read_private_within`, before
the record is parsed) or the record (`IdentityKeyError`); both are
mapped here, and nothing else refuses at open:

| kind | refusal | platform | reason line | actions |
|---|---|---|---|---|
| no longer usable here | `Cipher(KeyInvalidated)`, `Cipher(KeyUnavailable)` | Android | `KeyLostDevice` | none; `KeyNoNewKey` |
| protected less than this device requires | `CustodyDowngrade` | Android (any platform with a wrapping key) | `KeyBelowDevice` | none; `KeyNoNewKey` |
| sealed by another device | `SealedUnreadableHere` | desktop | `KeyOtherDevice` | none; `KeyNoNewKey` |
| possibly a newer version's | `UnsupportedVersion(v)` with `v` above this build's version; `UnknownCustody` | both | `KeyNewerVersion` | none; `KeyNoNewKey` (the reason line names the update) |
| damaged | `NotARecord`, `Truncated`, `UnsupportedVersion(v)` with `v` below this build's version, `EndpointMismatch`, `KeyMismatch`, `Cipher(Unauthentic)`; the read's `TooLarge`, and its `Read` with `InvalidData` (bytes that are not text) or a permission refusal of a file this user owns while `endpoint-keys/` is a directory this user owns (a file its owner cannot read; a permission refusal of another user's regular file is "not protected", below: the client tells the two apart by the file's owner, which it looks up itself, since the open fails before the read looks at the owner); and any refusal of a key path that holds neither a regular file nor a link (a directory, a FIFO, a socket or a device file in the key file's place), whoever owns it (Q-kind, §12). Which refusal such a key path gets depends on the entry: one that this user can open is refused by its kind as `NotPrivate`, before the read looks at the owner or the mode; one whose own mode refuses this user is a permission refusal, "damaged" too whoever owns it, since it is not a regular file; and a socket, or a device file with no driver behind it, fails the open itself (`ENXIO` or `ENODEV`), which the client must tell apart from the I/O errors of "temporarily unusable" | both | `KeyDamaged` | none; `KeyNoNewKey` |
| not protected | the read's `NotPrivate` for the file (a regular file readable or writable by another user, a link, another user's regular file), and the read's permission refusal of another user's regular file (a root-owned 0600 file, for example). The read reaches the file only after `endpoint-keys/` is private; while the folder is loose, the kind is "key folder not safe" (below) | both (in practice the desktop) | `KeyExposed` | none; `KeyNoNewKey` |
| key folder not safe | the read's `NotPrivate` for an `endpoint-keys/` that is a link or not a directory at all; and any read refusal while `endpoint-keys/` is a directory another user owns, which the client checks itself, since the read judges the directory's mode and not its owner (a root-owned 0700 directory reads as a permission refusal); and the read's `NotPrivate` for an `endpoint-keys/` directory that this user owns and whose mode is loose (any permission for its group or for other users, 0711 and 0701 among them, though no other user can list a folder at either mode), whatever files it holds. The read stops at the directory and never reaches the file, so the person fixes the folder first. Try again then shows the file's own state: the key opens, or the page shows the file's kind ("not protected", "missing" or any other) (Q-loose, REPLY 01a207c7: a private key opens again once the folder is private, and nothing outlasts the fix) | desktop (Android's is the app's own) | `KeyDirUnsafe` | Try again, after the person fixes the folder |
| temporarily unusable | `Cipher(Platform)`; the read's `Read` for any I/O error but those in the "damaged" row and an other-owner directory | both | `KeyNotNow` | Try again |
| missing | no file (§7) | both | `KeyMissing` | none; `KeyNoNewKey` |

The client must tell these read refusals apart. `open` gives the
read's refusal as `IdentityKeyFileError::Read` with its cause
(`TooLarge`, `NotPrivate`, `DirUnsafe`, or the I/O error's kind). The
client finds out for itself what the table needs beyond those causes:
the kind and the owner of the entry at the key path, the owner of the
folder, and the `ENXIO` or `ENODEV` of the "damaged" row. A permission
refusal at the open carries neither the kind nor the owner of the
entry. The kind is judged before the owner: an entry that is not a
regular file is "damaged", whoever owns it. The error's shape is
rust-ui-dev's.
A refusal that persists on every attempt is never "temporarily
unusable", since Try again would repeat it for ever.

`Random` is not an open refusal: it can only fail the making of a key
(§5.4, failed). `UnknownCustody` carries no byte, so the client cannot tell a
future custody from a damaged one; the "newer version" line says only
that a newer version *may* read it, which is true of both. A version
below this build's was never written by any release, so it is damage.
"Not protected" offers no way to tighten the file's permissions: the
key may already have been read, so it is not used again (architect-cto's,
§12); from the Stage 22 release only a new identity (§5) shares
a card again. "Not used again" applies when the client refuses the
key file itself, not its folder: a loose directory this user owns,
over a private file, never lets another user read the file. It lets
other users list the folder's entries (each file's name, kind and
inode number), if it gives them the read bit, and see what `stat`
says of each file whose name they know (its size, times, owner, mode
and the rest of its metadata, never its contents), if it gives them
the search bit. With the search bit alone (0711, 0701), they can list
nothing, but the names are EndpointIds, which are public, so they can
still see each file's metadata; none of it is key material. If the directory gives another user both the write bit and
the search bit, a file that was swapped is refused at open by the
checks on the file itself, and a file that was removed is "missing";
the write bit without the search bit (0720, 0702) lets another user
neither swap a file nor remove one. The person sees
each result only after the folder is private (REPLY 01a207c7;
ADR-0063, second amendment of 2026-11-23). A private key
file in a loose directory opens after the folder is made private,
never while the folder is loose. When the folder is private, a key
file that is not private is refused by its own check, and is not
used again (Q-loose, REPLY 01a207c7).

Every reason line is followed by the same consequence line,
`KeyCannotShare`: messages are not affected, and its card cannot be
shared; it names no time when the key works again, since for most
kinds it never does.

While the identity is off (cards §5.2's Turn off, a replacement's
step 5, or the configuration; cards §5.7.6), the consequence line is
`KeyCannotShareOff` instead (2026-12-07, j265): the identity cannot
send or receive because it is off, and its card cannot be shared.
`KeyCannotShare`'s "You can still send and receive messages" is false
there (found in the desktop run of acceptance 47, on a replaced first
identity), and a person who reads only that the key blocks sharing,
on an identity that sends nothing, is left to guess why (Nielsen's
heuristic 1, visibility of system status). The line says that being
off, not the key, is why nothing is sent, and that the key is why the
card cannot be shared; it does not name Turn on, which the overflow
offers where it applies (cards
§5.2). Wherever this note places `KeyCannotShare` on §4.1's block, in
the text, in §8's table and in §9's checks, `KeyCannotShareOff` stands
in its place while the identity is off, in the same position and read
in the same order. The page shows the line for the state the identity
is in when the block is drawn, and draws it again when a Turn off or a
Turn on ends while the page is open; the line is text, not a stop of
its own, and the change takes no focus and is not announced:
`ConfirmIdentityOff` or `ConfirmIdentityOn` announces the change. The
share sheet's `KeyCannotShareHere` (§4.3) names no message and is the
same in both states.

For every kind but "temporarily unusable" and "key folder not safe",
whose Try again can still open the key, `KeyNoNewKey` follows
`KeyCannotShare`: InterWeave cannot give this identity a new key, so
the person is not left looking for a control that does not exist.
It promises no later version and names no implementation term (no
"EndpointId", no "derived"). For "possibly a newer version's" the
reason line has already named the one way the key may come back, an
update; `KeyNoNewKey` follows it all the same, since nothing else
here can help. Part 2 adds the offer of a new identity after it
(§5.1).

## 4. Where the state is shown

Three places, and no others: not on Chats, not as a notification, not
in a conversation. The one thing it blocks is reached through these.

### 4.1 The identity's card page (cards §5.2)

Where the page shows the identity's fingerprint (`human-client-ui.md`
§13: beside the PeerId), it shows instead a block:

- the heading `KeyStateTitle` ("This identity's key cannot be used"),
  with the warning icon before it, in `error`;
- the reason line of §3's table, then `KeyCannotShare`, then, for
  every kind §3 gives it, `KeyNoNewKey`;
- for "temporarily unusable": **Try again** (`TryAgain`, filled
  tonal) alone;
- for "key folder not safe": the reason line is `KeyDirUnsafe`, and
  under it, on a line of its own, `KeyDirUnsafePath` ("Folder
  location: {path}"), the path isolated (left to right, never translated),
  selectable and copyable as `human-client-ui.md` §11 asks of an exact
  identifier; the path appears nowhere but under `KeyDirUnsafe`,
  wherever that line shows (here and in the share sheet, §4.3). Then **Try again** (`TryAgain`,
  filled tonal) alone. Try again opens the key once more, as in §6, and whatever
  the folder then holds decides the state: the old file opens, or is
  refused by its own kind, or is missing (and §7 applies); the person
  is not told to keep or move the files;
- for every other kind: no action. The block ends with `KeyNoNewKey`,
  and the page's own controls (Save, Back) follow it. Until the
  Stage 22 release these kinds offered **Make a new key**
  (`KeyMakeNew`); from it none does, on either platform (ADR-0067
  decision 5).

The fields stay editable and **Save works**: the card is signed when it
is shared, not when it is saved, so editing it needs no key. (The build
of 2026-10-24 refuses Save with `NoIdentityKey`; that refusal goes.)

### 4.2 The list of identities (cards §5.1)

The identity's row gains a third line, `KeyStateRow` ("Key cannot be
used"), after the warning icon, in `error`. The icon and the words
carry it; the colour only repeats them. The row opens §4.1 as before.
A partly removed identity's row shows `IdentityPartlyRemoved` in the
line's place, and no icon of this note, while identities §7 says.

With one identity there is no list: the menu's Your card opens §4.1
directly, so the state is one tap from the menu either way.

### 4.3 The share sheet (cards §5.3)

Opened while the conversation's identity is in this state, the sheet
keeps its title and its "as {identity}" line, and replaces the preview
and the note (cards §5.3) with the reason line (for "key folder not safe",
`KeyDirUnsafe` with `KeyDirUnsafePath` under it, as in §4.1, since
the reason refers to the location shown) and `KeyCannotShareHere`
("You cannot share your card without this identity's key").
The primary becomes **Open your card** (`KeyOpenCard`), which opens
§4.1 for this identity; Cancel stays; Edit your card is not offered
(it is the same page). Share is never shown disabled, as cards §5.3
keeps for every state.

This state wins over cards §5.3's "no name yet": with neither a key
nor a name, the sheet shows this state, since Open your card leads to
the page where the name is added too, and a name alone would not make
the card shareable.

From §4.1, after Try again opened the key (§6), Back returns to the
sheet, which then shows the state that cards §5.3 gives the card: the
preview and Share as usual when the card has a name, or No name yet
with Add your name when it has none (cards §5.7.6); in every other
case Back returns to the sheet in this state. After Try again opened
the key, focus goes where cards §5.3, "Focus when the sheet opens",
puts it for the state the sheet now shows, and so never to Share
(cards §5.2's rule for a sheet control that is no longer shown). The sheet does not show
`KeyNoNewKey`: Open your card leads to the page that says it. The offer in an empty
conversation (cards §5.3) stays: it opens this sheet.

## 5. Replace with a new identity (part 2)

Status: part 2, 2026-11-22. Q-link, Q-list, Q-trust and Q-carry (§12)
are ruled by architect-cto (REPLY 01a20525), all four yes with
conditions, written below; the store's text for the link and the
list, and the ADR amendments, are architect-cto's supply on the j185
batch, not this note's. The list's bound and what the step does at
the trust overlay's row bound are Q-bound's two answers (§12,
2026-12-01): §5.2 and §5.3 say what the person sees at each, and
acceptance 33 and 35 check them. On 2026-12-02 §5 was brought to
architect-cto's eight rulings (REPLY 01a237a6-be74) on the sentences
rust-ui-dev-02 found the build could not meet as written (QUESTION
01a237a3-cc32); each changed place cites its ruling by number. Part 2 is built with plan §30 steps 1–3,
once an identity can be created and removed through the administrative boundary (ADR-0061
decisions 2 and 7). Until then, part 1's interim stands: `KeyNoNewKey`
and no action (§3, §4.1). From the Stage 22 release this replaces the
Stage 21 "Make a new key", which git history keeps (ADR-0067
decision 5: a new key is a new identity).

The person's goal is unchanged (§2): to share a card again. Under
ADR-0067 that means a new identity, which contacts see as a new
contact, so the flow has to say four things before it is confirmed:
who gets what, that messages to the old identity stop reaching them,
what the new identity takes from the old one (the people it trusts
and a copy of its contacts), and what happens to the old identity.
The rulings' common reason (REPLY 01a20525): a replacement is the
person's own confirmed act saying the new identity takes the place of
the old one, so what the old one held about other people may follow where the
confirmation says so; nothing about the old identity itself follows,
not its key, its EndpointId, its route or its messages (ADR-0061
decision 9).

### 5.1 Where it is offered

On §4.1's block, after `KeyNoNewKey`: **Replace with a new identity**
(`KeyReplace`), filled tonal (Save stays the page's one filled
button), for every kind that shows `KeyNoNewKey`. For "temporarily
unusable" it is a text button after Try again, and `KeyNoNewKey` is
not shown: Try again comes first, as the Stage 21 design had it. It
is never offered for "key folder not safe", where the person fixes the
folder and the key can open again (§4.1); a loose `endpoint-keys/`
that this user owns is of that kind, whatever files it holds
(Q-loose, §3). A new key cannot be minted into a loose folder
(Q-dir), and Replace does not change the folder's mode: the page
names the folder and the person makes it private, as for every other
folder that is not safe. When the person then chooses Try again, the
page shows the file's own state, and for every kind that shows
`KeyNoNewKey` ("not protected" and "missing" among them) it offers
Replace.

With one identity held there is no Your identities list, and §4.1's
page is the one the menu's Your card opens (§4.2): Replace is offered
there as on any §4.1 page, and its dialog opens over that page
(rust-ui-dev-02's Q9, REPLY 01a23fd1-8598). §5.4 says where the result
is shown.

It is offered nowhere else: not in the share sheet (§4.3, whose Open
your card leads here), not in the list of identities (§4.2's row opens
this page). It replaces part 1's no-action state and changes nothing
else in §3 or §4.

It is not offered on an added identity that has no card: step 1 makes
the new card from the old card's name and photo, and a settle makes
the alias from that name (§5.3), so there is nothing to take them
from. An added identity has no card when a Remove, or step 5 of a
replacement, deleted its rows before the device removed it
(identities §7). It has none after a restart too, when nothing stored
says that it was being removed or had been replaced; Remove is its way
on. It
also has none when its card was never written (identities §6.2). The same holds for the first identity
while it has no card to take a name from, because its card was never saved
(rust-ui-dev-02's Q10, REPLY 01a23fd1-8598); on Android
that is a first identity made at onboarding whose card page has not
been saved since (#851's phone run, QUESTION 01a24d57-073c). Such a
page shows the block as part 1 does, with no Replace. For
"temporarily unusable", the block shows Try again and no
`KeyNoNewKey`; otherwise it shows `KeyNoNewKey`. Where the page
allows Save, it also shows a line in Replace's place saying
that a saved name brings Replace (`KeyReplaceNeedsName`, 2026-12-07,
j258): text, not a stop of its own, after `KeyNoNewKey`, or after Try
again for "temporarily unusable", where Replace would be. The line
shows exactly where the card has no name and this client would offer
Replace on this page if the card had a name. A Save of a name closes
the page in the same way as any valid Save, and focus goes where
cards §5.2 puts it. When the page is opened again, Replace stands
in the line's place. Where Replace is held back because the client
cannot yet finish a replacement (below), the page shows no such line,
and a page in the span of a Remove, where Save is not allowed, shows
none either. Without the line, the page reads as a dead end while a
Save is the way on, as the share sheet's
`ShareCardNoName` already says for sharing (cards §5.3); the
consistency and the visible way on (heuristics 4 and 1) are the
evidence, and no person has been watched on this page. Once the
person saves a card on it, which the page allows
outside the span of a Remove (§4.1; identities §7), Replace is offered
as above, in both cases: after a restart the client cannot tell a card
that Remove or step 5 deleted from one never written, and a mark that
told them apart would be a stored mark of a removal, which ADR-0061
decision 7 rules out. A Replace pressed then is a new replacement of
that identity, confirmed in §5.2's dialog, with its own record: it is
not the third identity that §5.3 refuses, which is a cut replacement
made again without its record (Q-link). Where the identity had been
replaced already, the person then holds three identities, the new
one of each replacement and this one, until it is removed.

**Where a client cannot yet finish a replacement, it does not offer
one** (architect-cto's ruling 6, REPLY 01a237a6-be74). Replacing the
first identity ends by turning it off (§5.3 step 5), and a client that
then starts with the first identity off must still open as the new
one. On the desktop, Replace is therefore not offered on the first
identity until identities §7's Turn off and a start with the first
identity off are both built there (plan §30 records the desktop's
start refused while the first identity is off); until then that page
shows part 1's interim, `KeyNoNewKey` and no action (§3, §4.1), and an
added identity is offered Replace as above. On Android, step 1 makes
the new identity as Add does there and step 5 removes an added one as
Remove does there (plan §30 step 3, Android's half), so Replace is
offered on Android only once both Add and Remove are built in the
Android app, and on the first identity only once Turn off and a start
with the first identity off are built there too, as on the desktop.
Until then part 1's interim stands on Android for every identity that
is not yet offered Replace there. A page that shows the interim says
nothing of a replacement to come: `KeyNoNewKey` is true there as
written.

### 5.2 The confirmation

**Replace with a new identity** opens a dialog (Material's basic
dialog; on Android `AlertDialog`'s placement). In order:

- title `KeyReplaceTitle`: "Replace {identity} with a new identity?";
- `KeyReplaceBody`, one paragraph, every case: InterWeave makes a new
  identity with this card's name and photo; to your contacts the new
  identity is a different identity from {identity}, and they get the new identity's card only when
  you share that card with them.
  It says nothing of what becomes of messages sent to {identity}:
  that differs by case, and the case's own line says it (an added
  identity's Remove list, "People who write to {identity} will no
  longer reach you"; the first identity's `KeyReplaceTurnsOff` or
  `KeyReplaceStaysOff`, "while it is off"), since a first identity turned on again receives them
  again (§5.4; ADR-0067 decision 5, A 2026-12-03).
  It says nothing of when contacts can see the new identity itself: a
  trusted peer's directory query shows the new endpoint once it is
  advertised, before any card is shared (REPLY 01a20525, Q-trust), so
  "only after a share" is true of the card and of nothing else;
- `KeyReplaceCarries`, every case: the new identity trusts the people
  that {identity} trusts and gets a copy of the contacts of
  {identity}; nothing is sent to these people (Q-trust, Q-carry). The copy admits nobody new to the node:
  those peers are already in its admission set;
- what happens to the old identity, one of:
  - an added identity: `KeyReplaceRemoves` ("{identity} is then
    removed:"), followed by identities §7's Remove list as it stands
    there — `IdentityRemoveLoses`, `IdentityRemoveKey`,
    `IdentityRemoveMayHaveReached` when its count is not zero, and
    `IdentityRemoveOthersKeep` — so a removal by replacement says
    exactly what a removal by Remove says; then
    `KeyReplaceKeepsList`: what stays, the list of whom to share the
    new card with (§5.4). That list is the one thing of a removed
    identity that outlives its Remove (Q-list), so it is said beside
    what goes;
  - the first identity, on as the dialog opens: `KeyReplaceTurnsOff`: it is turned off; its
    conversations and contacts stay, to read; while it is off it
    cannot send or receive (identities §7's Turn off). The line names
    nothing as lost for good: the person can turn the first identity
    on again, and it then sends and receives (§5.4; ADR-0067 decision
    5, A 2026-12-03), so "cannot send or receive" is said of the time
    it is off and never as the end of the identity. The line does not
    tell the person that Turn on exists: the dialog's question is
    whether to make a new identity, and Turn on gives back the
    identity whose key cannot be used, which the person came here to
    leave. This dialog opens on the first
    identity only on a client that offers it Replace (§5.1, ruling 6
    of REPLY 01a237a6-be74);
  - the first identity already off when the dialog opens (a first
    identity turned off before its key failed, or one whose earlier
    replacement was finished and whose record a settle then discarded,
    §9 acceptance 47(c)): `KeyReplaceStaysOff` in `KeyReplaceTurnsOff`'s
    place (2026-12-07, j265). Step 5 leaves an identity that is already
    off as it is (§5.3, Finish replacing), so "is then turned off"
    would describe an act that does not happen. The line says that the
    identity stays off, then what stays and what stops, as
    `KeyReplaceTurnsOff` does. The dialog takes the line from the
    state the identity is in when the dialog opens. The page's
    overflow is behind the dialog, so the person cannot turn the
    identity on or off while it shows; a change made outside the app
    meanwhile does not redraw the dialog, and both lines are true of
    the result, since step 5 leaves the first identity off either way;
- `KeyReplaceListOver`, only when more of the old identity's
  conversations match §5.4's list than the list holds (Q-bound (a),
  §12): the list keeps the `{limit}` conversations where the card was
  shared, or a share tried, most recently, and `{left}` others will not
  be on it. `{limit}` is the list's bound, 4,096 (`STATE.md`), and
  `{left}` the count less the bound; both are counts formatted as the
  locale formats one, and `{left}` takes the locale's plural form. The
  client counts the conversations when the dialog opens, over the same
  predicate and in the same order as the list (§5.4). The line changes
  no action: the count never refuses a replacement, which is a lost
  key's one way out (ADR-0067 decision 5), so Replace stays offered
  and coloured as above. For an added identity the conversations left
  off are deleted in step 5 with the rest, so the person cannot see
  later which they were; for the first identity they stay, to read.
  At or under the bound the line is not shown. A count that cannot be
  read (a store read that fails, the pending own-card rows included)
  shows no line and blocks nothing: the dialog opens as at or under
  the bound, and the replacement goes ahead with no count told to the
  person (rust-ui-dev-02's QUESTION 01a23829-7c38, option (a)). The
  write counts again (§5.3, step 2), so where, at the write, more
  conversations match than the list holds, the step stops before
  writing and Finish replacing asks with that count, and no
  conversation is left off that the person was not told of. An error
  line of its own, with no dialog until the count could be read, was
  rejected: it would block a lost key's one way out on a read that the
  write makes again anyway;
- `KeyReplaceOldNewer`, only for "possibly a newer version's": a newer
  version may be able to use this identity's key; to keep this
  identity, update InterWeave first;
- `KeyReplacePending`, only when the old identity has own-card rows not
  yet Accepted by remote transport: those still held are cancelled,
  and one already on its way may still arrive, as the old identity's
  card (§5.3, step 3). Where those rows cannot be read, the line is not
  shown, just as a count that cannot be read shows no
  `KeyReplaceListOver` (above): the line says a card has not reached a
  contact, a fact that the client then does not know, and the line
  changes none of the dialog's actions (rust-ui-dev-02's QUESTION
  01a238a2-cf2f, option (a));
- `KeyReplaceChannels`, only when the old identity holds at least one
  stored join of a channel (`design/2026-12-03-channel-join-leave.md`):
  the new identity joins none of the old identity's channels, and the
  person can join them again under the new identity. With none, the
  line is not shown (architect-cto's REPLY to 01a23972, Q3: a
  replacement takes no stored join). It is built with the join per
  identity, not before it: until a client can Join, no identity holds
  a stored join to lose. Where the stored joins cannot be read, the
  line is not shown, as for `KeyReplacePending` (above), and the
  replacement is not refused: `STATE.md` and `human-client-ui.md` §13
  say so (A 2026-12-03 (iv), architect-cto's REPLY 01a23a8f to
  QUESTION 01a23a79);
- `KeyReplaceDesired`, only when the identity replaced is the first
  identity and the profile's `channels.desired` names at least one
  channel: after the replacement, this device's settings join those
  channels for no identity while the first identity is off, and an
  identity holds one only by a Join of its own. The first identity
  turned off holds no session, and the new identity is an added one,
  which joins none of the channels `channels.desired` names
  (architect-cto's INFO 01a239b9, point 1, written
  in #821). Turned on again, the first identity's session joins them
  again (§5.4; ADR-0067 decision 5, A 2026-12-03; `STATE.md`'s
  joined-channels paragraph), so the line says "while it is off" and
  never "no longer". It is built with the first identity's
  replacement, not with the join;
- actions **Cancel** (`Cancel`) and **Replace** (`KeyReplaceConfirm`).
  Replace is filled in `error` for an added identity (its
  conversations and contacts are deleted, with no Undo) and for
  "possibly a newer version's" (the person may lose an identity an
  update could keep); otherwise filled, not in `error`, since nothing
  is deleted and the cost is said above.

Focus opens on Cancel, so Enter alone never replaces. Back, Escape
and a tap on the scrim cancel. There is no Undo after Replace: the
removal has none (identities §7), and a new identity whose card may
already have been shared cannot be taken back.

### 5.3 Doing it

Confirm (unless the press is refused before step 1, §5.4): the
dialog closes, and the block shows `KeyReplacing`
("Replacing {identity}…") with an indeterminate progress indicator in
place of its actions, for as long as it takes. It is not cancellable:
a half-done replacement is the one outcome the step must not leave
unsaid. The rest of the page stays usable, but while it runs every
item the old identity's overflow holds is shown disabled, as cards
§5.2 shows the overflow's items while a change runs (rust-ui-dev-02's
Q11, REPLY 01a23fd1-8598). These items include Make default, and Turn
off where the overflow holds it (the first identity only, cards
§5.2). A Make default there could otherwise make the old
identity the default after step 4 has read where the default is, and
step 5 would then remove or turn off the default. Remove, unlike the other items,
is not offered at all, since step 5 is itself the old identity's removal. If the snackbar of a Turn off of this identity is
still showing when Replace is confirmed, the snackbar and its Undo are
withdrawn when the step starts: that Undo is a Turn on, which the first
identity is not offered while a record names it with its second mark
unset (below). The Turn off stands; nothing held focus
in the snackbar, so focus does not move (Q12).

The step, in this order:

1. **The new identity.** Created as plan §30 step 1 creates one (on
   Android, step 3): a new key, a new EndpointId, a new alias chosen as
   Add an identity chooses one, and a card with the old card's name
   and photo, not yet shared with anyone. The record that the new
   identity replaces the old one (Q-link, the store's) is written
   **before** the key is sealed and before the administrative add:
   the client generates the key pair, so it knows the new EndpointId
   first. If the record were written later, a kill between the add and
   the record's write would leave an added identity with no record, and
   a kill between the seal and the record's write would leave a key file
   that no record names; in either case, the next Replace would mint
   another key and make a third identity (ADR-0061 decision 7, A
   2026-11-26 (ii)). The order is: the key pair generated, the record,
   the key sealed at the new identity's key path, the add, then the card
   (Add's Create, too, writes the card after the add, identities §6.2).
   On Android the seal makes the platform key first and writes the key
   file only after it, so a key file never stands at the path without
   its platform key (as built: the store's `install` makes the sealed
   record, and with it the platform key, before it creates the file). If
   the record cannot be written, nothing is sealed and no add is sent:
   the step ends as failed (§5.4), and the old identity is unchanged. If
   the seal fails after the record is written (on Android, this includes
   a seal that made the platform key and then failed before it wrote the
   key file), the step first empties the new key path and the platform
   key, as the settle's `refused` item does, so that nothing that the
   seal left can be added later. Then, since the record is there, the
   step settles the record at once, as the record of a cut step is
   settled (below): the add is refused `key_missing`, the remove is
   sent, the record is discarded, and the step ends as failed. If the
   key path or the platform key cannot be emptied, no add is sent and
   the record is kept. In that case, and on any other answer that keeps
   the record, the step ends with `KeyReplaceUnknown`, as it does
   whenever a record is kept, and never with `KeyReplaceFailed`. The add
   names the key and carries an alias and the client kinds of an
   identity. The client chooses that alias from the old card's name, in
   the way it chooses an alias for any new identity. An endpoint list
   that the client reads before the add and that fails is treated as Add
   treats one (identities §6.2: a failed read never ends a Create by
   itself), and the add is sent; its answer decides as below
   (architect-cto's ruling 7, REPLY 01a237a6-be74). The record holds no
   key, alias or client kinds: it holds the two ids and its marks:
   the first mark, that step 2 has written the share-again list and
   the contacts, unset until then (ruling 2, REPLY 01a237a6-be74;
   `STATE.md`), and, for the first identity only, the second mark,
   that step 5 has turned it off, unset until then (step 5; ADR-0067
   decision 5, A 2026-12-03). "The record's marker" below is the first
   mark. The add's
   answer decides what follows, as a settled record's does (below). On
   `added` or `unchanged`, the step goes on. On `refused`, the record
   is settled as below: it is discarded and the step ends as failed
   (§5.4), unless the key path or the platform key cannot be emptied
   or the remove gives any other answer; then it is kept, and the step
   ends with `KeyReplaceUnknown`. On any other answer of the add, the
   record is kept and the step ends with `KeyReplaceUnknown` (below).
   Nothing of the old identity is touched before this step has stored
   the new one, so a failure here leaves the old identity exactly as
   it was.
2. **What the new identity takes.** After the add and before step 5,
   in this order: the share-again list (§5.4) and the copy of the old
   identity's contacts, as rows of the new identity with routes, name
   and photo as accepted (Q-carry), are stored in one write, with the
   record's marker set in it, so that all three are stored or none is
   (architect-cto's rulings 2 and 3, REPLY 01a237a6-be74); then the
   old identity's trusted set is written as the new identity's, as
   trust acts of the person under the new identity, through the
   endpoint dimension (Q-trust; the add itself still writes the set
   empty, ADR-0067 decision 6). The set copied is the peers that both
   of the old identity's lists hold, the set its Trust page shows as
   trusted (identities §5.1), taken in the order of its inbound list
   as `admin.trust.list` returned it to the client, each peer written
   in both directions before the next (ruling 5, REPLY 01a237a6-be74),
   so that a copy stopped part way holds the first peers of that order,
   in both lists, and no others. A peer in one of the old identity's
   lists alone is not copied: the person does not see it as trusted
   there. None of these writes sends anything. The old identity's own rows then go or stay
   with it in step 5. The list is written whole or not at all, and
   never past its bound (Q-bound (a), `STATE.md`): the client counts
   the matching conversations again at the write and writes the first
   4,096 of them in the list's order (§5.4), the ones the confirmation
   said it keeps. Where more match at the write than the list holds
   and more than the confirmation counted, a conversation would be
   left off that the person was not told of: nothing of the list is
   written, nothing else of step 2 is, and the step stops with
   `KeyReplaceUnfinished` and Finish replacing (below). No line of its
   own says why: the dialog that Finish replacing opens then says the
   new count. Where fewer match than counted, or no more than the
   list holds, the write goes on. The trust overlay's row bound
   (Q-bound (b)) can refuse a write
   while both sets exist; the step then stops there, the list and the
   contacts written and the trusted set partly copied, and the person
   finishes it with Finish replacing once room is made (below,
   `KeyReplaceTrustFull`, `KeyReplaceTrustFullOutside` and
   `KeyReplaceTrustFullInherited`).
   Where no entry holds the old identity's endpoint (it was taken out
   of the configuration outside this client), `admin.trust.list` for
   it answers `EndpointUnknown` (`LOCAL-IPC.md`, the endpoint
   dimension). There is then no set to take: the trust copy writes
   nothing more and is complete, peers that an earlier, stopped copy
   wrote to {new} stay in {new}'s lists, and the replacement goes on
   to step 3 (ADR-0067 decision 5, A 2026-12-24). Only that answer to
   that read counts: the client never takes the old id's absence from
   `admin.endpoints.list` as that answer, and every other error of
   the read, or no answer, is a refusal that leaves
   `KeyReplaceUnfinished`, as any refusal in steps 2 to 5 does. The
   result tells the person that the trusted set did not follow (§5.4,
   `KeyReplacedTrustNotCarried`).
3. **The old identity's pending cards.** As in the Stage 21 design,
   and for the same reason (a card of an identity about to go): the
   step closes a Cancel snackbar of any of the old identity's card
   rows, if one is open, and its Undo with it, then withdraws every
   own-card row of the old identity that the client still holds (Not
   sent, and Sending not yet handed to the transport; where the client
   cannot tell the two Sending kinds apart, it treats every Sending row
   as taken), with no Undo. A row the transport took may still arrive;
   it carries the old identity's card, whose key still matches the old
   identity, so the counterparty sees the old contact, and its
   conversation is on the share-again list (§5.4). A Cancel of one of
   these rows answered while the step runs is announced once, with
   message-swipe §8's words and no snackbar or Undo, after the step's
   own announcement and never over it; a refusal of a row the step
   withdrew is not announced and does not return the row, since the
   row is already gone. A refusal of a row the step left applies as
   message-swipe §8 says, its announcement also after the step's own.
4. **The default.** The new identity becomes the default if the
   old identity is the default when this step runs, and not otherwise,
   whether the old one is an added identity or the first (ADR-0067
   decision 5, A 2026-12-04). A default the person gave to another
   identity, before the replacement or between a stopped replacement
   and Finish replacing, stays where they put it. The default moves
   only because step 5 removes or turns off the old identity, and an
   identity that is the default cannot be removed or turned off; the new identity takes the
   old one's place and no more than the old one held.
5. **The old identity.** An added identity is removed, as identities
   §7's Remove removes one and in Remove's order (its key path, its
   platform key, its rows, then the device's remove), and the record
   of step 1 is deleted in the transaction that deletes its rows, so no
   record of a removal survives (ADR-0061 decision 7, A 2026-11-04);
   only the share-again list, owned by the new identity, outlives it
   (§5.4). A stop after that transaction (the device's remove refused,
   answered `Internal`, or its answer lost with the id still listed or
   the list failing) is therefore Remove's own unfinished state on the
   old identity, not this design's: no record names it any more, so
   there is no `KeyReplaceUnfinished` and no Finish replacing
   (architect-cto's ruling 1, REPLY 01a237a6-be74). The stops list
   below says what the person sees then. The first identity is turned off, as identities
   §7's Turn off turns it off, and once that turning off is answered
   the record's second mark is set (`STATE.md`, ADR-0067 decision 5,
   A 2026-12-03). For the first identity, that mark, and not its being
   off, is what says step 5 is done: a first identity found off may be
   one the turning off reached before the process ended, and one found
   on may be a finished replacement's, turned on again (§5.4). The
   record is kept while both exist, and
   goes if the new identity is ever removed, or with the first
   identity's rows where identities §7's clean-up rule deletes them
   (ruling 8, REPLY 01a237a6-be74); the rule deletes them only once the
   list holds the new id (ADR-0061 decision 7, A 2026-12-02 (ii)).
   Whatever stands at the
   removed identity's key path is treated as Remove treats it (ADR-0063
   decision 2, ruled on #748, A 2026-11-30): one unlink, or one removal
   of an empty directory, takes it; a directory that holds anything is
   left where it is; and where nothing is at the path (the key file is
   already missing), there is nothing to take. A directory left
   where it is completes the step as it stands, with no sync. Where
   the entry is gone, removed by the step or found absent by it, the
   step goes on once `endpoint-keys/` has synced, which makes the
   entry's absence survive a crash, for an entry the step removed and
   for one it found absent alike; an absent `endpoint-keys/` has
   nothing to sync. So Finish replacing is never
   offered because of a directory left there or a key file already
   missing (§11 says why the person is told nothing of an entry left
   behind). A key file already missing is not a failure of the unlink.
   Once the entry is gone, removed now or found absent, a directory
   that cannot be opened for the sync or synced stops the step with the
   key gone: no platform key is retired, no row of the old identity is
   deleted, the device is not asked to remove it and the record of
   step 1 is kept, and the page
   shows `KeyReplaceUnfinished` and Finish replacing (below), whose
   step 5 stops the same way until the directory syncs. If the unlink
   or removal itself fails for any reason other than a directory that
   holds anything, the step stops, whatever the entry is (a key file
   included), as any refusal in
   steps 2 to 5 does: `KeyReplaceUnfinished` and Finish replacing
   (below). For example, each of these stops the step: an entry that
   this user cannot remove, a directory in which the entry cannot be
   looked up, a read-only or busy file system, and an I/O error. Remove in identities §7 stops in the same way.

**Every point the step can stop at resolves to a state the person
already knows**:

- stopped before step 1 has written its record: the old identity is
  in this state as before, unchanged; after a failure (not a kill)
  `KeyReplaceFailed` shows under its actions, and Replace is offered
  again.
- **a record whose new identity the endpoint list lacks** (ADR-0061
  decision 7, A 2026-11-25): the add was cut, failed, left ahead of
  the running device, or applied late. A list that answered without
  the new id therefore does not say that the add never happened, and
  the client reads nothing from such a list: it **settles** the record by
  sending the same add again, with the key at the new identity's key
  path, at the app's next open and whenever Replace is pressed on the
  old identity (unless that press is refused before the settle
  starts, §5.4). A record that names the first identity, its second
  mark set or not, is also settled at any moment the app reads the
  endpoint list (the app's open, a reconnection, the list opened, the end
  of a Turn on, a Turn off or a Make default), except after a settle
  of that record has ended in this run of the app with the record
  kept, for as long as no list read since has held the new identity.
  During that exception only Replace and the next open settle the
  record, and a reconnection whose list still lacks the new identity
  does not end the exception. It ends once a settle ends with the new
  identity added or a list holds the new identity, so a later removal
  outside the app is seen by the next list moment: when no action is
  pressed, at most one add is sent each time the list lacks the new identity (`STATE.md`, A 2026-12-05 and A
  2026-12-05 (ii);
  architect-cto's REPLY 01a24480-7424 and INFO 01a24494-8d7d, on
  rust-ui-dev-02's QUESTIONs 01a2447e-47cf and 01a24490-7a2a). A
  list moment is needed because a finished replacement's page offers
  no Replace, so a new identity removed outside the app while the app runs
  is seen only by a list. A record that names an added identity keeps
  the two moments above, except while the list lacks both its ids,
  when identities §7's clean-up rule settles it at every list moment
  (`STATE.md`, A 2026-12-05; item 38). The add sent again makes its alias again, as step 1
  made it, from the old identity's card name as it is then, since the
  record holds no alias (ADR-0061 decision 7, A 2026-11-26 (ii)).
  Two cases end in the `refused` item below, which discards the
  record. In the first, the key was never sealed (the step was cut
  between the record and the seal), and the add is refused
  `key_missing`. In the second, an entry with a different alias was
  left ahead of the running device, and the add is refused `exists`.
  That second case comes from any change, between the cut and the
  settle, in the alias that the client would choose: a rename of the
  old identity, or a lower suffix freed among the aliases held (by a
  Remove, or by a rename of an identity's alias away from that
  suffix). A new identity never causes such a change: while the entry
  is left ahead, an add of another id with the entry's alias is refused
  `alias_taken` (`LOCAL-IPC.md`). After such a change, the settle's
  add makes an alias that differs from the alias of the entry left
  ahead. In either case, the person never saw that replacement
  finish: the old identity stands with `KeyReplaceFailed`, and
  Replace, pressed again, makes a new identity, since no record names
  the old identity any more. While a record names the old identity,
  Replace opens no dialog and mints no second key. While the client
  settles the record, the old identity's block shows `KeyReplacing`
  with its progress line in place of its actions, and its overflow is
  as it is while the step runs: every item shown disabled, Remove not
  offered. The add's answer
  decides (for a record whose second mark is set, §5.4's "A finished
  replacement whose new identity the list lacks" says what the first
  identity's page shows; the items below are for a record whose
  mark is unset):
  - `added` or `unchanged`: the new identity is registered, and the
    replacement is one stopped after its add: the next case,
    `KeyReplaceUnfinished` and Finish replacing. After a Replace
    whose add failed or was cut, this is what the person sees at the
    next open, or on pressing Replace again.
  - `refused`, whatever the reason: the one answer on which the record
    is discarded. The client first empties the new identity's key path
    and its platform key (after which an add applied late is refused
    as `key_missing`), then sends the administrative remove of the new
    id, and, once that remove answers `removed` or `EndpointUnknown`,
    deletes the record together with the new identity's rows. The
    old identity then stands as before, with `KeyReplaceFailed` under
    its actions for this session and Replace offered again; the next
    Replace opens §5.2's dialog and makes a new key. The old identity
    stands this way where the list holds its id. Where the old
    identity is the first identity, it stands this way whatever the
    list holds, since the first identity is always held. Where the old
    identity is an added identity whose id the list lacks and whose
    key file is kept, the old identity stands this way only until the
    next list that answers without that id, and that list un-holds it
    (identities §7, "Once no record names it"). Where the old identity
    is an added identity whose id the list lacks and whose own key
    path is empty, the next list that answers without that id takes
    its rows (identities §7, "An identity that cannot come back leaves
    with nothing of it left"). Emptying the new identity's key path
    fails in the same ways as Remove's does (ADR-0063 decision 2,
    §5.3 step 5): an entry this user cannot remove, a read-only or busy
    file system, an I/O error, a platform key that cannot be
    deleted, or, once the entry is gone, removed now or never sealed
    (the first case above), a directory that cannot be opened for the
    sync or synced (ADR-0061 decision 7, A 2026-11-30). On such a failure the remove is not sent and the record
    is kept, as on the next item's answers, so a record never goes
    while the new key is still on disk: an add applied late would then
    register an identity that no record names.
  - any other answer of the add or of that remove, a key path or
    platform key that could not be emptied, or a list that
    failed: the record is kept, and the old identity's block shows
    `KeyReplaceUnknown` under Replace, not in `error`, since nothing
    is known to have failed. Replace settles the record again, as does the
    next open. `KeyReplaceFailed` is never shown while a record is
    kept, since its "Choose Replace with a new identity to try again"
    would promise a fresh start that Replace does not make then.
    **The new identity's page while the record is kept this way.**
    The new identity is listed whenever the device lists its id (an
    add that was applied though its answer was lost, or a remove that
    did not answer), and its rows are never taken for the record's
    sake (identities §7). Where its key cannot be used, its page
    offers no Replace, whatever its card: a Replace there would make
    a third identity and leave {old} unreplaced, as for the new
    identity of an unfinished replacement (below), and would make a
    second record over an identity whose own add the old identity's
    settle may still apply. Its block shows `KeyReplaceNewUnknown`
    ("This identity is meant to replace {old}, but InterWeave could
    not check whether this identity was made. To check again, open
    {old} and choose Replace with a new identity. This identity cannot
    be replaced.") in place of `KeyNoNewKey`, and for
    "temporarily unusable", where `KeyNoNewKey` is not shown, in the
    same place, before Try again. For "key folder not safe" the block
    is §4.1's, which offers no Replace. The line is text, not in
    `error`, since nothing is known to have failed. It points to
    {old}'s Replace, the one act that settles the record from a page
    (§5.4, "Not known"), whichever way it ends, and not to this
    identity's Remove, which stays offered as identities §7 offers it:
    the line answers the question the record leaves open, which only
    a settle answers, and where this identity's key file is present
    ("temporarily unusable"), that settle may yet finish the
    replacement with this identity, which a Remove would end. The line names no time for "cannot be replaced": it
    goes with the record (below), and no settle's end gives this page
    a Replace at once (an unfinished replacement's new identity offers
    none either). The line follows the record: once a settle ends with the record
    discarded, the identity's rows go with it (identities §7); once it
    ends with `added` or `unchanged`, the page shows what it shows for
    the new identity of an unfinished replacement (below); while it
    ends with the record kept, the line stays. This page is reached
    from Your identities as any identity's is; the old identity's
    block offers no Open {new} in this state, since {new} may not
    exist on the device.
  A record alone thus shows as unfinished only after its add has
  answered `added` or `unchanged`, and as the old identity's former
  state only after the record is discarded.
- stopped after step 1, before step 5 is done and, for an added old
  identity, before step 5 has deleted its rows: both identities exist.
  The old identity's page shows `KeyReplaceUnfinished` ("{new} was
  made to replace this identity, but the replacement did not
  finish.") and,
  in place of Replace, **Finish replacing** (`KeyReplaceFinish`),
  which runs steps 2 to 5 only, without a dialog (the person
  confirmed them) unless the list is still to be written and more
  conversations match than it holds (below), and never creates
  another identity. This needs the
  record of step 1 (Q-link). Without that record, a second Replace
  would make a third identity, which this design does not accept.
  **For the first identity**, this state lasts while the record's
  second mark is unset (step 5), whether the first identity is on or
  off: on where step 5 had not turned it off, or where an operator or
  the command-line client enabled it; off where the process ended
  between the turning off and the mark. Its page shows
  `KeyReplaceUnfinished` and Finish replacing either way, and its
  overflow offers no **Turn on** while the mark is unset, though cards
  §5.2 offers Turn on on any identity that is off (`human-client-ui.md`
  §13, ADR-0067 decision 5, A 2026-12-03): Finish replacing's step 5
  turns the first identity off, so a Turn on offered now would be
  taken back by it. For the same reason the page does not show
  `IdentityDefaultNeedsOn` there (cards §5.2), whose "turn it on first"
  would point to a Turn on the page does not offer. Where the first
  identity is on in this state, its overflow offers **Turn off** as
  cards §5.2 offers it (the person may stop it sending and receiving
  without finishing), and it runs as there, except that its snackbar
  `ConfirmIdentityOff` carries no Undo while the mark is unset: the
  Undo is a turning on, which this state does not offer (`STATE.md`:
  a first identity the client itself turned on is one whose mark is
  set). The page then shows this state, off. The way back is Finish
  replacing, then Turn on once the mark is set (§5.4); nothing is
  deleted by the Turn off, so no Undo is owed for content. Finish replacing's step 5 turns the first identity
  off as step 5 does, which leaves one that is already off as it is,
  and sets the mark once that turning off is answered; a turning off
  refused leaves this state, as any refusal in steps 2 to 5 does.
  Once the mark is set, no Finish replacing is
  offered for that record, whether the first identity is on or off,
  and Turn on is offered as §5.4 says.
  The same holds in every other state in which a record names the
  first identity as the old one with its second mark unset: "not
  known" (`KeyReplaceUnknown`, §5.4) and the new identity's key
  missing (`KeyReplaceNewKeyMissing`, below). In each of these states, the first
  identity's overflow offers no Turn on, its page no `IdentityDefaultNeedsOn`, and a Turn off there
  carries no Undo, since a settle that finds the add, or a key that
  opens again, leads to `KeyReplaceUnfinished`, whose Finish replacing
  turns the first identity off. A first identity the person had turned off before pressing
  Replace is therefore not offered Turn on until the record is
  resolved: a settle that discards it, Remove of {new}, which deletes
  the record (`STATE.md`), or a finish that sets the mark. Each state
  without Turn on names the way on (Replace to check again, Open {new} to
  remove it), so the page is no dead end (rust-ui-dev-02's Q8, REPLY
  01a23fd1-8598).
  A refusal anywhere in steps 2 to 5 before step 5 deletes the old
  identity's rows leaves this state too, never `KeyReplaceFailed`,
  whose words are true only before step 1 has stored the new identity;
  a refusal after that deletion is the next case. If the new identity has no card,
  Finish replacing first writes it. Step 1 writes the card after the
  add, and the new identity has none when the process ended between
  the add and the card. Finish replacing writes the card with the old
  card's name and photo as they are when Finish replacing runs; a card
  the new identity already has is never rewritten. Without that card
  the new identity would be finished under its alias, and the
  contacts it is shared with would get a card with no name. Step 2
  resumes where it stopped. The list and the contacts are one write,
  stored whole or not at all with the record's marker: where the marker
  is set they are not written again, and where it is not, nothing of
  them was stored and the write is made whole, so a contact is never
  written twice. Only the trust copy resumes peer by peer: a peer that
  is already in both of {new}'s lists is not written again
  (architect-cto's ruling 3, REPLY 01a237a6-be74). The copy reads the
  old identity's lists again when it resumes, so where that read
  answers `EndpointUnknown` the copy is complete as step 2 says, and
  Finish replacing goes on to step 3 (ADR-0067 decision 5,
  A 2026-12-24). When step 2
  stopped at the trust overlay's row bound, the page shows under
  `KeyReplaceUnfinished`, as "Which line shows" below decides,
  `KeyReplaceTrustFull`, `KeyReplaceTrustFullOutside`,
  `KeyReplaceTrustFullInherited` or, where its read is not answered,
  none of them, and Finish replacing is offered again.
  The daemon's answer does not say that it was the row bound: it is
  `InvalidArgument`, shared with the refusal of the local peer and of
  a write past the admission set's bound (`LOCAL-IPC.md`,
  `admin.trust.set`). The client is to take an `InvalidArgument` on
  a write of the copy as the row bound, on this ground (architect-cto's
  ruling R3, 2026-12-01): the method's other `InvalidArgument` answers
  are the local peer, a list past `MAX_ALLOWED_PEERS` and the
  admission set past `MAX_ALLOWED_PEERS` (`set_endpoint_trust`,
  `TrustSources::per_endpoint`). The admission set unions every
  configured endpoint's own set, on or off, with the operator's list
  (`PeerTrustPolicy::admission`), so a peer the old identity's list
  answered is already in it, whatever set the old identity has: the
  copy cannot grow the admission set, and so cannot take {new}'s list
  past `MAX_ALLOWED_PEERS` either, and the local peer is in no set.
  That ground holds by construction and is not proved against the
  daemon here: rust-ui-dev confirms it when the copy is built, and
  where the two refusals cannot be told apart the page shows
  `KeyReplaceUnfinished` without `KeyReplaceTrustFull`,
  `KeyReplaceTrustFullOutside` or `KeyReplaceTrustFullInherited`.
  One gap stays: a peer whose trust is
  removed from the old identity outside the app between the client's
  read of its list and the write of the copy leaves the admission set,
  and the write of that peer can then be the admission bound's
  refusal, which the client takes as the row bound. No line changes
  for it.
  The bound is the overlay's `MAX_ENDPOINT_SET_ROWS` (Q-bound (b),
  §12): 16,384 rows over every endpoint's trusted sets together, one
  person trusted both ways taking two: the identities' and those of
  any other endpoint the profile configures, such as an agent's
  (`LOCAL-IPC.md`, `admin.trust.set`: any configured endpoint,
  authored or added, enabled or not, may hold a set). A copy meets it
  only on a node whose other endpoints already trust many people, and
  it can meet it with far fewer than that in any one of them.
  **Which line shows**, decided again at each stop. When step 2 stops
  at the bound, the client
  reads the trust lists (`admin.trust.list`, both lists) of its own
  identities other than this one and {new}, the first identity turned
  off included. An identity trusts a peer here as its Trust page
  shows it: the peer is in both of its lists (`LOCAL-IPC.md`, where
  the two members of an own set differ: the person's view is the
  peers both hold, and a peer in one list alone is shown as not
  trusted). It counts toward a line only where its
  `admin.trust.list` answer carries `set: own` (architect-cto's ruling
  R1, 2026-12-01): an identity answering `inherited` or `authored`
  holds no overlay row, so nothing under it frees one. Its first
  Remove trust copies its effective set into the overlay before the
  removal (`LOCAL-IPC.md`, "The first write creates the set from what
  the endpoint admitted"), and the row bound counts that copy: at a
  stop of the copy at most one row is free, so that write is refused,
  or, with one inherited peer, ends at an empty own set, and no row is
  freed either way. Only the first identity can be in that state,
  where its `admin.trust.seed` was refused or failed: an added
  identity is given an empty own set at its add. Such a peer of an
  identity with its own set has
  Remove trust, which frees its two rows. A peer in one list alone
  has none: the only act on it is Trust, which adds a row, and no
  line points to it. A list of that shape comes from authored
  subsets that differed or from an overlay written by hand
  (`LOCAL-IPC.md`), never from an act in the app, so its rows are
  counted with those set outside the app:
  - where at least one of them with its own set trusts at least one
    peer, the page shows `KeyReplaceTrustFull`, which says what makes
    room: stopping trusting someone under an identity other than this
    one and {new}, which frees that identity's rows. One such act may
    not be enough: the line shows again after each Finish replacing
    until the copy fits (acceptance 33). A stated limit of this line,
    which names no identity: where the first identity is not this one,
    has no own set and shows trusted peers, "one of your other
    identities" can lead the person to it, and its Remove trust there
    is refused or frees no row (above).
    What its Trust page shows on that refusal is the Trust page's
    design, not this note's;
  - where none of them with its own set trusts anyone, and the first
    identity, where it is not this one and has no own set, shows no
    peer as trusted, the
    rows are held by endpoints
    that are no identity of this client, or by an identity in one
    list alone, and none of those identities has anyone to stop
    trusting: the page shows `KeyReplaceTrustFullOutside` in
    `KeyReplaceTrustFull`'s place, saying what did not finish and why,
    that none of the person's identities other than this one and
    {new} trusts anyone ({new} may: a copy stopped part way has given
    it the first peers), and
    that the room is taken by trust set on this device outside the
    app. It names no act in the client and no command: what is set
    outside the app is changed there, by whoever set it, and a
    command named here would be one the person may not have. It does
    not say that nothing in the app can make room, which would be
    false on some nodes: a row in one list alone can be freed in the
    app, by Trust and then Remove trust on its peer where the total
    is one row under the bound, or by removing an added identity
    that holds it. Those rows were not set in the app and no line
    names those acts; the pages that offer them still do.
    `KeyReplaceTrustFullRemove` is not shown with it.
    Finish replacing stays offered, since the rows may be freed;
  - where none of them with its own set trusts anyone and the first
    identity is not this one, has no own set and shows trusted peers,
    neither of those two lines is true: `KeyReplaceTrustFull` would
    point to a removal that is refused or frees no row (above), and
    `KeyReplaceTrustFullOutside` would say that none of the other
    identities trusts anyone, which the first identity's Trust page
    contradicts. The room is still held as in the line above: an
    identity answering `inherited` or `authored` holds no overlay row,
    so the rows past this identity's and {new}'s are held by endpoints
    that are no identity of this client or by a list in one member
    alone, neither set by an act in the app. The page shows
    `KeyReplaceTrustFullInherited` in `KeyReplaceTrustFull`'s place
    (architect-cto's acceptance, 2026-12-01), saying what did not
    finish and why and that the room is taken by trust set on this
    device outside the app: `KeyReplaceTrustFullOutside`'s first and
    last sentences. Its sentence that none of the other identities
    trusts anyone is the only one false here, and the sentence before
    it, naming the replacement's two identities, is there only to set
    that one apart from {new}. The line says nothing of whether the
    person's other identities trust anyone, names no act in the app
    and no command, and does not say that nothing in the app can make
    room, as for `KeyReplaceTrustFullOutside` and for the same reasons.
    `KeyReplaceTrustFullRemove` is not shown with it, and Finish
    replacing stays offered;
  - where that read is not answered, the page shows
    `KeyReplaceUnfinished` alone, as for a refusal it cannot tell
    apart (above), and Finish replacing stays offered.
  What the arithmetic proves is narrower than an identity: this
  identity and
  {new}, both on, each hold at most `MAX_ALLOWED_PEERS` (4,096) peers
  in each of their two lists, since every peer an identity that is on
  trusts is in the node's admission set, so they hold at most 8,192
  rows each. A write of
  the copy adds a row {new} lacks, so before it {new} holds fewer than
  8,192, and after it the two hold at most 16,384, which the bound
  admits: a write of the copy meets the bound only where another
  endpoint holds rows, which may be an identity of this client or an
  endpoint that is none. Where it is the first identity
  turned off, by an earlier replacement or by Turn off, as the only
  other identity: its trust stays (identities §7), it can still come
  in front (cards §5.7.6), and its Trust page removes trust as for
  any identity with its own set (without one, as above), since `admin.trust.set` refuses no write for a
  turned-off endpoint (`LOCAL-IPC.md`). The Trust page of an identity
  that is off offers Remove trust as when it is on, and acceptance 33
  checks it.
  Removing an added identity other than these two frees its rows
  too, and `KeyReplaceTrustFullRemove`, a line of its own after
  `KeyReplaceTrustFull` and never with `KeyReplaceTrustFullOutside`
  or `KeyReplaceTrustFullInherited`, says so only where the node has
  such an identity (a line need not name every act that frees a row,
  and with `KeyReplaceTrustFullOutside` or
  `KeyReplaceTrustFullInherited` this one is not shown): where the only
  other identity is the first one, which has no Remove (identities
  §7), the line is not shown, so nothing on the page points to a
  removal the person cannot make. Under this
  identity or {new}, stopping trusting someone takes from {new} what
  the replacement is there to give it, so the line does not point
  there. It does not offer the first identity's removal, which the
  device refuses, nor Turn off, which leaves an identity's trusted
  sets as they are (`EndpointOverlay::set_enabled`). This identity's
  own rows make no room for the copy: an added identity's go only in
  step 5, after it, and the first identity's stay. It names no figure: the bound counts rows, which no screen shows
  the person, and a number of people would not match it.
  **Finish replacing over the list's bound** (Q-bound (a), `STATE.md`):
  the count §5.2's dialog showed is the session's and is stored
  nowhere, so a list still to be written (the record's marker unset)
  is counted again when Finish replacing is pressed, and where more conversations match than the
  list holds the person is asked first, whatever an earlier
  confirmation said: after the step stopped because the count rose,
  and equally after a restart, after a settle, or after a stop
  elsewhere before the list was written. The dialog is placed as
  §5.2's and holds, in order, the title `KeyReplaceFinishTitle`
  ("Finish replacing {identity}?"), `KeyReplaceListOver` with the new
  count, and the actions **Cancel** and **Finish replacing**
  (`KeyReplaceFinish`), filled, not in `error`: the deletions it leads
  to were confirmed in §5.2's dialog, and the one consequence that is
  new, the conversations left off, is said in the line. Focus opens on
  Cancel; Back, Escape and a tap on the scrim cancel. Cancel changes
  nothing: the page stays as it was, with focus on Finish replacing.
  Confirmed, Finish replacing runs as above, its write held to this
  dialog's count as the step's is to §5.2's: where the count has risen
  again past both, nothing of the list is written, the page shows the
  same state, and the next Finish replacing asks with the newer count.
  At or under the bound, or once the list is written, no dialog
  opens.
  **The new identity's key is missing**, however that came to be (its
  key file deleted, or an add applied late after a settle emptied its key
  path): no replacement is finished toward it (ADR-0061 decision 7, A
  2026-11-25). The old identity's page then shows
  `KeyReplaceNewKeyMissing` ("{new} was made to replace this
  identity, but the key of {new} is missing, so the replacement cannot
  finish. Remove {new}, then replace this identity again.") in place
  of `KeyReplaceUnfinished`, and in place of Finish replacing a text
  button **Open {new}** (`KeyReplaceOpenNew`), which opens the new
  identity's page as its row in Your identities opens it. That page
  shows the missing key (§4.1) and, while the replacement is
  unfinished, `KeyReplaceNewRemove` ("This identity was made to
  replace {old}, but the key of this identity is missing, so the
  replacement cannot finish. Remove this identity, then replace {old}
  again.") in place of `KeyNoNewKey`, and no Replace:
  replacing it would make a third identity and leave {old} unreplaced.
  Its Remove is identities §7's, offered as there (where the new
  identity has already become the default in step 4, another identity
  is made the default first, as for every default); the record goes
  in that Remove's transaction, and the old identity's page then shows
  its own key-missing block (§4.1) with Replace again, in place of
  `KeyReplaceNewKeyMissing`. Where the old identity is the
  first identity, its page shows that block whatever the list holds,
  since the first identity is always held. Where the old identity is
  an added identity whose id the list lacks and whose own key file is
  kept, its page shows that block only until the next list that
  answers without that id (identities §7, "Once no record names it").
  Where the old identity is an added identity whose id the list lacks
  and whose own key path is empty, the next list that answers without
  that id takes its rows (identities §7, "An identity that cannot come
  back leaves with nothing of it left"). The key is checked whenever
  the old or the new identity's page is shown and before Finish
  replacing runs; a key that goes missing while the page is open
  shows this case at the next showing, and Finish replacing pressed
  then ends in it without a write.
- **stopped in step 5 after the old identity's rows are deleted** (an
  added identity only; the record went in that transaction, ruling 1
  of REPLY 01a237a6-be74): on the old identity this is identities §7's
  Remove that did not finish after deleting its rows, and the
  replacement is shown as done. Everything the person confirmed for
  the new identity is then stored (its card; the list; the contacts;
  the trusted set as far as the copies could read it, which, where
  the read answered `EndpointUnknown`, holds the peers that an earlier,
  stopped copy wrote and no others (§5.3, step 2; §5.4, "Where the
  trusted set did not follow"); the default where step 4 moved it),
  and the old identity can neither send nor receive (identities §7:
  its session is closed once its rows are deleted). So the session
  shows the result (§5.4, "Replaced"): the switch to {new},
  `KeyReplaced` focused, and the share-again list.
  After it, the snackbar `IdentityRemoveUnfinishedRows` names the old
  identity by the name the step read from its card just before step 5
  deleted the card, under Replace and under Finish replacing alike,
  as it does after a Remove (identities §7). Where that name and the
  new identity's card name are the same, the snackbar shows the old
  identity as `IdentityNameTwin` (identities §6.1, which compares that
  name and not the old identity's alias). The snackbar is announced
  after `KeyReplaced` and never over it, with no Undo; focus stays on
  `KeyReplaced`. The old identity stays
  listed as identities §7 says for that state, `IdentityPartlyRemoved`
  on its row and in the switcher, until its Remove again ends done or
  it leaves by the clean-up rule; its page is the one identities §7
  gives a partly removed identity (`KeyMissing`, the alias line,
  Remove alone in the overflow), with no line of §5 and no Replace. After a restart it is as identities §7 says (it receives
  again, like any identity whose key is missing, until it leaves), and
  {new}'s page shows the list without `KeyReplaced`, as after any
  replacement.
  **Alternative named:** stay on the old identity's page with
  `IdentityRemoveUnfinishedRows`, and show `KeyReplaced` and the switch
  only once Remove again ends done. Rejected: the person's goal, to
  share a card again (§2), is reachable now, and the device's remove
  may finish only at its own next start (identities §7, a configuration
  left ahead), so the list would wait on an act that changes nothing
  the new identity holds; and `KeyReplaced` is the session's, so a
  Remove finished in a later session could not show it at all.
  Showing both, the replacement done and the old identity's removal
  not finished, keeps each state visible where it applies (Nielsen's
  heuristic 1, visibility of system status). **Hypothesis:** a person
  who meets this stop shares the new card from the list, and later
  chooses Remove on the old identity's row; falsified if, in a test,
  such a person reads `KeyReplaced` as saying that the old identity is
  gone and does not act on its `IdentityPartlyRemoved` row, or reads
  the snackbar as the replacement having failed.
- after step 5: the result (§5.4).

The client never shows "replaced" before step 5 is done or, for an
added identity, has deleted the old identity's rows (the case above),
and never shows the new identity before it is stored where the next
start will open it.

### 5.4 The result

**Replaced.** The client switches to the new identity and shows the
new identity's card page in front, with no transition and no switch
snackbar: its fingerprint row, and under it `KeyReplaced` ("{new} has
replaced {old}. Your contacts get the new card only when you share it
with them."). When a share sheet shows a Share running at the moment the
replacement finishes, the switch waits until that Share answers, and
after a Share that sent nothing it waits until the sheet closes (cards
§5.3, "A replacement that finishes while Share runs", j367); when the
identity in front leaves the held list while the switch waits and its
new identity is still held, the switch is carried out at that leaving,
in one change, the default never in front between (cards §5.3, j369).
Where that leaving happens while the network service is stopped, the
start after the stop puts the new identity in front only where that start meets
the condition in cards §5.3's sub-bullet on that leaving, and the carried switch
then shows only its result; where the start does not meet the condition, what the
start shows and how the carried switch follows it are as that sub-bullet
says (cards §5.3).
The line is that session's: it is not stored, and after an added
identity's step 5 nothing stored names the old one (REPLY 01a20525,
Q-link), so once the page is left, or the app restarts, it does not show
again; the list below does.

**Where the trusted set did not follow.** Where step 2's trust read
answered `EndpointUnknown` in a run of this replacement in this
session (§5.3, step 2), the page shows `KeyReplacedTrustNotCarried`
under `KeyReplaced`. The confirmation said that {new} would trust the
people {old} trusts (`KeyReplaceCarries`), and that is no longer true,
so the person is told where the replacement reports its end, and knows
that those people must be trusted again as {new} (ADR-0067 decision 5,
A 2026-12-24). The line is text, read in order after `KeyReplaced`,
not a Tab stop and not focused; it is the session's, and it shows and
stops showing at the same times as `KeyReplaced`. It shows in the same
way in the case "stopped in step 5 after the old identity's rows are
deleted" (§5.3), where the snackbar `IdentityRemoveUnfinishedRows` is
announced after this line. It names both identities, so the twin rule
above applies to it (identities §6.1). It is worded to be true in each
of the cases that the client cannot tell apart, since it has only that
one answer: the old set had peers and none was copied, an earlier,
stopped copy had written the first of them, or the old set was empty.
The client does not count what it cannot read, so the line names no
figure and does not say that anyone is missing. The replaces record
holds no mark for the trust copy (`STATE.md`), so every run that goes
on to step 3 first carries out step 2's trust read (§5.3, "The copy
reads the old identity's lists again when it resumes"; ADR-0067
decision 5, A 2026-12-24). Therefore, where a step after step 2
stopped a replacement and a later session finishes it, that finishing
run reads again: while the old identity's endpoint is still gone, the
read answers `EndpointUnknown` again, and the finishing run shows the
line. In one case no line shows, and that is not a gap. It is the
case where both of these are true: no run of this replacement in the
finishing run's session read `EndpointUnknown`, and the old
identity's endpoint was added again outside this client before the
finishing run. In that case, the add wrote an empty set for the
endpoint (ADR-0067 decision 6), and the read answers with that empty
set. That empty set is the set that the copy carries, so the trusted
set did follow.
**Alternative named:** a line of its own on {new}'s Trust page.
Rejected: the person reads the result on the card page, and the Trust
page is opened only by a person who already suspects a gap (Nielsen's
heuristic 1, visibility of system status). **Hypothesis:** a person
who reads the line opens {new}'s Trust page and trusts again the
people they meant to; falsified if, in a test, such a person reads it
as the replacement having failed, or later sends to someone the new
identity does not trust and is surprised by the refusal.

The person learns of the switch from `KeyReplaced` itself, on the new
identity's page: it names both identities, and it is focused and so
announced (§8). The new identity takes the old card's name (§5.2), so
the line shows each identity as identities §6.1's `IdentityNameTwin`,
the name with its short EndpointId, wherever the two names are the
same; the same rule holds for every line of this note that names the
other identity of a replacement (identities §6.1 lists them). Cards §5.7.5's transition is not drawn for this switch
on any platform (rust-ui-dev-02's QUESTION 01a238a2-cf2f, option (b)).
That transition is drawn only for the switch made by opening a
notification of another identity. The person does not make that
switch from inside the identity in front; here the person has just
pressed Replace on the
identity being replaced, and the result names where they are. No
`ConfirmIdentitySwitched` snackbar shows either, whichever identity was
in front when Replace was pressed. Where the old identity was in
front, the snackbar's Switch back would lead to the old identity,
which is gone if it was an added identity and off if it was the first
identity. Where another identity was in front (the old identity's page
opened from Your identities, under `IdentityNotInFront`), Switch back
would lead to that other identity, which still exists, but the
snackbar is not shown there either: the person confirmed an act on the
old identity's page, `KeyReplaced` says where they now are, and the
identity they were in before is one choice away in the switch on Chats
(cards §5.7.1). With one result, whichever identity was in front,
Replace always ends in the same place. When the first identity was
held alone and Replace was pressed on the page Your card opened, the
client now holds two identities: the new identity's page is shown in the
same way as when it is opened from Your identities, and Back from it leads to Your identities,
where the first identity is listed as off (Q9). (A hypothesis: falsified if, in
a test, people right after a replacement say they are still in the
identity they were in before — the old one, or the one in front when
Replace was pressed — or send from that identity.)

Then, when any conversation of the old identity holds or may hold its
card — `card_shared_at` set, an own-card row not yet Accepted by remote
transport when the step ran (withdrawn or on its way), or a card that
may have left this device (ADR-0063 decision 1, A 2026-10-27), read
over the old EndpointId's conversations (plan §30 step 2) —
`KeyShareAgainTitle` ("Share your new card in these conversations")
and one row per such conversation, most recently shared first. The
third arm, a card that may have left this device, is not built in the
batch that builds the replacement: the record it reads is carried by
plan §30, and until it lands the list is read from the first two arms
alone (architect-cto's ruling 4, REPLY 01a237a6-be74). A conversation
whose only trace is such a card is then not on the list. "Most
recently shared" orders the conversations by the later of their
`card_shared_at` and the time of their latest own-card row of the
second arm, the most recent first (ruling 4); the dialog's count and
`KeyReplaceListOver`'s 4,096 (§5.2) use the same order. A row's
title is the new identity's contact for that route (copied in step 2),
else the route as the client shows a route; the list stores no title
and no message. A row opens the new identity's conversation
with that conversation's remote route (a new one if it has none) with
the share sheet open (cards §5.3). The list answers "who should hear
from me": those, and nobody else.

The list is read over the old identity's conversations and stored
in step 2, before step 5 deletes them: remote routes only, `{peer,
endpoint}` with their order, owned by the new identity (Q-list, the
store's). A row leaves when it has been shared from; all leave when
the person closes the list with **Done** (`KeyShareAgainDone`); all go
with the new identity's Remove. Until then it is shown on the new
identity's card page, also after the page is left and after a
restart, while the new identity is in front. When its page is opened
from Your identities while another identity is in front, the page
shows no list and no Done: a row opens a conversation of the new
identity, and opening that conversation there would change the
identity in front without the person seeing the change (rust-ui-dev-02's
QUESTION 01a238a2-cf2f, option (a)). The list is shown again once the
person switches to the new identity and opens its page. It cannot
be a list shown only until the page is left: for an added identity the
conversations it is read from are deleted in step 5, so leaving the
page would lose it for good. The list holds at most 4,096 rows
(Q-bound (a), §12, `STATE.md`): where more conversations match, it
holds the 4,096 first in its order, most recently shared, as
`KeyReplaceListOver` said before the person confirmed (§5.2, §5.3).

Because the new identity trusts the old one's peers and holds a copy
of the old one's contacts (step 2), a row opens a conversation with a
named contact, and the counterparty's reply to the shared card is
admitted. The counterparty still sees a new identity, and still has
their contact for the old identity until they accept the new card.

**Failed** (step 1 refused — either a key pair that cannot be generated
or a record that cannot be written, both of which leave no record; or a
seal or platform key that failed after the record was written, or an add
answered `refused`, in each of these two cases after the record has been
discarded as §5.3 says): `KeyReplaceFailed` ("InterWeave could not make
the new identity. {identity} has not changed. Choose Replace with a new
identity to try again."), in `error`, under the actions, and Replace
offered again. Its words are true because it is shown only when no
record is left: the next Replace opens §5.2's dialog and starts over.

**Not known** (the add, or the remove that discards a refused add's
record, gave any other answer; the new key path or platform key could
not be emptied; or the list failed; §5.3): the record is
kept, and `KeyReplaceUnknown` ("InterWeave could not check whether the
new identity was made. {identity} has not changed. Choose Replace with
a new identity to check again. Checking again does not make a second
new identity. If the check finds that the new identity was made,
you can then finish replacing {identity} with it.")
shows under the actions, not in `error`, with Replace offered. Replace
settles the record (§5.3) and opens no dialog. The line follows each
settle's outcome, the ones at the next open and at a list moment
(§5.3) included, so after a restart it shows again only when the
settle at the open also ended with the record kept.

**Refused before step 1** (rust-ui-dev-02's QUESTION 01a23a18-e06e,
option (a)). A press that would start the step or a settle is refused
by the client before either starts, with nothing generated, written
or sent. Such a press is Replace confirmed in §5.2's dialog, Replace
pressed while a record is kept (it opens no dialog, "Not known"
above), or Finish replacing pressed or confirmed in its dialog (§5.3).
One line, `KeyReplaceRefused`, answers every such refusal, whatever
its cause:

- the store is degraded (`StorageDegraded` shown). A store that
  refuses the record's write without being degraded first is not this
  case: the step has started, and it ends as "Failed" above;
- the `replaces` records cannot be read;
- the client holds no key factory;
- a replacement, a settle or a Remove runs on this client. While one
  runs for an identity the client holds, no identity's page offers
  Replace or Finish replacing (as built in #819). A press can still
  reach this cause: a dialog confirmed after one of them started
  (such as a settle that the clean-up rule started for another
  identity while the dialog was open), or a press while a settle
  runs for an old identity that the client does not hold;
- the identity is one for which no page offers the action: the first
  identity where §5.1 does not offer the action, a partly removed
  identity (§5.3), the new identity of a record whose second mark is
  unset (§5.3), or an
  identity the client no longer holds. A press that reaches the client anyway gets
  the line, so that it is not answered with silence.

`KeyReplaceRefused` is shown in `error`, under the actions: its
Replace form after Replace, and its Finish replacing form after Finish
replacing. Where the block draws neither Replace nor Finish replacing
at that moment (a replacement, a settle or a Remove runs, or the
action is not offered on this page), the line stands where the
actions would stand. Where `KeyReplaceUnknown` or
`KeyReplacedByUnknown` shows, the line stands directly above that
line and below every other line of the block. Where neither
`KeyReplaceUnknown` nor `KeyReplacedByUnknown` shows, the line is the
block's last line. This keeps the line in the same place whether or
not the actions are drawn (rust-ui-dev-02's QUESTION 01a24c31-af24,
Q1 (a)). It takes focus, and Tab and Shift+Tab move from it as §8
says. `KeyReplacing` is not shown, and the actions stay as they
were. The block's other lines stay too: `KeyReplaceUnfinished`,
`KeyReplaceTrustFull` and its kin, `KeyReplaceUnknown` and
`KeyReplacedByUnknown` are still true, since nothing was written. The
new line is placed before `KeyReplaceUnknown` or
`KeyReplacedByUnknown`. The new line takes the place of one line only,
`KeyReplaceFailed`: both answer Replace, and the new line answers the
later press. The line gives no cause and no next step. The degraded
store is named by the app's
`StorageDegraded` notice, as for Add an identity (identities §6.2,
"With the store degraded"). A record that cannot be read has no fix
the person can make. A running replacement, settle or Remove ends on
its own, and the action is offered again when it does. And the
remaining causes leave no action the person should take again. So a
"try again" would be false or useless in each case. It is shown until
the next press of Replace or Finish replacing (that press removes the
line first), until the page is left, or until the block shows another
state; nothing is stored, so a reopened page does not show it. A
press refused again shows it again and moves focus to it again (§8),
so that no press is answered with silence.
**Alternative named:** Replace and Finish replacing disabled while
`StorageDegraded` shows, as Add an identity is. Not taken: an
unreadable record, and a dialog confirmed after the store became
degraded, would still need the line, so the alternative would add a
second way of saying the same refusal. **Alternative named:** `KeyReplaceFailed`.
Rejected: it says InterWeave could not make the new identity, and
no attempt was made; after Finish replacing, that new identity
already exists.

The old identity, after a replacement:

- an added identity: gone, from every list and every screen, as after
  Remove; or, where step 5 stopped after deleting its rows, listed as
  identities §7's partly removed identity until it leaves (§5.3);
- the first identity: listed as off (identities §7), its conversations
  and contacts readable under it, its page still showing this state's
  block (§4.1) without Replace, since it has been replaced: its
  `KeyReplaced` line reads from the old side as `KeyReplacedBy` ("{new}
  has replaced this identity."), read from the record of step 1, which is
  kept while both exist. If the new identity is later removed, the
  record goes with it, and the first identity's page shows this
  state's block with Replace again and no `KeyReplacedBy`, on or off.
  If the new identity is instead removed from the list outside the
  app, the page follows the settle of the record (below, "A finished
  replacement whose new identity the list lacks").

**The first identity turned on again** (ADR-0067 decision 5,
A 2026-12-03; `human-client-ui.md` §13). Once the record's second
mark is set (§5.3, step 5), the first identity's overflow offers
**Turn on this identity** as cards §5.2 offers it on any identity that
is off, with its `ConfirmIdentityOn`, its refusal and its "while a
change runs" unchanged. Before the mark is set it offers none (§5.3,
the unfinished state). Turned on, the replacement is not undone, and
the person has the identity they had before it, without its Replace:

- it is listed as on, and it sends and receives as before the
  replacement: its key signs its card and nothing else (ADR-0063
  decision 5), so messages to it reach the person again, and its
  messages waiting to be sent are tried, as cards §5.2 says for any
  identity turned on;
- its session joins the channels `channels.desired` names again, at
  its open (`STATE.md`'s joined-channels paragraph; §5.2's
  `KeyReplaceDesired` said "while the first identity is off");
- while the record names it, its page shows §4.1's block for its kind
  (the reason line, `KeyCannotShare`, then `KeyNoNewKey` where §3
  shows it), then `KeyReplacedBy`, then Try again where §3 keeps it,
  and no Replace and no Finish replacing. This block is the one the
  page shows while the identity is off, except that `KeyCannotShare`
  shows in place of `KeyCannotShareOff` (§3). While a settle has left the record kept and no
  list since has held the new identity, the page differs (below). No second replacement of the
  first identity is offered or made while the new identity exists,
  whether the first identity is on or off;
- the default stays where it is (on the new identity if step 4
  moved it there), and the new identity keeps its trusted peers, its
  contacts and the share-again list. Turn on changes none of them, and
  nothing on the new identity's page changes;
- Turn off, Make default and the rest of the first identity's overflow
  are as cards §5.2 offers them for the first identity; Turn off
  brings back the state after the replacement.

A first identity that is on with the mark set, however it came to be
on (an operator, or the command-line client's `identities enable`), is
this same state, and its page is the same. Where its key opens later
(Try again, §6, or at a start), the page shows its fingerprint row
and no block, as any identity whose key opens; `KeyReplacedBy` is a
line of the block and goes with it. That case is left as §4.1 and §6
make it (§11).

**A finished replacement whose new identity the list lacks** (the
record's second mark set, the new identity removed outside the app;
`STATE.md`, A 2026-12-04; rust-ui-dev-02's QUESTION 01a241f4-a68f).
At the moments §5.3 gives a record that names the first identity (a
list moment, except while the list still lacks the new identity
after a settle has kept the record; the
app's next open; Replace pressed on the first identity), the record
is settled as §5.3 settles any record whose new identity the list
lacks. While it settles, the first identity's
block and overflow are as §5.3 says for a settle. The settle never
changes the second mark, so it never brings back Finish replacing and
never takes away Turn on. A settle withdraws the Undo of a Turn off
of the first identity: that Undo is a Turn on, and Turn on is
disabled with the rest of the overflow while the settle runs. The
Turn off stands, and nothing in the snackbar takes focus. Where the
settle starts at the end of that Turn off itself (a list moment,
§5.3), `ConfirmIdentityOff` shows without Undo, as it does on a first
identity whose mark is unset, so the person is told that the identity
is off, although no Undo is offered. Where the snackbar is still
showing when a later settle starts (Replace pressed, or another list
moment), the snackbar and its Undo are withdrawn when the settle starts,
as §5.3 withdraws them when the step starts (Q12). Nothing in the
snackbar takes focus, so withdrawing the snackbar moves no focus unless
the person has moved focus to its Undo. With focus anywhere but the
Undo, a settle started at a list moment leaves focus where it was, and a
settle started by Replace moves focus as §8's row "Replace pressed while
a record names the old identity" says. Where focus is on the Undo as the
settle withdraws it, focus goes to the page's overflow button, as cards
§5.2's "When a snackbar goes while its Undo has focus" gives: the button
stays while the settle runs, its items shown disabled. The way back is
the overflow's Turn on, which is offered again however the settle ends:
as below for `added`, `unchanged` and a kept record, and after `refused`
as cards §5.2 offers it on any identity that is off (rust-ui-dev-02's
QUESTIONs 01a2447e-469d and 01a2447e-47cf). How the settle ends decides
what the first identity's page shows:

- `added` or `unchanged`: the page as it was before the new identity
  was removed, with `KeyReplacedBy`. After `added` the new identity is
  listed again, and it trusts no one: the removal outside the app
  deleted the new identity's trusted set, and the add writes the set
  empty (`LOCAL-IPC.md`, `admin.endpoints.remove` and
  `admin.endpoints.add`). Nothing copies the old identity's trust to
  the new identity again: that trust was copied once, on the person's
  confirmation (ADR-0067 decision 5). When the new identity is in
  front, it shows the notice that any identity trusting no one shows
  (in the form `human-client-ui.md` decides). A settle copies no
  trust, as architect-cto ruled (§12, Q-settle-trust).
- `refused`: the record is discarded as §5.3 discards it, and the
  first identity's page shows its block with Replace again and no
  `KeyReplacedBy`, as after the new identity's Remove (item 34). No
  `KeyReplaceFailed` is shown: the person saw this replacement finish,
  and the line would tell them that a replacement they did not just
  ask for had failed. The settle also ends this way when the new
  identity's key file is missing, since the add is then refused
  `key_missing`.
- any other answer, or a list that failed: the record is kept,
  `KeyReplacedBy` is not shown, and `KeyReplacedByUnknown` ("{new}
  has replaced this identity. InterWeave could not check whether {new}
  is still on this device. Choose Replace with a new identity to check
  again. Checking again does not make a second new identity.") is the
  block's last line, placed under the actions as `KeyReplaceUnknown`
  is, as text and not in `error`, with Replace offered among the
  actions above it. `KeyReplaceUnknown` is not shown, since its
  "{identity} has not changed" and its promise of a Finish replacing
  are not true of a finished replacement. When Replace is pressed, it
  settles the record again and mints no key (§5.3: while a record
  names the old identity, Replace opens no dialog). Turn on stays offered while the
  identity is off, and Turn off keeps its Undo, as §5.4 offers them
  once the mark is set: neither depends on the new identity. A settle
  withdraws that Undo (above); while the list still lacks the new
  identity after a settle has kept the record, no list moment starts
  another settle (§5.3). Once a list holds the new identity (an add whose
  answer was lost took effect), the record is no longer kept this way:
  the page is as `added` leaves it, `KeyReplacedBy` with no Replace
  (`STATE.md`, A 2026-12-05 (ii)).

This case does not cover a new identity that is in the list again
but whose key file is missing (an add applied late): no settle runs,
the replacement is finished, and the first identity's page shows `KeyReplacedBy`, not
`KeyReplaceNewKeyMissing` or Open {new}, whose "the replacement cannot
finish" is false once the mark is set. The new identity's page shows
the missing key as §4.1 does, without `KeyReplaceNewRemove`, which is
for an unfinished replacement, and offers Replace as §5.1 does for a
missing key: the new identity of a record whose second mark is set
may itself be replaced (`STATE.md`, A 2026-12-04).

## 6. Try again ("temporarily unusable", "key folder not safe")

Try again opens the key once more. Opened: the block is replaced by the
fingerprint row, nothing announced beyond §8. Refused again with the
same kind: `KeyNotNowAgain` ("InterWeave still could not use this identity's
key.", §10) under the
actions. The actions stay as they were: for "temporarily unusable"
with part 2 built, Try again and Replace (§5.1), and in every other
case Try again alone. Refused again with another kind: that kind's
block, with `KeyNoNewKey` and Replace where §3 and §5.1 give them, and
focus on its reason line (§8, "Try again, refused with another kind").
The same holds for Try again under "key folder not safe" (§4.1).

## 7. Next to other states

- **The store's key** (cards §7): when the store cannot be opened, its
  screen comes first and nothing of this note shows until the store is
  open. A Keystore change that invalidates the store's key may
  invalidate identity keys too; after the store's recovery, each such
  identity is in this state, with its own line.
- **A missing key file** is always the "missing" state, for every
  identity, from the Stage 22 release (ADR-0067 decision 5): a key
  made at open would name an id the configuration does not, so the
  silent first key (Q-missing, architect-cto's; ADR-0063 A 2026-10-24,
  2026-10-27) is withdrawn. An identity's key is made only where the
  identity is created: the desktop's by `transportctl endpoint init`
  or `adopt`, Android's at onboarding (ADR-0067 decision 4 as amended
  on architect-cto's branch, 840747b85, not yet on main). The same
  holds when the whole `endpoint-keys/` directory is missing outside
  the recovery flow. Until the Stage 22 release a key was made
  silently for an identity whose card no conversation held or might
  hold; §5.4's share-again predicate was the test.
- **Restore on fresh state** (identity note `IdR1NewKeys`): the person
  is told before the phrase that the words restore the PeerId, that
  each identity's key is gone, and that each identity is replaced by a
  new one, which contacts see as a new identity. On Android the first
  identity's key is minted at Restore (ADR-0067 A 2026-11-21, on
  architect-cto's branch, 840747b85, not yet on main), so it
  is a new identity and shows no state here. On a desktop state root
  whose configuration still names the key files, each such identity is
  in the "missing" state with `KeyNoNewKey` until it is replaced (§5)
  (`human-client-ui.md` §13).
- **Remove an identity** (cards §5.2) is unchanged and needs no key; its
  confirmation still names the key as going with it.
- **The command line**: the flag for a key change (ADR-0063 d. 6) is
  withdrawn with the key change itself (ADR-0067 decision 5); the
  command line makes no key under an existing identity either.

## 8. Accessibility

**Reading order**, §4.1's block: the heading (read with "warning"), the
reason line (for "key folder not safe", `KeyDirUnsafe`, then
`KeyDirUnsafePath` read as one item), `KeyCannotShare`, `KeyNoNewKey`
where §3 gives it, then the actions, if any; it sits where the
fingerprint row would, so it is read in the page's order. §4.2's row
reads its third line with the row: "{name}, {route label}, key cannot
be used" (not on a partly removed identity's row, §4.2). §4.3's sheet: title, "as {identity}", the reason line (with
`KeyDirUnsafePath` after it, as one item, for "key folder not safe"),
`KeyCannotShareHere`, Cancel, Open your card.

**Focus.** Every case, with its check:

| case | focus goes to | check |
|---|---|---|
| §4.1 opened | the page title (focusable heading), as cards §9's table for Your card | keyboard |
| the share sheet opens in this state | Open your card: it sends nothing and only opens the card page (§4.1), so the rule in cards §5.3, "Focus when the sheet opens", puts focus on Open your card | keyboard |
| §4.1, a kind with `KeyNoNewKey` | the page title, as above; `KeyNoNewKey` is text, read in order, not a stop of its own; Tab from the block goes to Replace with a new identity where §5.1 offers it, otherwise to the page's next control | keyboard; desktop screen reader reads it once, after `KeyCannotShare` |
| §4.1 with `KeyReplaceNeedsName` (§5.1, a page whose card has no name) | the page title, as above; `KeyReplaceNeedsName` is text, read in order after `KeyNoNewKey` (after Try again for "temporarily unusable"), not a stop of its own; Tab from the block goes to the page's next control. A Save of a name closes the page, and focus goes where cards §5.2 puts it after a valid Save. When the page is opened again, it shows Replace in the line's place, and Replace is a Tab stop of the block, as the row above says | keyboard; desktop screen reader reads it once, after `KeyNoNewKey` (after Try again for "temporarily unusable") |
| Replace with a new identity pressed | the dialog's Cancel | keyboard; screen reader reads the title, then the body in §5.2's order |
| the dialog cancelled (Cancel, Back, Escape, scrim) | Replace with a new identity | keyboard |
| Replace confirmed, while `KeyReplacing` shows | the block's progress line (the button that held focus is gone) | keyboard; screen reader announces `KeyReplacing` once |
| replaced | after the switch to the new identity (§5.4, no transition), the `KeyReplaced` line on its card page, which is announced by being focused, not again | keyboard; screen reader |
| Back from the new identity's page after Replace on the first identity held alone, from the page Your card opened (§5.4, Q9) | the new identity's row in Your identities, not the list's title that identities F4 gives when Your identities opens: the person comes back from the new identity's page, not from the menu, and the row opens the page the person came from | keyboard |
| step 5 stopped after the old identity's rows were deleted (§5.3; under Replace or Finish replacing) | as "replaced": `KeyReplaced` on {new}'s card page, announced by being focused; the snackbar `IdentityRemoveUnfinishedRows` takes no focus and is announced once, after `KeyReplaced` (after `KeyReplacedTrustNotCarried` where that line shows) | keyboard; screen reader reads `KeyReplaced`, then `KeyReplacedTrustNotCarried` where that line shows, then the snackbar, once each |
| replaced, or step 5 stopped after the old identity's rows were deleted, with `KeyReplacedTrustNotCarried` shown (§5.4, "Where the trusted set did not follow") | `KeyReplaced`, as in the rows "replaced" and "step 5 stopped after the old identity's rows were deleted" above; `KeyReplacedTrustNotCarried` is text, read in order after `KeyReplaced`, not a Tab stop of its own and never focused | keyboard: Tab from `KeyReplaced` skips the line; desktop screen reader reads `KeyReplaced`, then `KeyReplacedTrustNotCarried`, once each, then the snackbar where one shows |
| the replacement failed | `KeyReplaceFailed`, announced by being focused, not again | keyboard; screen reader |
| Replace confirmed, Replace pressed while a record is kept, or Finish replacing pressed or confirmed, and refused before step 1 or a settle starts (§5.4, "Refused before step 1"), the first press or a later one | `KeyReplaceRefused`, announced by being focused, not again; it is placed under the actions, so Shift+Tab reaches the action pressed and Tab the next line or control; where the block draws no Replace or Finish replacing (§5.4), it stands where the actions would stand: before `KeyReplaceUnknown` or `KeyReplacedByUnknown` where one of these two lines shows, and as the block's last line otherwise. Shift+Tab then reaches the previous Tab stop and Tab the next line or control, as under the actions. Where the block still draws an action, such as Try again, the previous Tab stop is that action. Where the block draws no action, the previous Tab stop is the last of the block's lines that is a Tab stop of its own: `KeyReplaceUnfinished`, or the trust line under it. `KeyReplaceUnfinished` and the trust line stay Tab stops while `KeyReplaceRefused` shows (their own rows, below in this table), so `KeyReplaceRefused` never changes which lines are Tab stops (rust-ui-dev-02's QUESTION 01a24c31-af24, Q2 (a)). Where the block has neither such an action nor such a line, the previous Tab stop is the page's control before the block. The block's other text lines, `KeyNoNewKey` among them, are not Tab stops of their own | keyboard; screen reader |
| Replace pressed while a record names the old identity (§5.3, settling), and not refused before the settle starts (the row above) | the block's progress line, as while `KeyReplacing` shows; then, for a finished first identity's record (second mark set, §5.4), as the row for that record's settle below; otherwise as `added`/`unchanged` (the `KeyReplaceUnfinished` row below), `refused` (as "the replacement failed") or kept (the next row) | keyboard; screen reader announces `KeyReplacing` once |
| a settle started by Replace ended with the record kept | `KeyReplaceUnknown`, announced by being focused, not again; it is placed under the actions, so Shift+Tab reaches Replace and Tab the page's next control | keyboard; screen reader |
| a settle of a finished first identity's record (second mark set, §5.4) ends | Started by Replace and ended with the record kept: `KeyReplacedByUnknown`, announced by being focused, not again; Shift+Tab reaches Replace and Tab the page's next control, as the row above. Started by Replace and ended `added` or `unchanged`: `KeyReplacedBy`, announced by being focused, not again, and not a Tab stop once focus leaves it; `KeyReplacedBy` sits above the block's actions (§5.4), so Shift+Tab reaches the `KeyDirUnsafePath` line where it is shown, else the page's control before the block, and Tab reaches Try again where the block draws it, else the page's next control. Started by Replace and ended `refused`: Replace, which the block draws again, announced by its name only, with no line saying that anything failed (`STATE.md` A 2026-12-04: the person is not told that a replacement failed). Started at the app's open, however it ended: as the row for the page opened while such a settle runs. Started at another list moment: as the next row | keyboard; screen reader |
| a settle started by a list moment other than the app's open (§5.3: a record that names the first identity) ends while the old identity's page is open | focus stays where it was, and the page shows what the settle left; the line the settle leaves is read in order, not focused | keyboard |
| the old identity's page opened while a settle at the app's open runs | the page title, as §4.1; the progress line is read in order and announced once when the settle ends, with the line it ends on | keyboard; screen reader |
| the old identity's page with `KeyReplaceNewKeyMissing` opened, or Finish replacing pressed and ended in it | the page title when opened; after Finish replacing, `KeyReplaceNewKeyMissing`, announced by being focused, not again; Tab reaches Open {new} after it | keyboard; screen reader |
| Open {new} pressed | the new identity's page title, as §4.1; `KeyReplaceNewRemove` read in order, then the page's controls; Back returns to the old identity's page, focus on Open {new} | keyboard |
| the new identity's page opened while a record that names it is kept with `KeyReplaceUnknown` (§5.3) | the page title, as §4.1; `KeyReplaceNewUnknown` is text, read in order where `KeyNoNewKey` would be, not a stop of its own; Tab from the block goes to Try again where §3 keeps it, else to the page's next control, never to a Replace | keyboard; desktop screen reader reads it once, after `KeyCannotShare` |
| a settle ends while that page is open (a list moment's settle, identities §7's clean-up rule) | stays where it was, and the page shows what the settle left (§5.3); where the record was discarded and the identity leaves Your identities, identities F22 | keyboard |
| the new identity removed from its page while the replacement was unfinished | as identities §7's Remove done; on returning to the old identity's page, Replace with a new identity, in the block | keyboard |
| the old identity's page with `KeyReplaceUnfinished` opened | the page title, as §4.1; Tab reaches `KeyReplaceUnfinished`, then the trust line under it where one shows, then Finish replacing; `KeyReplaceUnfinished` and the trust line are each a Tab stop of its own | keyboard |
| Turn off chosen on a first identity that a record names with its second mark unset (`KeyReplaceUnfinished`, `KeyReplaceUnknown` or `KeyReplaceNewKeyMissing`, §5.3), the identity on | the overflow then holds no item (no Turn on while the mark is unset, no Make default on an identity that is off, no Remove on the first identity), so the overflow button is removed and focus moves to the page title, as cards' row for a change that leaves no button (identities F31; rust-ui-dev-02's Q7, REPLY 01a23fd1-8598); `ConfirmIdentityOff` has no Undo, so nothing in the snackbar takes focus; the page's block is unchanged except that `KeyCannotShareOff` shows in place of `KeyCannotShare` (§3), a change that takes no focus; where the Turn off's end is a list moment at which §5.3 settles the record, the block instead shows `KeyReplacing` and then what the settle left, as the row for a settle started by a list moment says | keyboard |
| a replaced first identity's page opened, the record's second mark set, and the record not kept by a settle, or kept but with the new identity held by a list since, the identity off or turned on again (§5.4) | the page title, as §4.1; `KeyReplacedBy` is text, read in order after `KeyNoNewKey` where §3 shows it, else after `KeyCannotShare`, not a stop of its own; Tab from the block goes to Try again where §3 keeps it, else to the page's next control, never to a Replace or a Finish replacing | keyboard; desktop screen reader reads it once |
| a replaced first identity's page opened while a settle has left its record kept and no list since has held the new identity (`KeyReplacedByUnknown`, §5.4) | the page title, as §4.1; `KeyReplacedByUnknown` is text, read in order after the block's actions, not a stop of its own; Tab from the block reaches Try again where §3 keeps it, then Replace, then the page's next control | keyboard; desktop screen reader reads it once |
| a list holds the new identity while that page is open with `KeyReplacedByUnknown` (§5.4) | focus stays where it was, except where it was on Replace, `KeyReplacedByUnknown` or `KeyReplaceRefused`: these are gone, and focus moves to `KeyReplacedBy`, announced by being focused, not again | keyboard; screen reader |
| Turn on or Turn off chosen on that page, and the Undo of Turn off | stays on the overflow button, as cards §9 item 1's focus table; the block changes only in its consequence line, which is `KeyCannotShare` while the identity is on and `KeyCannotShareOff` while it is off (§3); that change takes no focus, so nothing in the block takes focus; where the end of the Turn on or Turn off starts a settle (§5.3), as the next row | keyboard |
| a settle of that page's record starting at the end of a Turn on or a Turn off of it, or while a Turn off's snackbar shows (§5.4) | at the Turn off's end, `ConfirmIdentityOff` shows without Undo (`ConfirmIdentityOn` has none); later, the snackbar and its Undo close as the settle starts. Nothing in the snackbar takes focus, so focus does not move when its Undo goes, unless the person moved focus to the Undo. With focus anywhere but the Undo: when Replace started the settle, focus moves as the row "Replace pressed while a record names the old identity" says; when a list moment started it, focus stays where it was (after a Turn off's end, focus is on the overflow button, whose items are shown disabled while the settle runs). With focus on the Undo as it goes, focus moves to the overflow button (cards §5.2, "When a snackbar goes while its Undo has focus") | keyboard; with focus on the Undo, as cards §9 item 1's row "a snackbar goes while its Undo has focus" checks it |
| Finish replacing pressed, and not refused before the settle starts (§5.4, "Refused before step 1") | the progress line, then as "replaced", or as one of the four stops below | keyboard; screen reader |
| Finish replacing pressed with the list still to be written and over its bound (§5.3) | the dialog's Cancel | keyboard; screen reader reads `KeyReplaceFinishTitle`, then `KeyReplaceListOver` |
| that dialog cancelled (Cancel, Back, Escape, scrim) | Finish replacing | keyboard |
| that dialog confirmed | as "Finish replacing pressed" | keyboard; screen reader |
| steps 2 to 5 refused for another reason (the list's count risen at the write among them, §5.3 step 2), or step 2 stopped at a refusal the client cannot take as the row bound, or at the row bound with the read of "Which line shows" not answered (§5.3), under Replace or Finish replacing | `KeyReplaceUnfinished`, announced by being focused, not again, and a Tab stop of its own while it shows; Tab reaches Finish replacing after it | keyboard; screen reader |
| step 2 stopped at the trust overlay's row bound with an identity of this client other than this one and {new}, with its own set, trusting someone in both its lists (§5.3, "Which line shows"), under Replace or Finish replacing | `KeyReplaceTrustFull`, announced by being focused, not again, and a Tab stop of its own while it shows; `KeyReplaceTrustFullRemove`, where shown, is text, read in order after it, not a stop of its own; Tab reaches Finish replacing after it | keyboard; screen reader reads `KeyReplaceTrustFullRemove` once, after `KeyReplaceTrustFull` |
| step 2 stopped at the trust overlay's row bound with no identity of this client other than this one and {new}, with its own set, trusting anyone in both its lists, and with the first identity, where it is not this one and has no own set, showing no peer as trusted (§5.3, "Which line shows"), under Replace or Finish replacing | `KeyReplaceTrustFullOutside`, announced by being focused, not again, and a Tab stop of its own while it shows; Tab reaches Finish replacing after it | keyboard; screen reader reads `KeyReplaceTrustFullOutside` once, and no `KeyReplaceTrustFullRemove` |
| step 2 stopped at the trust overlay's row bound with no identity of this client other than this one and {new}, with its own set, trusting anyone in both its lists, and with the first identity not this one, without its own set, and showing trusted peers (§5.3, "Which line shows"), under Replace or Finish replacing | `KeyReplaceTrustFullInherited`, announced by being focused, not again, and a Tab stop of its own while it shows; Tab reaches Finish replacing after it | keyboard; screen reader reads `KeyReplaceTrustFullInherited` once, and no `KeyReplaceTrustFullRemove` |
| a row under `KeyShareAgainTitle` | the conversation's share sheet, as cards §5.3 opens it | keyboard |
| back on the new identity's card page from a row's conversation, the card shared | the next row of the list, else Done | keyboard |
| back on the new identity's card page from a row's conversation, not shared | the row that opened it | keyboard |
| Done under the list | the new identity's fingerprint row (the list and Done are gone) | keyboard |
| the page goes to the background during `KeyReplacing` (the step, or a settle) | on return, as "replaced", "failed", "not known" (`KeyReplaceUnknown`), unfinished, or the new identity's key missing, according to what the step or settle left; for a settle of a finished first identity's record (second mark set, §5.4), as the row for that record's settle above; the announcement is made on return, once | keyboard; screen reader |
| a card row's Cancel answered while the step runs (§5.3 step 3) | stays where it is; a success is announced once after the step's own announcement | keyboard; desktop screen reader |
| Try again, opened | the fingerprint row | keyboard |
| the `KeyDirUnsafePath` line ("key folder not safe"), on the page | reached by keyboard in reading order before Try again, so the path can be selected and copied; it opens nothing | keyboard; screen reader reads it once |
| the `KeyDirUnsafePath` line, in the share sheet | reached by keyboard in reading order before `KeyCannotShareHere` and the actions, so backwards from Open your card, where the sheet's focus opens; selectable and copyable, it opens nothing | keyboard; screen reader reads it once, with the reason line |
| Try again, refused again | `KeyNotNowAgain` | keyboard; screen reader |
| Try again, refused with another kind (§6; the Try again button may be gone) | the new kind's reason line (for "key folder not safe", `KeyDirUnsafe`, with `KeyDirUnsafePath` next in reading order), announced by being focused, not again; Tab then reaches the kind's action (for "key folder not safe", after the `KeyDirUnsafePath` line): Try again where §3 keeps it, else Replace with a new identity where §5.1 offers it, else the page's next control | keyboard; screen reader |
| Open your card from the sheet | as cards §5.2 | keyboard |
| Back from §4.1 to the sheet, Try again opened the key | where focus would go if the sheet opened in the state it now shows (cards §5.2, §5.3 "Focus when the sheet opens"): Cancel when the card can be shared, never Share | keyboard |
| Back from §4.1 to the sheet, no key | Open your card | keyboard |

The Stage 21 rows for Make a new key, its dialog, `KeyMaking` and the
made and failed results are withdrawn with it; the rows above for
Replace take their place.

On Android every screen-reader check is a blocked precondition while
TalkBack does not reach the app (cards §8); the keyboard checks run.

**Not by colour alone**: the warning icon and the words carry the
state; `error` repeats them. The icon's colour and the heading in
`error` hold 4.5:1 on every surface the block can sit on — the page's
`surface` and, in the sheet, the sheet's container — in light and
dark.

**Targets**: Try again, Replace with a new identity, Finish replacing,
Open {new}, each row under `KeyShareAgainTitle` and Done are at least
48 dp tall on Android and 24 px on the desktop.

**Motion**: the progress indicator (§5.3) is the platform's; with
reduced motion it is the platform's reduced form. The switch after
Replace has no transition (§5.4).

## 9. Acceptance

On both clients unless said; Android's screen-reader checks blocked as
§8 says.

1. Android, a device row (`human-client-ui.md` §13): remove the
   identity's wrapping key from the Keystore, start the app: the
   identity's page shows `KeyStateTitle`, `KeyLostDevice` and
   `KeyCannotShare` and `KeyNoNewKey`, and no action; conversations
   send and receive as before.
2. Android: a `filesystem-only` key file in the identity's place shows
   `KeyBelowDevice`; desktop: a Keystore-sealed file shows
   `KeyOtherDevice`; on both, a file of another identity, a version
   byte below this build's, and a file over the record bound each show
   `KeyDamaged`; a version byte above this build's, and an unknown
   custody byte, show `KeyNewerVersion`; desktop: the key file made
   readable by the group shows `KeyExposed`, and the key file at mode
   0000 (owned by this user, so the open is refused) shows `KeyDamaged`.
   Another user's 0600 key file (`KeyExposed`, §3) is not checked:
   making one needs a privilege a test run does not have.
3. With two identities, the list's row of the one in this state shows
   `KeyStateRow` with the icon, and only that row.
4. Share in a conversation of that identity shows the sheet with the
   reason line, `KeyCannotShareHere` and Open your card, focus on Open
   your card; no Share control; nothing is sent. With the card's name
   also empty, the sheet shows the same, not Add your name.
5. On the page, Save of a changed name works in this state.
6. Withdrawn (ADR-0067 decision 5): Make a new key and its dialog.
   In its place: for every kind but "temporarily unusable" and "key
   folder not safe", the page shows `KeyNoNewKey` after
   `KeyCannotShare` and no control in the block, on both clients.
7. Withdrawn (ADR-0067 decision 5): the counterparty's key change. A
   different key is another identity; item 25 checks what the
   counterparty sees.
8. Withdrawn with the Stage 21 step (its cut points); item 24 checks
   the replacement's.
9. Withdrawn with §5.3 (a failed new key).
10. A key that cannot be opened transiently (a test seam returning a
    platform cipher error once): `KeyNotNow` and Try again; Try again
    opens it and shows the fingerprint.
11. An identity's key file removed starts in the "missing" state
    with `KeyNoNewKey`, and no key is made by itself, whether or not
    the identity ever shared its card, has an own-card row pending or
    has neither; with the whole `endpoint-keys/` directory removed,
    every identity does the same. A restart shows the same state, and
    no file appears in `endpoint-keys/`.
12. Focus follows §8's table, row by row, by keyboard; on the desktop,
    the screen reader reads §8's order and each announcement once.
13. Withdrawn with the Stage 21 step (pending own cards and the Cancel
    snackbar at a new key); item 26 checks the replacement's.
14. A key file of non-text bytes, and one of mode 0000 owned by this
    user, each show `KeyDamaged`, not `KeyNotNow`. Desktop: in a private
    `endpoint-keys/`, a directory of mode 0700 in the key file's place,
    a FIFO of mode 0600 in the same place, and a Unix socket of mode
    0600 there, each owned by this user, each show `KeyDamaged`, not
    `KeyExposed` and not `KeyNotNow`; the open does not wait for the
    FIFO. A device file is not checked: making one needs a privilege
    or a mount that allows devices, which a test run does not have.
    With identities' Remove built, four runs, each with one entry at
    the key path of an added identity: in three runs, one each of the
    three entries above, with the directory empty, and in the fourth, a
    0700 directory that holds one file.
    Remove completes in each run and the identity is gone; the empty
    directory, the FIFO and the socket are gone from the key path, and
    the directory that holds a file is still there with its file. With
    part 2 built, Replace of such an identity shows the result (§5.4)
    in each of the four runs, never `KeyReplaceUnfinished`. In a fifth
    run, a seam makes the unlink of an ordinary key file fail with an
    I/O error: Remove shows `IdentityChangeFailed` (identities §7), the
    identity is still listed and its key opens. Replace is not offered
    for a key that opens (§5.1), so with part 2 built, a sixth run uses
    the same seam on a key file of bytes that are not text, a regular
    file that the page shows as `KeyDamaged`: Replace shows
    `KeyReplaceUnfinished` with Finish replacing, as with item 31's seam
    that refuses step 5.
15. Desktop, in three runs: `endpoint-keys/` at mode 0755 over a 0600
    key file, over a 0644 key file, and with no key file. Each run
    shows `KeyDirUnsafe` with the path and Try again, no `KeyNoNewKey`
    and no Replace, and the directory's mode is not changed. In the
    run with no key file, Try again pressed before the person makes
    the directory 0700 shows `KeyNotNowAgain` under Try again, and
    focus is on `KeyNotNowAgain` (§8, "Try again, refused again"); the
    directory's mode is still not changed. After the person makes the
    directory 0700, Try again has these results: in the 0600 run, the
    key opens and the page shows no block; in the 0644 run, the page
    shows `KeyExposed` and `KeyNoNewKey` (and Replace, with part 2
    built), and the key does not open; in the run with no key file,
    the page shows `KeyMissing` and `KeyNoNewKey` (and Replace, with
    part 2 built). In the 0644 run and the run with no key file, focus
    after Try again is on the new reason line, and Tab reaches Replace
    with part 2 built, else the page's next control (§8, "Try again,
    refused with another kind"). A further run at mode 0711 over a
    0600 key file shows `KeyDirUnsafe` as the 0755 run does, though no
    other user can list that folder.
16. Desktop: `endpoint-keys/` replaced by a link to a private directory
    shows `KeyDirUnsafe` with the path and Try again, and no
    `KeyNoNewKey`; the link is not followed, changed or replaced; after
    the person puts a private directory there, Try again shows the
    state the open then finds.
17. Desktop: `endpoint-keys/` owned by root with mode 0700 shows
    `KeyDirUnsafe`, not `KeyDamaged`, with Try again alone.
18. Desktop: `endpoint-keys/` replaced by a regular file shows
    `KeyDirUnsafe` with `KeyDirUnsafePath` and Try again alone; Share
    in a conversation of that identity shows the same two lines in the
    sheet.
19. No kind of §3's table shows a Make a new key control, on either
    client, on the page, in the share sheet or in a menu; `KeyNotNow`
    shows Try again alone, and refused again (item 10's seam returning
    the platform error twice) shows `KeyNotNowAgain` with Try again
    alone. This item checks `KeyNotNowAgain` for part 1 only; with
    part 2 built, item 21 checks it.
20. With every kind of item 2 and `KeyMissing` in turn, the sheet of
    §4.3 shows the reason line and `KeyCannotShareHere` and not
    `KeyNoNewKey`; Open your card opens the page, which shows it.

Items 1, 6 and 19's "no action" describe part 1's interim. With
part 2 built, every kind that shows `KeyNoNewKey` also shows Replace
with a new identity after it wherever §5.1 offers Replace, and item 21
replaces "no action" in items 1, 6 and 19 there.
Items 21–46 are part 2's. On a client that does not yet offer Replace
on the first identity (§5.1, ruling 6 of REPLY 01a237a6-be74), the
first identity's page shows part 1's interim as items 1, 6 and 19
say, and every run that expects Replace on the first identity is
blocked there until the client offers it: item 15's "and Replace,
with part 2
built" and its Tab to Replace (where the identity is the first),
item 21's on the first identity, item 22's, 23's and 29's first-identity
runs, item 30's on the first identity's key (a desktop configuration
always names it), and item 34. Item 33's run that turns the first
identity off waits for Turn off itself. On Android the same holds for
an added identity until Add and Remove are built in the Android app.
Items 43 and 46 wait for the first identity's replacement, as the runs above
do. Item 42 waits for the join per identity
(`design/2026-12-03-channel-join-leave.md`): until a client can Join,
no identity holds a stored join, and the item cannot be set up.
Q-link, Q-list, Q-trust and Q-carry are
ruled (REPLY 01a20525); items 33 and 35 check Q-bound's two answers
(§12, 2026-12-01). A cut "at a point" in
items 24 and 31 is a test seam that ends the process there, and so is
item 39's end between the add and the card; rust-ui-dev is to provide
these seams beside item 26's holding seam. Items 36 and 37 need seams on
the add's and the remove's answers. Item 36 (c) and item 24's last run
need one that keeps a written overlay from the running daemon. Item
28's runs need a seam that fails the seal (on Android, after the seal
has made the platform key) and one that fails the deletion of that
platform key. Item 37's last run needs one that fails the unlink of
the new key. Item 33 needs the overlay written before the daemon
starts, as `crates/transport/composition/tests/endpoint_set.rs`
writes it; item 35 needs a store seeded with more matching
conversations than the list holds, and a seam that adds or removes a
matching conversation between the dialog's count and the write.
Until each seam exists, the runs that need it are
blocked.

21. With part 2 built: every kind that shows `KeyNoNewKey` shows
    Replace with a new identity after it, except on an added identity
    that has no card (§5.1): an added identity whose card write was
    refused (`IdentityCardNotSaved`, identities §6.2, by a seam) and
    whose key file is then removed shows `KeyNoNewKey`, then
    `KeyReplaceNeedsName`, and no Replace; a Save of a name on its
    page closes the page as cards §5.2 says, and the page, when it is
    opened again, shows Replace in that line's place; the same with
    the first identity whose card was never saved
    (on Android, one made at onboarding) and whose key file is
    removed: `KeyNoNewKey`, `KeyReplaceNeedsName` and no Replace,
    then, after a Save of a name, the page, when it is opened again,
    shows Replace (Q10, j258);
    with the key made "temporarily unusable" instead (item 10's seam),
    such a page shows Try again, then `KeyReplaceNeedsName`. On a
    client that does not yet offer Replace on the first identity
    (§5.1), the first identity with no card shows `KeyNoNewKey` and
    neither Replace nor `KeyReplaceNeedsName`, before and after a Save
    of a name. `KeyReplaceNeedsName` is not a Tab stop. "temporarily unusable"
    shows Try again, then Replace as a text button, and no
    `KeyNoNewKey`; "key folder not safe" shows Try again alone. Replace
    is not in the share sheet or the list of identities. "Temporarily
    unusable" refused again (item 10's seam returning the platform
    error twice) shows `KeyNotNowAgain` with Try again and Replace, as
    §6 says; "key folder not safe" refused again shows `KeyNotNowAgain`
    with Try again alone.
22. Replace opens the dialog with focus on Cancel, and Enter cancels.
    For an added identity it shows `KeyReplaceBody`,
    `KeyReplaceCarries`, `KeyReplaceRemoves` and the Remove list of
    identities §7 with the same counts that identity's Remove would
    show, then `KeyReplaceKeepsList`, and Replace in `error`; for the
    first identity, `KeyReplaceBody`, `KeyReplaceCarries` and
    `KeyReplaceTurnsOff` (`KeyReplaceStaysOff` where it is already
    off, item 48), no `KeyReplaceKeepsList`, and Replace not in
    `error`; for "possibly a
    newer version's", `KeyReplaceOldNewer` too and Replace in `error`.
    With an own-card row Not sent, `KeyReplacePending` shows.
23. Replace confirmed on an added identity that had shared its card in
    conversations A and B: the client switches to a new identity with
    the old card's name and photo, a fingerprint different from any
    before and a new EndpointId; `KeyReplaced` is focused; the list
    shows A and B and no other; the old identity is in no list, and
    its conversations and contacts are gone. On the first identity,
    itself the default: the same, and the first identity is listed as
    off, its conversations readable, its page showing `KeyReplacedBy` and no
    Replace; the new identity is the default. After leaving the page,
    and after a restart, `KeyReplaced` is not shown and the list is.
    The default after Replace depends on where it was before (§5.3
    step 4): if the added identity was the default, the new identity
    is; if another identity C was the default, in an added identity's
    replacement or in the first identity's, C is still the default and
    the new identity is not, and in the first identity's
    replacement the first identity is listed as off in this case too.
24. Killed during `KeyReplacing`, at each point the step can be cut:
    before the record of step 1 is written, the next start shows the
    old identity in this state, unchanged (its card rows not
    withdrawn), with no new identity, no `KeyReplaceUnfinished`, and
    Replace, which then makes exactly one new identity; after the
    record is written but before the key is sealed, the next start
    settles the record (§5.3): the add is sent once and refused
    `key_missing`, the record is discarded, and the old identity
    stands as before, with `KeyReplaceFailed` under its actions and
    Replace, which then makes exactly one new identity; after the key
    is sealed but before the administrative add, the next
    start settles the record (§5.3): the add is sent once with the key
    the cut step minted, and the old identity's page shows
    `KeyReplaceUnfinished` and Finish replacing, which completes the
    replacement under that key and makes no third identity; after the add and
    before the first identity's second mark is set (after its turning
    off included, item 46 (g)) or, for an added one, before its
    rows are deleted (inside step 2 included), the old identity's page
    shows `KeyReplaceUnfinished` and Finish replacing, which completes
    the replacement and makes no third identity (Q-link); for an added
    one, after its rows are deleted and before the device's remove, the
    next start shows no record, no `KeyReplaceUnfinished` and no
    `KeyReplaced`, the new identity's page with the list, and the old
    identity as identities §7 says after a restart (§5.3, ruling 1 of
    REPLY 01a237a6-be74), its page showing `KeyNoNewKey` and
    `KeyReplaceNeedsName` with no Replace, since it has no card
    (§5.1), and Remove; after a Save of
    a name on that page, the page, when it is opened again, shows
    Replace, and Replace, when pressed, opens §5.2's dialog for a new
    replacement; after, as item 23. In the run that cuts
    the step between the record and the seal, no key file is at the
    new id's key path before the settle. One more run: the add is left
    ahead of the running device (its publish and restore are made to
    fail, and the add is answered `Internal`). Then the old identity
    is renamed, the failure is no longer made, and the app is
    restarted. The settle's add is refused `exists`, the record is
    discarded, and the old identity stands with `KeyReplaceFailed` and
    Replace, as in the run that cuts the step between the record and
    the seal.
25. After 23, A's row opens a conversation of the new identity with
    A's route and the share sheet; Share sends the new card, and A's
    counterparty's client shows it as a card of an identity it does
    not hold (cards' proposal for a new route), not a key change and
    not an update of the old contact. B's counterparty receives no
    card until B is shared from the list; a directory query of theirs
    may show the new endpoint once it is advertised, which is not a
    card and changes nothing in their contacts.
26. The old identity has a card row Not sent in C and one Sending in D
    that the transport has not taken (a test seam holding it), and a
    Cancel snackbar open on a third row in E: after Replace, C's and
    D's rows are withdrawn with no Undo and never sent (a restart
    included), E's snackbar is closed with no Undo, and C, D and E's
    conversations are on the list where the predicate (§5.4) holds
    for them. With step 1 failed by item 28's seam, C's and D's rows
    are not withdrawn and E's snackbar is still open.
27. The list survives leaving the page and a restart, until every row
    has been shared from or Done is pressed (Q-list); for an added
    identity, it is still there after its conversations were deleted.
28. Creating the new identity refused (a test seam): `KeyReplaceFailed`
    under the actions, the old identity unchanged, Replace offered
    again, and no second identity listed. With the add answered
    `refused` by the seam: the new key path is empty and the platform
    key gone before the administrative remove is sent (read in the
    client's log order), no record and none of the new identity's rows
    are left, and the next Replace opens §5.2's dialog. With the seal
    of the new key made to fail after the record is written: the add
    is answered `key_missing`, the record is discarded, and the same
    holds. On Android, with the seal made to fail after it made the
    platform key and before it wrote the key file: the platform key is
    deleted before the add is sent, no key file is ever at the new key
    path, the add is answered `key_missing`, and the same holds. In one
    more Android run, the deletion of that platform key is also made to
    fail: no add is sent, the record is kept, and `KeyReplaceUnknown`
    shows, never `KeyReplaceFailed`; the next settle's add, with still
    no key file at the path, is refused `key_missing`.
29. Q-trust and Q-carry: the old identity, added, trusts peers P and
    Q, each in both its lists, and holds R in its inbound list alone
    (an overlay written by hand), and holds contacts A (name, photo)
    and B. After Replace, the endpoint dimension of `admin.trust.list`
    for the new EndpointId lists P and Q as `administered`, in both
    lists, and not R (ruling 5 of REPLY 01a237a6-be74), and for the old
    one nothing (it is removed); the new identity's contacts are A and B with the same
    names, photos and routes; no counterparty receives a message or a
    card from the replacement (their clients show nothing new); and
    A's reply to the card shared from A's row is admitted and shown.
    On the first identity, the same for the new identity, and the
    first identity's own trusted set and contacts are unchanged.
30. A desktop restore whose configuration names two identities' key
    files that are gone: each shows "missing" with `KeyNoNewKey` and
    Replace, and is replaced from its own page; the first replacement
    changes nothing on the other's page.
31. Cut inside step 2 (item 24's seam), in two runs (rulings 2 and 3
    of REPLY 01a237a6-be74): cut before the write of the list and the
    contacts, the store holds neither the list nor any copied contact
    and the record's marker is unset; cut after that write and after P
    is copied, before Q, the store holds the list, A and B, and the
    marker is set. In each, Finish replacing writes the rest, and the
    new identity then lists P and Q once each, in both lists, and holds
    A and B once each. A seam refusing step 5 before the old
    identity's rows are deleted (its key path, its platform key, or
    the deletion of its rows) shows `KeyReplaceUnfinished` focused, not
    `KeyReplaceFailed`, and Finish replacing offered. A seam refusing
    the device's remove after the rows are deleted (ruling 1) shows
    the result instead: the switch to the new identity, `KeyReplaced`
    focused and the list, then the snackbar
    `IdentityRemoveUnfinishedRows` naming the old identity; no
    `KeyReplaceUnfinished`, no Finish replacing and no record; the old
    identity listed with `IdentityPartlyRemoved`, its page offering
    Remove and no Replace; and Remove there, with the seam lifted,
    ends done. In the run where the device's remove is refused, the
    old identity was added with "Anna Rossi" in the Name field and
    the Family name field empty, so its alias is `anna-rossi`. By
    cards §5.4.1's rule, `anna-rossi` and "Anna Rossi" are not the
    same name. The new identity has the old card's name,
    so `KeyReplaced` and the snackbar both show the old identity as
    `IdentityNameTwin`: the `{name}` is "Anna Rossi" (never
    `anna-rossi`), and the `{short}` is the second line of the old
    identity's row in Your identities.
    The default is read when step 4 runs, not when Replace is
    confirmed (§5.3 step 4). Two more runs test this, cut before the
    write of the list, on an added identity, with the old identity on
    and a third identity C held: with C the default when Replace is
    confirmed and Make default chosen on the old identity before
    Finish replacing, the new identity is the default after it; with
    the old identity the default when Replace is confirmed and Make
    default chosen on C before Finish replacing, C is still the
    default after it. And a third
    run in one session, with no restart: on the first identity, itself
    the default and on, C held, the step stopped before step 4 by item
    35 (e)'s seam (a matching conversation added before the write);
    Make default chosen on C, then Finish replacing confirmed: C is
    still the default, and the first identity is off.
32. The stored list holds remote routes and their order only: the
    store's row for it carries no title and no message text (read by
    the store's shape guard). A row's title is A's contact name; after
    A's contact is renamed under the new identity, the row shows the
    new name; a row whose route has no contact shows the route as the
    client shows a route. Removing the new identity removes the list.
33. Q-bound (b). Every start of this item takes the shipped
    `human-and-claude.yaml` for its endpoints only, with
    `trust.allowed_peers` empty, and every identity holding its own set
    (`admin.trust.list` answering `set: own`), except the run that says
    otherwise (architect-cto's ruling R2, 2026-12-01): the node's
    admission set unions the operator's list with every own set and is
    refused past `MAX_ALLOWED_PEERS` (`PeerTrustPolicy::admission`), so
    the file's `PEER_A` would take the full starts past it, and with
    `PEER_A` in the operator's list an unseeded first identity trusts
    it and a seeded one holds its two rows. The old identity, added,
    trusts P and Q, each in both its lists, P before Q in the inbound
    list `admin.trust.list` returns for it (§5.3 step 2's order, ruling
    5 of REPLY 01a237a6-be74), and another
    added identity W and the first identity trust enough people that,
    with the old identity's rows, the copy of P fits under
    `MAX_ENDPOINT_SET_ROWS` and the copy of Q does not. After Replace
    the page shows `KeyReplaceUnfinished` and `KeyReplaceTrustFull`,
    the latter focused, Tab reaching Finish replacing after it; the
    line names no figure; the endpoint dimension of `admin.trust.list`
    for the new EndpointId lists P and not Q, and the old identity is
    still listed. Finish replacing with nothing freed ends the same
    way and writes nothing more (the control). Then, in one run, W
    stops trusting one person: Finish replacing copies Q and
    completes, and the new identity lists P and Q once each. In a
    second run from the same start, W is removed: Finish replacing
    completes the same way. In a third, W is turned off: Finish
    replacing ends as before, with `KeyReplaceTrustFull`. In each
    of these runs the page shows `KeyReplaceTrustFullRemove` after
    `KeyReplaceTrustFull`, read in order and not a stop of its own,
    while W is listed; from a start without W,
    in which the first identity and the old one are each full in both
    lists (16,384 rows, §12) so that the first copy is refused, it shows
    `KeyReplaceTrustFull` and no `KeyReplaceTrustFullRemove`. In that
    start the first identity is turned off: brought in front, its Trust
    page lists its peers with Remove trust on each; after Remove trust
    on one, Finish replacing copies one peer, the new identity lists
    that one peer only, and the page shows `KeyReplaceTrustFull` again
    (§5.3, the first identity turned off as the only other identity).
    From a start in which the old identity is full in both lists, an
    endpoint the profile configures that is no identity of this client
    (in the shipped `human-and-claude.yaml`, the `claude` entry) is
    full in both lists with the old identity's peers (16,384 rows
    together; with other peers the node's admission set would be
    over its own bound), and no other identity,
    added or first, trusts anyone: after Replace the page shows
    `KeyReplaceUnfinished` and `KeyReplaceTrustFullOutside`, the latter
    focused, Tab reaching Finish replacing after it, and neither
    `KeyReplaceTrustFull` nor `KeyReplaceTrustFullRemove`, the same
    with an added identity W present that trusts no one; the line names no act
    in the app and no command. Finish replacing with nothing freed ends
    the same way (the control). Then that endpoint's set is emptied
    outside the app: Finish replacing copies the rest and completes.
    In a run from a start with one row fewer in that endpoint's
    set and one of those peers in the first identity's inbound list
    alone, put into its own set by an overlay written by hand
    (§5.3; under this item's starts no seed can give it that list,
    since the operator's list is empty and the shipped file's entries
    inherit, and `admin.trust.set` writes both lists), which its Trust
    page shows as not trusted: the page shows
    `KeyReplaceTrustFullOutside`, not `KeyReplaceTrustFull`.
    In a run from a start with that endpoint trusting all but one
    of those peers (16,382 rows together): Replace copies one peer,
    the page shows `KeyReplaceTrustFullOutside`, and the new identity
    lists that one peer.
    In a last run, from a start that differs in two things, that
    endpoint trusting all but one of those peers (8,190 rows) and the
    first identity trusting one of them (2 rows), 16,384 together:
    the page shows `KeyReplaceTrustFull`, not
    `KeyReplaceTrustFullOutside`.
    In the run that differs from the item's starts (ruling R1): the
    first identity holds no own set (as where its `admin.trust.seed`
    was refused at the row bound) and inherits at least one peer, the
    operator's list carrying peers the old identity trusts and only
    those; no identity with its own set other than the old one and
    {new} trusts anyone; and the copy stops at the bound. The page
    shows `KeyReplaceUnfinished` and `KeyReplaceTrustFullInherited`,
    the latter focused, Tab reaching Finish replacing after it, and
    none of `KeyReplaceTrustFull`, `KeyReplaceTrustFullRemove` or
    `KeyReplaceTrustFullOutside`; the line names no act in the app and
    no command, and says nothing of whether the other identities
    trust anyone. Finish
    replacing with nothing freed ends the same way.
34. On the first identity replaced, then the new identity removed: the
    record goes with it, and the first identity's page shows its block
    with Replace again and no `KeyReplacedBy`.
35. Q-bound (a), with the old identity holding N conversations that
    match §5.4's predicate, each shared at a distinct time:
    (a) N = 4,096: §5.2's dialog shows no `KeyReplaceListOver`, and
    after Replace the list holds 4,096 rows.
    (b) N = 4,100: the dialog shows `KeyReplaceListOver` with 4,096
    and 4, after the old identity's lines, and Replace as without it;
    Cancel changes nothing. After Replace the list holds 4,096 rows,
    the most recently shared in order, none of the four least recently
    shared, and the store reports no error and is not degraded.
    (c) N = 10,000: Replace is offered and completes, the line saying
    4,096 and 5,904.
    (d) The store alone: a write of 4,097 rows under one identity is
    refused by its own error, writes no row, and leaves the store
    neither degraded nor in recovery.
    (e) N = 4,096 at the dialog and one matching conversation added
    before the write: nothing of the list, the contacts or the
    trusted set is written for the new identity; the page shows
    `KeyReplaceUnfinished`, focused, and Finish replacing. Finish
    replacing opens §5.3's dialog with 4,096 and 1, focus on Cancel;
    Cancel leaves the page as it was, focus on Finish replacing;
    confirmed, the list holds 4,096 rows and the replacement
    completes. The same with 4,100 counted and 4,101 at the write.
    (f) 4,100 counted and one removed before the write: the step does
    not stop, and the list holds 4,096 rows.
    (g) N = 4,100 and the process ended between the add and the list
    (item 24's seam), the app restarted: Finish replacing opens the
    dialog with 4,096 and 4 before anything of step 2 is written. With
    N = 4,096 it runs without a dialog.
    (h) The order (§5.4, ruling 4 of REPLY 01a237a6-be74): N = 4,097,
    where conversation X has the oldest `card_shared_at` of all and an
    own-card row Not sent made after every other conversation's
    `card_shared_at`: the dialog says 4,096 and 1, and after Replace, X
    is the list's first row and the conversation with the next oldest
    `card_shared_at` is not on it.
    (i) The count unreadable (a test seam failing the dialog's count
    read): with N = 4,100, the dialog opens with no
    `KeyReplaceListOver` and Replace as without it; after Replace, the
    step stops before writing the list, the page shows
    `KeyReplaceUnfinished`, and Finish replacing opens §5.3's dialog
    with 4,096 and 4. With N = 4,096 the replacement completes with no
    second dialog.

36. Settling (§5.3), each with a test seam on the add after the record
    is written: (a) the add answers `Internal`: the old identity shows
    `KeyReplaceUnknown`, not `KeyReplaceFailed`, focused, with Replace;
    the record is still stored; Replace opens no dialog, writes no new
    key file (the key directory listed before and after), and sends
    the add again with the same key; where the old identity is an added
    one, a reconnection and Your identities opened while the record is
    kept send no add (the client's log), since only the open and
    Replace settle its record (§5.3; items 46(i) and 47(d) test the first
    identity's list moments); (b) the seam lets that add
    answer `added`: `KeyReplaceUnfinished` and Finish replacing; before
    Finish the node lists the old identity and exactly one new one,
    and after it, when the old one was added, the new one alone; (c) the add left ahead (the
    daemon writes the overlay and the seam keeps it from the running
    device), the app restarted: the list lacks the new id, the open
    re-sends the add, and its `unchanged` or `added` leads to (b), never
    to `KeyReplaceFailed`; (d) the list fails at the open: the record
    and the new key are kept and `KeyReplaceUnknown` shows; (e) in
    step 1 itself, the endpoint list read before the add made to fail
    (ruling 7 of REPLY 01a237a6-be74): the add is still sent once,
    read in the client's log, and its `added` goes on as item 23.
37. A refused settle whose remove answers `Internal`: the record is
    kept, `KeyReplaceUnknown` shows, and the next settle (the add now
    refused as `key_missing`, since the key path is empty) sends the
    remove again; on `EndpointUnknown` the record and the new
    identity's rows are deleted and `KeyReplaceFailed` shows. A
    refused settle whose unlink of the new key fails (a seam): no
    remove is sent (read in the client's log), the record and the key
    file are kept, and `KeyReplaceUnknown` shows.
38. Neither identities §7's clean-up rule nor §6.2's kept-key rule
    takes a record, the new identity's key or its rows while a record
    names it: with the add left ahead (item 36 (c)) and the list
    answering without the new id, the new key file and the record are
    still there after the list is read, before the settle's add. The
    old identity is not exempt (ruling 8 of REPLY 01a237a6-be74): with
    the replacement stopped in step 2 and the old identity, added and
    "missing", then removed from the device outside the app, the next
    list that answers without its id deletes its rows and the record
    with them; the old identity leaves the list, and the new one stays
    with what step 2 wrote and shows no `KeyReplaceUnfinished`, Finish
    replacing or `KeyReplaced`, as an ordinary identity. While the list
    lacks both ids (ADR-0061 decision 7, A 2026-12-02 (ii); identities
    §7): with the old identity an added identity in every set-up
    below (the first identity is always held, so the first identity
    would not leave the list), with the add left ahead (item 36 (c)),
    and with the old identity's key path empty and its endpoint
    removed outside the app, the list
    answering without either id leaves the old identity's rows, the
    record and the new key file, and the old identity is still listed,
    reading `IdentityUnavailable`, its page showing `KeyReplacing` and
    then what the settle's add leaves: `KeyReplaceUnfinished` in the
    `unchanged` set-up below, `KeyReplaceFailed` in the plain set-up,
    and `KeyReplaceUnknown` where a seam fails the add. The settle's add makes its alias again, the lowest suffix the
    list leaves free (§5.3), and the old endpoint's removal frees the
    old alias. So the run reaches `unchanged` only where the old alias
    is not lower than the new one. In the `unchanged` set-up the
    identities are `anna`, `anna-2` and the old one, `anna-3`, and
    `anna-2` is removed before the replacement, so the new identity
    takes `anna-2`. There the add is answered
    `unchanged` (the endpoint registered), and the next list that
    answers deletes the old identity's rows and the record. In the
    plain set-up, the old identity `anna` and the new `anna-2`, the
    freed `anna` is chosen again, the add is refused `exists`, the
    record is discarded, and the next list deletes the old identity's
    rows. The kept-key run is the plain set-up with the old identity's
    key file left at its key path, damaged (`KeyDamaged`, §3), in place
    of an empty key path. After the discard, the old identity's page
    shows `KeyReplaceFailed` and Replace. Then make the device answer
    `admin.endpoints.list` by a reconnection. After that list, the old
    identity is no longer listed in Your identities, the switcher or
    the switch, and its rows are still in the store (identities §7,
    "Once no record names it").
39. The process ended between the add and the card (a seam): the new
    identity is listed by its alias; Finish replacing writes its card
    with the old card's name and photo as they are then (the old
    card renamed before Finish: the new name), and completes. With the
    new card already written and renamed by the person, Finish
    replacing leaves it as it is.
40. The new identity's key file deleted while the replacement is
    unfinished: the old identity's page shows `KeyReplaceNewKeyMissing`
    and Open {new}, no Finish replacing and no Replace; Finish
    replacing pressed on a page shown before the deletion ends in that
    state, with nothing written (the store and `admin.trust.list`
    unchanged). The new identity's page shows `KeyReplaceNewRemove`
    and no Replace. Removing it deletes the record, and the old
    identity's page shows Replace again; Replace then makes exactly
    one new identity.
41. rust-ui-dev-02's QUESTION 01a238a2-cf2f, on each platform:
    (a) Replace confirmed: no `SwitchingTo` transition and no
    `ConfirmIdentitySwitched` snackbar shows; the new identity is in
    front with its card page open and `KeyReplaced` focused, the
    screen reader reading `KeyReplaced` once. This is checked in two
    runs, with the same result in both: one with the old identity in
    front, and one with another identity in front and the old
    identity's page opened from Your identities. (b) With a test seam that
    fails the read of the old identity's own-card rows when the dialog
    opens, and one row Not sent: the dialog shows no
    `KeyReplacePending`, and Replace is offered as without the seam.
    (c) After a replacement whose list holds rows, with another
    identity switched to and the new identity's page then opened from
    Your identities: no `KeyShareAgainTitle`, no rows and no Done; with
    the new identity then switched to and its page opened: the list
    and Done show, unchanged.

42. With the old identity holding a stored join of a channel, the
    Replace dialog shows `KeyReplaceChannels`; with none, it does not.
    After the replacement, the new identity's session holds no join of
    that channel and the new identity has no stored join of it
    (`design/2026-12-03-channel-join-leave.md`). (b) With a test seam
    that fails the read of the old identity's stored joins: the dialog
    opens, shows no `KeyReplaceChannels`, and Replace is offered and
    goes ahead.

43. Replacing the first identity with `channels.desired` naming a
    channel: the Replace dialog shows `KeyReplaceDesired`; with
    `channels.desired` empty, or replacing an added identity, it does
    not. Setup: no added identity holds a stored join of that
    channel. After the replacement, while the first identity is off,
    no identity's session holds a join of that channel until it is
    joined with Join; turned on again, the first identity's session
    holds it (item 46 (c)). Waits for
    the first identity's replacement (§9's preamble).
44. Refused before step 1 (rust-ui-dev-02's QUESTION 01a23a18-e06e),
    on each platform that offers Replace. Runs:
    - the store degraded, with `StorageDegraded` shown before the
      press;
    - a seam that fails the read of the `replaces` records;
    - the Replace dialog open on an added identity while a settle of
      another identity's record is made to start (a seam holding that
      settle's add);
    - Replace on the new identity of a kept record. The page does not
      offer Replace there, so a seam sends the press to the client
      directly.
    In each run, Replace confirmed (in the fourth run, sent by the
    seam) shows `KeyReplaceRefused`'s Replace form, in `error`, and
    focused. No `KeyReplacing` is shown. The press leaves no key file,
    record, administrative add (in the client's log) or listed
    identity beyond those present before it. Where the line stands
    and what the block offers:
    - first and second runs: under the actions, Replace still
      offered;
    - third run: the block's last line, no action offered while the
      held settle runs; Shift+Tab reaches the page's control before
      the block, never `KeyNoNewKey`;
      after the seam lets the settle end, Replace is offered again;
    - the third run's held settle, with the third run's page showing
      `KeyReplaceUnknown` (a kept record, item 37's first case) and
      Replace sent by the seam, because the page offers no Replace:
      the line, directly before `KeyReplaceUnknown`, and
      `KeyReplaceUnknown` still shown;
    - the third run's held settle, with the third run's page showing
      `KeyReplaceUnfinished` (item 24's seam) and Finish replacing's
      dialog confirmed after the held settle starts: Shift+Tab from
      the line reaches `KeyReplaceUnfinished`, or the trust line under
      it where one shows (item 33), never the page's control before
      the block, and Tab from the page title reaches
      `KeyReplaceUnfinished`, then that trust line where it shows;
    - on the desktop, the third run's held settle, with the third
      run's page showing `KeyReplacedByUnknown` (the page of item
      47(b)'s replaced first identity), and Replace sent by the seam,
      because
      the block draws no Replace while the held settle runs: the
      line, directly before `KeyReplacedByUnknown`, and
      `KeyReplacedByUnknown` still shown;
    - fourth run, with the new identity's key file removed so that its
      page draws §4.1's block: the block's last line, after
      `KeyReplaceNewRemove` where that shows; no Replace offered,
      before or after the press.
    Then, in the first run:
    - Replace pressed and confirmed again: the line is shown again and
      focused again.
    - With `KeyReplaceFailed` shown before the press, it is gone and
      the new line is in its place.
    - On an unfinished replacement (item 24's seam), Finish replacing
      pressed: the Finish replacing form, with `KeyReplaceUnfinished`
      still shown and Finish replacing still offered. With item 33's
      row bound set up so that `KeyReplaceTrustFull` shows, the same:
      `KeyReplaceTrustFull` stays.
    - With a record kept and `KeyReplaceUnknown` shown, Replace
      pressed (no dialog opens): the Replace form before
      `KeyReplaceUnknown`, which stays, and focus on the new line,
      never on a progress line.
    - With the line shown, the store takes writes again and Replace is
      pressed: the line is gone when the dialog opens, and is not
      shown under `KeyReplacing` after the confirm.
    - On the desktop, with the line shown beside `KeyReplaceUnknown`,
      the store takes writes again and a list moment's settle
      (identities §7's clean-up rule) ends with the page open: the
      block shows that settle's outcome, without `KeyReplaceRefused`.
    - The page left and opened again: no `KeyReplaceRefused`.
45. The new identity's page while the record is kept with
    `KeyReplaceUnknown` (§5.3), on each platform where Replace is
    offered (§5.1), set up as item 37's first case: the settle's add
    refused, the new key path emptied and the remove answering
    `Internal`, so that the device still lists the new id and its key
    is missing. (a) The new identity is in Your identities; its page
    shows §4.1's block with `KeyReplaceNewUnknown` in place of
    `KeyNoNewKey`, naming {old}, and no Replace. (b) A card saved on
    that page (name filled): still no Replace, and the line stays. (c)
    A press sent by item 44's fourth-run seam on this page: as item 44
    says for that run. (d) Tab from the block
    reaches the page's next control, never a Replace; the screen
    reader reads the line once, after `KeyCannotShare` (desktop). (e)
    On {old}'s page, Replace (no dialog) settles the record: with the
    remove now answering `EndpointUnknown`, the record and the new
    identity's rows are deleted, the new identity leaves Your
    identities, and {old}'s page shows `KeyReplaceFailed` and Replace.
    (f) With the seam instead keeping the key file and letting the
    settle's add answer `added` (item 36 (b)): the new identity's page
    shows what an unfinished replacement's new identity shows, and
    {old}'s page `KeyReplaceUnfinished` and Finish replacing. In no
    run does the node list more than the old identity and one new
    one.
46. Turn on on a replaced first identity (§5.4; ADR-0067 decision 5,
    A 2026-12-03), on each platform that offers Replace on the first
    identity (§5.1). Setup: item 23's first-identity run done, the
    first identity trusting `PEER_A` before it, a message of the
    first identity left Not sent before Replace, and the new
    identity's list not yet closed with Done.
    (a) The first identity's overflow offers Turn on. Chosen:
    `ConfirmIdentityOn`, the identity listed as on, and its page
    showing the block with `KeyReplacedBy` and neither Replace nor
    Finish replacing; Tab from the block reaches Try again where §3
    keeps it, else the page's next control (§8). The new identity is still the default, and its
    Trust page, its contacts and its list hold what they held before
    the Turn on.
    (b) `PEER_A` sends to the first identity's EndpointId: the message
    arrives in its conversation. A message sent from it is Accepted by
    remote transport, and the message left Not sent is tried.
    (c) With `channels.desired` naming a channel and no Join made: once
    the first identity is on, its session holds a join of that
    channel, and the new identity's holds none.
    (d) After a restart: the first identity is still on, and its page
    is as in (a).
    (e) Turn off chosen on it: listed as off, its page as after the
    replacement, Turn on offered again; Undo turns it on, as (a).
    (f) Desktop only, since this note names no way on Android to
    enable an identity outside the app: the first identity enabled
    outside the app, with the mark set
    (the command-line client's `identities enable`, the app closed):
    at the next start, the page is as in (a), with no Finish replacing
    and no `KeyReplaceUnfinished`.
    (g) The replacement cut after the turning off is answered and
    before the second mark is set (a seam built with the mark, which
    rust-ui-dev builds with the first identity's replacement): at the
    next start, the first identity is off, its page shows
    `KeyReplaceUnfinished` and Finish replacing, and neither Turn on
    in its overflow nor `IdentityDefaultNeedsOn`. On desktop only, as
    (f): run again with the first identity enabled by
    `identities enable` before that start: the same page, the identity
    on. In both, Finish replacing completes: the first identity is
    off, the mark is set, and the page and overflow are as after the
    replacement, Turn on offered, and no third identity is made.
    (h) The replacement cut in step 5 after the new identity is made
    the default and before the first identity's turning off is sent
    (the same seam), on every platform: at the next start, the first
    identity is on, its page shows `KeyReplaceUnfinished` and Finish
    replacing, and its overflow Turn off and no Turn on. Turn off
    chosen: `ConfirmIdentityOff` with no Undo, focus on the page title,
    the overflow then holding no item (§8), the identity listed as
    off, the page unchanged except that `KeyCannotShareOff` shows in
    place of `KeyCannotShare` (§3), and still no Turn on. A restart leaves it so. Finish replacing then
    completes as in (g), and Turn on is offered.
    (i) The first identity turned off, then Replace confirmed on it
    with the add's answer lost (item 36's seam): `KeyReplaceUnknown`,
    and neither Turn on in its overflow nor `IdentityDefaultNeedsOn`.
    A settle that then discards the record (as item 37's second
    settle does): `KeyReplaceFailed` shows, and Turn on is offered
    again. Again with the first identity on: Turn off chosen in
    `KeyReplaceUnknown` shows `ConfirmIdentityOff` with no Undo, focus
    on the page title (§8), and no Turn on; that Turn off's end is a
    list moment and no settle has kept the record yet, so it
    settles the record (§5.3): the seam counts a second add, and the
    block shows `KeyReplacing` until the settle ends. With that add's
    answer lost too, `KeyReplaceUnknown` shows again, and a
    reconnection and Your identities opened then send no further add
    (the seam's count). With item 40's set-up on
    the first identity (`KeyReplaceNewKeyMissing`): neither Turn on nor
    `IdentityDefaultNeedsOn`, and Turn off chosen while it is on shows
    `ConfirmIdentityOff` with no Undo and focus on the page title; Open
    {new}, then Remove of the new identity, deletes the record, and the
    first identity's overflow offers Turn on again.
    (j) Two identities held, the first on and not the default: while
    Replace on it runs (`KeyReplacing`, a seam holding the step), its
    overflow shows Turn off and Make default disabled, and no Remove;
    the same while a settle of its record runs (Replace pressed with
    the record kept, item 44's seam holding that settle's add). Again, with Turn
    off chosen on it first and Replace confirmed while that Turn off's
    snackbar shows: the snackbar is gone when `KeyReplacing` shows, and
    the overflow offers no Turn on while the step runs. Again with an
    added identity A held, on and not the default, beside the first
    identity on: while Replace on A runs (the same seam), A's overflow
    shows Make default disabled and offers no Remove (and no Turn off,
    which an added identity never offers); the same while a settle of
    A's record runs.
    (k) The first identity held alone: the page the menu's Your card
    opens offers Replace, and once replaced, the new identity's page
    is shown with `KeyReplaced`; Back leads to Your identities, listing
    the new identity and the first identity as off, focus on the new
    identity's row (§8).
    Waits for the first identity's replacement (§9's preamble).
47. A finished replacement of the first identity whose new identity
    the list lacks (§5.4; rust-ui-dev-02's QUESTION 01a241f4-a68f).
    Desktop only, since this note names no way on Android to remove an
    identity outside the app (as 46(f)). Setup: a third identity C
    held and on; item 23's first-identity run done (the second mark
    set); C made the default; then, with the app closed, the new
    identity's endpoint removed outside the app, its key file left in
    place. The removal is refused while the new identity is the
    default, and the start needs an identity on, so C is both the
    default and on. At the next start, with item 36's seam on the
    settle's add:
    (a) the add answered `added`: the first identity's page shows
    `KeyReplacedBy`, Turn on offered, and no Replace, Finish
    replacing or `KeyReplaceUnfinished`; the new identity is listed,
    and its Trust page shows no one trusted;
    (b) the add's answer lost: the page, opened, has focus on its
    title, and shows `KeyReplacedByUnknown`
    as the block's last line, under the actions, Tab reaching Replace
    before the page's next control, and no `KeyReplacedBy`
    or `KeyReplaceUnknown`, with Replace
    offered, Turn on offered, and no Finish replacing; Turn on chosen:
    `ConfirmIdentityOn`, the page unchanged except that
    `KeyCannotShare` shows in place of `KeyCannotShareOff` (§3); Turn
    off chosen then:
    `ConfirmIdentityOff` with Undo. Replace pressed while that snackbar
    shows, the add now answering `added`: the snackbar and its Undo
    close as the progress line shows, the identity stays off, and
    Turn on is offered when the settle ends; no dialog opens, no key is minted, the page
    shows `KeyReplacedBy` with no Replace, and focus is on
    `KeyReplacedBy` (§8); then the new identity's endpoint removed
    outside the app again and Your identities opened: a settle runs,
    the seam counting one more add; again from (b)'s state, Replace pressed, the
    add now answering `refused`: no `KeyReplaceFailed`, the block
    offers Replace with no `KeyReplacedBy` or `KeyReplacedByUnknown`,
    and focus is on Replace;
    (c) the add refused (the key file deleted before the start): no
    `KeyReplaceFailed`; the page shows the block with Replace and no
    `KeyReplacedBy`, and Replace then opens §5.2's dialog, which
    shows `KeyReplaceStaysOff` and no `KeyReplaceTurnsOff` (item 48);
    (d) from (a)'s state, Turn on chosen; then, with the app running,
    the new identity's endpoint removed outside the app again, and
    Turn off chosen on the first identity, the add answering `added`:
    `ConfirmIdentityOff` shows without Undo, the progress line shows,
    focus stays on the overflow button, and when the settle ends the
    page shows `KeyReplacedBy` with Turn on offered. Turn on chosen,
    the endpoint removed once more, and Turn off chosen with the add's
    answer lost: `KeyReplacedByUnknown`, focus still on the overflow
    button; then Turn on, Turn off, a reconnection and the list opened
    send no further add (the seam counts one for this removal), and
    the snackbar of the Turn off in that list keeps its Undo;
    (e) from (a)'s state, Turn on chosen, then Turn off chosen; while
    its snackbar shows, the new identity's endpoint removed outside
    the app and a reconnection made, the add answering `added`: the
    snackbar and its Undo close as the settle starts, focus does not
    move, and when the settle ends the page shows `KeyReplacedBy` with
    Turn on offered;
    (f) from (a)'s state, with the app closed, the new identity's key
    file deleted, then the app started: no settle runs (the seam counts
    no add), the first identity's page shows `KeyReplacedBy` and no
    Replace, and the new identity's page shows §4.1's missing key,
    without `KeyReplaceNewRemove`, with Replace offered, which opens
    §5.2's dialog;
    (g) as (b), the seam keeping the add's answer from the client and
    the entry it wrote from the running device (item 36(c)); then, with
    focus on Replace, the seam releasing the entry and a reconnection
    made: no add is sent, the page shows `KeyReplacedBy` with no
    Replace, and focus is on `KeyReplacedBy`; then the new identity's
    endpoint removed outside the app and Your identities opened: the
    seam counts one more add.
    In no run is the second mark changed, and a restart after each
    leaves the page as the run ended. Waits for the first identity's
    replacement (§9's preamble).
48. Lines that were wrong after a replacement (2026-12-07, j265; found
    in the desktop run of item 47), on each platform that offers
    Replace on the first identity (§5.1); the runs from item 47(c)'s
    state are desktop only, as item 47 is:
    (a) Two identities with the same name: item 23's first-identity
    run done, the new identity keeping the old card's name. On the
    new identity's page, `KeyReplaced` names each identity as
    `IdentityNameTwin` (identities §6.1), and each `{short}` is the
    second line of that identity's row in Your identities; the screen
    reader reads the line once, as shown (desktop). The first
    identity's page, opened from Your identities while the new
    identity is in front, shows `IdentityNotInFront` with both
    identities in that form, and `KeyReplacedBy` names the new
    identity in that form. Then the new identity's card saved with
    another name: the first identity's page, opened again, shows
    `IdentityNotInFront` and `KeyReplacedBy` with each name alone.
    The other lines identities §6.1 lists use the same rule; this item
    runs it on the three that item 47's run met, and not on the others.
    (b) An identity that is off: on the first identity's page in (a),
    the block shows `KeyCannotShareOff` where `KeyCannotShare` would
    be, and no `KeyCannotShare`. Turn on chosen with the page open:
    `KeyCannotShare` in its place, focus where it was (on the
    overflow button), the screen reader reading `ConfirmIdentityOn`
    and not the changed line (desktop); Turn off chosen: back to
    `KeyCannotShareOff`. Item 47(c)'s page, which shows Replace on
    an identity that is off, shows `KeyCannotShareOff` too.
    (c) The dialog on an identity that is off: item 47(c)'s Replace
    opens §5.2's dialog with `KeyReplaceStaysOff` and no
    `KeyReplaceTurnsOff`; item 22's first-identity run, with the
    identity on, shows `KeyReplaceTurnsOff` and no
    `KeyReplaceStaysOff`. Replace confirmed in item 47(c)'s dialog:
    the identity stays off, as §5.3's step 5 leaves it, and the new
    identity's page shows `KeyReplaced` as in (a).
    Waits for the first identity's replacement (§9's preamble).

## 10. Strings

The Text column is language-culture-en's final English (2026-10-24;
part 1's rows, `KeyNoNewKey`, `KeyNewerVersion`, `KeyCannotShare` and
`KeyCannotShareHere`, 2026-11-23; `KeyDirUnsafe`, changed for Q-loose
and for folders at 0711 and 0701, 2026-11-23; `KeyNotNowAgain`,
2026-11-23; part 2's `KeyReplaceBody`,
`KeyReplaceCarries`, `KeyReplaceKeepsList`, `KeyReplaced`,
`KeyReplacedBy` and `KeyReplaceUnfinished`, 2026-11-23;
`KeyReplaceListOver`, `KeyReplaceFinishTitle`,
`KeyReplaceTrustFull`, `KeyReplaceTrustFullRemove` and
`KeyReplaceTrustFullOutside`, 2026-12-01;
`KeyReplaceTrustFullInherited`, 2026-12-01, REPLY 01a23355;
`KeyReplaceRefused`, 2026-12-03; `KeyCannotShareOff`,
`KeyReplaceStaysOff` and the changed `KeyReplaced`, 2026-12-07, j544); the third
column is what it must say. A row marked *retired* is not in the build from the Stage 22
release; it stays here as the record. Part 2's rows (§5) are
ux-designer's proposals for language-culture-en to finalise, marked
*proposed*. `{identity}` is the identity's card name, or its route
label without one (cards §5.7.6); `{path}` is the folder's full path
as the platform shows it, isolated as a path, never translated;
`{old}` is the replaced identity's name and `{new}` the new
identity's, each as `{identity}` is, and each as identities §6.1's
`IdentityNameTwin` ("{name} ({short})") where the line names two
identities with the same name, or is shown on the page of one of
them and names another with the same name (the usual case after a
replacement, §5.4; identities §6.1 lists the rows); `{limit}` and
`{left}`
(`KeyReplaceListOver`) are counts, formatted as the locale formats a
count.

| Key | Text | Where; must say |
|---|---|---|
| `KeyStateTitle` | This identity's key cannot be used | §4.1 heading |
| `KeyLostDevice` | This phone no longer allows InterWeave to use this identity's key. | Android, invalidated or gone; must not claim a cause the client cannot know |
| `KeyBelowDevice` | This identity's key has weaker protection than this phone requires, so InterWeave does not use it. | a downgrade; must say it is refused on purpose, not broken |
| `KeyOtherDevice` | This identity's key was saved on another device and works only there, not on this computer. | desktop, a sealed record |
| `KeyNewerVersion` | This version of InterWeave cannot use this identity's key, because the key file has a format this version does not know. A newer version may be able to use it. To find out, update InterWeave. | must name the update as the way to keep the key, and say only that a newer version *may* read it (§3: the client cannot know); names no new key, which is not offered (until the Stage 22 release it ended: "If you make a new key, you lose this key.") |
| `KeyDamaged` | This identity's key file is not valid, so the key cannot be used. | every damaged or foreign record, and anything but a regular file or a link in the key file's place |
| `KeyNotNow` | InterWeave could not use this identity's key. The problem may be temporary. Try again. | a platform error; must suggest trying again, not a loss |
| `KeyMissing` | This identity's key is missing from this device. | a lost file (§7); must not suggest the person deleted it |
| `KeyCannotShare` | You can still send and receive messages, but you cannot share this card. | after every reason; must say what is blocked and what is not, and name no time when the key works again, since for most kinds it never does (until 2026-11-23: "...until the key can be used.") |
| `KeyCannotShareOff` | This identity is off, so it cannot send or receive messages. You cannot share this card because this identity's key cannot be used. | §3, §4.1, in `KeyCannotShare`'s place while the identity is off (2026-12-07, j265); must say that the identity cannot send or receive because it is off, not because of the key, and that the card cannot be shared because of the key, not because the identity is off, so that the person does not expect Turn on to allow a share (language-culture-en, j544: "You cannot share this card." alone, after a sentence with "so", reads as a second result of being off); names no time when the key works again, as `KeyCannotShare`; does not name Turn on |
| `KeyMakeNew` | *retired* Make a new key | §4.1 action |
| `KeyStateRow` | Key cannot be used | §4.2 row line |
| `KeyNoNewKey` | InterWeave cannot give this identity a new key. | §3, §4.1, after `KeyCannotShare`, for every kind but `KeyNotNow` and `KeyDirUnsafe`; must say no new key can be made for this identity, so the person does not look for one; must not promise a later version, blame the person, or name an implementation term (EndpointId, derived); never in the share sheet (§4.3) |
| `KeyCannotShareHere` | You cannot share your card without this identity's key. | §4.3 sheet; as `KeyCannotShare`, no time when the key works again |
| `KeyOpenCard` | Open your card | §4.3 primary |
| `KeyNewTitle` | *retired* Make a new key for {identity}? | §5.1 title |
| `KeyNewBody` | *retired* The next time you share your card with a contact who has it, their app will show a warning that the card might be from someone else. Tell them it was you. Until then, nothing changes for them. | §5.1; must name the change, the warning they will see, and that nothing happens before a share |
| `KeyNewOld` | *retired* The old key will be deleted and cannot be used again. | §5.1, every kind but missing |
| `KeyNewOldNewer` | *retired* A newer version of InterWeave may be able to use the old key. To try to keep it, update InterWeave first. If you make a new key, you lose the old key. Updating later will not bring it back. | §5.1, newer version; must say the choice is the update or the loss, and claim no more than *may* |
| `KeyNewConfirm` | *retired* Make a new key | §5.1 confirm |
| `KeyMaking` | *retired* Making a new key… | §5.2 |
| `KeyMade` | *retired* This identity has a new key. Your contacts have the new key only after you share your card with them again. | §5.3 |
| `KeyShareAgainTitle` | *proposed (brought back, changed):* Share your new card in these conversations | §5.4 list heading; must say the card to share is the new identity's (Stage 21: "Share your card again in these conversations") |
| `KeyNewFailed` | *retired* InterWeave could not make a new key. Choose Make a new key to try again. | §5.3, failed before the old file was removed; says nothing about what changed |
| `KeyExposed` | Other users of this device may be able to read or change this identity's key file. To be safe, InterWeave does not use this key. | §3 "not protected"; must say why it is refused, and not suggest fixing the file |
| `KeyNewFailedGone` | *retired* The old key was deleted, but InterWeave could not make a new key. Choose Make a new key to try again. | §5.3, failed after the old file was removed; must say the saved key is gone and the new one was not made (architect-cto, Q-order) |
| `KeyDirUnsafe` (changed 2026-11-23) | This identity's key must be kept in a regular folder that your user account owns and that gives no permissions at all to any group or any other user. The location shown is not a folder like that, so InterWeave does not use any key kept there. Make the location shown a regular folder that your user account owns and that gives no permissions at all to any group or any other user, then choose Try again. | §3, desktop only; must be true for a symbolic link, a folder owned by another user account, a file where the folder should be, and (Q-loose, 2026-11-23) a folder that this user owns and that gives any permission to a group or other users, for which "owns" alone was already true, so the text also says that the folder must give no permissions to any group or any other user. Not "only your user account owns and can open": "only" may be read as covering the owner alone, and then the second sentence is false for that last folder (language-culture-en, j409); must be true whatever files the folder holds, no key file included, so it says "any key kept there" and not "the key" (language-culture-en, j410); must be true of a folder at 0711 or 0701, which the read refuses (any permission for another user) though no other user can list it, so "open" must not read as "list" to a person who checks their folder (review 6019805428; the words are language-culture-en's): it says "gives no permissions at all to any group or any other user", which the person can check against the folder's permissions, and not "can open" (language-culture-en, j411); must say what to make of it, since the client never changes what it does not own |
| `KeyDirUnsafePath` | Folder location: {path} | §4.1 and §4.3, desktop only, the line under `KeyDirUnsafe` wherever it shows; a label and the path, `{path}` last so no punctuation touches it |
| `KeyNewPending` | *retired* In some conversations, your card has not reached the contact yet. If InterWeave has not sent the card yet, making a new key cancels it. If InterWeave has already sent the card, it cannot be canceled, and the contact may still receive it with the old key. | §5.1, only when this identity has own-card rows not yet Accepted by remote transport; must not promise a cancellation the client cannot make (review round 3, F11) |
| `KeyNotNowAgain` (changed 2026-11-23) | InterWeave still could not use this identity's key. | §6, after Try again under "temporarily unusable" or "key folder not safe" refused with the same kind; must be true when no key file is there (a loose folder that holds none, a file where the folder should be), so not "the key", as if one were found; must not repeat the folder's state, which the reason line above says |
| `KeyReplace` | *proposed:* Replace with a new identity | §5.1 action; must name the result, a new identity, not a new key |
| `KeyReplaceNeedsName` | *proposed:* To replace this identity with a new identity, first save a name for this card. | §5.1, in Replace's place on a page whose card has no name, only where Replace would otherwise be offered and Save is allowed (2026-12-07, j258); must say that a saved name is what brings Replace, so the person does not read `KeyNoNewKey` as the end; must name the card's name as the thing to save, as `ShareCardNoName` does for sharing; must not promise that Replace makes a new key, nor name a time |
| `KeyReplaceTitle` | *proposed:* Replace {identity} with a new identity? | §5.2 title |
| `KeyReplaceBody` | *proposed (a sentence taken out of the final text):* InterWeave makes a new identity with this card's name and photo. To your contacts, the new identity is a different identity from {identity}, and they get the new identity's card only when you share that card with them. | §5.2, every case; must say: a new identity with the same name and photo; contacts see a different identity, and get its card only after a share. Says nothing of messages sent to the old identity, which the case's own line says (`IdentityRemoveLoses` for an added identity, `KeyReplaceTurnsOff` or `KeyReplaceStaysOff` for the first), since for the first identity they stop only while it is off (ADR-0067 decision 5, A 2026-12-03). Never "key change"; never that contacts cannot see the new identity before a share, since a trusted peer's directory shows it once advertised (REPLY 01a20525) |
| `KeyReplaceCarries` | The new identity trusts the people that {identity} trusts and gets a copy of the contacts of {identity}. Nothing is sent to these people. | §5.2, every case, after `KeyReplaceBody`; must say both copies, that they are the new identity's, and that nobody is told (Q-trust, Q-carry) |
| `KeyReplaceRemoves` | *proposed:* {identity} is then removed: | §5.2, an added identity, before identities §7's Remove list; must say the removal follows the new identity |
| `KeyReplaceKeepsList` | Only one thing of {identity} stays: a list of the conversations where you shared its card or tried to share it, so that you can share the new card with the same people. The list holds no messages. | §5.2, an added identity, after the Remove list; must say what stays (the list, Q-list) beside what goes, that it is the only thing kept, and that it holds no messages |
| `KeyReplaceTurnsOff` | *proposed:* {identity} is then turned off. You can still read its conversations and contacts. While {identity} is off, it cannot send or receive messages. | §5.2, the first identity while it is on as the dialog opens (`KeyReplaceStaysOff` where it is off); must say what stays (to read) and what stops (send and receive) and that it stops because the identity is off; names nothing as lost for good, since Turn on gives it back (ADR-0067 decision 5, A 2026-12-03); does not name Turn on |
| `KeyReplaceStaysOff` | {identity} stays turned off. You can still read its conversations and contacts. While {identity} is off, it cannot send or receive messages. | §5.2, the first identity when it is already off as the dialog opens, in `KeyReplaceTurnsOff`'s place (2026-12-07, j265); must say that it stays off, not that the replacement turns it off; then as `KeyReplaceTurnsOff`: what stays (to read) and what stops (send and receive) while it is off; names nothing as lost for good; does not name Turn on |
| `KeyReplaceListOver` | one: InterWeave then shows a list of the conversations in which to share the new card. The list can show at most {limit} conversations. It shows the {limit} conversations where you most recently shared or tried to share the card of {identity}, and not the other {left} conversation. other: InterWeave then shows a list of the conversations in which to share the new card. The list can show at most {limit} conversations. It shows the {limit} conversations where you most recently shared or tried to share the card of {identity}, and not the other {left} conversations. | §5.2, after the old identity's lines, and §5.3's Finish replacing dialog, only when more conversations match the list than it holds (Q-bound (a)); must say the bound, which are kept (the most recently shared), and how many will not be on the list; `{limit}` and `{left}` are counts formatted per locale; `{left}` is always 1 or more here, the first form for 1 and the second for any other count; must not say the replacement is refused or limited in any other way; must be true for the first identity (its conversations stay) and for an added one (deleted) |
| `KeyReplaceOldNewer` | *proposed:* A newer version of InterWeave may be able to use this identity's key. To try to keep this identity, update InterWeave first. | §5.2, "possibly a newer version's"; must say the choice is the update or the replacement, and claim no more than *may* |
| `KeyReplacePending` | *proposed:* In some conversations, this identity's card has not reached the contact yet. If InterWeave has not sent the card yet, replacing the identity cancels it. If InterWeave has already sent the card, it cannot be canceled, and the contact may still receive it. | §5.2, only when the old identity has own-card rows not yet Accepted by remote transport, and not when they cannot be read; must not promise a cancellation the client cannot make |
| `KeyReplaceChannels` | *proposed:* The new identity starts with none of this identity's channels joined. You can join them again as the new identity. | §5.2, only when the old identity holds a stored join of a channel, and not when its stored joins cannot be read; must say: the new identity joins none of the old one's channels; the person can join again; names no channel |
| `KeyReplaceDesired` | *proposed:* This device's settings automatically join some channels as this identity. After the replacement, while this identity is off, the settings do not join these channels as any of your identities. You can join them yourself as the new identity. | §5.2, only when the identity replaced is the first and `channels.desired` names a channel; must say: the settings' channels are joined for no identity while the first identity is off (turned on, it joins them again; ADR-0067 decision 5, A 2026-12-03); an identity holds one only by its own Join; names no channel |
| `KeyReplaceConfirm` | *proposed:* Replace | §5.2 confirm |
| `KeyReplacing` | *proposed:* Replacing {identity}… | §5.3 |
| `KeyReplaced` (changed 2026-12-07) | {new} has replaced {old}. Your contacts get the new card only when you share it with them. | §5.4, the new identity's page, that session only; must name both identities so that the person can tell them apart, each as `IdentityNameTwin` where the names are the same (§5.4), and that contacts get the new card only after a share; names {new} once, since in the twin form a second "{name} ({short})" makes the line longer and tells the person nothing new (language-culture-en, j544; until 2026-12-07: "...get the card of {new} only when you share that card with them."); as `KeyReplaceBody`, never that they cannot see the identity before it |
| `KeyReplacedTrustNotCarried` *proposed* (2026-12-24) | InterWeave could not check whether {new} trusts the same people as {old}, because {old} had been removed from this device outside InterWeave. {new} trusts only the people on its Trust page. | §5.4, "Where the trusted set did not follow", under `KeyReplaced`, that session only; must say that the trust the confirmation promised (`KeyReplaceCarries`) did not follow and why, in words true whether none of the old set, its first peers or an empty set reached {new}, so no figure and no "some" or "anyone missing"; must point to where the person sees whom {new} trusts; names both identities, each as `IdentityNameTwin` where the names are the same; must not say the replacement failed |
| `KeyReplacedBy` | {new} has replaced this identity. | §5.4, the first identity's page after it was replaced, off or turned on again, while the record names it, except while a settle has left the record kept and no list since has held the new identity (`KeyReplacedByUnknown`) |
| `KeyReplacedByUnknown` | *proposed:* {new} has replaced this identity. InterWeave could not check whether {new} is still on this device. Choose Replace with a new identity to check again. Checking again does not make a second new identity. | §5.4, a finished replacement of the first identity whose new identity the list lacks, the record kept after a settle; must say the replacement happened, must not say anything failed or that {identity} has not changed, and must say that no second new identity is made |
| `KeyReplaceFailed` | *proposed:* InterWeave could not make the new identity. {identity} has not changed. Choose Replace with a new identity to try again. | §5.4, step 1 failed and no record left; true only because nothing of the old identity is touched before step 1 (§5.3) and because it is never shown while a record is kept |
| `KeyReplaceUnfinished` | {new} was made to replace this identity, but the replacement did not finish. | §5.3, the old identity's page after a stop between steps 1 and 5 |
| `KeyReplaceTrustFull` | InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. To make room, choose one of your other identities, not {new}, and stop trusting someone as that identity. Then choose Finish replacing. | §5.3, under `KeyReplaceUnfinished` when step 2 stopped at the trust overlay's row bound, only where an identity of this client other than this one and {new}, holding its own set (`set: own`, ruling R1), trusts at least one peer, in both its lists as its Trust page shows it ("Which line shows"; else `KeyReplaceTrustFullOutside`, `KeyReplaceTrustFullInherited` or `KeyReplaceUnfinished` alone); must say what did not finish and why; then (Q-bound (b), 2026-12-01) the act that makes room, stopping trusting someone under an identity other than this one and {new}, and Finish replacing after it; the removal is `KeyReplaceTrustFullRemove`'s; no figure, since the bound counts rows (two for one person trusted both ways) over every endpoint, which no screen shows; must not point to the first identity's removal (refused) or to Turn off (frees nothing); a stated limit: naming no identity, its "one of your other identities" can lead the person to the first identity where that identity is not this one and has no own set, and its Remove trust is then refused at the bound or frees no row (§5.3) |
| `KeyReplaceTrustFullRemove` | Or, to make room, remove one of your other identities that you added and no longer use, but not {new}. | §5.3, after `KeyReplaceTrustFull`, only where the node has an added identity other than this one and {new}; must say the removal makes room and exclude the two identities of the replacement; must say the identity to remove is one the person added, since the first identity cannot be removed and is not one of the two, so without it the line reads as offering a removal the device refuses; never shown where the only other identity is the first one, whose removal the device refuses, nor with `KeyReplaceTrustFullOutside` or `KeyReplaceTrustFullInherited` |
| `KeyReplaceTrustFullOutside` | InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. This identity and {new} are the two identities in this replacement. None of your other identities trusts anyone. This device is full because of trust that was set on it outside this app. | §5.3, under `KeyReplaceUnfinished` in `KeyReplaceTrustFull`'s place, when step 2 stopped at the row bound, no identity of this client other than this one and {new} holding its own set trusts anyone, a peer in one list alone not counting, and the first identity, where it is not this one and has no own set, shows no peer as trusted ("Which line shows"; where it shows one, `KeyReplaceTrustFullInherited`, ruling R1); must say what did not finish and why, as `KeyReplaceTrustFull`'s first sentence does; that none of the person's identities other than this one and {new} trusts anyone, {new} excluded in words since it may trust the peers already copied, and in words that neither say nor imply that {new} trusts anyone, since where the first copy was refused it trusts no one; that the room is taken by trust set on this device outside the app; must name no act in the app and no command; must not say that nothing in the app can make room (false where a row in one list alone can be freed, §5.3) |
| `KeyReplaceTrustFullInherited` | InterWeave stopped before {new} trusted all the people that this identity trusts, because this device cannot hold more trusted people. This device is full because of trust that was set on it outside this app. | §5.3, under `KeyReplaceUnfinished` in `KeyReplaceTrustFull`'s place, when step 2 stopped at the row bound, no identity of this client other than this one and {new} holding its own set trusts anyone, a peer in one list alone not counting, and the first identity is not this one, has no own set and shows at least one peer as trusted ("Which line shows", ruling R1; architect-cto's acceptance, 2026-12-01); `KeyReplaceTrustFullOutside`'s musts less its sentence on the other identities: must say what did not finish and why, as `KeyReplaceTrustFull`'s first sentence does; that the room is taken by trust set on this device outside the app; must say nothing of whether the person's other identities trust anyone, since the first identity's Trust page shows trusted peers; must name no act in the app and no command; must not say that nothing in the app can make room (false where a row in one list alone can be freed, §5.3); never shown with `KeyReplaceTrustFullRemove` |
| `KeyReplaceFinish` | *proposed:* Finish replacing | §5.3 action, in place of Replace; also the confirm of the dialog it opens over the list's bound |
| `KeyReplaceFinishTitle` | Finish replacing {identity}? | §5.3, the title of the dialog Finish replacing opens when the list is still to be written and more conversations match than it holds |
| `KeyReplaceRefused` | Replace: Could not replace {identity}. Nothing was changed. Finish replacing: Could not finish replacing {identity}. Nothing was changed. | §5.4, "Refused before step 1"; one whole text per action, as `IdentityChangeFailed`; must say the act did not happen and that nothing was changed by this press; must not say InterWeave tried to make a new identity, must not say why or how to go on (no cause the person can act on is common to the refusals), and in the Finish replacing form must not suggest the new identity made earlier was undone |
| `KeyReplaceUnknown` | *proposed:* InterWeave could not check whether the new identity was made. {identity} has not changed. Choose Replace with a new identity to check again. Checking again does not make a second new identity. If the check finds that the new identity was made, you can then finish replacing {identity} with it. | §5.4, a replaces record kept after a settle; must not say that anything failed or promise a fresh start, and must say that no second new identity is made |
| `KeyReplaceNewKeyMissing` | *proposed:* {new} was made to replace this identity, but the key of {new} is missing, so the replacement cannot finish. Remove {new}, then replace this identity again. | §5.3, the old identity's page, an unfinished replacement whose new identity's key is missing; must say why it cannot finish and point to the new identity's Remove |
| `KeyReplaceOpenNew` | *proposed:* Open {new} | §5.3 action, in place of Finish replacing; opens the new identity's page, switches nothing |
| `KeyReplaceNewRemove` | *proposed:* This identity was made to replace {old}, but the key of this identity is missing, so the replacement cannot finish. Remove this identity, then replace {old} again. | §5.3, the new identity's page in that case, in place of `KeyNoNewKey` |
| `KeyReplaceNewUnknown` | *proposed:* This identity is meant to replace {old}, but InterWeave could not check whether this identity was made. To check again, open {old} and choose Replace with a new identity. This identity cannot be replaced. | §5.3, the new identity's page while a record that names it is kept with `KeyReplaceUnknown` on {old}'s page, in place of `KeyNoNewKey` (for "temporarily unusable", before Try again); must name {old}; must say, as `KeyReplaceUnknown` does on {old}'s page, that whether it was made is not known, and nothing that says it failed; must point to Replace on {old} as the way to check, and say this identity cannot be replaced (its page offers no Replace), naming no time, since no end of the check gives this page a Replace at once (§5.3); must not tell the person to remove this identity, since only a check settles the record, and where the key file is present it may finish the replacement with this identity |
| `KeyShareAgainDone` | *proposed:* Done | §5.4, closes the share-again list |

`TryAgain` and `Cancel` are the existing keys.

## 11. Deliberately left out

- **Why** a Keystore key was invalidated: the client cannot know, so it
  names no cause (`KeyLostDevice`).
- **Moving or exporting a key**, and any way to bring an old key back:
  ADR-0064's.
- **A notice on Chats or a notification** for this state: it blocks
  only Share, which leads here.
- **Replacing several identities at once** (a desktop restore whose
  every identity is "missing", §7): each is replaced from its own page,
  one at a time; a "replace all" would be one confirmation for several
  deletions.
- **Replacing an identity whose key opens**: a person who wants a new
  identity adds one (identities note); Replace is offered only in this
  state.
- **Telling contacts automatically** after a replacement: a share is
  the person's act (ADR-0059), so part 2's list offers it and sends
  nothing.
- **A line about an entry left at the key path** (a directory that
  holds anything, which Remove and Replace leave, ADR-0063 decision 2):
  nothing is shown. What Remove's dialog said stays true, since no key
  was there (`IdentityRemoveKey`), nothing of the identity is in that
  entry, which the client did not write, and the person has nothing to do for
  the app: no new identity gets that key path, since the path's file
  name is the identity's EndpointId, and a new identity's EndpointId is
  derived from its new key. Bringing the same key back (ADR-0064,
  proposed) would find that entry at the same path; ADR-0064 decides
  how such a restore treats the entry, and it is not designed here. On Android the
  folder is the app's own and the person cannot open it, so a line
  naming it would offer a place they cannot reach; on the desktop the
  person who put a directory there finds it where they put it.
  Considered and not taken: one line naming the location, once, when
  the step completes (architect-cto's suggestion, REPLY 01a209d9).
- **`KeyReplacedBy` on a replaced first identity whose key opens
  later** (§5.4): the page shows its fingerprint row and no block, so
  no line names {new}. Saying it there would need a line under the
  fingerprint row, which is the cards note's row (the next item), and
  a key that opens after its replacement is not a case a person or a
  test has met yet. Considered and not taken here: keeping the block
  for that case alone, which would say "cannot be used" of a key that
  can.
- **The fingerprint row's own design** (the key-change proposal is
  withdrawn, ADR-0067 decision 5):
  built from `human-client-ui.md` §3 and §13 directly; their
  interaction design is owed to cards (Stage 21 backlog), and this note
  only names where it replaces the row.

## 12. Questions

Q-file, Q-missing, Q-order and Q-dir's tightening describe the new key
and the silent first key of Stage 21, withdrawn from the Stage 22
release (§5, §7); they stay as the record. Replace does not tighten
the folder: a loose one is shown as "key folder not safe" for the
person to fix (§3, §5.1).
The answers on refusals and
on "key folder not safe" still hold.

For architect-cto (QUESTION 01a16d88), answered by DECISION 01a16d8a
the same day, as read here:

- **Q-file**: the refused file goes only on the person's confirmation
  of a new key, never before and never on its own; the new key is
  written first, then the old file removed and its alias retired, in
  one step. For a newer version's record the state says to update
  first, the new key stays offered, and its confirmation says the saved
  key is deleted and an update will not bring it back; nothing is kept
  aside, since a second sealed file with no reader is a secret at rest
  for nothing. A platform error: Try again first, the new key beside
  it.
- **Q-missing**: a missing file is not a first key unless the identity
  never shared its card (§7); otherwise the "missing" state and a
  confirmed new key. ADR-0063 decision 1 is amended with that on
  architect-cto's branch.

Asked after review round 1 (QUESTION 01a16d92), answered by
architect-cto (REPLY 01a16d93) the same day:

- **Q-order**: "new key first" withdrawn, since one alias per identity
  makes it impossible on Android. The order on both platforms: confirm,
  remove the old file, create the new key; a stop after the removal is
  the "missing" state at the next open, confirmed again, never a silent
  key; the failure line then says the saved key is gone and the new one
  was not made (§5.2, §5.3).
- **Q-exposed**: confirmed as read: refused, a new key offered, no
  offer to tighten the file; the reason is one sentence (§3).
- **Q-route**: the share record alone, `card_shared_at` on any
  conversation that speaks as the identity; the accepted-card clause is
  gone from the ADR amendment (§7). Revised 2026-10-27 (REPLY
  01a17abe) once cards §5.3 set `card_shared_at` at Accepted: a
  pending own-card row counts beside the record, since a card on its
  way may still arrive.

Asked after review round 2, the note built on the reading given:

- **Q-dir**: a non-private `identity-keys/` makes every removal and
  creation in it refuse. Answered by architect-cto (REPLY 01a16d9b):
  a real directory this user owns with a loose mode is made owner-only
  by the client as the step's first part, asking nothing; a link, or a
  directory another user owns, is refused with no new key and a line of
  its own (`KeyDirUnsafe`, desktop only) naming what to make private
  and where, with Try again; the client never follows or replaces a
  link there and never changes what it does not own. `KeyNewFailed`
  stays for a tightening or a create the platform refuses. A file
  standing where the directory should be is the same class, confirmed
  by architect-cto (REPLY 01a16dad): the client replaces nothing it did
  not make.

Asked by architect-cto for ADR-0067 decision 5 (REQUEST 01a202c7,
2026-11-22, after rust-ui-dev-02's report 01a202c6 that the store's key
replace was removed), as read here:

- **Q-interim**: every kind of §3's table keeps its explanation and
  offers no Make a new key; Try again stays for the temporary kind;
  the screen says what it says in its place (`KeyNoNewKey`, §3). Read
  here also as: Try again stays for "key folder not safe", which is
  also fixed by the person and opened again, not by a new key; and the
  silent first key goes with the new key, since ADR-0067 decision 5
  withdraws it in the same sentence (§7).
- **Q-restore**: `IdR1NewKeys` says the words restore the PeerId, each
  identity's key is gone, and each identity is replaced by a new one;
  never that contacts will see each key change: they see a new
  identity (identity note §10).

Asked of architect-cto with part 2 (QUESTION 01a204e4, 2026-11-22),
answered by REPLY 01a20525 the same day: all four yes, with
conditions, and the new identity taking the old card's name and photo
confirmed as drawn. The common reason: ADR-0061 decision 9 keeps
identities apart because the person keeps them apart, and a
replacement is the person's own confirmed act saying the new identity
stands for the old one, so what the old one held about other people
may follow where the confirmation says so; nothing about the old
identity itself follows. The store's text (STATE.md, the link and the
list), the amendments of ADR-0067 decision 5 and ADR-0061 decision 7,
and `human-client-ui.md` §13 are architect-cto's supply on the j185
batch. As read here:

- **Q-link**: yes, the store's. Written **before** the administrative
  add, since the client mints the key and knows the new EndpointId
  first (§5.3 step 1); and, as ADR-0061 decision 7, A 2026-11-26 (ii)
  adds, also before the key is sealed. Kept until step 5 for an added
  identity and deleted with its Remove, so no record of a removal
  survives; kept while both exist for the first identity, and gone if
  the new one is ever removed (§5.4). After an added identity's step 5
  nothing stored
  names the old one: `KeyReplaced`'s {old} is that session's.
- **Q-list**: yes, as the one thing of a removed identity that
  outlives its Remove, so `KeyReplaceKeepsList` says it is kept beside
  what goes. Stored as remote routes only, `{peer, endpoint}` with the
  order, owned by the new identity; a row's title is read from the new
  identity's contacts, else the route as the client shows a route; no
  stored title, no message. A row leaves when shared from, all leave
  at Done, all go with the new identity's Remove (§5.4).
- **Q-trust**: yes. The copy admits nobody new to the node, since the
  peers are already in its admission set; it is the person's trust act
  under the new identity, written after the add through the endpoint
  dimension and before step 5, the add itself still writing the set
  empty (ADR-0067 decision 6). The confirmation says it
  (`KeyReplaceCarries`). Two consequences are designed: a partly
  copied set when the overlay's row bound refuses (§5.3, finished by
  Finish replacing), and `KeyReplaceBody`'s "only after a share" made
  true of the card and not of the identity, which a trusted peer's
  directory query shows once it is advertised.
- **Q-carry**: yes, a copy before step 5, as rows of the new identity;
  the old identity's rows then go or stay as ADR-0067 decision 5 says.
  Nothing is sent by it. A contact is the counterparty's accepted card,
  and their key has not changed, so the row is as true under the new
  identity as under the old.

Asked of rust-ui-dev-02 (the store and the overlay) with this
revision, and answered: (b) by their REPLY 01a20adb-b016 and its
correction 01a20adc-c8ae (2026-11-24); (a) by architect-cto's ruling
of 2026-12-01 (REQUEST 01a230c5-cf76, `STATE.md` at 6dbf56379 and
bedb61c62 on #801, ADR-0067 decision 5 as amended 2026-12-01), on the number and the refusal rust-ui-dev-02
proposed. The question, as asked:

- **Q-bound**: two bounds the rulings ask for. (a) The share-again
  list needs a stated bound (REPLY 01a20525, Q-list). Proposed: the
  bound the old identity's own conversations already have, so that
  every conversation the predicate selects fits and no row is dropped;
  if the store has no such bound, a number of rows with what the step
  does above it, which, since a dropped row loses for good who should
  hear about the new identity, is asked of the person before the
  replacement rather than dropped silently. (b) The trust overlay's row
  bound: its name and size, whether a replacement can reach it in
  practice, and what frees a row, so that `KeyReplaceTrustFull` can say
  what the person can do. Acceptance 33 and 35 wait for it.

The answers:

- (a) The list holds at most 4,096 rows for one new identity. The
  store has no bound on an identity's conversations, so more of them
  can match than the list holds; it truncates nothing and evicts no
  row, and a write of more rows than the bound is refused by an error
  of its own. The client counts the matching conversations before the
  confirmation; over the bound, the confirmation says the list will
  hold the 4,096 most recently shared and how many it will not hold
  (`KeyReplaceListOver`, §5.2), and on the person's confirmation the
  client writes those. The count never refuses a replacement (ADR-0067
  decision 5). Where more match at the write than the confirmation
  counted, and one would go unlisted that the person was not told of,
  nothing of the list is written and the step stops unfinished;
  Finish replacing asks with the new count. The count is the
  session's and stored nowhere, so Finish replacing asks whenever the
  list is still to be written over the bound (§5.3; architect-cto's
  INFO 01a230ce, bedb61c62). This is the proposal's second branch: the
  old identity's conversations have no bound to borrow, and no row
  goes unlisted without the person being told.
- (b) The bound is `MAX_ENDPOINT_SET_ROWS`
  (`crates/api/trust-api/src/lib.rs`), 16,384 rows over every
  endpoint's trusted sets together, inbound and outbound, so one
  person trusted both ways takes two; a write that crosses it is
  refused and changes nothing: the overlay names the refusal
  (`SetRowsExceeded`), and the client is answered `InvalidArgument`,
  the answer the local peer and the admission set's bound also get
  (`LOCAL-IPC.md`, `admin.trust.set`), with no cause in it. A replacement meets it only
  where the other endpoints already hold many rows (two identities
  each full in both lists are exactly 16,384), and then the copy is
  refused part way. What frees rows: stopping trusting someone under
  any identity with its own set (ruling R1, below), and removing an added identity, whose sets go in the
  same write (`EndpointOverlay::remove`,
  `crates/config/profile-config/src/endpoint_overlay.rs`, and the test
  `a_remove_drops_its_sets_in_the_same_write_and_frees_their_rows`,
  `crates/transport/composition/tests/endpoint_set.rs`; read on main
  by rust-ui-dev-02, REPLY 01a230c7-b5d0 as relayed by architect-cto's
  INFO 01a230c9, and by ux-designer; neither ran the test). The first
  identity is authored: its remove is refused and frees nothing. The
  old identity's own rows go only in step 5, after the copy. §5.3,
  `KeyReplaceTrustFull`, `KeyReplaceTrustFullRemove`,
  `KeyReplaceTrustFullOutside` and `KeyReplaceTrustFullInherited`
  follow. rust-ui-dev-02 offered a check of the
  copy's rows before the confirmation, as (a) counts; not taken: the
  bound is met only on a node whose endpoints already trust
  thousands of people, the stop loses nothing and Finish replacing
  ends it once room is made, and a count before the dialog would race
  the write as (a)'s does, so the stop would be needed anyway.
- Rulings R1 to R3 on (b), architect-cto's REQUEST 01a2332f-9b3b
  (2026-12-01): R1, an identity counts toward a line of "Which line
  shows" only where it holds its own set, and only the first identity
  can lack one; R2, on the starts of acceptance 33; R3, on the ground
  on which a refusal of the copy is taken as the row bound, and the
  gap that this ground leaves (§5.3 step 2). Under R1, the case where
  the first identity is not this one, has no own set and shows trusted
  peers has its own line, `KeyReplaceTrustFullInherited`,
  proposed by ux-designer and accepted by architect-cto's REQUEST
  01a23335-52d3 the same day.

Asked of architect-cto after review round 4 on #738 (F18), and
answered with option (a) by REPLY 01a207c7 the same day: "not used
again" is the key file's own refusal; a refusal that comes only from
a loose directory this user owns, over a private file, ends when the
folder is private, and no mark outlasts the fix; a file that is not
private stays "not protected" and is not used again. §3 places every
loose folder that this user owns under "key folder not safe", since
the read stops at the folder: the person fixes the folder first, and
Try again then shows the file's own state, so the rule for the file
applies from the first open that reaches the file (review F23, F24
on #738); §5.1 and
acceptance 15 follow. ADR-0063 records the ruling (A 2026-11-23,
decision 2): exposed is the file's own state; the directory is judged
first, and a file's own state is judged only once the directory is
private. The mapping in §3 follows that ruling. The question, as asked:

- **Q-loose**: on the desktop, "not protected" can come from the
  `endpoint-keys/` directory alone (this user's, loose mode, each key
  file private). A new key cannot be minted into it (Q-dir), and
  making it owner-only first, as Q-dir's answer did for Stage 21's
  new key, lets every key in it open again at its next open, the
  replaced identity's and the turned-off first identity's included,
  against §3's "not used again". The same reopening already follows
  when the person makes the folder private themselves (§3: the state
  lasts until a key opens). Asked: (a) may a key refused only for the
  folder's mode be used again once the folder is private (then this
  case is "key folder not safe": Try again after the person fixes the
  folder, and §3's sentence is narrowed to the file), or (b) must the
  refusal outlast the folder's fix (a stored mark, the store's), and
  Replace then tighten the folder first?

Asked of architect-cto with job j166 (review round 1 on #746), and
answered yes the same day, 2026-11-23, by REPLY 01a208d0-28c6: a
directory, a FIFO, a socket or a device file at the key path is a
record that is not
valid ("damaged", §3), whoever owns it, since no record is there.
ADR-0063 records the ruling (second amendment of 2026-11-23, decision
2: its three causes of "exposed" say "regular file"); §3 and
acceptance 14 follow. Review round 1 on #748 found that the read does
not refuse every such entry by its kind: one whose own mode refuses
this user fails the open with a permission refusal, and a socket or a
device with no driver fails it with `ENXIO` or `ENODEV`. §3's
"damaged" row names all three, and ADR-0063 decision 2 has named them
since the same review. That review's F4 found that a directory in the
key file's place of an added identity could not be removed by Remove,
since Remove deleted the key path as a file, so Replace's step 5 (§5.3) would have stopped at that
entry.
architect-cto ruled it the same day (REPLY 01a209d9, ADR-0063 decision
2): one unlink, or one removal of an empty directory, takes the entry; a
directory that holds anything is left; Remove and Replace complete
either way. The second review of #748 corrected that last clause,
"complete either way" (F5, F7; ADR-0063 decision 2 as amended): a path
that holds nothing has nothing to take, and any other failure of the
unlink or of the directory's removal stops the step. §5.3 step 5 and
acceptance 14 follow, and §11 says why the person is told nothing of an
entry left behind. That text named no sync, and the reviews of #800
met the case it left out: an absence never made durable could put the
key file back at the path after a crash. ADR-0063 decision 2's
amendment of 2026-11-30 made a path that holds nothing empty only once
its directory has synced, and §5.3 step 5 has said so since (REQUEST
01a22ad1-8d39, job j215).
The question, as asked:

- **Q-kind**: the read refuses anything at the key path that is
  neither a regular file nor a link (a directory, a FIFO) as
  `NotPrivate`, before it looks at owner or mode
  (`crates/config/profile-config/src/private_read.rs`,
  `open_private_as`). ADR-0063 decision 2's "exposed" names three
  causes, none of them this, and `KeyExposed` ("Other users … may be
  able to read or change …") is not true of a directory at 0700 that
  this user owns. Until architect-cto answers, this note reads it this
  way: such a key path is "damaged" (§3), whoever owns it, since no
  record is there and the read never looks at the owner; acceptance 14
  checks this reading. What happens to a directory in the key file's
  place when Replace removes the old identity is not designed here.

The owner asked architect-cto for this ruling on 2026-12-03, after the
review of STATE.md's join rule found that the cards note offered Turn
on on any identity that is off while that rule held only if a replaced
first identity stayed off; architect-cto ruled the same day (REPLY
01a23a8f, item 2; ADR-0067 decision 5, A 2026-12-03), and brought
here by REQUEST 01a23a90:

- **Q-turn-on**: a replaced first identity is offered Turn on, and
  turned on it takes back nothing of the replacement: it sends and
  receives, its session joins the configuration's channels again, the
  new identity keeps the default, its trusted peers, its contacts and
  its list, and no second replacement of the first identity is offered
  while the new identity exists. The record's second mark, set once
  step 5's turning off is answered, says whether the replacement is
  finished: while it is unset Finish replacing is offered and Turn on
  is not, the first identity on or off; once it is set, the reverse.
  §5.2 (`KeyReplaceTurnsOff`, `KeyReplaceDesired`), §5.3 (step 5 and
  the unfinished state), §5.4, §8, acceptance 24, 43 and 46, §10 and
  §11 follow it.

architect-cto amended ADR-0067 decision 5 on 2026-12-04 (A
2026-12-04), after rust-ui-dev-02, building the first identity's
replacement, found that step 4 took the default from a third identity
the person had chosen (REPLY 01a23fd1-7f27, Q5), and brought it here
by REQUEST 01a23fdc-1e8c:

- **Q-default**: the new identity becomes the default if the old
  identity is the default when step 4 runs, for an added identity and
  the first alike; a default the person gave to another identity stays
  where they put it. Step 4 had said "and always when the old one is
  the first identity". §5.3 step 4, §5.4 and acceptance 23 follow it;
  acceptance 46's run is item 23's first-identity run, whose first
  identity is the default.

Asked of architect-cto by QUESTION 01a2420b-83c1 (2026-12-04), after
review round 5 of #835 (F8), and answered by REPLY 01a2420d-c52b the
same day, ruling (a):

- **Q-settle-trust**: when the record of a finished replacement is
  settled `added` after its new identity was removed outside the app,
  the new identity comes back with an empty trusted set. §5.4 and
  acceptance 47 are written for the reading that nothing copies the old identity's
  trust again, since the person confirmed the copy once and the
  removal outside the app undid it. Ruled so: a settle has no
  confirmation, the old identity's set may have changed since the
  one the person confirmed, and an act the person did not confirm
  ends at less trust, never more. architect-cto records it in `STATE.md` beside
  A 2026-12-04. The ruling covers trust only, not the contacts copy
  or the share-again list.
