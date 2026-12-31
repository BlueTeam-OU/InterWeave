# Several identities in one client: the identity in front, Add, Remove, trust, notifications and a contact's routes — desktop and Android

Status: proposal, 2026-11-04. **This note opened no stage.** Stage 22
(plan §30, several user identities in one client) was roadmap only when
this note was written, and only the owner's word could open it; the
design was the one part of the stage that could go first. The owner opened the
stage on 2026-11-19 (plan §30's opening record), so the stage's steps
now build what follows.

Asked by architect-cto (REQUEST 01a1a689, job j89), read against
`origin/main` b563dd00c, for four things: how every acting screen names
the identity it acts as (§5); Add an identity, Remove one, advertise off
and the lock-screen notification under several identities (§6–§9); the
contact page's route-delete control beside Move (§10); and what the
keyboard reaches on each new screen (§11). It is written against plan
§30's steps and `human-client-ui.md` §3, §4, §10 and §13 as they stand.
Where a step's wording leaves a choice open, this note decides it and
names the alternative. The plan, `human-client-ui.md` §13 and the ADRs are architect-cto's;
what the design needs changed in them is asked in §16, not changed
here.

**What this note replaces.** `design/2026-10-21-contact-cards.md`
designed the identity flows (its §4, §5.1, §5.2, §5.4.1, §5.7, §6.3,
§6.4) before ADR-0067 (A 2026-10-28) made an EndpointId the name of the
endpoint's own key and made trust per identity. Where this note and
those sections differ, this note governs, and each of them (§4, §5.1,
§5.2, §5.4.1, §5.7.1, §5.7.2, §5.7.3, §5.7.5, §5.7.6, §6.3, §6.4)
carries a line pointing here. Wherever those sections say "route
label" of one of the person's own identities, read §6.1's rule: the
card's name, else the alias, as the name, and `ShortEndpoint` where a
second line shows the route. And wherever they say trust is the
device's — cards §5.1's shared-device statement, §5.7.2's Trust row,
`IdentitiesShareDevice`'s last sentence and `TrustAllIdentities` —
read §5.1 and §6.1: since ADR-0067 d. 6 trust is the identity's, and
`human-client-ui.md` names these four as overridden until contact-cards
is revised (its §13 block, A 2026-11-04, landed with #553). What this
note does not mention there
stands as written: the editor's photo step and unsaved-changes dialog
(cards §5.2); the switch and its switcher (cards §5.7.1), except for
that rule and for §6.1's order of the rows and the switcher's Your
identities button; what changes the identity in front (cards
§5.7.3), except for §5.3 and §5.4 below; the new-conversation rule
(cards §5.7.4); and Make default and Turn off (cards §5.2). A rule
is stated in one place; other sections point to it.

Owner of the design: ux-designer. The words are language-culture's:
§13 names each string, where it shows and what it must say, and its
text is language-culture-en's (§16); a key §13 marks as proposed waits
for their words. Colours are roles of
`design/2026-10-16-android-look.md` §3. Both clients render the same
Slint UI (`crates/human/ui-slint`) from the same `ui-model`; "narrow"
and "wide" are the layouts `app.slint` already has (one pane, two
panes). Built by rust-ui-dev, in steps 1–3 of plan §30.

## 1. What is already decided

The records this note answers to, so a reviewer can check it against
them:

- **ADR-0061**: an identity is an endpoint of the node with its card
  (d. 1); it is created through the administrative boundary (d. 2); a
  conversation speaks as exactly one identity for life (d. 3); a contact
  is one remote identity held by the local identity that accepted it
  (d. 4); what two identities of one node share is said (d. 5); Remove,
  Turn off and every command-line form (d. 7); the client operates as
  one identity at a time and names it on every acting screen, and the
  lock screen's redacted form names none (d. 9).
- **ADR-0067**: the EndpointId is derived from the endpoint's key and
  cannot be chosen (d. 2); what a person types to pick an endpoint is a
  **local alias** that never reaches the wire (d. 3); the add takes a
  key and returns the derived id (d. 4); a different key is another
  identity, and the key-change proposal is withdrawn (d. 5); **trust is
  per identity**: each identity's trusted set is its own, an added
  identity's starts empty, the first identity's is seeded once from what
  the device trusted (d. 6); broadcast admission stays the node's
  (d. 6).
- **Plan §30**: steps 1–3 and the exit gate; the route-delete control
  "beside Move" is ux-designer's to place (step 2).
- **`human-client-ui.md`** §3 (contacts, one identity at a time), §4
  (conversations, the shared-node statement), §10 (notifications) and
  §13 (the Stage 22 criteria, bullets 7 and 13 to 19 and 36 by that
  section's own count).

**Dependencies, now on `main`.** When this note was written, none of
these was on `main`. Each one is now, in the contract and in the code
(checked on `main` 2026-11-28), and from rust-ui-dev-02's j152, which
builds the add screens, a client calls D1. Every acceptance case in
§14 that rests on one still names it, to record what the case tests:

- **D1** `admin.endpoints.add`, `admin.endpoints.remove` and
  `admin.endpoints.set_advertise` (p2p-network-dev, plan §30 Activate;
  `LOCAL-IPC.md`, the endpoint set's methods, which listed only `list`,
  `revoke`, `set_enabled` and `set_default` when this note was
  written), and the embedded host's configuration path, which calls the
  same function on Android. §6.2 relies on the following behaviours of
  the add and the remove, which `LOCAL-IPC.md` names. An add sent again with the
  key, alias and client kinds of an entry the profile already holds
  answers `unchanged`, creates nothing new and leaves the endpoint
  registered, registering it if it was not registered yet (as after an
  add that was left ahead), so a retry is one identity; with a
  different alias or different client kinds it is refused `exists`. An
  add whose key file is absent when the daemon applies it is refused
  (`key_missing`) and creates nothing, so an add the client stopped
  waiting for cannot create an endpoint once the client has emptied that
  key's path. An add that leaves the configuration ahead of the running
  device (ADR-0028) answers `Internal`, as a write that failed does, and
  the client cannot tell the two apart. A remove of the id takes such an
  entry out of the configuration and answers `removed`. An add sent
  again after an add that was left ahead can be answered
  `BackendUnavailable` in place of `unchanged`, with the entry still in
  the configuration and not yet registered (`LOCAL-IPC.md`, the endpoint
  set's methods, A 2026-11-25). A refusal says that the add it answers
  created nothing. It says nothing about an earlier add of the same key
  whose outcome was unknown, since the entry that the earlier add left
  ahead can still be in the configuration when a later add is refused
  (ADR-0061 decision 7, A 2026-11-26). Neither the add nor the remove
  promises more about an answer that was lost: a
  write the client stopped waiting for may still commit after a later
  list has answered (`LOCAL-IPC.md`, A 2026-10-23; ADR-0061 decision 7,
  A 2026-11-24). §7's Remove is written for that: when an id is read
  back present after a lost answer, the Remove is not known to have
  finished, and what the person is told stays true if the device removes
  the endpoint a moment later. §7 relies on two answers of the remove
  and on one behaviour: a remove of an id the device does not hold
  answers `EndpointUnknown`, told apart from a refusal; a remove that
  leaves the configuration ahead of the running device (ADR-0028)
  answers `Internal`, as a write that failed does; and the remove takes
  the identity's trusted set (its `inbound` and `outbound` members,
  ADR-0028) out of the endpoint overlay with the endpoint.
- **D2** the endpoint dimension of `admin.trust.set` and
  `admin.trust.list` (p2p-network-dev's IPC minor, contract text
  architect-cto's; ADR-0067 d. 6).
- **D3** the alias's grammar and uniqueness rule. When this note was
  written, `ENDPOINTS.md` named the alias and gave it no grammar.
  architect-cto ruled it
  (§16 Q4): the retired label grammar `^[a-z][a-z0-9._-]{0,63}$`,
  unique within the profile over authored and added entries, refused by
  name (`AliasInvalid`, `AliasTaken`). The text landed with
  BlueTeam-OU/InterWeave#553 (merged 2026-11-04), and the enforcement
  with p2p-network-dev's Stage 22 batch.

**architect-cto's rulings of 2026-11-04** (REPLY 01a1a69f, answering
§16) are cited below as "ruled"; they land as amendments dated A
2026-11-04 in ADR-0061 (decisions 7 and 9), ADR-0067 (decision 3),
`human-client-ui.md` and `ENDPOINTS.md` on PR #553. Until #553 merged
(2026-11-04), they were a dependency of the same kind as D1–D3, and the
cases that rest on them still say so.

## 2. What the owner asked, and how it is read

The owner, as ADR-0061 and ADR-0067 quote them:

> One user of the app can have many user identities on the same phone.
> So for any EndpointId he can add a display_name and a photo

> two endpointid are two identities even if they belong to one user.
> Avoid any ux that can let the user think that is operating with one
> while operating instead with the other

> trust is per identity (endpointid)

Read here as in contact-cards §1, with one addition from the third
quote: trusting a peer is something the person does **as** an identity,
so the Trust screens are acting screens like Send and Accept, and they
name the identity in front (§5.1). Until ADR-0067, contact-cards §5.7.2
said the opposite (trust was the device's); that row is replaced.

## 3. The person's goals

- "Be the right person to the right people, and never mix them up"
  (contact-cards §2). At every moment they can act, they know which
  identity acts.
- "Start a second identity for work." They think of a name and a face,
  never of a key or an id. They need to know that the new identity
  starts with nobody: it trusts no one and no one has its card.
- "Stop being this identity." They need to see everything that goes
  before it goes, that it cannot be undone, and what the people who knew
  that identity keep.
- "I trust Anna as my work self, not as my private self." Trusting is
  now per identity; a person who learnt the old rule must not trust in
  the wrong one.
- "Nobody who picks up my locked phone learns who I am in this app."
- "This contact has a route I no longer want under it." They want it
  out of the contact without losing the contact or the conversation.

## 4. Rules every screen here keeps

Contact-cards §3 stands, except its "one identity in front" item, which
§5 restates for ADR-0067. In addition:

- **With one identity held, nothing of this note's identity naming is
  shown** (ADR-0061 d. 3): no switch, no "as" line, no identity subtitle,
  no trust-scope line. The first identity is shown only where asked for
  (its card, Settings).
- **The identity is named in words** on every acting screen, never by a
  face or a colour alone (WCAG 1.4.1).
- **No screen in front of one identity shows another identity's
  conversations, contacts, card or trusted peers**, and no count, list,
  suggestion or state is computed from them, with two exceptions: the
  switch's badge, which counts and names nothing (contact-cards
  §5.7.1), and a channel's posts, which the device admits from every
  peer it trusts whichever identity reads the channel (ADR-0067 d. 6,
  broadcast stays node-wide; §5.1). Neither names another identity or
  its peers.
- **An EndpointId is never typed and never chosen** (ADR-0067 d. 2). The
  person meets it only as the short form §6.1 shows.

## 5. The identity in front on every acting screen

With two or more identities held, each screen that can send, share,
accept, trust, create or delete names the identity in front. This table
replaces contact-cards §5.7.2 and is the one list; a screen added later
gets a row here.

| # | screen | acts | how it names the identity, both platforms |
|---|---|---|---|
| N1 | Chats | open, start, delete a conversation | the switch in the app bar (cards §5.7.1) |
| N2 | a conversation | send, share, accept or decline a card, delete messages | `ComposerAs` above the send control with the 24 dp avatar; the send control's name `SendAs`; with no composer, the line where the composer would be |
| N3 | the share sheet | share | `ShareCardAs` (cards §5.3) |
| N4 | a card proposal | accept, decline | `ComposerAs` of its conversation (N2) is on screen; Accept's context (cards §5.4.1) ends with `ProposalAs` ("If you accept, the card is saved in the contacts of {identity}."), a sentence of its own, in every case but S, where Accept is not shown (Close stands in its place, cards §5.4.1) |
| N5 | new conversation | start | `NewConversationAs` at its top (cards §5.7.4) |
| N6 | Contacts, a contact | delete, move, remove a route, rename, remove a photo | the identity as the app bar's subtitle |
| N7 | **Trust** | trust, untrust | the identity as the app bar's subtitle, and `TrustScope` under the title (§5.1) |
| N8 | **Peers** | trust (a row's Trust), add, remove an address | the identity as the subtitle; a row's trust state is the identity's (§5.1) |
| N9 | **add-a-peer's trust step** (`design/2026-10-22-add-a-peer.md` §5.3) | trust | the Trust button's label is `TrustStepAs` ("Trust as {identity}") |
| N10 | an identity's card | save, make default, turn off, remove | that identity as the subtitle; `IdentityNotInFront` when it is not in front (cards §5.7.2) |
| N11 | Your identities | add | no identity in front acts: the list names each identity on its row, and the check marks the one in front |
| N12 | Details | add as a contact, open contact | `DetailsIdentity` (cards §6.4) |
| N13 | discard and recreate | delete stored data | not one identity: the confirmation says it is every identity's data (cards §7.2) |
| N14 | recovery, show my phrase | — | not an identity: the device's (ADR-0061 d. 6) |

Peers' Add and Remove of an address act on the device's address list,
which every identity shares (ADR-0062: one overlay for the node). The
subtitle still shows, since the same screen trusts as the identity
(N8), and `PeersShared` says under the Add button that addresses are
the device's, for every identity. **Alternative named:** move Trust off
the Peers screen so that Peers names no identity. Rejected: add-a-peer
§3 makes trust "a second act on the same screen", which a person needs
right after adding an address, and taking it away would add a trip to
Trust for every new peer.

### 5.1 Trust is the identity's

ADR-0067 d. 6: what the person trusts, they trust as the identity in
front, and only that identity admits the peer at the route. So:

- **Trust** (the page): its list is the trusted set of the identity
  in front (D2), its subtitle names the identity, and `TrustScope` under the
  title says, with two or more identities held: "The peers listed here
  can exchange messages with {identity}. Each of your other identities
  trusts its own peers." With
  one identity, `TrustScope` is not shown (its second sentence would be
  false), and from the Stage 22 release `TrustExplanation` loses "Only"
  and its claim about this profile and says what the list is: the
  peers this identity trusts, who can write to it (ruled, §16 Q9: the
  first identity's set and the device's own list differ from the
  seed's first write on, and a peer only the device's list holds can
  post in a channel). Revoking, with one identity or several, states
  only what the act does at this identity's route: the peer's messages
  to this identity are refused until it is trusted again
  (`ConfirmRevoke`, `ConfirmRevokeAs`; ruled, §16 Q10). Nothing about
  channels, connections, the device's own list or another identity's
  set: a peer the device's own list or another identity's set still
  holds keeps its connection and can still post in a channel.
- **No "From this profile's configuration" line on an identity's
  rows.** Today each row says where it came from (`TrustFromConfiguration`
  or `TrustAddedHere`). After the change the first identity's set is
  seeded once from what the device trusted, and from then on the
  configuration's list no longer decides it (ADR-0067 d. 6), so
  "from the configuration" would tell the person that a change in the
  file would reach this identity, which it does not. Every row of an
  identity's set is the identity's own and can be untrusted here.
  **Alternative named:** keep the line on rows the seed copied. Rejected
  for that reason. Ruled (§16 Q5): the list reports every row of an
  identity's set, the seed's included, as the client's own write, with
  no configuration origin. So, from the Stage 22 release, Trust's rows
  carry no origin line: `TrustFromConfiguration` is retired, and
  `TrustAddedHere` stays only on Peers' address rows (add-a-peer §5.2),
  where it marks where an address came from.
- **Peers rows** (add-a-peer §5.2): the trust state is that of the identity
  in front. `PeerStateTrusted` stays with one identity ("this device
  tries to connect to this address": true, since the device dials every
  peer in its admission set, the union of every identity's set and
  the device's own list; ADR-0067 d. 6), and with two or more reads
  `PeerStateTrustedAs`, the same claim after "Trusted by {identity}". `PeerStateNeedsTrust` today adds "this device does not
  connect to this address", which is false when another identity trusts
  that peer and would tell the person so. With two or more identities
  held, it reads `PeerStateNeedsTrustAs` ("Not trusted by {identity}")
  with no claim about connecting. **Alternative named:** say "another
  of your identities trusts this peer". Rejected: it shows another
  identity's trust, which §4 forbids.
- **The contact page's route rows** show `ContactRouteTrusted` or
  `ContactRouteNotTrusted` from the set of the identity in front (cards §6.3).
  They show a trust word only while that set is known. While it is
  not — no read has answered yet, or the set is unread as add-a-peer
  §5.2's "trust unread" defines it (its read failed or was refused, or
  a Trust's answer was lost and not read back) — no route row shows a
  trust word, since either word would be a guess, and "Not trusted"
  could be false. Opening the contact page while the set is not known
  asks for its read. While no read has answered, nothing stands in the
  words' place. Once the set is unread, one line stands above the
  first route row and says why the words are missing:
  `ContactTrustUnread` (`ContactTrustUnreadAs` with two or more
  identities held), or `ContactTrustNotPermitted` when the read was
  refused. These three texts are the Peers texts of add-a-peer §5.2,
  reworded for this page (§13): "whether each peer is trusted" would
  suggest that the page lists peers, and this page shows the routes of
  one contact, each with its PeerId. The line has no Try again: opening
  the page again reads the set again, and acting on trust is Trust's and
  Peers', not this page's. It is plain text, read in its place in the
  reading order and not announced, and holds no focus; when a read
  answers while the page shows, the trust words appear and the line is
  no longer shown, and focus stays where it was. With two or more
  identities held, the set is that of the identity in front, which the
  page's subtitle names. **Alternative named:** no line, the words
  simply missing. Rejected: the person sees route rows without a
  trust state and nothing that says whether trust is unknown or
  absent (a missed state, the visibility-of-status heuristic).
  (rust-ui-dev-02's QUESTION 01a25464, U3; the texts are
  language-culture's, j550.)
- **The trust step after adding an address** (N9) trusts as the
  identity in front, and its button's label says so (`TrustStepAs`).
- **Channels**: a channel's publishers are admitted by the device, for
  every identity (ADR-0067 d. 6, broadcast stays node-wide). With two
  or more identities held, a channel conversation's Details carry
  `ChannelTrustNode` ("A peer can post in this channel if any of your
  identities trusts it, or if it is in this device's own list of trusted
  peers."), which names no identity and no peer. The
  device's own list is the operator's (ADR-0067 d. 6), written by
  `transportctl trust allow` and never by an identity's trust act.
- **The no-reach notice** (add-a-peer §5.6), shown when the device knows
  no address and trusts no peer: in front of an identity that trusts no
  peer, that identity can write to no one even when another identity
  trusts many. This note reads "trusts no peer" as **the set of the
  identity in front is empty** (ruled, §16 Q2: the effective set of the
  identity in front, never the device's admission set). The second form,
  `NoReachIdentity` ("{identity} does not trust any peer yet. To
  exchange messages as {identity}, trust a peer."), its action opening
  Trust, shows from the second identity on when that set is empty and
  the address list is not; with the address list empty too, the notice
  is add-a-peer §5.6's. Ruled (§16 Q8): the form is decided by the set
  of the identity in front and the address list alone, never by what
  another identity trusts. This per-identity reading is the Stage 22
  release's; before it, the one identity's set is the node's (ADR-0062
  d. 8). The notice promises nothing
  about channels, whose publishers the device admits (above). With one
  identity held, `NoReachIdentity` is never shown, and the notice shows
  as add-a-peer §5.6 says, unchanged.

### 5.2 An identity that cannot act now

Contact-cards §5.7.6 stands, with these states added. Each is shown on
the identity's row in Your identities and in the switcher, and in place
of `ComposerAs` in its conversations, the send control disabled with
the same text as its reason:

- **Starting** (`IdentityStarting`): the client is asserting the
  identity's advertise setting before it takes the lease (§8), or is
  taking the lease. No send, no Share, no Accept, no trust act until it
  ends; drafts can be typed. There is no time-out of the design's own:
  while the call blocks, the identity stays Starting (exit gate:
  "with it made to block, no lease is granted until it returns").
  A call the client gives up on (a time-out set by the transport, not
  by the design) is handled as a call that blocked: the client takes no
  lease and asks again at the pace at which it reconnects a lost
  session (architect-cto's REPLY 01a216e9, item A), and between the
  attempts the identity stays Starting without a break: no Try again,
  no words of its own, and focus does not move. Until the lease is
  taken, both before the first attempt and between the attempts, the
  identity's session is in the client's Reconnecting state. The notice
  slot shows that state as it already shows the state of any session:
  the Reconnecting notice, or the no-daemon notice while the daemon is
  absent (`SessionNotice`). This design adds nothing to that notice and
  hides nothing of it. The row and the composer line are what say that
  the identity is Starting, and while the daemon is absent the identity
  stays Starting in the same way. Try again is offered for an answered
  refusal (Could not start, below), not for a call that the client gives
  up on: the client is already asking again, and nothing the person does
  here makes the next attempt sooner. When a retry that Try again began
  gives up in the same way, the row and the line stay as they are
  through that retry's Starting (Could not start, below): Try again in
  its place, disabled, with its progress indicator, until an attempt
  is answered.
- **Could not start** (`IdentityNotHidden`): the advertise assertion
  failed, so the client took no lease (an assertion that is answered
  `EndpointUnknown` does not lead to this state, §7, "Its endpoint
  gone, before a list says so"). "{identity} is not connected.
  This device could not make sure that {identity} stays unlisted." With **Try again**
  (`TryAgain`) on the identity's row and, in a conversation, at the end
  of that line, which stands in place of `ComposerAs`; the composer's
  field stays, drafts can be typed, and Send stays disabled. Try
  again runs the assertion and then the lease again; through that
  retry's Starting, Try again stays in its place, disabled, with a
  progress indicator in it, and the line reads `IdentityStarting`. With one identity
  held the same line names no identity (`IdentityNotHiddenOne`: "You
  are not connected. This device could not make sure that you stay
  unlisted.").
- **Off** and **no lease** as cards §5.7.6 says.
- **No room at the daemon** (rust-ui-dev-02's QUESTION 01a2119d, U4):
  the daemon closed the identity's data connection with `Overloaded` at
  its connection limit (`human-client-ui.md` §13, A 2026-11-25, landed
  with #761). The client shows it as it shows no lease:
  `IdentityUnavailable`, with no words of its own and no Try again: the
  client already retries, at the pace at which it reconnects a lost
  session, and the other identities keep working meanwhile; nothing the
  person can do in this client makes room sooner. Words of its own would
  name the daemon's connection limit, which the person cannot act on
  here. When the retry gets the lease, the composer line goes back to
  `ComposerAs`, as after any no-lease state. (Hypothesis: a person who
  meets this state waits, or retries later; falsified if a person who
  meets it reports it, and plan §30's note of 2026-11-25 makes the first
  such report the moment at which the limit is decided again.)
- **The device cannot store new messages** (U4): every identity releases
  its endpoint (STATE.md, A 2026-11-25), so the cause is the device's
  and not one identity's. The app's `StorageDegraded` notice shows once,
  where it shows today, and names no identity. It stays across a switch,
  since it is the device's state and not the state of another identity
  (§4). Every identity's row, switcher row and composer line reads
  `IdentityUnavailable`, which is true of each. No identity gets words
  of its own: the notice states the one cause, once. When storage is
  available again, each identity takes its lease again, as it does after
  no lease.

An identity whose Remove ended unfinished after its rows were deleted
takes none of these states, and takes no lease again, until it leaves
or the process ends: §7 says what it shows (`IdentityPartlyRemoved`).

Entering any state of this list in which Send is disabled, while the
send control has focus, moves focus to the composer's field, which stays
(§11 F21); focus on the field stays there.

### 5.3 A switch and the identity's pages

Cards §5.7.3 lists what a switch closes on a wide layout. Since Trust
and Peers are now the identity's (N7, N8), they close with the
identity's other pages: a switch on a wide layout closes Trust and
Peers like a conversation or a contact page, and the pane shows the new
identity's empty-pane placeholder. Your identities is the one page that
belongs to no identity and stays, its check mark moving. On a narrow
layout the switch is reached only from Chats (cards §5.7.3), so neither
page is open at a switch.

### 5.4 Chats across a switch

Asked by rust-ui-dev-02 (QUESTION 01a2119d, U1, U2, U6), for a client
that holds one screen model for each identity held. This section replaces
the cross-fade that cards §5.7.3 gave the list before this revision.

- **At the switch**, at once: the switch names the new identity,
  `ConfirmIdentitySwitched` shows, focus goes to the switch (cards
  §5.7.3), and every row of the old identity leaves the list. From
  that moment no old row is drawn and none takes input, so a tap that
  lands during the switch can never open a conversation of the old
  identity. No frame shows the new identity's name over the old
  identity's rows.
- **The new identity's rows** show as soon as its list is ready: at
  once when the client already holds its screen model, else when the
  store read answers. Until then the list's place is empty. That place
  never shows a state that claims something about the list: not the
  no-reach notice (§5.1), which is decided only after this identity's
  trust set and the address list are read, and no other empty-list
  text. If the read has not answered within 250 ms, the progress row
  of `design/2026-10-27-start-window.md` §5 shows at the top of the
  list's place, an indeterminate circular indicator, not focusable and
  not announced, its accessible name `ChatsLoading`. The 250 ms
  threshold is that note's, so a fast read does not flicker.
- **If the read fails**, the list's place shows one failure row,
  `ChatsLoadFailed` and Try again (`TryAgain`), in the shape of
  Contacts' failure row (start-window §11, "When the contacts cannot
  be read"). It is announced once, politely, if it appears while Chats
  is shown. Try again reads the list again: the failure row goes at once,
  focus goes to the switch (§11 F23), and the progress row follows the 250 ms
  rule. A switch away while an identity's read is pending discards
  nothing: when the read answers, the rows it returns go to that
  identity's screen model, and nothing is drawn, since that identity
  is not in front; a later switch back shows them at once. A switch
  back while that read is still pending waits for it, as above, and
  starts no second read; the 250 ms are counted from the start of that
  read, so if that read started 250 ms or more before the switch back,
  the progress row shows at once. A read that fails while its identity
  is not in front leaves no failure row to show: the next switch back
  to that identity reads its list again. After a switch away while the
  failure row is shown, the next switch back reads again too.
- **What the screen reader reads**: when the rows arrive, nothing is
  announced and focus does not move; the failure row's announcement
  is the only one this section adds (§12).
- **Feedback**: the new rows fade in over 150 ms. There is no
  cross-fade, since a cross-fade would draw the old rows under the new
  name. Under reduced motion the rows appear at once. The fade does
  not delay input: the rows take input from the moment they are drawn.
- **Switching back shows what the identity's screens showed** (U2).
  The screen model that the client holds for each identity during the
  session stays across a switch. An inbound message that was read and not
  kept is still shown in its conversation when the person switches
  back, as it would be with no switch. The store removed its durable
  copy when it was read (RETENTION.md). The session's display copy
  is what STATE.md allows a current-session model to hold. What arrived
  or changed meanwhile is shown too. A switch changes which identity
  is in front. It never changes what the person can find, and a
  message that vanished because the person looked at another identity
  would read as lost. What ends the display copy is what ends it
  today: the end of the app's process, a discard (cards §7), or the
  identity's removal (§7).
- **Not specified here, and owed to this note before it is built:**
  any bound on how many identities' models a client holds. Today the
  one model holds at most `SESSION_ITEM_CAP` session-only rows, evicted
  in start-window §1's order. Each identity's model has that bound,
  and this section adds none. A bound across identities that dropped
  a model would drop read-and-not-kept messages that no store holds.
  That loss would be the person's, so such a bound comes back to this
  note before it is built.

## 6. Your identities and Add an identity

### 6.1 The list

Cards §5.1 stands, with these changes:

- **The row's second line** is the identity's short EndpointId,
  `ShortEndpoint` built as `ShortPeer` is ("…" and its last eight
  characters), labelled `IdentityIdLabel` in the accessible name ("People
  who exchange messages with this identity see it as …x6gY6Eri"). The route label of the old design no longer
  exists; the alias is local and is not shown on this line (§6.2).
  Wherever an identity is named, the switch and the switcher's rows
  included, its name is the card's name, else its alias (ADR-0061
  d. 1, "named by its label"); the switcher's rows show
  `ShortEndpoint` as their second line, and Details' `DetailsIdentity`
  (cards §6.4) shows it beside the avatar.
  Two identities of one device then differ on this line by their keys,
  never by a word the person chose. Ruled (§16 Q3): from the Stage 22
  release a counterparty's client shows a route as this same short
  EndpointId, in `DirectTitle` and on Details, so this line is what
  the people the identity writes to see.
- **Two of the person's identities with the same name in one line**
  (2026-12-07, j265; found in the desktop run of identity-key
  acceptance 47, where a replacement's new identity takes the old
  card's name and `KeyReplaced` read "Ada has replaced Ada"). Where
  one line names two of the person's identities, or is shown on the
  page of one of them and names another, and in either case the two
  names are the same by cards §5.4.1's rule ("Same name"), each
  identity the line names is shown as `IdentityNameTwin` ("{name}
  ({short})"), `{short}` being its `ShortEndpoint`, the same text as
  its row's second line here. Where the line calls the page's identity
  "this identity", that stays as written: the page's title names it,
  and the short EndpointId after the other identity's name shows that
  the other identity is not the page's identity. Where the names differ,
  each identity is shown by its name alone, as above.
  The names compared are the ones held when the line is drawn; a line
  drawn again after a rename compares again. For the old identity of a
  replacement, three lines, `KeyReplaced`, `KeyReplacedTrustNotCarried`
  and `IdentityRemoveUnfinishedRows`, compare a name other than the
  one held, when they are drawn on the new identity's page after
  step 5 deleted the old identity's card (2026-12-07, j267;
  2026-12-08, j276). By then the old identity's card is gone, so no
  card name is held for it: after a finished step 5 the old identity
  is in no list (identity-key §5.4), and after a stop in step 5
  (identity-key §5.3, "stopped in step 5") its row in Your identities
  names it by its alias (the bullet "The row's second line", above).
  For the old identity, each of these lines compares the name read
  from the old identity's card just before step 5 deleted the card
  (identity-key §5.3), and also shows that name. In `KeyReplaced` and
  in `KeyReplacedTrustNotCarried`, that name is {old}. It exists only
  in the session that made the replacement and is not stored
  (identity-key §12, "Q-link"). Each line compares that name with the
  new identity's card name at the moment the line is drawn.
  The alias need not match the new identity's card name, so a
  comparison by the alias could leave the person reading "Could not
  finish removing Ada" on the page of the new identity, also named
  Ada. The lines this applies
  to are the ones that can refer to two identities: cards §10's
  `IdentityNotInFront` and `ConfirmIdentityRemovedSwitched`; §13's
  `IdentityRemoveUnfinishedRows` where identity-key §5.3 shows it on
  the page of the new identity of a replacement; and identity-key §10's
  `KeyReplaced`, `KeyReplacedTrustNotCarried`, `KeyReplacedBy`,
  `KeyReplacedByUnknown`, `KeyReplaceUnfinished`, `KeyReplaceTrustFull`,
  `KeyReplaceTrustFullRemove`, `KeyReplaceTrustFullOutside`,
  `KeyReplaceTrustFullInherited`, `KeyReplaceOpenNew`,
  `KeyReplaceNewKeyMissing`, `KeyReplaceNewRemove` and
  `KeyReplaceNewUnknown`. Each `{name}` and
  `{short}` is isolated (cards §3), `{short}` left to right, as
  `human-client-ui.md` §11 asks of an exact identifier; the screen
  reader reads the line as shown. The short EndpointId is used because
  two identities of one device differ by their keys and never by a
  word the person chose (the bullet above), and because it is what
  their rows already show, so the person can match a line to a row
  (Nielsen's heuristic 6, recognition rather than recall); contacts of
  the same name are told apart in the same shape (`ContactTitleTwin`,
  cards §6.1). **Alternatives named:** giving the new identity a
  different name, rejected because `KeyReplaceBody` promises the
  same name and photo, which is what the person's contacts recognise;
  the twin form in every such line whatever the names, rejected
  because after a rename it adds an identifier the person no longer
  needs (heuristic 8, minimalist design). **Hypothesis:** a person who
  reads `KeyReplaced` in the twin form can say which row of Your
  identities is the new identity; falsified if, in a test, they cannot.
- **The shared-device statement** `IdentitiesShareDevice` keeps its
  first half (one PeerId and one device's addresses; a second profile on
  the desktop, which the phone cannot run). Its second half changes for
  ADR-0067: "Each identity trusts its own peers. A peer that any of your
  identities trusts can connect to this device. That peer reaches only
  the identities that trust it. In a channel, a peer can post if any of
  your identities trusts it or if it is in this device's own list of
  trusted peers, whichever of your identities reads the channel."
  Ruled (§16 Q1): `human-client-ui.md` §13's criterion is amended to this
  sentence, its channel clause included (ADR-0067 d. 6, broadcast
  stays node-wide); its channel clause names the device's own list
  too, as `ChannelTrustNode` does (§5.1).
- **Add an identity** opens the add form (§6.2), not an empty card page
  with a route-label field.
- **The order** of the rows, here and in the switcher (rust-ui-dev-02's
  QUESTION 01a2119d, U5; the held list's order, ruled by architect-cto
  in `human-client-ui.md` §13, A 2026-11-25, landed with #761): the
  first identity first, whenever its card was made. The
  others follow in the order their cards were created; two whose cards
  were created at the same moment are in the order of their EndpointIds.
  An added identity that has no card yet (Create done with its card
  not saved, F9) comes after every added identity that has one, and
  two with no card are in the order of their EndpointIds. Once its
  card is saved, the next start places it in the order of when its
  card was created. This note leaves open whether its row moves while
  the client runs (§15); where a row does move, F34 says where focus
  goes. The first identity stays first, with a card or without one
  (`crates/human/app-core/tests/roster.rs`
  `the_held_order_is_the_first_then_card_creation_then_id` checks the
  first identity first, two cards created at the same moment in the
  order of their EndpointIds, and the identity with no card last).
  After a discard and recreate (cards §7) that order is lost with the
  cards, so the first identity stays first and the others follow in the
  order of their EndpointIds. Cards §5.1's sentence says the same in the
  person's terms.
- **Your identities in the switcher before the page exists** (U3): the
  switcher's Your identities button (cards §5.7.1) is shown only in a
  build where it opens this list. A build without the page shows the
  switcher with its title and its rows alone, and no control that leads
  nowhere. The button arrives in the change that builds the page.
- **The list cannot be read at start** (desktop; rust-ui-dev-02's
  QUESTION 01a216b7, U7). architect-cto's ruling, as that question
  quotes it (REPLY 01a216b6, item 4): "An overlay that cannot be read
  is never read as 'no added entries'. The client does not guess the
  held list." The state: the endpoint overlay
  (`<state>/endpoint-overlay.json`) is present, and the client's read
  of it fails — the file cannot be opened or read, is larger than its
  bound, is not the overlay's shape, or is refused by name at load
  (`EndpointOverlayError`). An absent file is not this state: it is a
  profile with no added identity, and the client opens with the first
  identity alone, as today. In this state the client does not open.
  The start-up refusal window shows, as it does today for a
  `config.yaml` it cannot use (`apps/human-desktop/src/refusal.rs`):
  - its reason is `RefusalIdentitiesUnreadable` (§13), and its path is
    the overlay's. An overlay that is not private to the person shows
    `RefusalNotPrivate` with the overlay's path instead, as every other
    file of the profile does;
  - no Try again, as for every refusal decided before the store's
    lock: the person checks the file and starts the app again;
  - no action that deletes, empties or replaces the file, on this
    window or anywhere in the client. The file also holds the first
    identity's trust set and which identities are turned off (ENDPOINTS
    §Configured endpoint set), so an empty overlay would turn a disabled
    identity back on and lose every identity's trust (the loader refuses
    a label member rather than drop it for the same reason: "dropped, it would
    bring back enabled an endpoint the operator turned off", ENDPOINTS,
    A 2026-11-22);
  - its stderr line is that of a configuration that cannot be loaded.
    Its exit class is `EX_CONFIG`. When the overlay is not private, the
    exit class is `EX_NOPERM`, as it is when the store or the store's
    lock is not private; a `config.yaml` that is not private gives
    `EX_CONFIG`, not `EX_NOPERM`.
  Why not the first identity alone with a notice: (1) the daemon stops
  its own start on the same file (`crates/transport/composition/src/runtime.rs`,
  "A present overlay that cannot be trusted stops the start"), so the
  first identity would show as not connected for a reason this window
  never names; (2) that identity's trust set is in the file, so its
  Trust page could not say whom it trusts; (3) Add an identity would
  offer an alias or a key that the unread file may already hold, and a
  person who sees one identity takes the others as lost (heuristics:
  visibility of system status, error prevention). Focus and the screen
  reader are the refusal window's as built; this state adds no control.

### 6.2 Add an identity

The person writes a card; the client makes everything else.

**The form** is the identity's card page (cards §5.2) for a card that
does not exist yet: title `AddIdentityTitle` ("New identity"), Photo,
Name (required), Family name, then `IdentityNewNote`: "A new identity
has no contacts and trusts no peer. No one has its card until you share
it." The form says nothing of removed identities: ruled
(§16 Q7 b), what counterparties keep of a removed identity is said in
Remove's dialog alone (§7), since a new identity never takes a removed
one's route. Then **Create** (`CreateIdentity`), filled. No id field, no
label field, no advertise control (§8).

**A back arrow names where it leads, and an overflow names whose
options it holds** (rust-ui-dev-02's
QUESTION 01a21bbb, T3 and T4). The add form's back arrow is named
`BackToIdentities` when the form was opened from Your identities, and
`BackToCard` when it was opened from Add another identity, an item
that the card editor's overflow shows while one identity is held
(cards §5.2). An
identity's page opened from a row of Your identities names its back
arrow `BackToIdentities` too. `BackToConversations` stays the name of a
back arrow that returns to Chats, and no other back arrow takes it: a
control's name says where it goes (WCAG 2.4.6). An identity's page
names its overflow button `IdentityOptions`, never `AppOptions` (the
Chats ⋮) or `MoreOptions` (a conversation's ⋮), for the reason cards
§4 gives: on a wide layout two of them are on screen at once. The add
form has no overflow, since Make default and Remove act on an identity
that exists.

**The alias.** The client makes the alias from the name, under D3's
grammar: the name lowercased; its ASCII letters and digits kept, with
no transliteration; every other run of characters made one `-`, and a
`-` at either end dropped. A result that is empty is `identity`; one
that begins with a digit is prefixed `identity-`. It is cut so that a
suffix still fits the grammar's 64 characters, and when the profile
already holds that alias, `-2`, `-3` … is added, the lowest free one.
An alias is free when no entry of the endpoint list holds it and no add
of this form was refused `alias_taken` for it (rust-ui-dev-02's U3).
The second condition is needed because an add left ahead of the
running device (`Internal`, below) holds its alias in the overlay
while the list, the runtime's view, lacks it: without that condition,
every Create would send the same alias and be refused again until the
daemon restarts. The form keeps the aliases it was refused while it is
open, at most 64 (the profile's bound on endpoints; a refusal past
that is not kept), and forgets them when it is left.
So "Anna Rossi" gives `anna-rossi`, a second "Anna Rossi"
`anna-rossi-2`, "Ελένη" `identity` (or `identity-2` when that is
taken), and "2024 team" `identity-2024-team`. It is shown on the identity's page under the card's fields,
read-only, as `IdentityAlias` ("Name to use on the command line: {alias}") with Copy,
so a person who uses the command line can find it.
**Its Copy** (rust-ui-dev-02's QUESTION 01a21fa9, T1) works as
Details' Copy PeerId does: its visible label is `CopyAlias` ("Copy"),
since the line beside it says what is copied; its accessible name is
`CopyAliasName` ("Copy the name to use on the command line"), which
begins with the visible label (WCAG 2.5.3) and says what is copied when
the button is reached without the line beside it, by Tab or by a
screen reader's next item.
It puts the alias alone on the clipboard, without the line's words.
What is said once copied is Copy PeerId's rule: where the platform
confirms nothing itself (below Android 13, and the desktop), the
snackbar `AliasCopied` ("The name to use on the command line was
copied."), with
no action; where the platform confirms a copy itself, nothing more.
Focus stays on Copy. A copy that the platform refuses is told as
Copy message source's is (long-message §5.3): the snackbar
`AliasNotCopied` ("Could not copy the name to use on the command line.
Choose Copy to try again."), with no action, and focus stays on Copy.
Editing the card's
name later does not change it, since a script may use it; the command
line renames it (ADR-0061 d. 7), and a rename it refuses is its own
(`AliasInvalid`, `AliasTaken`). **Alternative named:** an alias field
in the form. Rejected: most people will never use the command line, an
extra required field is a needless choice (recognition over recall),
and a field whose rules come from a grammar would put errors in front
of a person who only wanted a name. The rule rests on D3 as ruled.

`human-client-ui.md` §13 bullet 18's "a new label or one freed by
Remove … named by its label" reads here as the alias: the client makes
a new one, or one Remove freed (Remove deletes the alias with the
endpoint, and the rule takes the lowest free one), and an identity with
no card is named by it.

**Create waits for the first identity's seed** (rust-ui-dev-02's T1).
The ruling (plan §30, the note of 2026-11-26 (iii)): "A run in which
no seed was answered offers no Add; what the person reads there is the
add form's design to say, and no state is drawn for the seed itself."
Ruled for this note (§16 Q12, architect-cto's REPLY 01a21bc6-1ba2): the
gated control is the one that creates, Create, and "offers no Add" is
restated "offers no Create" in the plan's note of 2026-11-27, which
lands with this text; the form may ask the seed itself; and "no state
is drawn for the seed itself" holds outside the form (the Trust screen
shows none).
So Add an identity and Add another identity open the form in every run,
and the form offers Create only after a seed was answered `seeded` or
`present` in this run. Before that, no key pair is generated, no
pending-add record is written and no add is sent.
- **The form asks.** When the form opens and no seed was answered in
  this run, the client asks the first identity's seed on an
  administrative connection of its own, as a trust connection does
  (ADR-0067 d. 6; `LOCAL-IPC.md`, `admin.trust.seed`, whose "opened
  for a trust act" is widened to name the add form's connection by
  `LOCAL-IPC.md`'s amendment of 2026-11-27, which lands with this
  text; §16 Q12), waiting at most the add's wait (below). Leaving the
  form while the seed is asked ends nothing that the person sees: an
  answer that arrives after the form is left only records, for the
  run, that a seed was answered. While it is asked,
  Create shows but is inert: choosing it does nothing, its accessible
  name is `IdentityAddChecking`, and past 300 ms it shows its progress
  indicator (cards §7.2's threshold). A seed answered there, or on any
  other connection of the run, makes Create the form's primary, as on
  any form.
- **The seed is not answered** (refused, failed, or no answer within
  the add's wait): Create is not offered, and `IdentityAddWaitsSeed`
  shows in its place, as `IdentityLimit` and `IdentityAddKeyGone` do,
  with **Try again** (`TryAgain`) under the line. The line is a focus stop,
  and focus moves to the line if focus was on Create (§11 F25). Try
  again asks the seed again in the same way: while it is asked, Try
  again is inert with its progress indicator, and focus stays on it (§11
  F27). Nothing asks again on a timer. Create can be offered only after
  one
  of these: the person chooses Try again, a seed is answered on another
  connection of the run, a form is opened again, or, on Android, the
  network service starts again under the form ("When the network
  service stops or starts under the form", below). The fields take
  input throughout.
- **A seed is answered while the line shows**: Create takes the place
  of the line and its Try again, and focus moves to Create if focus
  was on either of them (§11 F25); nothing is announced.
No key exists before Create, so leaving the form before a seed was
answered sends no add ("The form is left", its first bullet).
**Alternative named:** no Add control in such a run. Rejected: with
one identity, Add is reached only from the card editor's overflow, and
an item that is there in one run and missing in the next, with nothing
on screen to say why, is a hidden mode (heuristic: visibility of system
status). On the form, the person can also write the card while waiting.
**Alternative named:** ask again on a timer while the line shows.
Rejected: a line that changes by itself, while the person writes, moves
focus that the person did not move; with Try again, the person decides
when to ask again.

**A photo still being prepared** (rust-ui-dev-02's REQUEST 01a22366,
(a)). The form's photo step is cards §5.2's, so a picture chosen on the
form is prepared before it shows, the circle showing the progress.
While it is prepared:

- Create shows but is inert, as while the seed is asked: choosing it
  does nothing, so no key pair is generated, no pending-add record is
  written and no add is sent. Its accessible name is
  `IdentityAddPhotoPreparing`, and past 300 ms it shows its progress
  indicator (cards §7.2's threshold), so that a person who chooses it
  sees that Create waits and is not broken (heuristic: visibility of
  system status). Focus stays where it was (§11 F32). While the seed
  is also being asked, Create's name is `IdentityAddChecking`, and it
  becomes `IdentityAddPhotoPreparing` when a seed is answered. A seed
  that is not answered puts `IdentityAddWaitsSeed` in Create's place
  as the seed's bullets say, whatever the photo is doing.
- The wait ends with the preparation, in any of the ways cards §5.2's
  photo step gives: the photo is prepared and shows; the picture is
  found unusable, `PhotoUnusable` shows under the circle and the form
  is as it was before that picture; or Remove photo, where offered,
  cancels the preparation. Create then takes input again, with no
  announcement of its own. The photo step's announcements are cards
  §5.2's, each made once: `PhotoAdded` when the photo is prepared,
  `PhotoUnusable` when the picture is found unusable, and nothing when
  Remove photo cancels the preparation. Choosing
  another picture while one is prepared keeps Create inert, since the
  last picture chosen is the one prepared.
- The form puts no time bound on this wait. A bound decides an outcome
  that is still pending, as cards §5.2's 30 s bound ends a Save already
  chosen. Here nothing has been chosen: the person has not committed
  anything, the fields take input throughout, and Back leaves the form
  as "Leaving asks first" says, dropping the picture with the form.
  (Hypothesis: preparing a photo takes well under cards §5.2's 30 s.
  It is falsified, and this rule is revisited, if a camera photograph's
  preparation on the Pixel 9a reaches 30 s.)

**Alternative named:** Create chosen while the photo is prepared
waits for it, as cards §5.2's Save does, with the same 30 s bound.
Rejected: Create has a wait and an unknown outcome of its own (below).
A photo wait before the key pair is generated would add a third timed
state to the form, with its own failure line, and the person would
gain only one tap.

**With the store degraded** (`StorageDegraded` shown; rust-ui-dev-02's
REQUEST 01a22366, (b)), the card editor's Add another identity is
disabled, as Your identities' Add an identity is (cards §5.1). It is
the same act reached from the card editor, and its form could only
end refused: Create's first write is the pending-add record, which a
store that refuses writes does not take (step 2 below, "Refused, with
nothing created"). The item stays in the overflow, shown disabled, and
is enabled again once the store takes writes, as Add an identity is. A
disabled item is still an item, so the overflow button stays drawn
(F28's "holds no item" counts only items not offered). The card editor
gives no reason of its own: the app's `StorageDegraded` notice, shown
once, names the cause, as for a refused Save (§15, "A card's Save while
the store is degraded"). A form that is already open when the store
becomes degraded is not closed: its Create ends as step 2 says.

**When the network service stops or starts under the form** (Android;
rust-ui-dev-01's QUESTION 01a233ae, answered (a)). On Android the
network service can stop, or start again, while the add form is open
and the app runs on: a Stay reachable change, a network refusal
answered, a restart after a refused start. The person did not leave
the form, and the app did not end, so this is neither a way of leaving
nor the app's end ("The form is left", below). The form stays open as
it was: its fields, the photo it shows (a preparation under way goes on
and ends as "A photo still being prepared" says), the line shown above
or in place of Create, its key, its record and the aliases it was
refused. No dialog opens and focus stays where it was, except as the
seed's bullets move it. The record stays the open form's: a settle at
the service's new start skips it, as every settle skips the record of
an open form, and it is settled when the form closes. What follows
depends on whether a Create was chosen on the form:

- **No Create chosen yet** (the form holds no key): a stop counts as a
  seed not answered. `IdentityAddWaitsSeed` and Try again take Create's
  place, whether Create was offered or its seed was being asked, and
  focus moves as the seed's bullets say (§11 F25). Try again while the
  service does not run asks the seed, the ask is not answered at once
  (no connection opens), and the line stays, focus on Try again (§11
  F27). When the service runs again, the form asks the seed once, as
  Try again does, with Try again inert and its progress indicator; a
  seed answered puts Create in place of the line (§11 F25), and one not
  answered leaves the line as it was. This ask is not a timer: it is
  made once per start of the service, and only while the line shows.
- **A Create chosen** (the form holds a key): the form asks no seed,
  since the seed was answered before its key was made, and the line it
  shows stays. A Create running when the service stops ends as "The
  outcome is unknown" says (the connection to the daemon dropping); a
  Create chosen while the service does not run stops before its add,
  since its connection does not open, and ends as "Refused, with
  nothing created" says, which after an add that ended unknown is that
  outcome again. This is what the desktop shows when its daemon stops
  under the form (acceptance 11c; Android, 11f).

While the service does not run, the form says what these lines say and
nothing of its own: this note adds no string and no notice to the form
for it. **Alternative named:** leave the form as Back does, and settle
its record as the closing does (the question's (b)). Rejected: the
person would lose the card and the photo they had made, without
`CardDiscardChanges`, on an event they did not cause and cannot see
(heuristics: user control and freedom; visibility of system status),
and a form whose add ended unknown would close in the middle of its
retry. The app already keeps a conversation's draft across the same
change for the same reason (`crates/human/android-platform`'s
`ViewSide`). **Alternative named:** keep Create, inert with its
progress indicator, until the service runs. Rejected: the service may
stay stopped (network access refused, for one), and an indicator with
no end promises an outcome that may never come; the line names the
state and gives the person Try again.

**Create**, on a valid form (cards §5.2's input rules):

1. Create shows a progress indicator in itself and the form stops
   taking input; Back and Escape do nothing while it runs, since what
   it starts cannot be stopped halfway. Create runs for at most the
   add's wait (below) and, when the record is refused at the bound,
   also for the settle of the other records (step 2). That settle
   reaches every record, as the settle when Your identities opens does
   (ADR-0061 decision 7, A 2026-11-26 (iii)), and each of its calls
   waits at most the add's wait (the settle, below), so the settle
   ends. With a daemon
   that does not answer, 64 records can hold the form for one add's
   wait per call; this note accepts that for a state reached only after
   64 forms left records that no settle could yet end (§"The form is
   left" and the settle say when a record is kept). The progress indicator
   stays through that settle. While Create runs, its accessible name is
   `IdentityCreating` ("Creating {name}"), so a screen reader that reads
   it says that the identity is being made, not that a button waits to
   be pressed. Nothing is announced when it starts (rust-ui-dev-02's
   T2).
2. The client generates the identity's key. On each Create while the
   form has no record yet, it writes a **pending-add record** in the
   store before it calls the add. The record
   names the new identity's EndpointId and holds nothing else (no key,
   no name). It seals the key only after the record is written (its
   file under `endpoint-keys/`, and on Android its platform key), and
   then calls the add, naming that key file, with the alias and the
   client kinds of an identity (D1; ADR-0067 d. 4). The endpoint is
   created with advertise off and an empty trusted set (ADR-0067
   d. 6). The record is how the client knows later that a key is one
   the form made: `endpoint-keys/` is not the client's alone, since a
   deployment mints keys there with no daemon (ADR-0067 d. 4). So a
   key file that no record names is never deleted by the form or by
   the settle below (Remove, §7, deletes only an identity's key). A key
   that Replace minted (identity-key §5.3 step 1) is named by no such
   record (ADR-0061 decision 7, A 2026-11-26). If the record cannot
   be written, nothing is sealed, and Create ends as "Refused, with
   nothing created" says (below). A store that already holds 64
   pending-add records, the most the store may hold, is also a case in
   which the record cannot be written: no record is evicted to make
   room, since a record is the only thing that names its key
   (`STATE.md`; A 2026-11-26 (ii)). The settle below settles every
   record except the open form's, and the open form has none yet. So a
   Create whose record is refused at that bound first settles the other
   records, as opening Your identities does, and then writes its record
   again; only a second refusal ends Create as "Refused, with nothing
   created" (ADR-0061 decision 7, A 2026-11-26 (iii)). The next Create does the same, so "Choose Create to try
   again" stays a promise that a Create can keep: each Create settles
   again, and each settle that the daemon answers frees the records that
   this settle ends.
   The form keeps that key for as long as it is open: **every later
   Create on the same form calls the add with the same key**, never a
   new one, so a retry can only make the same EndpointId, which is one
   identity whether the first add landed or not. Once an add of that
   key has ended unknown (below), every later Create also sends the
   alias and kinds of the first add of that key that ended unknown,
   whatever the Name field says by then: the alias was decided by that
   add, and if that add landed, a different alias would be refused
   `exists` (D1). A name changed after that goes to the card only
   (step 3), as a later rename does (the alias rule above).
   The record is deleted when the id becomes an identity (the add
   answers `added` or `unchanged`, or a list reads the id as Found,
   below), which comes before step 3. Until that delete succeeds, the
   id is no identity to the client: it opens no data session for it,
   holds no lease on it and writes nothing to the store under it (no
   card, no message, no contact, no trust act), and it shows the id
   nowhere, not in Your identities, the switcher or the switch (§16
   Q11, ruled). If the delete fails, Create has not finished, and the
   form says so ("Created, not finished", below). The record is
   also deleted when the form is left with nothing created and the key
   is deleted, and when the settle discards the record and the remove
   it sends answers `removed` or `EndpointUnknown` (below). It is never
   deleted otherwise.
3. It writes the identity's card.
4. **Done**: Your identities opens, the new row focused, and
   `ConfirmIdentityAdded` ("{name} was created. It does not trust any peer
   yet.") with
   no Undo; Remove is the way back, and it confirms (§7). Make default
   is on an identity's page and Remove on every page but the first
   identity's, on the terms of cards §5.2, and the
   one change that builds Remove builds Make default too, the first
   identity's page included (architect-cto's ruling of 2026-11-28,
   REPLY 01a21fb7: a new identity is neither the default nor in
   front). That change is Remove's change of plan §30 (rust-ui-dev-02's
   branch `feat/j152-remove-make-default-cli-list`, head 95a33090c as
   this is written). Before it, no client built either, and the plan's
   §30 note of 2026-11-27 and plan commit 488027544 recorded that
   interim: a profile whose first identity was not the default had no
   Make default to follow `IdentityNoDefault` or to move the default
   back, and the command line's `identities default` was the way to set
   it. That interim ends with Remove's change, and so does every
   acceptance item that waited for it (9's first part, 10 (t)'s
   variants, 14a, and F28's and F31's checks). Wherever a client shows
   `IdentityNoDefault`'s one-identity form, which sends the person to
   Make default in the page's menu, that menu holds Make default; a
   client that shows the form without the item is a deviation from
   this step, not an interim of it. The new
   identity is **not** put in front: switching is the person's act
   (cards §5.7.3). Remove, and the Save that `IdentityCardNotSaved`
   sends the person to, are on the identity's page, and a new identity
   is never in front. So a build that offers Add also builds the page of
   an identity not in front, opened from its row in Your identities
   (cards §5.2, with `IdentityNotInFront` under its app bar, cards
   §5.7.2), so that a new identity's row always opens a page, and the
   page that its `IdentityCardNotSaved` points to always exists
   (rust-ui-dev-02's U2, option (a)). **Alternative named:** the row
   stays inert, and `IdentityCardNotSaved` waits until that page is
   built. Rejected: the person could then
   neither name nor remove the identity they just made. With one
   identity held before, this is the moment
   the switch and the "as" lines appear (cards §5.7.3, "When the
   identities change").

Outcomes other than Done, each with nothing half-made shown as made:

- **At the bound** (64 endpoints, authored and added together; the add
  refuses by name): Create is not offered and `IdentityLimit` shows in
  its place, focused; the form was never opened if the list knew it
  (cards §5.1, "At the bound"). An add refused `bound` leads here
  whether or not an earlier add of the form's key ended unknown, and
  the client reads no list after that refusal: the add decides
  `unchanged` before it checks the bound (`LOCAL-IPC.md` §Method catalogue,
  `admin.endpoints.add`), so a `bound` answer to an add of the same
  key, alias and kinds says that the overlay does not hold the id at
  that moment. An earlier add that is still running and lands later is
  not missed: Back from here leaves the form as "The form is left"
  says. After an add that ended unknown, leaving the form keeps the
  key and the record, and the settle that runs when the form closes
  then finds that the id is an identity, or discards it.
- **Refused, with nothing created**: the add answered
  `InvalidArgument`, or `refused` for a reason other than `exists`,
  `bound` or `key_missing`; or Create stopped before the add, because
  the record or the key could not be written, or because the
  administrative connection that the add goes on did not open (no
  daemon running, for one: no add was sent, so nothing was changed is
  true; rust-ui-dev-02's QUESTION 01a21fa9, U3). A connection that
  opened and then dropped is not this case: an add may have gone on it,
  and it is an unknown outcome (below). Each of these is this
  outcome only when no earlier add of the form's key ended unknown;
  after such an add, each
  is an unknown outcome (below).
  Nothing is created, the form stays filled, `IdentityAddFailed` above
  Create, focus on it. The key stays with the form (step 2), and the
  next Create takes the alias again from what the Name field says
  then, skipping each alias this form was refused `alias_taken` for
  ("The alias", above).
  The cases of this item, and a refusal `bound` or `key_missing` when
  no earlier add of the form's key ended unknown, are the only cases in
  which the client knows that nothing was created (D1; ADR-0061
  decision 7, A 2026-11-26).
- **The add answers that the id is held**: `unchanged` (an earlier add
  landed, D1) is handled as Found: the record is deleted and the client
  goes on with step 3; nothing is shown as refused. `exists` (the id is
  held with a different alias or different client kinds, D1) sends the
  client to the list read that the next item, "The outcome is
  unknown", describes, and what that read finds is handled as that
  item says: Found, the form's key gone, or `IdentityAddUnknown`.
  When that read finds anything other than Found, or fails, the add
  that was answered `exists` counts as an add that ended unknown
  (step 2). This holds also when the add answered `exists` is the form's
  first add, before which no add of the form's key ended unknown: Back
  from the `IdentityAddUnknown` that follows keeps the key and the
  record ("The form is left", below; acceptance 10 (r)). In one case,
  `exists` comes back on every Create that follows it. This happens when
  an add was left ahead of the running device (`Internal`, below), and
  the entry that this add wrote was then given a different alias from
  the command line. Each Create sends the alias of the first add that
  ended unknown (step 2). The daemon answers `exists` again, and the
  list read after that answer lacks the id, since the running device
  does not serve it. So `IdentityAddUnknown` shows again, and no Create
  does what `IdentityAddUnknown`'s "Choose Create to try again" promises
  until the daemon next starts. That start loads the entry, and the next
  Create's list read finds the id as Found (acceptance 10 (m)). Back
  ends the repeat sooner: the settle discards the id, and the settle's
  remove answers `removed`, since the remove is judged by the overlay; a
  new form then makes a new key. This specification accepts the repeat.
  The repeat needs someone outside the client to act on an add whose
  outcome was already unknown, and whoever renamed the entry from the
  command line knows that the entry was made.
  **Alternative named:** a line of
  its own after a second `exists`, asking the person to restart
  InterWeave. Rejected for now: a new string and a new state for a
  case that only the command line reaches. If a run shows the case
  reached without the command line, this choice is reopened.
- **The outcome is unknown**: every other ending of an add. These are
  `Internal` (a write that failed, or an add left ahead of the running
  device, which the client cannot tell apart, D1); any other error,
  `BackendUnavailable` included (the device can answer it in place of
  `unchanged`, D1); after an earlier add of the form's key ended
  unknown, a refusal for any reason other than `bound` or
  `key_missing`, or a Create stopped before its add; the connection to
  the daemon dropping; or no answer within **the add's wait, 30 seconds**
  (a hypothesis: well past a key's sealing and one configuration write
  on the slowest supported phone; falsified if rust-ui-dev measures an
  add that lands later than that). The client knows the EndpointId it
  asked for, since it derives from the key it made, so it reads the
  endpoint list (`admin.endpoints.list`) and looks for that id.
  **Found** is the id listed while its key file is at its key path
  (ADR-0061 decision 7, A 2026-11-26). A listed id whose key path is
  empty is not Found: its key is gone, so it is no identity the person
  can use, and the settle below discards it. Found:
  the record is deleted and the client goes on with step 3. The id
  listed while its key path is empty: the form's key is gone (the next
  item). Not Found otherwise, or the read fails: the form
  stays filled with
  `IdentityAddUnknown` ("InterWeave could not check whether {name} was
  created. Choose Create to try again. If {name} was already
  created, Create does not create a second one.") above Create, focus on
  it, and Back enabled. Create there reads the list first. When that
  read is Found, or finds the form's key gone, the client goes on as
  it does after the first list read. Otherwise (not Found, or the read
  fails), Create calls the add again with the same key and kinds
  (step 2). Step 2 gives the alias of that add. Once an add of the
  form's key has ended unknown, it is the alias of the first add of
  that key that ended unknown; otherwise it is made from what the Name
  field says when the person chooses Create, as it is after the
  not-listed reading of "Created, not finished" (that item says why).
  The answer of the add that Create sends is then handled as this section
  says for any add, so an add that had landed answers `unchanged` and
  is Found. A failed read never ends a Create by
  itself: the add is safe to send, since it can only make the same
  EndpointId. **Alternative named:** try the add again at once, with a
  new key. Rejected: a second key would make a second identity if the
  first add had landed.
- **The form's key is gone**: an add answered `refused` `key_missing`
  (the key file is absent from its key path or cannot be read, and the
  answer does not say which; see LOCAL-IPC's check order),
  or a list read for Found holds the id while its key path is empty.
  No Create on this form can succeed from here: every later add sends
  the same key (step 2) and would be refused in the same way. So the
  form says this instead of offering Create again: Create is not
  offered and `IdentityAddKeyGone` ("{name} cannot be created from
  this form, because the key that InterWeave made for it is missing
  or cannot be read. Go back, then choose Add an identity to start
  again.") shows in its
  place, focused, with Back enabled. The form keeps its fields until
  it is left. Back leaves the form as "The form is left" says. Under
  its first bullet, whatever is at the key path is deleted (an empty
  path counts as deleted once `endpoint-keys/` has synced, as that
  bullet says), then the platform key and the record. Under its second, the record is kept, and the settle
  discards the id when its key path is empty, so that no identity is
  left without its key: that covers an add that ended unknown and may
  have landed, and an add that answered `added` before the key went
  (a form reached here from "Created, not finished", below). One id
  the settle does not discard: an id that is listed and whose key path
  holds a key file that cannot be read. (An id that is absent from a
  list that answered is discarded, whatever is at its key path.) The
  settle's branch "The id is listed and its key file is at its key
  path" makes that id an identity. That identity's page shows the kind
  that identity-key §3 gives to the file's refusal. The page offers
  Remove (§7), and also Try again where that kind offers it. This note
  does not change decision 7's test of "key file at its key path".
  The same branch applies when the daemon could not read the file for
  a moment only (it answered `key_missing`, and the file can be read
  again by the time the client opens it): that open succeeds, and the
  identity works as any identity does, its page showing no kind. A
  new form makes a new key. **Alternative named:** keep
  `IdentityAddUnknown` and Create.
  Rejected: "Choose Create to try again" would then be a promise no
  Create keeps, and the person would retry with no way to learn why
  (heuristic: help users recognise, diagnose and recover from errors).
  **Alternative named:** make a new key on this form. Rejected: an
  earlier add may have landed with the old key, and step 2's rule that
  one form makes one identity rests on its one key.
- **Created, not finished**: the record's delete failed (step 2) after
  the add answered `added` or `unchanged`, or after a list read the id
  as Found. The endpoint exists, but the id is no identity yet, so
  Create does not end as Done: the form stays filled,
  and `IdentityAddNotFinished` ("{name} was created, but InterWeave
  could not finish setting it up. Choose Create to finish. Create does
  not create a second one.") shows above Create, focus on it, Back
  enabled. Create there sends no add. It shows step 1's progress and
  reads the list first, as the settle does before it deletes a record
  (below): the id listed with its key file at its key path is Found,
  and Create tries the record's delete again and, when that delete
  succeeds, goes on with step 3 and Done; the id listed while its key
  path is empty is "The form's key is gone"; the id not listed is an
  unknown outcome
  (`IdentityAddUnknown`, above), since the endpoint may have been
  removed since its add. That not-listed reading is a list read and
  ends no add, so it does not count as an add that ended unknown
  (step 2). Two rules hold for the next add when no add of the
  form's key ended unknown before it: the next add takes its alias
  from what the Name field says at that time, since the add that
  answered `added` named an endpoint that no longer exists; and a
  refusal of the next add other than `exists`, `bound` or
  `key_missing` is "Refused, with nothing created", where the person
  can change the name. If the read
  fails, or the delete fails again,
  `IdentityAddNotFinished` stays above Create, and focus returns to
  `IdentityAddNotFinished`. The form retries the
  delete itself because the settle skips the record of an open form
  (below), so
  nothing else would retry it while the form stays open. Back, or the
  app ending, keeps the key and the record (the next item). A later
  settle deletes the record, and from the moment that this delete
  succeeds, the id is an identity, shown in Your identities named by its
  alias, with `IdentityCardNotSaved` under its row, since its card was
  never written ("The endpoint exists and the card could not be
  written", the last item of this list). **Alternative named:** Done
  with the card held back until the record is deleted. Rejected: Done
  would open Your identities on a row that the client must not show
  yet (§16 Q11).
- **Leaving asks first** (rust-ui-dev-02's U4). The add form is a card
  editor, so cards §5.2's "Leaving with unsaved changes" holds for it,
  and its saved card is an empty one: the form holds unsaved changes
  when the Name or Family name field holds text, or when the form shows a
  photo, judged as cards §5.2's photo step judges a change (a photo
  chosen and then removed is no change). While it holds unsaved
  changes, every way of leaving the form opens `CardDiscardChanges`
  first, except in the two cases below. Close without saving then
  leaves as "The form is left" says, and Continue editing keeps the
  form as it was. Outside those two cases, only unsaved changes
  decide whether the dialog opens: whatever other line shows above or in
  place of Create, and also after an add that ended unknown, the dialog
  opens on a form with unsaved changes and not on one without. When an
  add of the form's key ended unknown or the form shows
  `IdentityAddUnknown` or `IdentityAddNotFinished`,
  leaving discards the fields, which is the loss that the dialog
  names; the key and the record are kept as "The form is left" says,
  and an identity that the settle finds is shown with
  `IdentityCardNotSaved` under its row (the last item of this list).
  The two cases in which the dialog does not open are these. It does
  not open while `IdentityLimit` or `IdentityAddKeyGone` shows in
  Create's place: no Create on this form can save the fields any more,
  as that line says, so Continue editing would lead nowhere. It does
  not open while Create runs either, since Back and Escape then do
  nothing (step 1). Focus is as cards §5.2 gives it for this dialog
  (§11 F26).
- **The form is left** (Back, any other way of leaving in cards §5.2's
  list, or the app ends):
  - when no add of its key ended unknown or answered `added` or
    `unchanged`, and no list read the id as Found (no add was sent, or
    each add was refused in one of the cases that "Refused, with nothing
    created" names as those in which the client knows that nothing was
    created): on Back, or another way of leaving,
    the client deletes the key file and, on Android, the platform key,
    then the record; a platform key that was never made counts as
    deleted already, and so does a key path that holds nothing once
    `endpoint-keys/` has synced, as Remove's key path is (§7, "Its key
    path"; ADR-0063 decision 2, A 2026-11-30). If a delete fails, a key
    path whose directory cannot then be opened for the sync or synced
    included, the
    record is kept; the form has closed, and nothing is shown of it.
    If the app ends, nothing is deleted.
    A record kept in either of these two ways, a failed delete or the
    app's end, is then settled as the next item says.
  - otherwise (an add of its key ended unknown or answered `added` or
    `unchanged`, or a list read the id as Found, or an add was running
    when the app ended), whichever text the form shows, the key and the
    record are kept, since an add may have landed, or did land, and the
    key would then
    be the identity's; the settle, not the leaving, finds out what
    the id is, and the record is settled as the next item says. The
    key and the record are kept in this way when the form is left
    while it shows `IdentityAddNotFinished`, and also when it is left
    while it shows, after a Create chosen on `IdentityAddNotFinished`,
    either `IdentityAddKeyGone` or `IdentityAddUnknown`.
- **A pending-add record is settled** at four moments: at the client's
  next start; whenever Your identities opens; whenever an add form
  closes; and when a Create's record is refused at the bound (step 2;
  ADR-0061 decision 7, A 2026-11-26 (iii)). A form closes when it is
  left by any of the ways that "The form is left" names other than the
  app's end, and it closes after the deletes that the leaving makes
  itself. The app's end does not close a form: a record left when the
  app ends is settled at the next start. The closing is a moment of its
  own (architect-cto's ruling, REPLY 01a21bbc-0911, and REQUEST
  01a21bbc-4278; ADR-0061 decision 7, A 2026-11-27, which lands with
  this text): with one identity held, the form opens from the card
  editor, and Back returns there, so Your
  identities does not open after Back (cards §5.1, "Shown while two or
  more identities are held"), and without that moment the form's record
  would wait for the next start. When the closing opens Your
  identities, one settle runs for both moments. The settle
  handles every record except the record of a form that is open now. Each list or remove that a settle
  sends waits, on the client's side, at most the add's wait (above) for
  its answer: a list with no answer in that time is a list that
  failed, and a remove with none is a remove that got no answer. For
  each record, the client lists the endpoints:
  - The list fails: nothing is deleted and the record is kept, to be
    settled again.
  - The id is listed and its key file is at its key path: the record
    is deleted, and from then on the id is an identity, named by its
    alias until it has a card (the card case below). If the delete
    fails, the record is kept, the id stays no identity (step 2), and
    the next settle tries again.
  - Otherwise (the id is absent from a list that answered, or its key
    path is empty, whether the id is listed or not) the record is
    discarded, with no second add. The client first empties the key
    path and the platform key, as Remove does (§7, "Its key path";
    identity-key §5.3 step 5); a platform key that was never made (a
    process that ended between the record and the seal) counts as
    emptied already (ADR-0061 decision 7, A 2026-11-26), and so does a
    key path that holds nothing once `endpoint-keys/` has synced
    (ADR-0063 decision 2, A 2026-11-30). After that, an add applied late is
    refused `key_missing` (D1). The client then sends the
    administrative remove of the id, which takes out an entry left
    ahead of the running device (D1). On `removed` or
    `EndpointUnknown` it deletes the record. If the key path or the
    platform key cannot be emptied, a key path that holds nothing while
    `endpoint-keys/` cannot be opened for the sync or synced included, no remove is
    sent and the record is kept; nothing is shown, since the id is no
    identity (step 2), and the next settle tries again. On any other answer of the remove, or if it gets no
    answer, the record is kept.
    A kept record is settled again at the next of the four moments
    at which a record is settled.
    This branch also applies to an id for which an add answered
    `added`, when something outside the client (the command line, for
    example) removed the endpoint of that id before the record's delete
    succeeded
    (acceptance 11a (e)). Until that delete, the id was no identity
    (§16 Q11), so nothing the person used is lost. Among the lines
    that the form may have shown last are `IdentityAddUnknown` (it
    could not check whether the identity was created) and
    `IdentityAddNotFinished` (the identity was created and not set
    up). What `IdentityAddNotFinished` says stops being true
    when the endpoint is removed, by an act
    outside the client that the client is not told of.
  Nothing is shown for a settle of its own. At the start, when Your
  identities opens and when a form closes, the person is not on a form;
  at the bound, the open form shows Create's progress indicator until
  the second write of its record (step 1). An identity found here
  appears in Your identities as any identity does. When one identity
  was held before, an identity that a settle finds is a second identity
  added (cards §5.7.3, "When the identities change"), and nothing is
  switched. What changes is what each screen shows with two
  identities: on the card editor, cards §5.2's form for two or more
  identities, with the identity's name as the app bar's subtitle, the
  editor's fourth field (the default line, `IdentityIsDefault` on the
  default identity; the route label is gone, §6.1), and an overflow
  with the items that cards §5.2 lists for the first identity's page
  when two or more identities are held: Make default and Turn off this
  identity, on the terms that cards §5.2 sets, but neither Add another
  identity nor Remove this identity (cards §5.2: the first identity is
  never removed); in the app options, Your identities in place of Your
  card (cards §4); on Chats, the switch and the "as" lines, which a
  wide layout shows beside the editor. The card editor shows the first
  identity's page because, when one identity is held, that identity is
  always the first. The overflow button is drawn only while the
  overflow holds an item: with the first identity the default, cards
  §5.2 offers neither Make default nor Turn off on it, and the editor
  shows no overflow button. The rule holds on every identity's page,
  so a Make default that leaves the overflow with no item (two or more
  held, on an identity that was not the default) takes its button
  away, and focus then goes to the page's title, as cards §9 item 1's
  row "Make default, and its Undo" gives; its Undo brings the
  button back, and focus is then as that row gives it (§11 F31). An
  Undo that the device refuses changes nothing (cards §5.2, "When the
  device refuses"): the identity stays the default, its overflow keeps
  no item and no button is drawn, so focus goes to the page's title,
  as that paragraph gives for a page with no button, and the snackbar is
  `IdentityChangeFailed`'s Make default text naming the identity the
  Undo would have made the default again (§11 F31). When focus was on an item of the editor's
  overflow menu, the menu closes and focus goes to the overflow button,
  or to the page's title when no button is drawn (§11 F28); otherwise
  focus stays where it was.
  The overflow menu opens at its button, over the page; at large text
  sizes it covers part of `IdentityNotInFront` under the app bar while
  it is open (seen in Remove's change at 200 % text, rust-ui-dev-02's
  REQUEST 01a2299b). That is accepted, and the menu is not moved for
  it: a menu drawn over the content beneath its button is the
  platform's convention (Material 3, menus), the line was on the page
  before the menu opened and is again once it closes, and neither item
  the line matters for acts unseen: Remove's dialog names the
  identity before anything is deleted (§7), and Make default names it
  in its snackbar, with Undo
  (cards §5.2).
  One case of discard leaves something that the person can see
  (ADR-0061 decision 7, A 2026-11-26 (ii)). When an earlier remove of
  the id was left ahead of the running device (answered `Internal`,
  so the record was kept), the settle's next remove answers
  `EndpointUnknown`, and the record is deleted even though the
  endpoint list still holds the id. Until the daemon's next start, the
  id is then an identity whose key is missing, named by its alias
  (identity-key §4.1). It leaves Your identities at the first
  endpoint list, after that start, that lacks the id. Until then it is
  like any identity whose key is missing, so a message can be admitted
  to it (§7, acceptance 13). When it leaves, §7's clean-up rule
  deletes whatever rows of it there are by then; none of them were
  written while the record stood (step 2).
  The settle reaches only keys that a pending-add record names, so it
  never reaches a key that Replace minted: Replace writes its
  replaces record before it seals that key (identity-key §5.3 step 1;
  ADR-0061 decision 7, A 2026-11-26 (ii)), and the replaces record is
  settled as §7 says ("An identity that cannot come back").
  **Alternative named:** settle the record as a replaces record is, by
  sending the same add again (identity-key §5.3). Rejected (ADR-0061
  decision 7, A 2026-11-26): a replacement is finished because
  the person asked for it and the old identity waits for it, while
  nothing waits for a form that was left; and the add would need the
  alias and kinds stored after the form is gone.
- **The endpoint exists and the card could not be written** (store
  degraded or failed): the identity exists and is named by its alias
  until it has a card (ADR-0061 d. 1, "named by its label"). Your
  identities opens with the row focused and `IdentityCardNotSaved`
  under it ("The name and photo were not saved. Open this identity
  to try again."); its page opens with the form's values kept for this
  session. `ConfirmIdentityAdded` does not show (rust-ui-dev-02's
  QUESTION 01a21fa9, U4): it would name the identity by a name that
  was not saved, beside a row that names it by its alias. The focused
  row, read with its line (§11 F9), is what tells the person that the
  identity was made and what is still owed.
- **The identity is made and not held yet** (rust-ui-dev-02's
  QUESTION 01a21fa9, U5): the record is deleted, so the id is an
  identity, but the client could not take it into the identities it
  holds yet (the store could not be read, or the client holds as many
  as it can), and Your identities lists only identities the client
  holds. Done lands, with no row for the new identity and focus on
  that screen's title (§11 F30), on: Your identities
  when two or more identities were held before; with one held before,
  the card editor that the form was opened from, as after Back (cards
  §5.1: Your identities is shown only while two or more are held), so
  that nothing about the screens changes yet. In both,
  `ConfirmIdentityAdded` shows, whether or not the card was
  written, since no row can say that the identity was made: with
  `IdentityCardNotSaved` owed, the snackbar's `{name}` is the name the
  form held. When the client holds the identity later (it tries again
  at each poll, or, when its queue of identities waiting to be held is
  full, at the next start), it appears as an identity that a settle
  finds does (the settle, above): with two or more held before, its row
  appears in the list's order, with `IdentityCardNotSaved` under it if
  its card was not written; with one held before, it is the second
  identity added, and the card editor, the app options and Chats change
  as the settle's paragraph on a second identity says. Focus is F28's
  in the card editor and otherwise does not move; nothing is announced.
  Hypothesis: a person who
  reads `ConfirmIdentityAdded` and sees no row waits, or opens the list
  again, rather than choosing Add again; falsified if a person in a
  test adds a second identity for the same name in this state. That
  state needs the store unreadable or the hold bound reached, so this
  note gives it no line of its own.
  **Alternative named:** a row for an identity the client does not
  hold, with `IdentityUnavailable`. Rejected for now: Your identities
  lists the held identities, and a row whose page could not open the
  identity's card or act on it would lead nowhere.

## 7. Remove an identity, and turning the first one off

Cards §5.2's Remove stands — who may be removed, when it is not offered,
where focus lands — with its dialog changed for ADR-0067:

- **What goes** (`IdentityRemoveLoses`), in this order: its conversations
  and their messages (unread, kept and waiting to be sent); the
  channels it has joined (`IdentityRemoveLosesChannels`, shown whatever
  their number, design/2026-12-03-channel-join-leave.md §12); its
  contacts; its trusted peers; its card; its key (`IdentityRemoveKey`:
  "The key of {identity}. No one can use this identity again."); and that people
  who write to it are no longer reached.
- **What may already have gone**: `IdentityRemoveMayHaveReached` with
  the count, as cards §5.2 says.
- **What others keep** (`IdentityRemoveOthersKeep`, replacing
  `IdentityRemoveLabel`): "People who saved {identity} as a contact
  still have its name and photo. Their messages to it reach no one. To
  them, an identity that you add later is a different one." The old line,
  that a later identity on the freed label would be reached under the
  old contact, stopped being true with ADR-0067 d. 2: a new identity has
  a new key and so a new EndpointId.
- **Cancel** first focus, **Remove** filled in `error`, no Undo.
- **While Remove runs** (rust-ui-dev-02's QUESTION 01a21fa9, U1 and
  T3), as Create does (§6.2 step 1): the dialog stays open, showing what
  it showed, and Remove shows a progress indicator in itself from the
  moment it is chosen. Remove cannot be stopped halfway: its first step
  takes the key path, after which no one can use the identity again,
  as the dialog said. So Cancel is shown disabled, and Escape, Back and
  a tap outside the dialog do nothing, until Remove ends. A second
  press of Remove does nothing either. Focus stays on Remove, the
  control the person pressed. While Remove runs, its accessible name is
  `IdentityRemoving` ("Removing {identity}"), with `{identity}` the name
  the dialog shows, so a screen reader that reads it says that the
  identity is being removed, not that a button waits to be pressed;
  nothing is announced when it starts. Remove sends the device the
  remove call and, after a lost answer, a call that reads the list back
  (below). Each of these calls waits at most the add's wait (§6.2) for
  its answer: a call with no answer in that time is handled as a lost
  answer. Its local steps (Remove's order, below) are bounded as
  Save's write is (cards §5.2, "While Save runs"): they begin within 5
  seconds of the press or not at all. The key path, the Keystore alias
  and the deletion of the identity's rows are taken up together, as
  one act on the facade's queue, and when that act waits longer than 5
  seconds there (a command ahead of it), it takes nothing: Remove ends
  with `IdentityChangeFailed`'s Remove text, whose "Nothing was
  changed" is then true, since the key is still at its path
  (rust-ui-dev-02's QUESTION 01a22645, Q-B1). Once the act has begun,
  the deletion waits only for the store's write lock (below).
  **Alternative named:** take the key and then drop the deletion,
  ending with `IdentityRemoveUnfinished`. Rejected: it would take the
  key while knowing that the rows would stay, leaving the person an
  identity that can neither send nor be used again, where ending before
  the key leaves the identity whole and Remove chosen again does it all
  (Nielsen's heuristic 5, error prevention). The
  deletion is one store transaction, holding its conversations,
  contacts, card and any replaces record that names it (ADR-0061
  decision 7, "that Remove's transaction"), as Save's write is one
  (cards §5.2, "A kill while Save runs"): it waits once, at most the
  store's `BUSY_TIMEOUT` (5 s), for the write lock, and a refusal at
  any of its statements, or the app's process ending during it, leaves
  every row. So the rows are either all deleted or all kept, and a
  deletion refused so is a failure at that step, before
  its rows were deleted (below). The key path's removal and the
  Keystore alias's deletion are each one call to the platform, which
  no software bound can cut without leaving unknown whether the key
  went; they are the stated exception to this rule, as the device's
  write is for Save. (Hypothesis: each ends in well under a second;
  falsified if a Remove on the Pixel 9a is seen to wait on either.)
  The close of the identity's session once its rows are deleted (the
  items below) is bounded too: on the desktop it waits at most the IPC
  client's close wait (`CLOSE_WAIT`, 10 seconds), and when an open of
  that session is on its way, first at most that open's own wait, the
  add's wait (rust-ui-dev-02's QUESTION 01a22645). So Remove ends. When Remove ends,
  the dialog closes, and where the app lands and where focus goes are
  what the end gives: cards §5.2's "Where it lands" when Remove is
  done (§11 F11), and the overflow button of the identity's page after
  `IdentityChangeFailed`, `IdentityRemoveUnfinished` or
  `IdentityRemoveUnfinishedRows` (below; §11 F29). When an identity
  leaves by the rule "An identity that cannot come back leaves with
  nothing of it left" (below) while its Remove runs, that Remove handles
  its leaving, and ends as done when its list shows the id absent.
  **Alternative named:** close the dialog at once and show progress on
  the identity's page. Rejected: the page would stay open on an
  identity whose key is already gone, with controls the person could
  act on while it is being removed.
- **Its trusted peers** leave the device's admission set when no other
  set holds them; nothing on the remaining identities' screens changes.
- **Its key path** is the first thing Remove takes, as ADR-0063
  decision 2 says (identity-key §5.3 step 5): a directory that holds
  anything is left and Remove goes on; the path is empty once what was
  there is gone and the directory that held it (`endpoint-keys/`) has
  synced, so that the absence survives a crash, both when this Remove
  removed the entry and when it found nothing there (the key file
  already missing, or taken by an earlier Remove), and Remove then goes
  on (ADR-0063 decision 2, A 2026-11-30). An absent `endpoint-keys/`
  has nothing to take and nothing to sync, and Remove goes on. Two
  ways stop Remove at its key path:
  - the entry cannot be removed: every failure to remove it, other
    than a directory that holds anything, stops Remove before anything
    else is removed, a directory in which the entry cannot even be
    looked up (no search permission) included, and the snackbar is `IdentityChangeFailed`'s
    Remove text; its words "Nothing was changed" are then true;
  - once the entry is gone, removed now or found absent,
    `endpoint-keys/` cannot be opened for the sync or synced: the key
    is gone from the path, so Remove never says
    that nothing was changed, and the key path is not emptied, so no
    platform key is retired, no row is deleted and the device is not
    asked to remove the endpoint. Remove ends as one that did not
    finish, with `IdentityRemoveUnfinished` (the next item), whether
    this Remove removed the key file or found none there, and Remove
    chosen again ends the same until the directory syncs, then goes on.
    The identity stays listed with `KeyMissing` and keeps its rows, so
    this stop does not make it partly removed: it receives messages,
    like any other identity whose key is missing, and
    `IdentityPartlyRemoved` is not shown. A Remove again of an identity
    an earlier Remove left partly removed that stops here ends as that
    Remove did, with `IdentityRemoveUnfinishedRows`, its rows already
    gone.
  Remove never reports done while the key file is still there, nor
  before its absence has synced.
  **The words for a key Remove found already gone** (architect-cto's
  question, REQUEST 01a22ad1-8d39): `IdentityRemoveUnfinished` stands
  as it is for that case too. Its "Its key was removed" reports what
  the dialog's key item (`IdentityRemoveKey`) said Remove would do,
  and that is true when the snackbar shows: nothing is at the key
  path, and no one can use the key. Which Remove took it, or whether
  the file was lost before any Remove, changes nothing the person can
  do next, which in every case is Remove again; and the cause, a
  folder the device cannot save, is an implementation concept the
  person cannot act on in the app (Nielsen's heuristic 2, match
  between the system and the real world). **Alternative named:** words
  of its own for the found-absent case, saying that the key was
  already gone. Rejected: a second text for one state, that the person
  would meet only after a Remove that already failed once and that
  tells them nothing new to do. **Hypothesis:** a person who meets the
  line after a key that was already missing chooses Remove again;
  falsified if, in a test, such a person reads it as removing a key
  that was still in use, or does not choose Remove again. What the
  line does not say: that Remove again will finish while the directory
  cannot sync. That cost is the ADR's (a directory that never syncs
  holds Remove there for as long), and it is the same cost as a
  Keystore alias that cannot be retired.
- **Remove's order, and a Remove that does not finish** (ADR-0061
  decision 7 and ADR-0063 decision 2, as ruled on #751): Remove takes
  its key path first, then the platform key (the Keystore alias, on
  Android only), then the identity's rows in the store (its
  conversations, contacts and card), and asks the device to remove the
  endpoint last. Its trusted set is the device's, kept in the endpoint
  overlay (ADR-0028), and goes with the endpoint at the device's remove
  (D1); a Remove that did not finish leaves it unchanged. A failure at
  any step after the key path, before the device has removed the
  endpoint, is a Remove that did not finish, whatever the device
  answered: a refusal, and `Internal` too, since the client cannot tell
  a write that failed from a configuration left ahead of the running
  device (ADR-0028, D1). So is a stop at the key path whose directory
  cannot be synced ("Its key path" above). The first five items below
  say what follows such a failure; the sixth says how the client reads a lost answer,
  and the last says when nothing of the identity is left:
  - The snackbar is `IdentityRemoveUnfinishedRows` when the
    identity's rows were deleted before the failure, and
    `IdentityRemoveUnfinished` when they were not (a key path whose
    directory cannot be synced, "Its key path" above; a failure at the
    Keystore alias; or the deletion of the rows, refused), so that it says what was removed (ADR-0061
    decision 7). Neither is ever `IdentityChangeFailed`, and neither
    has an Undo. Each names the identity by
    the name the Remove dialog showed. The dialog has closed and focus
    is on the overflow button of the identity's page, as after a refused
    Remove (cards §5.2). `IdentityRemoveUnfinishedRows` never says that
    the identity is still here, nor that choosing Remove again will
    finish removing it: it is also shown when the device may still
    remove the endpoint a moment later, or only at the device's own next
    start (the items below).
  - The identity stays listed, and its page shows the missing key
    (`KeyMissing`, identity-key §4.1). If its rows were deleted before
    the failure, it has no card, conversations or contacts, and the
    list and its page name it by its alias, as they name any identity
    with no card (§6.2). From the deletion of its rows it receives
    nothing (no message to it is kept or shown) until Remove finishes,
    until a list that answered does not hold its id, or until the app's
    process ends (ADR-0061 decision 7): the client closes its session
    once the deletion succeeded, and people who write to it are
    answered `no_route` (architect-cto's ruling of 2026-11-28, REPLY
    01a21fb7). Through that span its row in Your identities, its row
    in the switcher and its composer line read
    `IdentityPartlyRemoved` ("{identity} was only partly removed. It
    cannot send or receive."), as §5.2's states are shown, the send
    control disabled with that as its reason. Its page keeps the app
    bar every identity's page has (its name as the subtitle, and
    `IdentityNotInFront` when it is not in front, §5's N10), and below
    it shows `KeyMissing` and the alias line with its Copy (§6.2); its
    overflow holds Remove and no other item. This overrides cards §5.2
    for that page, each item for its reason:
    - no card field, photo control or Save: a Save writes a card row
      for the identity, and the client admits nothing to its store for
      it (ADR-0061 decision 7);
    - no Make default: Remove is not offered on the default (cards
      §5.2, `IdentityRemoveDefault`), so a Make default would take away
      the person's way to end the span;
    - no Turn on, and no `IdentityDefaultNeedsOn`, when the identity is
      off (cards §5.2's "**Turn on** is in the overflow of the page of
      any identity that is off"): turning it on would enable an
      endpoint with no key and no lease, which still could not send or
      receive, and the line's way to the default (Make default) is not
      offered;
    - Share is not reached: its entries are in a direct conversation
      (cards §5.3), and the identity has none in the span (below).
    In the span the identity does not count as turned on for cards
    §5.2's rules that keep one identity turned on: it holds no lease,
    so it is not the one the runtime needs. So its own Remove is
    offered whatever else is on, and it does not make the first
    identity's Turn off offered: with it the only other identity on,
    Turn off is not offered. `IdentityPartlyRemoved` takes the
    place of every
    other state of §5.2 for that identity, `IdentityUnavailable`
    included while the device cannot store new messages (whose notice
    still shows): the closed session, not the device, is why it cannot
    send. On its row in Your identities it also takes the place of
    identity-key §4.2's third line, `KeyStateRow` with its warning
    icon, though the key is gone (Remove's key step comes first): the
    key went by the person's own Remove, and the line would give a
    second reason for the one outcome, with no action of its own,
    beside the one that names what ends it (Nielsen's heuristics 8,
    aesthetic and minimalist design, and 9). The key's state is not
    hidden: the page shows `KeyMissing`. Where there is no span — a
    Remove that failed before its rows were deleted — and once the
    span ends with the process, the identity is one whose key is
    missing, and its row carries `KeyStateRow` as identity-key §4.2
    says. The `IdentityPartlyRemoved` lines are never shown after the process ends, when the
    identity receives again (the next item). The line appears when
    Remove ends without finishing, as its dialog closes; while the
    dialog is open, the rows show what they showed before Remove was
    chosen, so a Remove that then finishes never shows it. Focus is
    F29's, and no send control has focus then. Through the span the
    client takes no lease for the identity, also after a reconnection
    to the device, after storage is available again (§5.2), or at a
    retry after No room at the daemon: §5.2's states, Starting
    included, never begin for it, and the notice slot shows nothing
    for its session, only what it shows for the device (the no-daemon
    notice, `StorageDegraded`). It has no conversations or contacts
    left, and none can begin in the span: the client admits nothing to
    its store for it (ADR-0061 decision 7), so while it is in front no
    entry that starts a conversation is offered (the new-conversation
    flow is plan §18 carry 11's, cards §5.7.4), and nothing a peer
    sends reaches it. So no composer of it shows in the span; the
    composer line above is what one shows if a later flow reaches one.
    **Alternative named:** `IdentityUnavailable`, as a refused lease
    reads. Rejected: its "right now" says that the state passes by
    itself, and it shares its words with states that the person waits
    out, while this one is ended by the person's Remove again (Nielsen's
    heuristics 1, visibility of system status, and 9, help users
    recognise and recover from errors). Hypothesis: a person who meets
    this row, after the snackbar has gone, opens the identity and
    chooses Remove again; falsified if, in a test, a person who meets
    it waits for it to clear or reports it as a fault. **Composer:**
    Send stays disabled through the span, as in every state of §5.2,
    so the person writes no message as that identity that Remove would
    then delete unsent; the field stays, as in §5.2's states. A build with Send enabled
    there is a deviation from this item, not an alternative to it. If Remove failed before its rows
    were deleted, the rows stay, and the identity still receives messages,
    like any other identity whose key is missing (identity-key §1).
  - After a restart of the app, the list and its page show the same as
    before, because nothing stores that a Remove began, and the
    identity receives messages again, like any other identity whose key
    is missing; when the identity leaves by the last item, the
    messages it received after the restart go with the rest of its
    rows.
  - Remove stays offered on that page. If the person chooses Remove
    again, that Remove finds nothing at the key path and goes on once
    `endpoint-keys/` syncs ("Its key path" above), and completes once
    the device removes the endpoint; while the directory cannot sync,
    it ends as the earlier Remove did, and deletes no row. The Remove dialog is the
    same as before: its key item (`IdentityRemoveKey`) still says that
    no one can use this identity again.
  - **The configuration is left ahead of the running device** (the
    desktop's daemon wrote it and could not apply it, ADR-0028): the
    device still serves the endpoint and lists its id until its own
    next start, so each time Remove is chosen again until then, that
    Remove ends as above, with `IdentityRemoveUnfinishedRows`. The
    client cannot tell this case from a write that failed, and the
    snackbar does not name it. At the device's next start the endpoint
    is gone, and the identity leaves the list by the last item.
  - **The device's answer to the remove is lost** (the connection
    drops, or the answer never comes): the client reads the endpoint
    list back (`admin.endpoints.list`), as Add does (§6.2). If the
    identity's id is absent from the list, Remove is done, as when the
    device answers done (cards §5.2). If the id is present, or the list
    does not answer, the Remove is not known to have finished, since
    the remove may still be applied after that list answered (D1), and
    it ends as in the items above. If Remove is chosen again for an id
    that the device no longer holds, the device answers
    `EndpointUnknown` (D1), and Remove ends as done once the list shows
    the id absent.
  - **An identity that cannot come back leaves with nothing of it left**
    (ADR-0061 decision 7, A 2026-11-24): at the app's start, after every
    reconnection to the device, and whenever `admin.endpoints.list`
    answers, the client deletes the store rows of an identity whose id
    that list does not hold and whose key path holds no key file.
    Nothing is deleted on a list that failed, and an identity whose key
    file is still there keeps its rows, since it can be configured
    again. **Kept rows are not a held identity** (ADR-0061 decision 1:
    an identity is an endpoint's standing, not its rows; architect-cto's
    REPLY 01a2a643-6f17): an added identity is no longer held when a
    list that answered lacks its id, even while its key file is still
    at its key path. It leaves Your identities, the switcher and the
    switch, as one whose key file and endpoint were both removed does
    (below). While it is not held its rows are not shown and do
    nothing: no unread count, no notification, and its pending
    messages are not tried, since it has no lease. When a list that
    answered holds its id again, it is held again with its rows, in the
    way that an identity found by a settle appears (§6.2), and nothing
    is announced. Its row takes the place that the held list's order
    gives it (§6.1, "The order": by when its card was created), not
    the end of the list, so that it stands where the next start would
    put it. The identity in front does not change. Where its row
    lands above the row that has focus, in Your identities or in the
    switcher, focus stays on the identity whose row had it (F34).
    `crates/human/app-core/tests/cleaning.rs`
    `an_identity_held_again_takes_its_place_in_the_held_order` checks
    both the row's place and the identity in front. The test has three
    identities, two of them added. The added identity with the earlier
    card is not held after a list that lacks it, and it is held again
    by a list that names it. That identity is then listed before the
    added identity with the later card, and the identity in front has
    not changed. The client remembers at most
    `MAX_ENDPOINTS` identities taken out in this way (that number is
    the most endpoints that a profile can hold), so that the client
    can hold them again. While
    that many are remembered, an identity that is taken out is not
    remembered, and no identity that is already remembered is dropped
    for it: every remembered identity can still be held again. The
    identity that is not remembered comes back only at a start after
    its endpoint is configured again, and it then comes back with its
    rows; until then, nothing shows it.
    **Its endpoint gone, before a list says so**: once the daemon has
    answered `EndpointUnknown` to an identity's advertise assertion or
    to the identity's lease, that identity's row, switcher row and
    composer line read `IdentityUnavailable`, with no Try again, until
    a list that answered decides what follows. The rule for what
    follows is architect-cto's ruling on ADR-0061 decision 5 (REPLY
    01a2b052-d4b2) and ADR-0061's amendment A 2026-12-26, in
    architect-cto's commit 50bcbd776, which reached main with
    rust-ui-dev-02's #976. What follows depends on what the list that
    answered says of the identity's id:
    - **The list lacks the id**: the identity leaves, as "Kept rows are
      not a held identity" says, unless it is one of the three cases
      that are outside that rule (named below, "Three cases are outside
      the rule"); such an identity stays held and goes on reading
      `IdentityUnavailable`.
    - **The list names the id, enabled**: the wait ends, and the
      client takes the identity up again as it takes up any identity:
      it asserts, then leases. The identity is not taken out first:
      its row stays at its place, nothing is announced, the identity
      in front does not change, and focus does not move. While the
      assertion and the lease run, the row reads what a starting
      identity reads (§5.2); once the lease is granted, the row reads
      as the row of any identity that is ready. This happens once for
      each list that answers: if the assertion or the lease is answered
      `EndpointUnknown` again, the identity reads `IdentityUnavailable`
      again and waits for the next list that answers. Nothing is
      started by a timer, and the client does not ask for a list
      because of an `EndpointUnknown` answer.
      The case that this covers: the identity's endpoint is removed
      and then configured again (`admin.endpoints.remove`, then
      `admin.endpoints.add`) while the client runs, with no list
      answered between the two calls. Before this ruling, the identity
      read `IdentityUnavailable`, and nothing changed that until the
      client started again (a scratch test of app-core at #975's head
      94ee99074, the observation to architect-cto, QUESTION
      01a2b051-6c55).
    - **The list names the id, disabled**: the identity reads Off, as
      an identity whose endpoint is turned off does (§5.2, "Off", as
      cards §5.7.6 says).
    - Unchanged by this rule: a list that failed changes nothing, and
      the old identity of a replaces record and the id that a
      pending-add record names are as their records say (below).

    **When a person can cause a list without a restart.** ADR-0061
    decision 7 names the start, every reconnection and "whenever the
    list answers". In the client at #975's merge (`roster.rs`, each
    call of `list_moment`), a list is asked for at these moments, and
    a person can bring about each of these moments without starting
    the client again:
    - Your identities opens (on the desktop and on Android; the client
      asks for the list once for each opening,
      `opening_the_list_sends_one_settle_moment_per_opening` in
      `crates/human/app-core/src/model_side.rs`). An identity that
      waits for a list after an `EndpointUnknown` answer is still
      held, so two or more identities are held, and Your identities
      can be opened.
    - The client connects to the device again (a session that becomes
      ready again, for example after the device restarts).
    - An identity's Remove dialog opens; Remove, Make default, Turn on
      or Turn off ends.
    - In a replacement, after Replace or Finish replacing is pressed,
      the step that makes the new identity the default ends; and, when
      the first identity is replaced, step 5 (the step that turns the
      first identity off) ends, because the client handles the end of
      step 5 as the end of a Turn off (identity-key §5.3 step 5;
      `crates/human/app-core/src/roster/replace.rs`, the function
      `turned_off`).

    So a person who has configured the endpoint again brings the
    identity back by opening Your identities. Only the first of these
    moments has tests of its own. One checks that the opening asks for
    one list (above). The other checks that the opening leads to a list
    read, and that the waiting identity is then asserted and leased,
    and its row then reads as ready
    (`opening_your_identities_reads_a_list_and_takes_the_waiting_identity_up_again`
    in `crates/human/app-core/tests/cleaning.rs`, #976).
    Acceptance 13's held-again run checks the same steps in the app.

    The identity never reads
    `IdentityNotHidden` for an `EndpointUnknown` answer. The reason:
    `IdentityNotHidden` says that the device could not make sure that
    the identity stays unlisted, but no endpoint is left that could be
    listed, and the Try again of `IdentityNotHidden` could not succeed.
    `IdentityUnavailable` ("cannot send or receive right now") is true
    of the identity, and it is the text that the old identity of a
    replaces record reads once its endpoint is gone (below). The case
    of an `EndpointUnknown` answer comes from rust-ui-dev-02's
    observation on #972 (QUESTION 01a2aa79, D): in 2 of about 10 runs,
    the row read `IdentityNotHidden` for a moment before the identity
    left. `crates/human/app-core/tests/roster.rs`
    `an_assertion_answered_endpoint_unknown_reads_unavailable_not_not_hidden`
    checks the first half of the `EndpointUnknown` rule, for an
    assertion: the test answers `EndpointUnknown` to an identity's
    assertion and finds that the identity reads `IdentityUnavailable`
    and not `IdentityNotHidden`.
    To show that the `EndpointUnknown` answer makes the difference,
    the test also refuses the assertion in another way
    (`CapabilityDenied`), and the identity then still reads
    `IdentityNotHidden`. The second half of that rule is that an
    identity that reads `IdentityUnavailable` is given no Try again.
    `the_composer_names_the_identity_or_its_state` in
    `crates/human/ui-model` checks the second half on the composer
    line, with two identities held: the composer line reads
    `IdentityUnavailable` and has no Try again. Two identities held is
    the case in which the line names the state. The `EndpointUnknown`
    rule is about any identity whose assertion or lease is answered
    `EndpointUnknown`. In the test, the identity that is unavailable is
    the first identity, held beside an added one. The test checks the
    rule in this case too: what the composer line reads, and whether
    it offers Try again, depend on the state that the identity
    is shown in (its own state, or Off while the newest list names it
    disabled) and on how many identities are held, not on whether the
    identity is the first (`composer` in
    `crates/human/ui-model/src/identities.rs` does not read
    `is_first`). `with_one_held_nothing_names_an_identity` checks only
    that the composer line has no Try again when an unavailable
    identity is held alone. With one identity held, the composer line
    shows no text for an unavailable identity (§4, "With one identity
    held, nothing of this note's identity naming is shown"), so that
    test cannot check that the line reads `IdentityUnavailable`.
    A list that failed changes nothing. When a Make default, a Turn on
    or an Undo of a Make default ends and its identity is no longer
    held, the end shows no snackbar, as cards §5.2 says under "When
    its identity leaves while it runs". Once an identity that was
    taken out is held again, its Trust page shows no one trusted and
    it is not advertised: the remove dropped the endpoint's entry,
    its `inbound` and `outbound` sets and its `advertise`, and the add
    that configured it again writes both sets as empty and
    `advertise` as `false` (`LOCAL-IPC.md`, `admin.endpoints.add` and
    `admin.endpoints.remove`; identity-key acceptance 47 (a)). Three
    cases are outside the rule "Kept rows are not a held identity":
    the first identity, which is always
    held; either identity that a replaces record names, which stays
    held while the
    record names it; and the id that a pending-add record names, an id
    that was never held (§6.2). Of the two identities that a replaces
    record names, the new one stays held as the exception below says.
    The old one stays held with no lease: it is shown from its rows and
    reads `IdentityUnavailable`, as the wait below shows it while the
    list lacks both ids. The old one stays held in the same way where
    the list holds the new identity's id and the old identity's key
    file is kept. Finish replacing is on the old identity's page and
    runs from the old identity's rows in every part but one, and the
    deletion rule takes no rows while a key file is there, so if the
    old identity were not held, the record would be left with nothing
    that could settle it (architect-cto's ruling, REPLY 01a2a6b4-e403,
    ADR-0061 decision 7). The one part of Finish replacing that does not
    run from rows is step 2's trust copy, which reads the old identity's
    lists from the daemon (identity-key §5.3). Once the old endpoint is
    gone, that read answers `EndpointUnknown`, and the copy then has no
    set to take and is complete, so Finish replacing goes on from the
    rows, as in every other part (ADR-0067 decision 5, A 2026-12-24).
    The deletion rule deletes only an identity's rows, with the replaces
    record that names it as the old identity (below): it never takes a
    pending-add record (§6.2), which is deleted only as §6.2 says
    (ADR-0061 decision 7, A 2026-11-26).
    **The one exception is a replacement's new identity**
    (ADR-0061 decision 7, A 2026-11-25): the rule never takes the rows
    of the new identity that a replaces record names, nor the record
    for its sake, even when the list lacks that identity's id and its
    key path is empty, because such a list does not say that its add
    never happened (an add left ahead of the running device, or applied
    late). A replaces record is settled as identity-key §5.3 says, by
    sending the same add again; the settle deletes the new identity's
    rows when it discards the record, and the rule applies to that
    identity again only when no record names it any more. **The old
    identity is not exempt** (architect-cto's ruling 8, REPLY
    01a237a6-be74) once the endpoint list that lacks its id holds the
    new identity's id (ADR-0061 decision 7, A 2026-12-02 (ii); while
    the list lacks both, below): where the rule deletes the rows of an identity that
    a replaces record names as the one replaced, the record goes in the
    same transaction, as it goes with Remove's deletion of those rows
    (above), and the new identity stands from then as an ordinary
    identity, with whatever the replacement had written for it (its
    card, the share-again list and the contacts where written, the
    trusted peers copied so far): its page shows its share-again list
    where it was written (identity-key §5.4), and none of the states of
    an unfinished replacement (identity-key §5.3). An identity whose
    rows the rule deletes leaves Your
    identities, the switcher and the switch, as one that Remove ended as
    done leaves them (cards §5.2), with no snackbar of its own: after a
    Remove, the person already chose to remove it, and
    `IdentityRemoveUnfinishedRows` did not say it was staying. An
    identity whose endpoint was removed by other means, with no Remove
    chosen, also leaves with no snackbar, like any endpoint that is
    taken out of the configuration, whether its key file was removed
    too (its rows deleted) or not (its rows kept, above). In one case
    there is a snackbar: when that identity was in front, the default comes in
    front, and the snackbar is `ConfirmIdentityRemovedSwitched` when two
    or more identities are left, or `ConfirmIdentityRemoved` when one is
    left, as after a Remove done (cards §5.2). Neither says anything
    of the identity's conversations, so each stays true of an identity
    whose rows are kept and can come back. The exception is a
    replacement's switch waiting at that moment, behind a Share or across
    a stop of the network service (across a stop, only where the start
    after the stop meets the condition in cards §5.3's sub-bullet on
    the identity in front leaving; a start that does not meet it shows
    what that sub-bullet says, and neither this snackbar rule, the
    landing below, nor F22 applies to that start), with
    its new identity still held: that new identity comes in front instead,
    with `KeyReplaced`, and the snackbar, landing and focus are as cards
    §5.3 says (the sub-bullet on the identity in front leaving while the
    switch waits; STATE.md, A 2026-12-20). While two or more identities
    are left, the identity in use never changes without the person being
    told which one it now is; with one left, the identity in use is
    shown only where the person asks for it (cards §5.2).
    Where its page or one of its screens was shown, the app lands as
    after a Remove done (cards §5.2, "Where it lands"); focus is F22's
    (§11).
    **While the list lacks both ids** (ADR-0061 decision 7, A 2026-12-02
    (ii)), the record still has to be settled, and it is the one thing that
    names the new identity's key, so the rule takes neither the old
    identity's rows nor the record. The record is settled first, as
    identity-key §5.3 says, by the same add sent again, and the old
    identity's rows and the record stay. If the settle keeps the
    record, they wait for a later list. If it registers the new
    identity, the rule takes them at the next list that answers, as
    above. If it discards the record, no record names the old identity
    any more, and the next list that answers without the old identity's
    id treats the old identity as it treats any identity: where the old
    identity's key path holds no key file, that list takes its rows,
    and where its key file is kept and it is an added identity, that
    list un-holds it (below, "Once no record names it"; the first
    identity is always held).
    While its rows wait, the old identity is shown from its rows as it
    was shown before the list lacked its id: it stays in Your
    identities and the switcher, and its page shows what identity-key
    §5.3 shows for what the settle has left (`KeyReplacing` while the
    settle runs, `KeyReplaceUnknown` under Replace while the record is
    kept, `KeyReplaceUnfinished` with Finish replacing after an add
    that registered the new identity, `KeyReplaceFailed` after a
    discard), with `KeyMissing` where its key is gone. The device
    holds no endpoint for it, so it takes no lease, and its row, its
    switcher row and its composer line read `IdentityUnavailable`, as
    no lease reads (§5.2), with no words of its own. This design adds
    no state for the wait: the wait ends without any act of the person,
    at the next list after a settle, and Replace, the one act that
    settles sooner, is already on the page; when it ends, the old
    identity leaves as above (Nielsen's heuristics 1, visibility of
    system status, met by the states already shown, and 8, aesthetic
    and minimalist design). Hypothesis: a person who meets the old
    identity in this wait takes no action on it or chooses Replace;
    falsified if,
    in a test, a person reports it as stuck or as a fault.
    **Once no record names it** (ADR-0061 decision 7, A 2026-12-24;
    architect-cto's REPLY 01a2a6df-82b3): a replaces record is
    discarded (identity-key §5.3, the `refused` answer), or it is
    deleted in the new identity's Remove (Remove chosen in identity-key
    §5.3's case "The new identity's key is missing", or chosen on the
    new identity while the replacement is unfinished). This case is the
    old identity's when, after the record ends in either of those ways,
    all three of these hold: it is an added identity, the device lists
    no endpoint for it, and its key file is kept. (The first identity
    is always held, so this case is never the first identity's.) The
    next list that answers without the old identity's id un-holds it,
    as "Kept rows are not a held identity" says above: it leaves Your
    identities, the switcher and the switch, and its rows are kept.
    There is a snackbar only if the old identity was in front, and the
    landing and focus are as given above for an identity that leaves,
    by F22's row (§11). This design adds no state, no list moment and
    no words for this case. The next list that answers without the old
    identity's id can come at any moment after the record ends: at a
    reconnection, when the app opens, or at any other read of the
    list. Until that list comes, the old identity's page shows what
    identity-key §5.3 shows: after a discard, `KeyReplaceFailed` with
    Replace; after the new identity's Remove, the state of the old
    identity's key, with Replace. If the person confirms Replace
    before that list comes, the Replace writes a record that names the
    old identity again, and the old identity then stays held as above.
    After the new identity's Remove, the app lands as cards §5.2 says.
    If the old identity was in front and then leaves while that
    Remove's snackbar shows, the old identity's snackbar takes the
    place of the Remove's snackbar, since one snackbar shows at a time
    (cards §6.2). After that list, the advice in `KeyReplaceFailed`,
    `KeyReplaceNewKeyMissing` and `KeyReplaceNewRemove` to replace the
    old identity again cannot be followed, since the old identity is
    no longer listed. The old identity's conversations come back if its
    endpoint is configured again. Only a change made outside the app
    leads to this case: the client never takes an identity's endpoint
    out while its key file is there (Remove and identity-key §5.3 step
    5 empty the key path first). Each identity whose endpoint such a
    change takes out leaves this way, with no words. **Evidence**:
    consistency with every other identity that is not listed
    (Nielsen's heuristic 4, consistency and standards).
    **Not chosen**: a variant of those three texts (`KeyReplaceFailed`,
    `KeyReplaceNewKeyMissing` and `KeyReplaceNewRemove`) for an old
    identity that the list lacks, saying that removing the new
    identity, or the next list after a discard, takes the old identity
    off the list. It would be a further wording of one block, for a
    state that only a change to the configuration outside the app
    reaches. That change makes every other identity leave with no
    words, so the variant would make this one leave differently. Also
    not chosen: a line on the old identity's page saying that it will
    leave. The line would announce a moment that the person cannot
    know in advance, and the only way to keep the identity is Replace,
    which the page already offers. **Hypothesis**: a person who meets
    this case does not report the old identity's conversations as
    lost; falsified if, in a test, a person who sees the old identity
    leave reports its conversations as lost.

**Turn off this identity** (the first identity) stands as cards §5.2
says. One addition: its trust stays. Turned off, it admits nothing
(its endpoint is disabled), and turned on again it trusts the same
peers.

## 8. Advertise off

Every identity's endpoint is unlisted, from its creation, and the first
one's from the client's first start of this release (ADR-0061 d. 5):
the endpoint directory lists none of them to a trusted peer. **There is
no control for it**, on any screen, and none is offered as disabled: a
switch the person cannot move is a question the system already
answered. What the person sees:

- on Your identities, under the shared-device statement,
  `IdentitiesUnlisted`: "Other devices cannot get a list of your
  identities from this device. A peer that already knows one of your
  identities can still send messages to that identity if that identity
  trusts the peer.";
- the Starting and Could not start states (§5.2), which are the only
  moments the setting is visible as work.

## 9. Notifications under several identities

**What the build has** (`NetworkService.kt` on `main`): one notification
of new messages, a count and no content, on a private channel; the
service's ongoing notification ("Stay reachable is on"), and a notice
posted when Stay reachable restarts without the app's network access
("Network access is off for this app"). Neither names an identity, and
both stay as they are. This note keeps the count form and adds the
identity.

**After the unlock**, with two or more identities held:

- one notification per identity that has new messages, its title the
  count as today, its sub-text (shown in the header) the identity's
  name; all of them in one notification group. The group's summary is
  the lock screen's entry below and names no identity: each identity's
  name and count are on that identity's own notification, and no line
  of the summary names an identity;
- opening an identity's notification switches to it visibly first
  (cards §5.7.5's transition, "Switching to {identity}"), then shows its
  Chats; opening the notification of the identity in front shows its
  Chats with no transition;
- opening the summary, when every new message belongs to one identity,
  does what opening that identity's notification does; when they belong
  to two or more, it opens Chats of the identity in front with the
  switcher open over it, switching nothing, and the person picks, since
  no one identity is the notification's (`human-client-ui.md` §13: a
  switch is one explicit act). Ruled (§16 Q7 a): this is ADR-0061 d. 9
  as amended 2026-11-04, for every notification with no one identity
  (the lock screen's entry, a group's summary, the desktop's redacted
  form); the switcher names the identities with news.

**When an identity's notification is cleared** (asked by
rust-ui-dev-01, 2026-12-04): the app clears an identity's notification
when that identity is in front of a focused window, or when the
identity leaves the list (below), and at no other time. Clearing
changes only the notification: it makes no message read.

- When the window gains focus, the app clears the notification of the
  identity in front, and no other identity's. A switch while the window
  is focused clears the notification of the identity that is now in
  front. Every other identity's notification stays until that identity
  is in front of a focused window or leaves the list, or until the
  person dismisses the notification.
- News for the identity in front while the window is focused raises no
  notification. News for any other identity raises or updates that
  identity's notification, whichever identity is in front.
- An identity that leaves the list takes its notification with it,
  whichever way it leaves:
  - Remove (§7);
  - §7's last item (after an unfinished Remove, outside the app, a
    replacement's old identity, an id that a pending add left);
  - the settle of a replaces record that discards the new identity;
  - Replace's step 5, which removes the added identity that was
    replaced (identity-key §5.3).
- When the last notification of the group is gone, whether the app
  cleared it or the person dismissed it, the summary is gone too, and
  with it the lock screen's entry.
- With one identity held, this is `main`'s rule: when the window gains
  focus, the app clears the one notification.

Rejected: the window gaining focus clears every identity's
notification. The person has seen the conversations of one identity
only. Another identity's news would leave the notification shade
before the person had read it or seen it. The badge on the identity
switch (`IdentityOthersUnread`) would still count that identity's
unread messages. But the badge is shown only inside the app, and when the
person has two or more other identities, the badge does not say which
of them has the messages.

**On the lock screen**, what follows holds whatever the person's
preview settings are: the app's own (`human-client-ui.md` §10), and
Android's setting that shows sensitive content on the lock screen or
hides it, whatever an Android version calls that setting. §10 has the
lock screen show only the redacted form on every client. When Android
is set to show no notifications on the lock screen, the lock screen
shows nothing, and that breaks none of the rules below. On the lock
screen:

- **one entry only**, the same whatever the number of identities, the
  identities that have news and their counts: the app's name and
  `MessagesWaitingLocked` ("New messages"), no count, no name;
- opening it asks for the unlock, then does what opening the summary
  after the unlock does (above). Only after the unlock is any identity
  shown;
- no identity's own notification is ever shown on the lock screen,
  whether one identity is held or two or more. The reason: when
  sensitive content is shown on the lock screen, Android shows in full
  every notification that permits its private form, including the
  count and the sub-text.

Ruled on rust-ui-dev-01's question of 2026-12-04, with their option
(b): every identity's notification is hidden on the lock screen. The
one entry is a separate notification that is always public: the
group's summary, which is there also when one identity is held.
Rejected: option (a), which read "preview setting" as the app's own
setting only. A person who chose to show sensitive content on the lock
screen for every app did not choose to tell a viewer of the locked
phone that a second identity exists, or what it is called. And §10
makes no exception for Android's setting.

**Alternative named:** one group per identity (cards §5.7.5 said so).
Rejected: on the lock screen each group shows as its own redacted entry,
so the number of entries tells someone holding the locked phone how many
identities have news and which messages belong together. The identity's
name is not the only thing a person may be hiding; that they have a
second one can be. The mechanism is rust-ui-dev's: a group whose
identity notifications are hidden on the lock screen, and whose summary
carries a public form that Android shows as one entry. What is checked
is what the lock screen shows under each of Android's lock-screen
settings (§14).

**With one identity held**: after the unlock, one notification as
today, naming no identity. That notification is hidden on the lock
screen, and the lock screen shows **the same entry as with two or
more**: the group's summary, the app's own public form with
`MessagesWaitingLocked`. It takes the place of the system's redaction,
which `main` gets today because it gives no public form. With
the system's redaction for one identity and the app's form for two,
the entry itself would tell a viewer of the locked phone that a second
identity exists.

**The desktop** has no system notification today (`human-client-ui.md`
§10 makes one optional). This note specifies none. Ruled (§16 Q6): a
desktop notification has one form and cannot tell a locked screen from
an unlocked one, so a later one is always the redacted form — the
count, no name, no content — and the identity is shown after the open,
by the summary's rule above. This replaces contact-cards §5.7.5's
desktop title that led with the identity's name, and its rule that
notifications of different identities are never folded into one
summary.

## 10. The contact page: a route's actions

Plan §30 step 2: Move puts a second route under a contact, and lands
with a control that deletes a route from a contact, beside it. The
command line already has the action (`contacts route delete`): it
removes one route of a contact and the key recorded for it, refuses a
contact's only route, and leaves the contact with its other routes
(`apps/human-cli/README.md`).

**Placement.** Each route row (cards §6.3) keeps **Open conversation**
as its one visible button, and gains a route menu button at its end
(⋮, 48 dp, accessible name `RouteMenu`: "Options for {routetitle}",
`{routetitle}` being the route row's own text: the short PeerId and
the route label, as `DirectTitle` builds it, cards §6.3), which holds, in
order:

1. **Move to another contact** (`MoveRoute`), offered as cards §6.3
   says;
2. **Remove from this contact** (`RemoveRoute`), offered only while the
   contact holds two or more routes.

On a contact with one route the menu holds Move alone (when offered),
and the menu button is absent when it would hold nothing. The contact's
**Delete contact** stays in the app bar's overflow.

The menu button is named by the row's text and never by the
conversation's title, because the button sits on one route's row and
acts on that route. The row's text names the route by its short PeerId
and its label. The conversation's title names the contact, and names
the route only as far as cards §6.1 needs to tell conversations apart:
on a contact with one route it can be the name alone. A name that
reads as its row does ties the button to the row it sits on (WCAG
2.4.6, labels that describe their purpose).

**Move's picker and confirmation** (cards §6.3 says when Move is
offered and what it does):

- **The picker's rows** are the eligible contacts, each drawn as
  cards §6.2 gives the Contacts list's row: the avatar, the title, in
  `ContactTitleTwin`'s form when another contact of the identity in
  front shares the name (cards §6.1, its rule for a contact with two or
  more routes included, so two contacts of one name are told apart
  here as they are there), and `ContactRoutes` when the contact holds
  two or more routes; in the list's order (cards §6.2). The rows follow
  those sections and not a build's list where the two differ: a list
  drawn without the twin title or `ContactRoutes` is that build's gap,
  and the picker does not copy it. A row's accessible name is its
  title, then `ContactRoutes` when shown.
- **Choosing a row** (tap, click, Enter or Space) replaces the picker
  with the confirmation, `MoveRouteConfirm`; nothing has moved yet.
  The rows carry no radio mark, since no second press follows them in
  the picker. **Alternative named:** radio rows with an OK button.
  Rejected: OK would be one more press that asks nothing, before the
  confirmation that asks; a list whose choice is made by the selection
  itself is the platform's simple dialog (Material).
- **`MoveRouteNoneSameDevice`**, when cards §6.3's rule (one route per
  PeerId) left at least one contact out, stands under the picker's
  title and above the rows, as
  the dialog's supporting text, and is the dialog's accessible
  description, read with its title when the picker opens: focus goes
  to the first row (cards §9 item 1), so a screen-reader user would
  otherwise reach the note only by going back past the rows.
  **Alternative named:** under the rows.
  Rejected: in a list long enough to scroll, the note falls below the
  visible part, and a person who looks for the missing contact reads
  the rows
  first and does not find why it is missing.
- **Cancel, Escape and Back end the Move** with nothing changed, in the
  picker and in the confirmation alike: the confirmation's Cancel does
  not return to the picker. To choose another contact, the person
  chooses Move again from the menu. **Alternative named:** Cancel in
  the confirmation goes back to the picker. Rejected: Cancel would
  mean two things in two dialogs of one flow, and Escape and Back
  in the confirmation would need a rule other than §11's "close with
  nothing changed". Focus: §11, F33.
- **The picker and the confirmation do not change while they show**:
  a contact that is deleted, or that is given a route of this PeerId,
  while they show does not leave the picker's rows, and the
  confirmation keeps its sentence. When Move is pressed and what the
  confirmation said no longer holds, nothing moves. What the
  confirmation said no longer holds in three cases: the chosen contact
  is no longer eligible; the route is no longer under the contact it was
  under when the picker opened; or the route has become, or stopped
  being, that contact's last route (`MoveRouteLast` shown or not), and
  the move would then delete a contact that the sentence did not name,
  or not delete the one it named. The confirmation closes and
  `MoveRouteNotMoved` shows as a snackbar with no Undo, since nothing
  moved; its lifetime is cards §6.2's. Focus: §11, F33. **Alternative
  named:** rows leave the picker as soon as their contact does.
  Rejected: a row that leaves under the pointer or the finger moves the
  next one into its place, and the tap meant for it chooses a contact
  the person did not mean; the case is rare, and refusing at Move is the
  safe way to handle it.

**Alternatives named.** (a) Two inline buttons, Move and Remove, beside
Open conversation. Rejected: at 200 % text on a 360 dp phone three
buttons do not fit on a row and wrap into an order that no longer reads
as one row's; and a destructive control next to the row's main one is
one slip away. (b) Remove shown on a contact's only route, doing Delete
contact. Rejected: one control whose result depends on a count the
person may not have noticed; and it hides the stronger act behind the
weaker word.

**Remove from this contact** runs at once, with no dialog, since it
deletes nothing the person cannot have back:

- the route leaves the contact, with its recorded key; the contact keeps
  its name, photo and other routes;
- the route's conversation stays; its title is the short PeerId again
  (with the route, the short EndpointId, beside it when
  `human-client-ui.md` §4 needs it: while a second conversation with
  that peer on another route exists), since it is under
  no contact of this identity; a later card on it is a new proposal;
- trust is not touched. The snackbar says so only when, as Remove
  runs, the identity's trust list was read, it holds {peer}, and no
  trust change of {peer} is unfinished: `ConfirmRouteRemovedTrustedAs`,
  "… {identity} still trusts {peer}."; with one identity
  `ConfirmRouteRemovedTrusted`, "… You still trust {peer}.". In every
  other case (the list does not hold {peer}, the list is not read yet,
  its read failed, or a trust change of {peer} is not finished), the
  snackbar is the plain `ConfirmRouteRemoved`, which says nothing about
  trust and so stays true;
- `ConfirmRouteRemoved` ("Conversation removed from {contact}") with
  **Undo**, which puts the route back under the contact with its key.
  The Undo is withdrawn, its snackbar closed, as soon as the route comes
  under another contact (an Accept, Details' Add as a contact, a Move
  into another contact), as soon as the contact is deleted, or as soon
  as a route of the same PeerId comes under the contact (a Move), since
  the reverse would break "one route per PeerId". A kill inside the
  window leaves the route removed, as the snackbar said
  (`design/2026-10-16-message-swipe.md`'s rule). An Undo of Remove or
  of Move (cards §6.3) that the store refuses changes nothing; its
  snackbar closes, and the app's existing storage notice and refusal
  announcement apply, as after a refused Undo in a conversation
  (message-swipe §8). Focus: §11, F16, not message-swipe §7's focus
  rule. Snackbar lifetime is
  cards §6.2's. The proposals in the session are recomputed
  (cards §5.4.5).
- Focus: on the next route row's Open conversation, else the previous
  one's; the contact always has one left.

**A Move or a Remove from this contact that the store refuses** (the
store degraded or full) changes nothing: the route stays where it was,
with its key. Move's confirmation closes; no snackbar shows, neither
`ConfirmRouteMoved` nor `ConfirmRouteRemoved`, and not
`MoveRouteNotMoved`, whose text says the contacts changed, which they
did not. The app's existing storage notice and refusal announcement
apply, as after a refused Undo (message-swipe §8). Focus: §11, F33.
**Alternative named:** keep the confirmation open, as cards §5.4.2
keeps a proposal after a refused Accept. Rejected: while the store
stays degraded, Move pressed again is refused again, and a dialog left
open reads as a Move still to come; cards §5.2's "When the device
refuses" closes the dialog of a refused identity Remove first for the
same reason.
(rust-ui-dev-02's QUESTION 01a25464, U2.)

## 11. Keyboard and focus

Every new control is reached by Tab on the desktop and by a hardware
keyboard or switch access on Android, in the reading order the screen
shows, and has a non-gesture form (none of these screens has a
gesture). TalkBack does not reach the app yet (plan §21's carried
accessibility reach): every control here is a labelled one so that it
can, and the TalkBack rows of §14 are blocked until it does.

**Keys, on every screen of this note:**

- Tab and Shift+Tab follow the reading order below; arrows move within
  a menu, a sheet's choice rows and a dialog's buttons, as the toolkit's
  menus already do, and do not leave them. The reading order is the
  logical one: a right-to-left window mirrors where the controls stand,
  but their Tab order is not mirrored (look spec §7's RTL item, which
  holds it for every screen of the app).
- Enter and Space press the focused control. In a text field, Enter
  presses the form's primary (Create on the add form, Save on a card)
  and Space types a space.
- Escape (desktop) and Back (Android) close the open menu, sheet or
  dialog with nothing changed, and focus returns to its opener; with
  none open, they leave the page as its back arrow does, through the
  unsaved-changes dialog when cards §5.2 asks for it.
  Two exceptions: while Remove runs in the identity Remove dialog,
  Escape and Back do nothing and the dialog stays (§7, "While Remove
  runs"; F29); and Escape and Back still close Move's picker and its
  confirmation with nothing changed, but focus goes where F33 says,
  since their opener (the route menu's item) is gone once they show
  (§10, "Move's picker and confirmation").
- **No shortcut switches identity.** Switching is reached by Tab to the
  switch and Enter. **Alternative named:** Ctrl+1…9 to switch. Rejected:
  a switch made without the switcher in view is the act the owner's rule
  forbids by name, since the person may not see which identity a
  number is.

**Reading order of each new or changed screen:**

| screen | Tab order |
|---|---|
| Chats (two or more identities) | back or app title, the switch, the app options ⋮, then the list as today |
| switcher (sheet or dialog) | its title (a focus stop, so the reading starts there), the identity rows, Your identities |
| Your identities | back arrow, title, the shared-device statement, `IdentitiesUnlisted`, the rows in order (a row is one stop; its Try again, when shown, the next), Add an identity or `IdentityLimit` |
| add form | back arrow, title, photo buttons, Name, Family name, `IdentityNewNote`, the line above Create when one shows, then Create or, in its place, `IdentityLimit`, `IdentityAddKeyGone`, or `IdentityAddWaitsSeed` and its Try again |
| an identity's page | as cards §5.2, then `IdentityAlias` and its Copy, then a snackbar's action when one shows, then the overflow button when it is drawn (it is drawn only while the overflow holds an item, §6.2's settle) |
| Trust | back arrow, title and subtitle, `TrustScope`, then as today |
| Peers | back arrow, title and subtitle, Show my address, Add an address, `PeersShared`, `PeersNoTrust`, the rows as today |
| a contact | as cards §6.3; on each route row, Open conversation, then the route menu button |
| route menu | Move, Remove |
| Move's picker | its title, `MoveRouteNoneSameDevice` when shown, the contact rows, Cancel |
| Remove dialog (identity) | title, the list of what goes, Cancel, Remove; while Remove runs, Cancel is not in the order (F29) |

**Focus table.** One row per case; prose elsewhere points here.

| # | case | focus goes to | check |
|---|---|---|---|
| F1 | the switcher opens | its title | keyboard |
| F2 | the switcher closes with nothing changed | the switch | keyboard |
| F3 | a switch by the switcher or Switch back | the switch, naming the new identity (cards §5.7.3) | keyboard |
| F4 | Your identities opens | the title | keyboard |
| F5 | the add form opens | the Name field | keyboard |
| F6 | Create ends Done | the new identity's row | keyboard |
| F7 | Create refused, failed, unknown or not finished | the line above Create (`IdentityAddFailed`, `IdentityAddUnknown`, `IdentityAddNotFinished`) | keyboard, with acceptance 11a (a), (c) and (f) for `IdentityAddNotFinished` |
| F8 | Create at the bound | `IdentityLimit` | keyboard |
| F9 | Create done, card not saved | the new row; `IdentityCardNotSaved` is read with it | keyboard |
| F10 | the identity Remove dialog opens | Cancel | keyboard |
| F11 | Remove done | as cards §5.2 ("Where it lands") | keyboard |
| F12 | the route menu opens | its first item | keyboard |
| F13 | the route menu closes with nothing chosen | the route menu button | keyboard |
| F14 | Remove from this contact | the next route row's Open conversation, else the previous | keyboard |
| F15 | its Undo | the restored row's Open conversation | keyboard |
| F16 | Remove's Undo (F15) or Move's Undo (cards §6.3), when it is withdrawn while focused or refused when pressed (the store refuses the write: nothing changes, the snackbar closes) | the snackbar's place is taken by the page: focus to the title of the page shown (the contact page or the Contacts list) | keyboard: for each of Remove and Move, Undo withdrawn by one of its events while focused, and Undo pressed with the store degraded |
| F17 | Try again on Could not start | stays on Try again, disabled, while Starting (§5.2); on success, the row (or the composer's field in a conversation); on a second failure, stays on Try again, enabled again | keyboard |
| F18 | a notification of another identity opens the app | after the transition, the conversation list's title of that identity | device |
| F19 | the lock-screen entry or the summary opened with news in two or more identities, switcher shown | the switcher's title | device |
| F20 | Move done (cards §6.3) | the moved-to contact page's title | keyboard |
| F21 | the identity in front becomes Starting, Could not start, No room at the daemon, unable to send because the device cannot store new messages, Off by the configuration, or with no lease, while its send control has focus (§5.2) | the composer's field | keyboard, with the daemon restarted, again with acceptance 30's two runs, and again with the identity's endpoint turned off in the configuration while the client runs |
| F22 | an identity leaves the list by §7's last item | the first of these cases that applies: when that identity was in front and a replacement's switch waits, behind a Share or across a stop of the network service (across a stop, only where the start after the stop meets the condition in cards §5.3's sub-bullet on the identity in front leaving; a start that does not meet it shows what that sub-bullet says, and none of this row's cases applies to that start), with its new identity still held, `KeyReplaced` on the new identity's card page (cards §5.3, the sub-bullet on that event; checked there, item 31 (m)); when that identity's page or one of its screens was shown, the screen and focus that F11 gives after Remove done (cards §5.2, "Where it lands"); when one identity is left, Chats replaces Your identities and the switcher, if either was shown, as after a Remove done with one left, focus on Chats' title (cards §5.2); when focus was on that identity's row in Your identities or the switcher, the next row, else the previous (cards §5.2's list rule); otherwise focus stays where it was | keyboard, with acceptance 13's late-remove run, in four runs: one from that identity's page; one with focus on its row in the switcher, with a row after it; one with focus on its row when it is the switcher's last row; one with two identities held, so that one is left, and the switcher open. In each of the four runs, a reconnection to the device makes `admin.endpoints.list` answer |
| F23 | Try again on Chats' failure row after a switch (§5.4) | the switch | keyboard, with acceptance 27's failing read |
| F24 | Create finds the form's key gone (§6.2) | `IdentityAddKeyGone`, in Create's place | keyboard, with acceptance 10's runs (j), (p) and (q), the variant of (n), and 11a (d) |
| F25 | the form's seed is not answered while focus is on Create, inert or offered (on Android, the network service stopping under the form, §6.2); or a seed is answered while `IdentityAddWaitsSeed` shows (§6.2) | in the first case, `IdentityAddWaitsSeed`; in the second, if focus was on the line or its Try again, Create, which takes their place; with focus elsewhere, focus stays where it was | keyboard, with acceptance 10 (u) and, on Android, 11f |
| F26 | `CardDiscardChanges` opens on the add form, and closes (§6.2, "Leaving asks first") | as cards §5.2 gives it: Continue editing on opening; on Continue editing, the control that had focus when the dialog opened, or, if that control no longer exists, the control that cards §5.2's rule gives for that case; on Close without saving, where the leaving puts it | keyboard, with acceptance 10 (w) |
| F27 | Try again under `IdentityAddWaitsSeed` (§6.2) | stays on Try again, inert, while the seed is asked; on a seed not answered, stays on Try again, enabled again; on a seed answered, as F25 | keyboard, with acceptance 10 (u) and, on Android, 11f |
| F28 | a settle finds a second identity while the card editor shows (§6.2, the settle) | if focus was on an item of the editor's overflow menu, the menu closes, and focus goes to the overflow button; when the overflow then holds no item (Make default and Turn off not offered there, cards §5.2), no overflow button is drawn, and focus goes to the page's title (rust-ui-dev-02's QUESTION 01a21fa9, U2); otherwise focus stays where it was | keyboard, with acceptance 10 (t)'s second variant, once with the first identity not the default (the overflow keeps an item, its Make default) and once with it the default (it keeps none) |
| F29 | Remove chosen in the identity Remove dialog (§7, "While Remove runs") | stays on Remove, its accessible name `IdentityRemoving`, while it runs; Tab and Shift+Tab do not reach the disabled Cancel; when it ends done, F11; when it ends with `IdentityChangeFailed`, `IdentityRemoveUnfinished` or `IdentityRemoveUnfinishedRows`, the overflow button of the identity's page | keyboard, with acceptance 13's refusal run, its run with the unlink made to fail, its runs with `endpoint-keys/` at mode 0300, a run whose remove answer is held past the add's wait, and 13a's run with a command held ahead of Remove's local steps; desktop screen reader: Remove read as "Removing {identity}" while it runs |
| F30 | Create ends Done with the identity made and not held yet (§6.2) | the title of the screen Done lands on: Your identities with two or more held before, the card editor with one; when the identity is held later, F28 in the card editor, and otherwise focus stays where it was | keyboard, with acceptance 11b's runs |
| F31 | Make default leaves the identity page's overflow with no item (§6.2's settle, the overflow button's rule) | the page's title; on its Undo, as cards §9 item 1's focus table gives it (the overflow button, back with Make default); on an Undo the device refuses, the page's title, with no button drawn | keyboard, with acceptance 14a; its refused-Undo run blocked, not passed, as cards acceptance 25's refused call is |
| F32 | Create is inert while the form's photo is being prepared, and the preparation ends (§6.2, "A photo still being prepared") | stays where it was throughout: on Create, Create stays focused while inert and after it takes input again; on a photo button, as cards §5.2's photo step gives it | keyboard, with acceptance 11e: focus on Create while the picture is prepared, once to each of its three ends; desktop screen reader: Create read as `IdentityAddPhotoPreparing` while inert |
| F33 | Move ends with nothing changed: Cancel, Escape or Back in its picker or its confirmation, or Move pressed when what the confirmation said no longer holds (`MoveRouteNotMoved`) (§10, "Move's picker and confirmation"); or a Move or a Remove from this contact that the store refuses (§10, "A Move or a Remove from this contact that the store refuses") | the route's menu button; when that button is no longer drawn (its menu would hold nothing now), the route row's Open conversation; when the route's row is no longer on the page, the page's title | keyboard: Cancel, Escape and, on the Pixel, Back, from the picker and from the confirmation; Move pressed in the confirmation, and Remove from this contact chosen in the route's menu, each with the store degraded before it is pressed or chosen: focus on the route's menu button; and three runs in which a contact or a route changes while a dialog shows: one run on a contact with one route whose only eligible target is deleted while the picker is open, then Cancel: focus on the row's Open conversation; one run, on a contact with two routes (so the menu keeps Remove), with the chosen contact deleted while the confirmation shows, then Move: `MoveRouteNotMoved`, focus on the route's menu button, and a desktop screen reader announces `MoveRouteNotMoved`; and one run with the route itself removed from its contact while the confirmation shows, then Move: `MoveRouteNotMoved`, focus on the page's title. **How the change is made while a dialog shows:** the command-line client cannot make it, since it is refused while the graphical client holds the profile's message store (exit 4, `lock` in `apps/human-cli/src/startup.rs`), and Android has no command line. The three runs need a test build's hook that makes the change when the dialog opens: `INTERWEAVE_TEST_MOVE_RACE`, read by the desktop built with `--features test-hooks`, once per process, so each run starts a new client process with one value. rust-ui-dev-02 built the hook with Move's picker and confirmation (`apps/human-desktop/src/move_race.rs`, the values in app-core's `test_hooks.rs`), with the name and the six values given as final (QUESTION 01a25464-c649, 2026-12-08). The three values F33's runs use: `delete-only-target` deletes the one eligible target when the picker opens, after the picker's list is read (the first run); `delete-chosen` deletes the chosen contact when the confirmation shows (the second run); `remove-route` removes the route from its contact when the confirmation shows (the third run). Acceptance 18 uses the hook's other three values. Each value acts through the store, as the command line's `contacts` would. When the state a value needs is missing, the hook writes nothing to the store and says so on the client's standard error; that run then checks nothing, and is set up again, never counted as passed. On the desktop the three runs are run with the hooked client. On the Pixel the debug APK has the same six values as an adb broadcast, `MOVE_RACE` with `--es race` and the value (rust-ui-dev-02's; `DebugHooks.kt` in `apps/human-android/android/app/src/debug/` gives the command in full). It differs from the desktop's hook in two ways that a run must follow. It is armed for the next Move dialog, not once per process: it is fired before the picker is opened, a later arming replaces one that no dialog has taken yet, and one not taken is gone when the app's process ends. And what it did is said in the app's log (logcat, tag `interweave`), in a line that begins `race hook: `: the arming, and then what the race did, or `nothing: ` and the state it needed, in place of the desktop's standard error; a run counts only when the log says the race was armed and then that it acted. On the Pixel, on 2026-12-31, on the debug APK of `2de113446`, the three runs' states and focus passed with adb key events, since the Pixel has no hardware keyboard (`apps/human-android/device-runs/2026-12-31-pixel-9a-leave-and-move-races.md`). The keyboard check itself is still owed there: all three runs again with a person's hardware keyboard, and this row's other checks: Cancel, Escape and Back from the picker and from the confirmation, each on its own (run 1's Cancel from the picker was pressed only after its race had acted), and Move, and Remove from this contact, each with the store degraded |
| F34 | the held list's order changes while a row of Your identities or of the switcher has focus: an identity held again lands above the focused row (§7, "Kept rows are not a held identity"), or any other change moves rows (rust-ui-dev-02's OBSERVATION reply, REPLY 01a2b110) | stays on the identity whose row had it, at that row's new place; it never goes to the identity that now stands where the focused row stood. When the same change takes out the focused identity, F22 applies, not this row; when a press or another row of this table places focus at that moment, that row applies. A screen reader may read the focused row again when the toolkit reports focus on it; moving the rows never makes it read another identity's row | keyboard, with acceptance 13's held-again focus run, in two runs, one in Your identities and one in the switcher; desktop screen reader in the same two runs: the row read after the list answers, if one is read, is the focused identity's. Desktop only, as the take-out run is. `crates/human/ui-slint` `a_row_held_again_above_the_focused_one_keeps_focus_on_its_identity` (on main with rust-ui-dev-02's #976) checks the view in both places |

## 12. Accessibility beyond focus

- **Names in words.** Every "as" line, subtitle and scope line is text
  in the accessibility tree, read with its control: the send control's
  name is `SendAs`, and with two or more identities held each Trust
  control's `TrustAs` ("Trust as {identity}: {peer}"): on the Trust
  page and in its confirmation, whose visible label is then
  `TrustPeerAs` ("Trust as {identity}") in place of `TrustPeer`; and a
  Peers row's Trust (N8), whose visible label `TrustThisPeer` ("Trust")
  it already begins with.
- **Announcements**: `ConfirmIdentityAdded`, the route-removed snackbar
  in each of its forms (`ConfirmRouteRemoved`,
  `ConfirmRouteRemovedTrusted`, `ConfirmRouteRemovedTrustedAs`),
  `MoveRouteNotMoved` and the switch's snackbar are announced once
  through the live region (WCAG 4.1.3); so are the transition's `SwitchingTo` and, when it
  appears while Chats is shown, Chats' failure row `ChatsLoadFailed`
  (§5.4).
- **Targets**: the switch, each switcher row, the route menu button and
  Try again are at least 48 dp high on Android, 24 px on the desktop
  (WCAG 2.5.8).
- **Contrast**: the check mark of the identity in front, the avatar ring
  on the switch and the `error` fill of Remove hold 3:1 against every
  surface they sit on (`surface`, `surface-container`, the sheet's
  `surface-container-low`), and text 4.5:1 (WCAG 1.4.3, 1.4.11). Each
  is one row of §14's contrast case.
- **Reduced motion**: the transition keeps its duration and loses its
  movement (cards §5.7.5); after a switch, the new rows appear at once,
  with no fade (§5.4).
- **Long names and other scripts**: a name is isolated plain text
  (cards §3); the switch ellipsises at the end, never to less than the
  avatar and three graphemes; every "as" line wraps rather than truncates, so
  the whole name is always read; at 200 % text each line still fits
  the 360 dp width by wrapping.
- **The Chats bar when the switch does not fit beside the title**
  (rust-ui-dev-02's question, 2026-11-21: the desktop's 280 px list
  pane cut "Conversations" to "Conversa…" beside the switch). The bar
  has one row when the whole title, the switch at its minimum and the ⋮
  fit side by side at the current text size. The switch's minimum here
  is the avatar, three graphemes and the ▾. This minimum is measured for
  each identity held, and the widest of those minimums counts, whichever
  identity is in front. So adding or removing an identity can change the
  number of rows in the bar, and changing the identity in front cannot.
  When the title, the switch at its minimum and the ⋮ do not all fit on
  one row, the bar has two rows. The first row holds the title, with the
  network-state line under the title, both across the whole width. The
  second row holds the switch at its start and the ⋮ at its end, the
  switch's name taking the width between them and ellipsising as above.
  Whether the bar has one row or two depends on the bar's width, the
  text size, the title and the widest minimum among the identities held,
  never on which identity is in front, so changing the identity in front
  never changes the bar's number of rows. The order stays §11's for
  Chats: the title, the switch, the ⋮, in reading order and in Tab
  order, in the one-row and in the two-row bar. Neither the title nor
  the switch ellipsises to make room for the other. In the two-row bar
  the title wraps at word boundaries, and a single word wider than its
  row breaks inside the word: no part of the title is ever ellipsised or
  hidden, and the title's accessible name is always whole. (This rule
  was first written as "a single word wider than its row ellipsises". It
  was changed on 2026-11-23, for two reasons. rust-ui-dev-02 found that
  the toolkit cannot ellipsise one word of a wrapped text. And an
  ellipsis hides part of the title from a person who enlarged the text
  to read it (WCAG 1.4.4), while a break inside the word keeps all of it
  and is allowed by reflow (WCAG 1.4.10). The cost: at 200 % text on the
  280 px pane, "Conversations" may show split between two letters, with
  no hyphen.) The build sets
  each row's height: at least the height that the Targets item above
  gives, and more when the row's content needs it. With one identity
  held there is no switch, and the bar has one row.
  **Alternatives named:**
  - (a) Wrap the title beside the switch. Rejected: "Conversations" is
    one word, so at the default text size every desktop with two or
    more identities would show the title broken inside the word, on
    two lines in a third of the bar's width. The two-row bar breaks a word
    only when the word is wider than the whole row, which can happen,
    for example, at 200 % text on the 280 px pane.
  - (b) Shrink the switch to the avatar alone. Rejected: §5 names the
    identity in front in words. Two identities without photos show the
    same placeholder, so the bar would no longer say who acts.
  - (c) Let the title ellipsise, as first built. Rejected: the desktop's
    list pane is 280 px at every window width of the wide layout, so
    every desktop with two or more identities would show a cut title at
    the default text size.
  - (d) Material's medium top app bar (the controls on the first row,
    the title under them). Rejected: it puts the title after the switch
    and the ⋮ in reading order, and with it §11's order and every
    return of focus to the title would change.
  (Hypothesis, from the platform convention that a top app bar's title
  is read before its controls; falsified if people with the 280 px list
  pane fail to find the ⋮ on the second row more often than on the
  first.)

## 13. Strings

The text of every string this note shows, as language-culture-en wrote
it (en-US). Key names are suggestions; rust-ui-dev names them.
Placeholders are cards §10's, and also `{alias}` (an identity's alias),
`{short}` (`ShortEndpoint`'s text), `{routetitle}` (a route row's
text on a contact page: the short PeerId and the route label as
`DirectTitle` builds it), `{tail}` (the last eight
characters of an EndpointId), `{contact}` (a contact's name) and
`{count}` (a number in digits). A key ending in `As` is the form shown
with two or more identities held; the key without it is the form with
one, unchanged unless this section says so. A text shown with two or
more identities never says "you trust" or "this profile" for a trust
that is now an identity's: it names `{identity}`, the identity in
front.

**New keys.**

| key | text | where | must say |
|---|---|---|---|
| `ProposalAs` | If you accept, the card is saved in the contacts of {identity}. | Accept's context, its last sentence, in every case but S (N4) | the contact is saved to the identity in front |
| `TrustStepAs` | Trust as {identity} | add-a-peer trust step's button (N9) | "Trust as {identity}" |
| `RefusalIdentitiesUnreadable` | InterWeave could not read the file below, which holds the list of your identities and of the peers that each identity trusts. InterWeave did not start, because the list that it would show you may be incomplete. Nothing was changed. Check the file, then start InterWeave again. | desktop start-up refusal window, the overlay's path below it (§6.1, "The list cannot be read at start") | the file lists the identities and their trust; the app did not open rather than show a list that may be incomplete; nothing was changed; check the file and start again. Must not say to delete the file or to put back an older copy: an older copy would bring back peers an identity has since stopped trusting |
| `TrustScope` | The peers listed here can exchange messages with {identity}. Each of your other identities trusts its own peers. | Trust, under the title | peers trusted here write to this identity; the other identities trust their own |
| `TrustPeerAs` | Trust as {identity} | the Trust page's trust control and its confirmation's primary, in place of `TrustPeer` ("Trust this peer") | "Trust as {identity}" |
| `TrustAs` | Trust as {identity}: {peer} | the accessible name of the Trust page's trust controls (`TrustPeerAs`) and of a Peers row's Trust (`TrustThisPeer`) | trust {peer} as {identity}; begins with the button's visible label |
| `RemoveTrustAs` | Remove trust as {identity}: {peer} | each Remove trust button's accessible name, Trust | untrust {peer} as {identity}; begins with the visible label |
| `PeersShared` | These addresses are saved on this device, for all your identities. | Peers, under Add | addresses are the device's, for every identity |
| `PeerStateTrustedAs` | Trusted by {identity}: this device tries to connect to this address | a Peers row, in place of `PeerStateTrusted` | trusted by {identity}; the device dials it |
| `PeerStateNeedsTrustAs` | Not trusted by {identity} | a Peers row | not trusted by {identity}; no claim about connecting |
| `ChannelTrustNode` | A peer can post in this channel if any of your identities trusts it, or if it is in this device's own list of trusted peers. | a channel's Details | anyone any of the person's identities trusts, or the device's own list holds, can post in the channel; names no identity and no peer |
| `NoReachIdentity` | {identity} does not trust any peer yet. To exchange messages as {identity}, trust a peer. | Chats, the no-reach notice's second form | {identity} trusts no one yet; trust a peer while using it |
| `IdentityStarting` / `IdentityStartingOne` | {identity} is connecting and cannot send yet. / Connecting. You cannot send yet. | row, switcher, composer | the identity is starting and cannot send yet |
| `IdentityNotHidden` / `IdentityNotHiddenOne` | {identity} is not connected. This device could not make sure that {identity} stays unlisted. / You are not connected. This device could not make sure that you stay unlisted. | row, switcher, composer | not connected: could not make sure it stays unlisted |
| `ShortEndpoint` | …{tail} | Your identities, a row's second line; the switcher's rows; `DetailsIdentity` | the short id, built as `ShortPeer` |
| `IdentityNameTwin` | {name} ({short}) | each identity a line names where it names two of the person's identities with the same name, or is shown on the page of one and names another with the same name (§6.1, "Two of the person's identities with the same name in one line") | the name, then what tells the identity apart: its short id, as its row shows it; shaped as cards' `ContactTitleTwin`; language-culture-en's final English (2026-12-07, j544) |
| `IdentityIdLabel` | People who exchange messages with this identity see it as {short} | that line's accessible name | read as what others see, including people who write first (language-culture-en, OBSERVATION 01a211a6) |
| `IdentitiesUnlisted` | Other devices cannot get a list of your identities from this device. A peer that already knows one of your identities can still send messages to that identity if that identity trusts the peer. | Your identities | identities are not listed to other devices; someone who knows one can still write to it if it trusts them |
| `AddIdentityTitle` | New identity | the add form | a new identity |
| `IdentityNewNote` | A new identity has no contacts and trusts no peer. No one has its card until you share it. | the add form | it trusts no one and no one has its card until shared |
| `CreateIdentity` | Create | the add form's primary | create |
| `IdentityAlias` | Name to use on the command line: {alias} | an identity's page | the name used in commands, with the alias; the alias last, nothing touching it |
| `CopyAlias` | Copy | the button beside `IdentityAlias` (§6.2) | new text, proposal; copy, the line beside it saying what |
| `CopyAliasName` | Copy the name to use on the command line | that button's accessible name (§6.2); never visible text | new text, proposal; begins with `CopyAlias`'s visible text (WCAG 2.5.3) and says what is copied |
| `AliasCopied` | The name to use on the command line was copied. | snackbar after that Copy where the platform confirms nothing itself (below Android 13, and the desktop), no action | new text, proposal; the command-line name was copied, named as `IdentityAlias` names it |
| `AliasNotCopied` | Could not copy the name to use on the command line. Choose Copy to try again. | snackbar when the platform refuses that Copy (§6.2), no action | new text, proposal, after `MessageNotCopied`; the copy failed, and Copy again is the way on |
| `ConfirmIdentityAdded` | {name} was created. It does not trust any peer yet. | snackbar | {name} added; it trusts no one yet |
| `IdentityAddUnknown` | InterWeave could not check whether {name} was created. Choose Create to try again. If {name} was already created, Create does not create a second one. | the add form, above Create | could not tell whether it was created; Create tries again and cannot make it twice |
| `IdentityAddNotFinished` | {name} was created, but InterWeave could not finish setting it up. Choose Create to finish. Create does not create a second one. | the add form, above Create | it exists, but is not ready yet; Create finishes it and makes nothing new |
| `IdentityAddKeyGone` | {name} cannot be created from this form, because the key that InterWeave made for it is missing or cannot be read. Go back, then choose Add an identity to start again. | the add form, in Create's place | this form can no longer create it, since its key is missing or cannot be read; leave and start a new form |
| `IdentityCardNotSaved` | The name and photo were not saved. Open this identity to try again. | a row | name and photo not saved; open it to try again |
| `IdentityAddWaitsSeed` | InterWeave cannot create an identity yet. Choose Try again to check again. What you entered stays on this form. | the add form, in Create's place, with Try again under it (§6.2, "Create waits for the first identity's seed" and, on Android, "When the network service stops or starts under the form") | new text, proposal; creating is not possible yet; Try again checks again; what was entered stays. Must not promise a moment it cannot keep, nor name the seed or the daemon |
| `IdentityAddChecking` | Checking whether an identity can be created | Create's accessible name while the form asks the seed (§6.2); never visible text | new text, proposal; the app is checking, and Create cannot be chosen yet |
| `IdentityAddPhotoPreparing` | Create, after the photo is ready | Create's accessible name while the form's photo is being prepared and no seed is being asked (§6.2, "A photo still being prepared"); never visible text | new text, proposal; Create cannot be chosen until the photo is ready; must name both the control and why it waits |
| `IdentityCreating` | Creating {name} | Create's accessible name while it runs (§6.2 step 1); never visible text | new text, proposal; the identity is being made now, and the button is not waiting to be pressed |
| `BackToIdentities` | Back to your identities | the back arrow's accessible name on the add form opened from Your identities, and on an identity's page opened from its row (§6.2) | new text, proposal; where the arrow returns |
| `BackToCard` | Back to your card | the add form's back arrow when it was opened from the card editor's Add another identity (§6.2) | new text, proposal; where the arrow returns |
| `IdentityOptions` | Identity options | an identity's page, its overflow button's accessible name (§6.2) | new text, proposal; the options of this identity, told apart from `AppOptions` and `MoreOptions` |
| `IdentityRemoving` | Removing {identity} | Remove's accessible name in the identity Remove dialog while Remove runs (§7, "While Remove runs"); never visible text | new text, proposal; the identity is being removed now, and the button is not waiting to be pressed; as `IdentityCreating` |
| `IdentityRemoveKey` | The key of {identity}. No one can use this identity again. | Remove dialog, an item of `IdentityRemoveLoses` | its key, so it can never be used again |
| `IdentityRemoveUnfinished` | Could not finish removing {identity}. Its key was removed, but the identity is still here. Choose Remove again to finish. | snackbar after a Remove that failed after its key path was taken and before its rows were deleted, and after one that stopped at a key path, removed now or found empty, whose directory cannot be synced (§7, "Its key path", which says why one text serves both) | the key is gone, the identity is still there; Remove chosen again finishes it |
| `IdentityRemoveUnfinishedRows` | Could not finish removing {identity}. Its key, conversations, contacts and card were removed. If this identity is still listed, choose Remove again. | snackbar after a Remove that failed after its rows were deleted, or whose answer from the device was lost, and before the device was known to have removed the endpoint (§7) | the key, conversations, contacts and card are gone; the identity may still be listed, or may leave the list a moment later or at the device's next start, so the text never says it is still here or that Remove again will finish it; while it is listed, Remove again is the way on; on the page of the new identity of a replacement (identity-key §5.3), `{identity}` is `IdentityNameTwin` where the old identity's name, as read from its card just before step 5 deleted the card, and the new identity's card name are the same (§6.1, "Two of the person's identities with the same name in one line"), and the name alone where they differ; after a Remove (§7), the snackbar is shown on the page of the identity it names, so `{identity}` is the name alone |
| `IdentityPartlyRemoved` | {identity} was only partly removed. It cannot send or receive. | the identity's row in Your identities and in the switcher, and its composer line in place of `ComposerAs`, from the end of a Remove that did not finish after deleting its rows until the identity leaves or the app's process ends (§7) | new text, proposal; Remove of this identity was begun and did not end; it sends and receives nothing now; never "right now" or "try again later", since waiting does not end it; never that Remove again will finish it (`IdentityRemoveUnfinishedRows`'s reason) |
| `IdentityRemoveOthersKeep` | People who saved {identity} as a contact still have its name and photo. Their messages to it reach no one. To them, an identity that you add later is a different one. | Remove dialog | others keep its name and photo, their messages reach no one, a new identity is a different one to them |
| `MessagesWaitingLocked` | New messages | lock screen | new messages, no count, no name; the same text as `MessagesChannel`, so the key may be that one |
| `NotificationIdentityLine` | — | not shown: since 2026-12-04 the group's summary names no identity (§9, the lock screen); the keys `NotificationIdentityLine` and `NotificationIdentityLineOne` are rust-ui-dev's to retire | — |
| `MoveRouteNotMoved` | Could not move this conversation, because your contacts changed while you were choosing. | snackbar, no Undo, when Move is pressed in the confirmation and what it said no longer holds (§10): the chosen contact was deleted or was given a route of this PeerId, the route left the contact it was under, or the route became or stopped being that contact's last route; the text names neither contact, since what changed may be either one, the source contact or the chosen one | new text, proposal; nothing moved, because the conversation or a contact changed while the dialog showed (the chosen contact, or the contact the conversation is under); never a fault of the person's; announced (§12) |
| `RouteMenu` | Options for {routetitle} | a route row's menu button, its accessible name (§10) | the options of this route, named as its row shows it, never by the conversation's title, which names the contact and names the route only as far as cards §6.1 needs, so the title can be the name alone |
| `RemoveRoute` | Remove from this contact | route menu | remove from this contact |
| `ConfirmRouteRemoved` | Conversation removed from {contact} | snackbar, with Undo, whenever the Trusted forms are not used: the identity's trust list not holding {peer} or not read yet, its read failed, or a trust change of {peer} not finished (§10) | removed the route from {contact}; says nothing about trust |
| `ConfirmRouteRemovedTrusted` / `ConfirmRouteRemovedTrustedAs` | Conversation removed from {contact}. You still trust {peer}. / Conversation removed from {contact}. {identity} still trusts {peer}. | the same snackbar when, as Remove runs, the identity's trust list was read, it holds {peer}, and no trust change of {peer} is unfinished (§10), with one identity / with two or more | removed, and trust is unchanged; each case one whole template, never a clause added to another |
| `ChatsLoading` | Loading your conversations | the accessible name of Chats' progress row after a switch (§5.4); never visible text | that the identity's conversations are being read |
| `ChatsLoadFailed` | Could not load your conversations. | Chats' failure row after a switch (§5.4), before Try again | the conversations could not be read; Try again reads them again |
| `ContactTrustUnread` / `ContactTrustUnreadAs` | The list of trusted peers could not be read, so this page does not show whether the PeerId of each route is trusted. / The list of peers that {identity} trusts could not be read, so this page does not show whether {identity} trusts the PeerId of each route. | a contact page, above the first route row, while the trust set is unread (§5.1, "The contact page's route rows"); the `As` form with two or more identities held | the trust list could not be read, so no route shows whether its PeerId is trusted; claims nothing changed and no PeerId's trust; offers no Try again |
| `ContactTrustNotPermitted` | daemon: This app is not allowed to read the list of trusted peers on this transport daemon, so this page does not show whether the PeerId of each route is trusted. / embedded: This app is not allowed to read the list of trusted peers, so this page does not show whether the PeerId of each route is trusted. | a contact page, in place of `ContactTrustUnread` when the read was refused (§5.1); daemon and embedded forms as `PeersTrustNotPermitted` | this app is not allowed to read trust here, so no route shows whether its PeerId is trusted; no Try again |

**Existing trust strings, their form with two or more identities.**
Each is shown in place of the key it names, with two or more
identities held; with one, that key's text stands. Each As form fills
its placeholders as the key it replaces does: in `ConfirmAllowAs`,
`ConfirmRevokeAs`, `PeerTrustedAs` and `PeerUntrustedAs`, `{peer}` is
the exact PeerId, whole, as in `ConfirmAllow`, `ConfirmRevoke`,
`PeerTrusted` and `PeerUntrusted` (`labels.rs`), never the short
PeerId of cards §10, since the confirmation is where the person checks
every character before trusting.

| key | in place of | text |
|---|---|---|
| `NoTrustedPeerAs` | `NoTrustedPeer` | No peer is trusted by {identity} |
| `ConfirmAllowAs` | `ConfirmAllow` | Do you want {identity} to trust {peer}? This peer can then exchange messages with {identity} until you remove trust from it. |
| `ConfirmRevokeAs` | `ConfirmRevoke` | Do you want {identity} to stop trusting {peer}? Messages that this peer sends to {identity} are then refused, until {identity} trusts it again. |
| `PeerTrustedAs` | `PeerTrusted` | {peer} is trusted by {identity}. |
| `PeerUntrustedAs` | `PeerUntrusted` | {peer} is no longer trusted by {identity}. |
| `AlreadyTrustedAs` | `AlreadyTrusted` | That peer is already trusted by {identity}. |
| `PeersNoTrustAs` | `PeersNoTrust` | An address lets this device reach a peer. Adding an address does not mean that {identity} trusts the peer. Trust is a separate step. |
| `PeersTrustUnreadAs` | `PeersTrustUnread` | The list of peers that {identity} trusts could not be read, so this page does not show whether {identity} trusts each peer. |
| `TrustStepTitleAs` | `TrustStepTitle` | Do you want {identity} to trust {peer}? |
| `TrustStepBodyAs` | `TrustStepBody` | Trust lets this peer exchange messages with {identity}. Before you choose Trust as {identity}, compare this PeerId with the PeerId on the other person's screen. |
| `TrustStepDoneAs` | `TrustStepDone` | Trusted by {identity} |
| `TrustStepLaterAs` | `TrustStepLater` | Not trusted by {identity} yet |
| `TrustStepWaitingAs` | `TrustStepWaiting` | InterWeave is adding {peer} to the peers that {identity} trusts. This is not finished yet. |
| `TrustStepLaterUnknownAs` | `TrustStepLaterUnknown` | You did not choose Trust as {identity}. InterWeave could not check whether {identity} already trusts this peer. |
| `TrustStepUnknownAs` | `TrustStepUnknown` | InterWeave could not check whether {identity} trusts {peer}. Choose Trust as {identity} to try again. Trusting a peer twice does no harm. |
| `TrustStepNotMadeAs` | `TrustStepNotMade` | {identity} still does not trust {peer}. Your choice of Trust as {identity} was not saved. Choose Trust as {identity} to try again. |
| `TrustStepSupersededAs` | `TrustStepSuperseded` | {identity} does not trust {peer}. Your choice of Trust as {identity} was not saved. Another program or window on this device might have changed whether {identity} trusts {peer} at about the same time. If you still want {identity} to trust {peer}, choose Trust as {identity} again. |
| `TrustStepSupersededUnreadAs` | `TrustStepSupersededUnread` | Your choice of Trust as {identity} for {peer} was not saved. Another program or window on this device might have changed whether {identity} trusts {peer} at about the same time. InterWeave could not check whether {identity} trusts {peer}. To see whether {identity} trusts {peer}, open the trust settings. |
| `ConfirmPeerTrustedAs` | `ConfirmPeerTrusted` | Peer trusted by {identity} |
| `ConfirmAddressRemovedTrustedAs` | `ConfirmAddressRemovedTrusted` | Address removed. {identity} still trusts this peer. |
| `ConnectBodyAs` | `ConnectBody` | InterWeave can reach a person as {identity} only when this device knows their address and {identity} trusts them. Each of you shows your address, and the other person adds it. |
| `ConnectDoneTrustedAs` | `ConnectDoneTrusted` | You added an address, and {identity} trusts this peer. |
| `ConnectDoneNeedsTrustAs` | `ConnectDoneNeedsTrust` | You added an address. {identity} does not trust this peer yet. |
| `ConnectDoneTrustUnknownAs` | `ConnectDoneTrustUnknown` | You added an address. InterWeave could not check whether {identity} trusts this peer. |
| `MoveRouteConfirmAs` | `MoveRouteConfirm` (cards §10) | Move this conversation from {name} to {other}? Moving does not change whether {identity} trusts {peer}. |
| `ContactRouteTrustedAs` / `ContactRouteNotTrustedAs` | `ContactRouteTrusted` / `ContactRouteNotTrusted` (cards §10) | Trusted by {identity} / Not trusted by {identity} |

`TrustStepBodyAs` leaves out "connects to this address only after you
trust this PeerId": in front of one identity the device may already
connect, because another identity trusts the peer, and saying so would
tell the person that (§4). `ConfirmRevokeAs` leaves out "Its
connections to this profile will close now" for the same reason (§7:
the peer leaves the device's admission set only when no other set
holds it). `ContactRouteNotTrustedAs` and `PeerStateNeedsTrustAs` have
the same text, and so do `ContactRouteTrustedAs` and
`TrustStepDoneAs`; each pair says one thing.

**Changed.**

| key | text | what changed |
|---|---|---|
| `IdentitiesShareDevice` | First half as cards §10, each platform's, up to and not including "Any peer you trust who knows an identity's label"; then: Each identity trusts its own peers. A peer that any of your identities trusts can connect to this device. That peer reaches only the identities that trust it. In a channel, a peer can post if any of your identities trusts it or if it is in this device's own list of trusted peers, whichever of your identities reads the channel. | the second half, for ADR-0067 (§6.1). The first half is cards §10's Text column, each platform's; on Android it ends "On this phone, any two of your identities can be linked in this way." (rust-ui-dev-02's QUESTION 01a21fa9, T4). The note "Android ends instead" in that row's last column was left from the row's first proposal, whose last sentence it replaced, and is withdrawn there |
| `IdentityRemoveLoses` | This deletes from this device: / The conversations of {identity}, with their unread and kept messages and the messages waiting to be sent / `IdentityRemoveLosesChannels`: The channels that {identity} has joined / The contacts of {identity} / The list of peers that {identity} trusts / The card of {identity}, with its name and photo / `IdentityRemoveKey` / People who write to {identity} will no longer reach you. This cannot be undone. | its items are §7's, in its order, the trusted peers, the key and the joined channels added; one item a line, each "/" a line break |
| `IdentityAddFailed` | The identity could not be created. Nothing was changed. Choose Create to try again. | it stands above Create now, not Save (§6.2), and names the button; shown only where the client knows that nothing was created (§6.2, "Refused, with nothing created"), never on `Internal`, which shows `IdentityAddUnknown` |
| `PeerStateNeedsTrust` | unchanged | kept only with one identity held |
| `IdentityDefaultHelp` | When people write to your PeerId without saying which identity the message is for, they reach your default identity. | for ADR-0067: an identity is reached by its own EndpointId, no label exists any more, and a message that names no identity reaches the default. language-culture-en's final English (a3d8ef33a), from the proposal of rust-ui-dev-02's QUESTION 01a21fa9, T2; must say who reaches the default: people who write to the PeerId without naming one of the identities; never "label" |
| `ConfirmDefaultSetOne` | From now on, when people write to your PeerId without saying who the message is for, they reach you. | the same, with one identity held; final English (a3d8ef33a, T2); must not use the word "identity" (cards §10), nor "label" |
| `IdentityNoDefault` | One identity: When people write to your PeerId without saying who the message is for, they do not reach you. To let them reach you, choose Make default in the menu on this page. Two or more identities: You have no default identity. When people write to your PeerId without saying which identity the message is for, they do not reach any of your identities. To set a default, open an identity that is turned on and choose Make default. | the same, both forms; final English (a3d8ef33a, T2); must say who is not reached, without "label", and, as before, what fixes it |
| `TrustExplanation` | The peers listed here can exchange messages with you. A change made here stays until you change it again. | from the Stage 22 release: no "Only", no claim about this profile (§5.1, §16 Q9) |
| `ConfirmRevoke` | Do you want to stop trusting {peer}? Messages that this peer sends to you are then refused, until you trust it again. | from the Stage 22 release: it states the route's refusal only, no claim that connections close or about channels (§5.1, §16 Q9, Q10); `{peer}` the exact PeerId, whole, as today |

**Retired**, since nothing shows them any more: `IdentityRemoveLabel`
(§7); `TrustAllIdentities` (cards §5.7.2's "trust is the device's",
false since ADR-0067); the route-label field's `IdentityRouteField`,
`IdentityRouteHelp`, `IdentityRouteNeeded`,
`IdentityRouteBadCharacters`, `IdentityRouteTooLong`,
`IdentityRouteTaken`, and `IdentityRouteLabel` (§6.1, §6.2);
`TrustFromConfiguration` (§5.1, from the Stage 22 release);
`ContactRouteRemovedTrust`, a clause added to another string, replaced
by the two whole templates of `ConfirmRouteRemovedTrusted`.

## 14. Acceptance

Each case is observable on the running build. "Two identities" means the
first and one added. Cases that need D1, D2 or D3 say so. All three
are on `main` (§1), so no case waits on one.

1. With one identity held, no switch, no "as" line, no identity subtitle,
   no `TrustScope`, `PeersShared` or `ChannelTrustNode`
   appears on any screen of §5's table. *(`human-client-ui.md` §13 bullet 13.)*
2. With two identities held, each screen N1–N12 names the identity in
   front as its row says, in words; switching changes every one of them
   at once. *(`human-client-ui.md` §13 bullet 13; exit gate.)*
3. With two identities, Trust in front of A lists A's trusted peers
   only; trusting P there makes P appear in A's list and not in B's;
   a message from P to B's endpoint is refused at the route while one to
   A's is delivered. Needs D2. *(ADR-0067 d. 6.)*
4. In front of A, with P trusted only by B, P's Peers row reads
   `PeerStateNeedsTrustAs` naming A and nothing about connecting; no
   screen in front of A says that another identity trusts P. Needs D2.
   On a contact page in front of A, with P a route's PeerId: with A's
   trust read held back by a test seam, the route row shows no trust
   word and no line stands above the rows; with the read made to fail,
   it shows no trust word, `ContactTrustUnreadAs` naming A stands above
   the first row, and leaving the page and opening it again with the
   read allowed shows the row's trust word and no line. The refused
   read (`ContactTrustNotPermitted`) is not run here: no recorded method
   makes the trust read refused, and it is carried as unchecked by
   name.
5. An identity's trust rows carry no configuration origin. Needs D2 and
   #553 (§16 Q5).
6. In front of an identity whose set is empty while the address list is
   not, Chats shows `NoReachIdentity` with an action opening Trust. Two
   more runs, with the address list empty: (b) B trusting a peer and
   (c) B's set empty too: in both, Chats in front of A shows add-a-peer
   §5.6's notice, the same screen whatever B holds. With one identity
   held, the notice is add-a-peer §5.6's, unchanged. Needs D2 and #553
   (§16 Q2, Q8).
7. Add: the form has no id, label or advertise field; Create makes an
   identity whose endpoint has advertise off and an empty trusted set,
   observed from the daemon (`admin.endpoints.list`, trust list for
   that endpoint); the new row is focused and the identity in front is
   unchanged. Needs D1, D2. *(`human-client-ui.md` §13 bullet 18; exit gate.)*
8. Add's alias follows §6.2's rule for each of its four examples and
   for a name of only punctuation (`identity`); renaming the card
   leaves the alias. Needs D3 (#553).
   On an identity's page, Copy beside `IdentityAlias` is read as "Copy
   the name to use on the command line", puts the alias alone on the
   clipboard, and keeps focus; `AliasCopied` shows on the desktop and
   below Android 13, and nothing shows on Android 13 or later. With
   the clipboard write made to fail, `AliasNotCopied` shows and focus
   stays on Copy.
9. Add at the bound: with 64 endpoints, Create is not offered and
   `IdentityLimit` is focused; the daemon's refusal by name shows the
   same if the list was stale. Needs D1. The count is the profile's
   endpoints as `admin.endpoints.list` answers them, held identities
   or not, so a profile whose 64 endpoints are not all held
   identities offers no Create either; the list read that gives it is
   Remove's change's (plan commit 488027544 recorded that, before it,
   the client counted only held identities and `IdentityLimit` showed
   from the add's `bound` refusal alone, which the second part of this
   item still checks). *(Exit gate,
   "the add refused at the profile's 64-endpoint bound".)*
10. Add's lost answer, two runs, each ending with exactly one identity
    for the form's key: (a) the daemon stopped after it has written the
    add and before it answers, then started again: `IdentityAddUnknown`
    shows, Create reads the list, finds the id, writes the card; (b) the
    daemon stopped before it writes the add, then started again: Create
    reads the list, does not find the id, and adds with the same key. In
    both, no second EndpointId exists, and after Back on
    `IdentityAddUnknown` with the daemon down, the key file and the
    pending-add record stay until a list that answers. Needs D1.

    Add's kept key, seventeen more runs, each observed from the daemon
    (`admin.endpoints.list`), `endpoint-keys/` and the store:
    (c) an add left ahead of the running device (its publish and
    restore made to fail, answered `Internal`): `IdentityAddUnknown`
    shows, never `IdentityAddFailed`. Then the Name field is changed and
    Create is chosen. The add carries the first add's alias and answers
    `unchanged`; the id is listed, the record is gone and the card has
    the new name. (d) As (c) up to `IdentityAddUnknown`, then Back: Your
    identities opens with no new row and nothing shown; the key file
    and, on Android, the platform key are gone, the remove answered
    `removed`, the record is gone, and after the daemon is restarted the
    list lacks the id. (e) As (d) with the unlink of the key file made
    to fail: no remove is sent and the record stays; once the unlink is
    no longer made to fail, the next start settles the record. (f) A
    key file sealed in `endpoint-keys/` by another program, named by
    no record, with its id unlisted: after a start and an opening of
    Your identities the key file is still there. (g) A Replace stopped
    inside its step 1, after the new key was sealed and before the add
    (the replaces record is written before the seal, so the record is
    there): after a start and an opening of Your identities, no
    pending-add settle has touched that key, and the settle of the
    replaces record has sent the step's add again (identity-key §5.3).
    (h) As (d), with the
    settle's remove answering `BackendUnavailable`, then a list that
    answers: the record stays, §7's clean-up rule does not take it, and
    the next settle removes the id and deletes the record. (i) A first
    Create refused `alias_taken`, then Back: the key file, the platform
    key and the record are deleted on Back, with no remove sent. (j) As
    (c) up to `IdentityAddUnknown`, then the key file moved aside and
    Create chosen, refused `key_missing`: `IdentityAddKeyGone` shows in
    Create's place, focused, and Create is no longer offered; neither
    `IdentityAddUnknown` nor `IdentityAddFailed` shows. Back deletes
    nothing: the record stays, and the key file stays in the place it
    was moved to. The settle
    then finds the key path empty, empties the platform key on Android,
    and sends the remove, which answers `removed`; the record is
    deleted, and after the daemon is restarted the list lacks the id.
    (k) The record's write made to fail: `IdentityAddFailed`, no key
    file sealed, no add sent; a second
    Create, with the write no longer made to fail, writes the record
    before its add. In a variant, the store holds 64 records, left by
    forms whose adds ended unknown, and the daemon is stopped. Create
    settles those records (each list fails, and all the records are
    kept), its record is refused again, and `IdentityAddFailed` shows,
    with no key file sealed and no add sent. After the daemon is started
    again, the next Create's settle discards those records, and that
    Create writes its own record. In a second variant, the store holds
    the same 64 records, the daemon is running, and a seam holds back
    each list's answer for some seconds, less than the add's wait: Back
    and Escape pressed while the settle runs do nothing, and the form
    stays open with Create's progress indicator until the settle ends;
    the settle then discards the 64 records and Create writes its own
    record. (l) A first add answered
    `BackendUnavailable`:
    `IdentityAddUnknown`. (m) An add left ahead as in (c), the entry's
    alias then changed from the command line, and Create chosen: the
    list lacks the id, the add answers `exists`, and the list read after
    it still lacks the id, so `IdentityAddUnknown` shows. Create is
    then chosen a second time, with no restart: the add carries the
    first add's alias again and answers `exists`, the list still lacks
    the id, and `IdentityAddUnknown` shows again, focused; no card is
    written and the record stays. The daemon is then restarted and
    Create chosen a third time: Create's list read finds the id as
    Found, and Create sends no add, deletes the record and writes the
    card. In a variant
    of (m), the daemon is restarted between that add and the list read
    after it, and the restart loads the entry: the list reads the id as
    Found and the card is written. (n) A pending-add record whose id is
    listed and whose key path is empty. To reach that state, an add
    registers the id and its answer is cut, and the list that is read
    after that add is made to fail, so `IdentityAddUnknown` shows; then
    the key file is moved aside and Back is chosen. The settle sends the
    remove of that listed id, which answers `removed`, and deletes the
    record. In a variant of (n) with Create in place of Back: the list
    that Create reads before its add holds the id with its key path
    empty, so no add is sent, `IdentityAddKeyGone` shows in Create's
    place, focused, and no card is written; Back then ends as in (n).
    (o) The process
    ended after the record was written and before the key was sealed:
    at the next start the list lacks the id, the settle counts the
    empty key path and the absent platform key as emptied, the remove
    answers `EndpointUnknown`, and the record is deleted. (p) A first
    Create refused `key_missing` (the key file moved aside after it was
    sealed and before the add): `IdentityAddKeyGone` in Create's place,
    focused, never `IdentityAddFailed`. Back deletes the platform key on Android, then
    the record, and sends no remove; the key file stays in the place it
    was moved to. (q) Desktop: as (n) until `IdentityAddUnknown`
    shows; then the key file set to mode 0000 (owned by this user, so a
    read of it
    is refused), the list read made to fail again, and Create chosen:
    the add is sent and refused `key_missing`, and
    `IdentityAddKeyGone` shows in Create's place, focused. Back deletes
    nothing: the key file (still at mode 0000) and the record both
    stay. The settle that runs when Your identities opens finds the id
    listed and a file at its key path, deletes the record and sends no
    remove. The id is
    then an identity: its row is named by its alias, with
    `IdentityCardNotSaved` under it, and its page shows `KeyDamaged`
    (identity-key §3) with Remove (§7). (r) A first add answered
    `exists`, with no earlier add of the form's key: after the key is
    sealed and before the add is sent, an endpoint is added from the
    command line with the form's key file and a different alias, and the
    list read after the form's add is made to fail.
    `IdentityAddUnknown` shows, focused, never `IdentityAddFailed`.
    Then Back is chosen: it keeps the key file and the record, and
    sends no remove. The settle that runs when Your identities opens
    finds the id listed with its key file at its key path and deletes
    the record. The id is then an identity, named by the alias given
    on the command line, with
    `IdentityCardNotSaved` under its row. Needs
    D1 and ADR-0061 decision 7 (A 2026-11-26, A 2026-11-27). (s) As (n), with the
    settle's remove left ahead of the running device (its publish and
    restore made to fail, answered `Internal`): the record stays. Then
    the failure is no longer made. At the next opening of Your
    identities the remove answers `EndpointUnknown` while the list still
    holds the id, and the record is deleted. Your identities then shows
    the id as an identity whose key is missing, named by its alias, with
    nothing announced. A message sent to it is admitted. After the
    daemon is restarted, the list lacks the id, the row is gone, and
    the store holds no row of it, not even that message's. Needs D1,
    the seam of acceptance 13's left-ahead run and ADR-0061 decision 7
    (A 2026-11-26 (ii)).

    In every run of acceptances 10 and 11a, Back on a form that holds
    unsaved changes means Back, then Close without saving in
    `CardDiscardChanges` (§6.2, "Leaving asks first"); run (w) checks
    the dialog itself.

    Add's form, five more runs (rust-ui-dev-02's QUESTION 01a21bbb; run
    (t) architect-cto's REQUEST 01a21bbc):
    (t) One identity held, the form opened from the card editor's Add
    another identity; as (c) up to `IdentityAddUnknown`, then Back and
    Close without saving: the card editor shows again, and Your
    identities does not open. The closing's settle has run, with no
    restart: the key file and, on Android, the platform key are gone,
    the remove answered `removed`, and the record is gone. In a variant,
    as (r) up to `IdentityAddUnknown`, from the card editor with one
    identity held, then Back and Close without saving: the closing's
    settle finds the id listed with its key file at its key path and
    deletes the record; the card editor then shows the identity's name
    as its subtitle and, when the first identity is not the default,
    an overflow with the items that cards §5.2 lists for the first
    identity's page, which include neither Add another identity nor
    Remove this identity, or, when it is the default, no overflow
    button; the app options show
    Your identities, nothing is switched, and focus stays where Back
    put it; on a wide layout the switch shows on the
    Chats bar beside the editor. In a second variant, for §11 F28, a
    seam holds back the closing settle's list answer for some seconds,
    less than the add's wait, and the editor's overflow menu is opened
    meanwhile: when the settle finds the id, the menu closes and focus
    is on the overflow button, in a run where the first identity is not
    the default, and on the editor's title, in a run where it is.
    Needs ADR-0061 decision 7 as amended A 2026-11-27. In the run where
    the first identity is not the default, the overflow holds Make
    default (§6.2 step 4), whether or not the first identity's Turn off
    is built, so its button is drawn and focus goes to it.
    (u) A run in which no seed was answered (a seam makes
    `admin.trust.seed` fail), in four variants. The first opens the
    form from Your identities, and the second from the card editor. In
    each of these two, the opening's ask is seen on the daemon, Create
    shows but is inert while the ask runs (read as
    `IdentityAddChecking`), then `IdentityAddWaitsSeed` and Try again
    show in Create's place, Create is not offered, and the fields take
    text. Try again, with the seam
    still failing, asks again and leaves focus on Try again, enabled
    again. Then the seam is lifted and Try again chosen: Create takes
    the place of the line and Try again, with focus on Create, and
    Create ends Done. In the third variant, as in the first two, the
    Name field holds text; Back is pressed while the line shows, then
    Close without saving: no add was sent, and no key file and no
    record remain. In the fourth, the seam delays the answer past the
    add's wait: the line shows when that wait ends. Needs "offers no
    Create" in the plan's note of 2026-11-27 and `LOCAL-IPC.md`'s
    widened seed ask (§16 Q12).
    (v) An add from the command line, of another key with the alias
    `anna-rossi`, left ahead
    of the running device (the seam of (c)), so that the list lacks it;
    then a new form with the Name "Anna Rossi": the first Create sends
    `anna-rossi` and is refused `alias_taken`, and `IdentityAddFailed`
    shows. A second Create, with the Name unchanged, sends
    `anna-rossi-2` and ends Done.
    (w) Back, Escape and the back arrow, each on a form whose Name holds
    text, open `CardDiscardChanges` with focus on Continue editing, and
    Continue editing keeps the form as it was; on an empty form, none of
    them opens it. After (c)'s `IdentityAddUnknown`, Back opens it, and
    Close without saving leaves as "The form is left" says. With
    `IdentityAddKeyGone` (run (p)) or `IdentityLimit` in Create's place,
    Back leaves with no dialog.
    (x) Desktop screen reader: the add form's back arrow is read as
    `BackToIdentities` when the form was opened from Your identities,
    and as `BackToCard` when it was opened from the card editor; an
    identity's page opened from its row reads `BackToIdentities` and
    names its overflow `IdentityOptions`; Create is read as
    `IdentityCreating` while it runs, and a seam holds back the add's
    answer so that Create keeps running. TalkBack blocked (§11).
11. Add with the card write made to fail: the identity exists, named by
    its alias, with `IdentityCardNotSaved`, its row focused, and no
    `ConfirmIdentityAdded` shows (§6.2). Needs D1.
11a. Add with the record's delete made to fail after the add answers
    `added`, six runs, each observed from the daemon's list, the
    store and the lease table. (a) `IdentityAddNotFinished` shows above
    Create, focused; the id is listed, no lease is held on it, the
    pending-add record is the only store row that names it (no card,
    conversation, contact or trust row), and it is in neither Your
    identities nor the switcher. With the delete no longer made to
    fail, Create sends no add, reads the list, deletes the record,
    writes the card and ends Done. (b) As (a)
    up to `IdentityAddNotFinished`, then Back with the delete still
    made to fail: Your identities shows no new row, and the key file
    and the record stay. With the delete no longer made to fail, the
    next opening of Your identities deletes the record and shows the
    row, named by its alias, with `IdentityCardNotSaved`. (c) As (a)
    up to `IdentityAddNotFinished`, then a second Create with the
    delete still made to fail: the same line stays, focus returns to
    it, and no add is sent. (d) As (a) up to `IdentityAddNotFinished`,
    then the key file moved aside and Create chosen with the delete no
    longer made to fail: `IdentityAddKeyGone` in Create's place,
    focused; the record is not deleted, no card is written, and the
    form never ends Done. Then Back: the platform key and the record
    are not deleted on Back; the settle on Your identities' opening
    finds the key path empty, empties the platform key on Android,
    sends the remove, which answers `removed`, and deletes the record;
    the list then lacks the id. (e) As (a) up to
    `IdentityAddNotFinished`, then the endpoint removed from the
    command line and Create chosen: the list lacks the id, so
    `IdentityAddUnknown` shows, focused; then Back: the key file and
    the record are kept on Back, and the settle discards the id (the
    remove answers `EndpointUnknown`) and deletes the record. (f) As
    (a) up to `IdentityAddNotFinished`, then the list read made to
    fail and Create chosen: the same line stays, focus returns to it,
    and the record is not deleted. Needs D1 and ADR-0061 decision 7 as
    #767 amends it.
11b. Add with the identity made and not held (§6.2, "The identity is
    made and not held yet"), in two runs: with the hold refused once
    (the store made unreadable for one poll), Your identities opens
    with no new row, focus on its title, and `ConfirmIdentityAdded`
    names the form's name; at the next poll the row appears in the
    list's order and focus has not moved. With the queue of identities
    waiting to be held made full, the same, and the row appears only
    after the app is restarted. In each run, with the card write also
    made to fail, `ConfirmIdentityAdded` still shows, and the row, when
    it appears, carries `IdentityCardNotSaved`. A third run starts with
    one identity held and the form opened from the card editor's Add
    another identity, the hold refused once: Done lands on the card
    editor, focus on its title, `ConfirmIdentityAdded` shows, and the
    editor, the app options and Chats are unchanged; at the next poll
    they change as for a second identity that a settle finds (10 (t)'s
    first variant), and focus is F28's.
11c. Add with no daemon running (desktop) on a form whose seed was
    answered earlier in the run, and no earlier add of its key ended
    unknown: Create ends with `IdentityAddFailed` focused, and the key
    file and the record are deleted when the form is left. On a form where an
    earlier add of its key ended unknown, the same stop ends with
    `IdentityAddUnknown`. Needs D1.
11d. Store degraded (`StorageDegraded` shown, the store made to refuse
    writes), with two identities held: Your identities' Add an identity
    and the added identity's Remove are disabled, with the degraded
    notice above them; an identity's Save stays enabled, and a Save
    chosen there leaves the editor open with its fields as they were,
    shows nothing that says the card was saved, and shows
    `CardNotSaved`, focused (cards §5.2, its acceptance 28 (a)).
    In a second run with one identity held, the card editor's overflow
    shows Add another identity disabled, and choosing it opens no form;
    once the store takes writes again, it is enabled and opens the form.
11e. Add with a picture whose preparation is held (a seam, or a large
    picture on the Pixel 9a), on a form whose seed was answered:
    while it is prepared, Create shows, choosing it does nothing (no
    key file under `endpoint-keys/`, no pending-add record, no add in
    the daemon's audit), and past 300 ms it shows its progress
    indicator. Three runs end the preparation: the photo prepared, the
    picture unusable, and Remove photo on a form whose circle showed a
    photo before. In each, Create then takes input, and a Create
    chosen then runs as §6.2's Create. A fourth run chooses a second
    picture while the first is prepared: Create stays inert until the
    second is ready. A fifth run holds the seed too: Create is read as
    `IdentityAddChecking`, then as `IdentityAddPhotoPreparing` once the
    seed is answered. With a desktop screen reader, the first three
    runs announce `PhotoAdded` once, `PhotoUnusable` once and nothing
    (cards §5.2), and Create announces nothing of its own.
11f. The network service stopping and starting under an open add form
    (Android, the Pixel 9a). Needs a way to stop and start the service
    while the form stays on screen, named by rust-ui-dev-01; until one
    is named, this item is blocked, not passed. Three runs, each on a
    form whose seed was answered, with text in Name and Family name and
    a prepared photo. In the first, no Create chosen and focus on
    Create: at the stop, the fields and the photo stay, no dialog
    opens, `IdentityAddWaitsSeed` and Try again show in Create's place
    and focus is on the line; Try again before the start leaves the
    line and focus on Try again; at the start, one seed ask is seen in
    the daemon's log, Create takes the line's place with focus on it
    (it was on Try again), and Create ends Done with the card as typed.
    In the second, a seam holds the add and the service is stopped
    while Create runs: `IdentityAddUnknown` shows, the key file and the
    record remain, the log shows the settle at the new start leaving
    that record, no seed ask is seen, and Create after the start ends
    Done with no second identity. In the third, the form shows
    `IdentityAddFailed` at the stop: the line stays through the stop and
    the start, and no seed ask is seen.
12. Add offers no configured endpoint that is not an identity (an
    agent's), and lists none as an identity. *(`human-client-ui.md` §13 bullet 18.)*
13. Remove: the dialog lists §7's items in order, with the key and
    `IdentityRemoveOthersKeep`; first focus on Cancel; after Remove the
    endpoint is gone from the overlay, the key file and alias are gone,
    its conversations, pending outbound (tried no further), contacts,
    trusted set and card are gone, and a may-have-reached count was
    shown when one existed. Not offered on the first identity or the
    default. With the unlink of the key file made to fail (identity-key
    acceptance 14's fifth run): the snackbar is `IdentityChangeFailed`'s
    Remove text, the identity is still listed, and its conversations,
    contacts, trusted set, card and key are all still there. With the
    key file deleted before Remove is chosen (the page shows
    `KeyMissing`), Remove completes: the identity and everything that
    the first part of this item lists are gone, and no snackbar shows
    `IdentityChangeFailed`. Desktop, two runs with `endpoint-keys/` at
    mode 0300 while Remove runs, so that the entry can be removed and
    the directory cannot be opened for its sync (app-core's
    `a_key_directory_that_cannot_be_synced_ends_unfinished` makes it
    so; not as root), one with the key file there and one with it
    deleted before Remove is chosen: the snackbar is
    `IdentityRemoveUnfinished`, never `IdentityChangeFailed`; focus is
    on the overflow button; the key file is not at the path; the
    identity is still listed with `KeyMissing` and its conversations,
    contacts, trusted set and card are all still there, its row not
    `IdentityPartlyRemoved`; the device still lists its id; Remove
    chosen again with the mode unchanged ends the same; with the mode
    set back to 0700, Remove chosen again completes. Android is not
    run: no person sets the mode of the app's private directory, and
    the client's code for the stop is the same. With the key file of a listed identity
    deleted, no Remove chosen, and `admin.endpoints.list` made to fail
    at the app's start and at a reconnection: its conversations,
    contacts and card are all still there, and are still there after a
    list that answers and holds the identity's id. With a seam that
    fails Remove after the key file is unlinked, in one run on each
    client at the device's administrative remove (a refusal) and, on
    Android only, in one more run at the Keystore alias's retirement:
    the snackbar is
    `IdentityRemoveUnfinishedRows` in the run at the administrative
    remove and `IdentityRemoveUnfinished` in the run at the alias,
    never `IdentityChangeFailed`; in each run focus is
    on the overflow button; the key file is gone; the identity is still
    listed, and its page shows `KeyMissing`, and still does after the
    app is restarted; in the run at the administrative remove, its
    conversations, contacts and card are gone and it is named by its
    alias, its trusted set is unchanged (D2), and a message sent to it
    before the restart is not shown, its sender answered `no_route`;
    in the run at the alias, its row in Your identities shows
    `KeyStateRow` with its icon (identity-key §4.2) and not
    `IdentityPartlyRemoved`;
    before the restart its row in Your identities and in the switcher
    reads `IdentityPartlyRemoved`, the Your identities row with no
    `KeyStateRow` line and no icon of it, and still does after the client
    reconnects to the device, with no lease taken for it; in one more
    run, the store is made to refuse writes after Remove has ended
    unfinished, and the row still reads `IdentityPartlyRemoved`, with
    `StorageDegraded` shown, and, once the store accepts writes again,
    no lease is taken for it; brought in front before the restart, it
    shows no conversation in Chats and no way to start one as it
    (needs plan §18 carry 11's new-conversation flow: no client builds
    one at this note's head, so before it the check holds by absence),
    and its page shows `KeyMissing`, the alias with its Copy, and an
    overflow of Remove alone, with no card field, photo control or Save,
    no Make default and no Turn on, and, opened while another identity
    is in front, `IdentityNotInFront`; in a run with no default, the
    first identity and this one on, the first identity's page offers
    no Turn off;
    after the restart neither row shows it, and its row in Your
    identities shows `KeyStateRow` with its icon;
    Remove chosen again completes as above, with no snackbar of
    failure. With a seam that drops the connection after the device has
    removed the endpoint and before the device's answer arrives: the
    list is read back, and Remove ends as done, with no snackbar of
    failure. With a seam that drops the connection before the device
    applies the remove: the snackbar is `IdentityRemoveUnfinishedRows`,
    as in the refusal run. With a seam that holds the remove until after
    the read-back has answered and then applies it (the late-remove
    run): the snackbar is `IdentityRemoveUnfinishedRows`; at the next
    list that answers (Your identities opened again) the identity is
    gone with no snackbar, and focus is as F22 says; in a run with three
    or more identities held and that identity in front when the remove
    is applied, the default comes in
    front with `ConfirmIdentityRemovedSwitched` naming the default; in
    one more run with that identity in front and two identities held,
    so that one is left, the snackbar is `ConfirmIdentityRemoved` and
    names only the removed identity. On the desktop, with
    the daemon's configuration write made to succeed and both its apply
    and the restore made to fail (`Internal`): the snackbar is
    `IdentityRemoveUnfinishedRows`, and Remove chosen again ends the
    same way; after the app is restarted with the daemon still running,
    a message sent to the identity is admitted as to any identity whose
    key is missing; after the daemon is restarted, the identity is gone
    from the list, and the store holds no row of it, not even that
    message's row. The take-out run uses an added identity that no
    replaces or pending-add record names and that is not the default.
    Something other than this client takes that identity's endpoint
    out of the configuration, and its key file is not deleted. The
    identity's rows are still there after the next list that answers,
    and the identity is no longer listed in Your identities, the
    switcher or the switch (§7, "Kept rows are not a held identity";
    `crates/human/app-core/tests/cleaning.rs`
    `an_identity_whose_key_file_is_there_keeps_its_rows_and_is_not_held`
    asserts that such an identity is not held once a list that answers
    lacks its id, and that its rows and its key file stay). From the
    take-out until
    that list, the identity's row does not read `IdentityNotHidden`
    (§7): the run fails if any read of the row that the run makes in
    that time gives that text. A state shown between two of the run's
    reads is not seen, so a pass shows only that none of the run's
    reads found that state. That rule's own check is §7's test of an
    assertion answered `EndpointUnknown`
    (`crates/human/app-core/tests/roster.rs`
    `an_assertion_answered_endpoint_unknown_reads_unavailable_not_not_hidden`);
    the run's reads are a second check. With its endpoint
    configured again and the next list that answers holding its id,
    it is listed again with its conversations, contacts and card, and
    no snackbar shows; its Trust page shows no one trusted (§7). How
    the endpoint is taken out and configured again is said after the
    step-2 run's variant. In one more run, the step-2 run, a
    replacement is stopped in its step 2 (identity-key §5.3) while the
    list holds the new identity's id. The old identity is an added
    one, and its key file is left at its key path, damaged
    (`KeyDamaged`), as in identity-key acceptance 38's kept-key run.
    The first identity is the default throughout, so the old identity
    is never the default and step 4 has nothing to move. The old
    identity trusts exactly two peers, each in both the old identity's
    inbound list and its outbound list. The client is built with its
    `test-hooks` feature and started with
    `INTERWEAVE_REPLACE_CUT_AFTER=TrustPeer(1)` set, and Replace is
    pressed: that variable ends the process once the trust copy has
    written its first peer, in both lists, and before it writes the
    second peer (identity-key §9 item 24;
    `crates/human/app-core/src/test_hooks.rs`). The client is then
    started again without that variable.
    Then something other than this client takes the old identity's
    endpoint out of the configuration, and its key file is not
    deleted. After the next list that answers, the old identity is
    still listed in Your identities, the switcher and the switch,
    reading `IdentityUnavailable`; its page shows
    `KeyReplaceUnfinished` with Finish replacing. Press Finish
    replacing. Its step 2 reads the old identity's lists from the
    daemon (identity-key §5.3), the daemon answers `EndpointUnknown`
    for an endpoint that no entry holds (`LOCAL-IPC.md`, the endpoint
    dimension), and the trust copy then writes nothing more and is
    complete (ADR-0067 decision 5, A 2026-12-24). The replacement
    finishes with the switch to the new identity, its card page with
    `KeyReplaced` focused and `KeyReplacedTrustNotCarried` under it,
    read after `KeyReplaced` (identity-key §5.4, "Where the trusted set
    did not follow"), and the share-again list. The old identity is no
    longer listed in Your identities, the switcher or the switch, and
    the new identity's Trust page shows as trusted only the one peer
    that the stopped copy had written before the stop, the first of
    the old identity's inbound list in the order `admin.trust.list`
    answers it (identity-key §5.3, step 2), and not the other.
    This press is the first check that steps 3 to 5 run
    for an old identity whose endpoint is gone: where the press ends
    in `KeyReplaceUnfinished` again, or step 5 stops after the old
    identity's rows are deleted, the run fails, and what the client
    shows goes to architect-cto with the step that did not finish
    (REPLY 01a2a717-b943). A variant of the step-2 run starts from the
    same set-up, with the old identity's endpoint taken out in the same
    way, and stops the replacement after its step 3: the client, built
    with its `test-hooks` feature as in that set-up, is closed and
    started again with
    `INTERWEAVE_REPLACE_CUT_AFTER=CardsWithdrawn`, and then Finish
    replacing is pressed; that variable ends the process once step 3 is
    done (identity-key §9 item 24;
    `crates/human/app-core/src/test_hooks.rs`). Start the client again
    without that variable; the old identity's page shows
    `KeyReplaceUnfinished` with Finish replacing. Press Finish
    replacing: the replacement finishes as in the step-2 run, with
    `KeyReplacedTrustNotCarried` under `KeyReplaced` (identity-key §5.4,
    "Where the trusted set did not follow"), and the new identity's
    Trust page shows as trusted the same one peer as in the step-2
    run, and no other. The variant fails if any result that it
    expects is not seen. Where the press after the restart ends in
    `KeyReplaceUnfinished` again, or step 5 stops after the old
    identity's rows are deleted, the variant fails, and what the client
    shows goes to architect-cto with the step that did not finish, as
    in the step-2 run.
    The take-out run, the step-2 run, its variant and the further run
    below are desktop only, as identity-key acceptance 47 is. Each
    takes the identity's endpoint out (the old identity's, in the
    three runs of a replacement) with an `admin.endpoints.remove` of
    that endpoint's id on the daemon's admin socket. The identity is
    not the default when the call is sent, because that call refuses
    to remove the default endpoint (`LOCAL-IPC.md`, the endpoint set's
    methods). Each run sends that call the way `remove_outside` in
    `tests/desktop-e2e/tests/human_app/replaced_lacking.rs` sends it
    for identity-key acceptance 47's runs: `remove_outside` calls the
    admin binding's `remove_endpoint`, expects the answer `removed`,
    and then reads the list until it no longer holds the id. Before
    the call, the take-out run reads the identity's alias: the `alias`
    of its row in `admin.endpoints.list`, as the admin binding's
    `endpoints_result` answers it. The take-out run's last step configures
    the endpoint again with an `admin.endpoints.add` on the same
    socket, through the admin binding's `add_endpoint`, as `lacking`
    in that file sends its add of a third identity: the kept key
    file's name (`<EndpointId>.key`), the alias read before the
    take-out, and the client kind `human-client`; the answer expected
    is `added` with the identity's id. At that point one identity is
    held, since the identity is taken out, and nothing in the app asks
    for a list; so after the add, the run restarts the daemon, and the
    client's reconnection after that restart makes the device answer
    `admin.endpoints.list`. The run finds the identity's row in the
    switcher by the name that the row shows: the name on the
    identity's card once the identity has a card, not the alias read
    before the take-out. No test on main was found that
    sends this add for an identity that no record names. For a
    settle's add, that file's module doc and `open_a` record that the
    shipped daemon answers `added` to an add after a bare
    `admin.endpoints.remove`, which leaves the key file in place.
    None of the refusals that `LOCAL-IPC.md`'s `admin.endpoints.add`
    lists applies to this add: the key file is there under the name
    its key derives, the remove freed the alias and the id, and the
    configuration holds one entry fewer than when the identity was
    added. None of the three runs of a replacement configures an
    endpoint again. A further run starts from a fresh set-up of the
    step-2 run: a replacement stopped in step 2, the list holding the
    new identity's id, the old identity's key file damaged as above,
    and the old identity's endpoint taken
    out with that key file not deleted. Then delete the new identity's
    key file, so that the old identity's page shows
    `KeyReplaceNewKeyMissing`. Choose Open {new}, choose Remove on the
    new identity, and make the device answer
    `admin.endpoints.list` by a reconnection. The old identity is then
    no longer listed in Your identities, the switcher or the switch,
    and its rows are still in the store (§7, "Once no record names
    it"). This run does not configure an endpoint again either. The run
    for the discard is identity-key acceptance 38's kept-key run.
    `crates/human/app-core/tests/replacing.rs`
    `neither_identity_a_replaces_record_names_is_unheld_while_it_names_them`
    asserts that the old identity of a replaces record, as in the
    step-2 run, stays held while the record names it, even when a list
    that answers lacks its id, and that, once the record has ended, the
    next list that answers without its id un-holds it, with its rows
    kept.
    The held-again focus run (F34) starts with three identities held:
    the first, Ann, and two added ones, Bea and Cy, Bea's card created
    before Cy's, so that the order is Ann, Bea, Cy. Bea is not the
    default. Take Bea's endpoint out as the take-out run does, and make
    the device answer a list by a reconnection: Bea leaves, and the
    order is Ann, Cy. Open Your identities and move focus to Cy's row
    with Tab. Only then configure Bea's endpoint again, as the take-out
    run's last step does, and restart the daemon: after the
    reconnection, the order is Ann, Bea, Cy, and focus is on Cy's row,
    not on Bea's. The order of these steps is what makes the run able
    to fail: opening Your identities asks for a list (§7, "When a
    person can cause a list without a restart"), so an add sent before
    the opening would hold Bea again before focus reaches Cy, and the
    restart would then move no row. Run it again with the switcher
    open, and focus on Cy's row in it, in place of Your identities.
    Where the switcher closes while the daemon restarts, that second
    run is blocked, not passed, and the view test that F34 names (§11)
    is its only check. In both runs, a desktop screen reader reads no
    row but Cy's after the list answers. Either run fails if focus is
    on any row but Cy's.
    The held-again run (§7, "Its endpoint gone, before a list says
    so", the list naming the id, enabled) starts with two identities
    held, the first and an added one, the added one not the default
    and in front throughout, with the switcher opened before
    `admin.endpoints.remove` is sent. The added identity's row is read
    in the switcher, since opening Your identities asks for a list
    (§7, "When a person can cause a list without a restart") and
    opening the switcher does not.
    Take the added identity's endpoint out with
    `admin.endpoints.remove`, as the take-out run sends it, and wait
    until the added identity's row in the switcher reads
    `IdentityUnavailable`, with no Try again (its lease answered
    `EndpointUnknown`). Then configure
    the endpoint again with `admin.endpoints.add`, as the take-out
    run's last step sends it. Between the two calls nothing in the app
    is opened or changed and the daemon is not restarted, so that no
    list is asked for; the row in the switcher still reads
    `IdentityUnavailable` after the add. Then close the switcher with
    Escape and open Your identities, without starting the client or
    the daemon again: the added identity's row
    may read `IdentityStarting` for a moment, then reads no state, and
    the composer line of its conversations reads `ComposerAs` with its
    send control enabled (go back to Chats and open one of its
    conversations to read it). The run fails if the added identity's
    row in Your identities still reads `IdentityUnavailable` 10
    seconds after Your identities opened. The 10 seconds are this
    run's bound, not the design's (§5.2 gives starting no time-out of
    its own), chosen to be far above what an assertion and a lease
    take on a local daemon that answers. Where the row in the switcher
    leaves before the add is sent (the client read a list between the
    two calls), or the row does not read `IdentityUnavailable` after
    the remove, the run is blocked, not passed, and what the client
    showed goes to rust-ui-dev with the moment at which the list was
    read. Desktop only, as the
    take-out run is. The disabled case (the list names the id with
    `enabled: false`) is checked by the app-core test
    `a_list_the_opening_reads_naming_it_disabled_makes_the_waiting_identity_read_off`,
    and the once-per-list bound (the assertion is answered
    `EndpointUnknown` again, and nothing more is tried until the next
    list) by the app-core test
    `a_second_endpoint_unknown_asserts_nothing_more_until_another_list`.
    Both tests are in `crates/human/app-core/tests/cleaning.rs` (#976).
    Needs D1.
    *(`human-client-ui.md` §13 bullets 17, 36; exit gate.)*
13a. Remove while it runs (§7, "While Remove runs"): with the
    device's answer to the remove held for 10 seconds, the dialog stays
    open, Remove shows its progress indicator, Cancel is shown disabled,
    and Escape, Back, a tap outside the dialog and a second press of
    Remove each change nothing; focus stays on Remove, which a desktop
    screen reader reads as "Removing {identity}". With the answer held
    past the add's wait, the list is read back and Remove ends as a
    lost answer does (13's runs), within twice the add's wait, 10
    seconds and, on the desktop, the session's close wait of the press
    (the local steps' queue bound, the deletion's one `BUSY_TIMEOUT` and
    `CLOSE_WAIT`, with nothing else holding the store or the key and no
    open of the identity's session on its way). In one more run a
    command is held ahead of Remove's local steps on the facade's task
    for longer than 5 seconds: Remove ends with `IdentityChangeFailed`'s
    Remove text, the key file still at its path, the rows kept and the
    device's remove not sent; Remove chosen again then ends as done. In two more runs, on an identity with a
    conversation, a contact, a card and a replaces record naming it, a
    seam acts after the deletion's first statement: (a) it refuses the
    deletion's last statement, and Remove ends unfinished with
    `IdentityRemoveUnfinished`, the device's remove not sent; (b) it
    ends the app's process, and after the app starts again the identity
    is listed with `KeyMissing`. In both, the conversation, the
    contact, the card and the replaces record are all still there, and
    a message sent to the identity afterwards is shown in its
    conversation. The replaces record's part needs the replacement's
    store change (STATE.md's replaces record; no store holds one at
    this note's head); before it, these runs check the conversation,
    the contact and the card alone. Focus at each end of Remove is
    F29's; run (b), whose Remove never ends, checks no focus after the
    restart.
14. Turn off the first identity once another is on: listed as off, its
    trusted set unchanged when turned on again; the composed-profile
    check passes. *(Exit gate.)*
14a. With two identities held, both on, and the first the default:
    on the added identity's page, Make default from the overflow; the
    overflow button is gone and focus is on the page's title; Undo on
    the snackbar brings Make default and the button back, and focus is
    on the overflow button. In a second run the Undo's write is made to
    fail (blocked, not passed, until a hook can make the device refuse
    it, as cards acceptance 25's refused call is):
    `IdentityChangeFailed` shows, naming the first identity, the added
    identity stays the default, no overflow button is drawn, and
    focus is on the page's title. *(§6.2, F31.)*
15. Advertise: no screen offers a control for it; with `advertise: true`
    authored and the assertion made to fail, the identity shows
    `IdentityNotHidden` with Try again and no lease is granted (when
    the assertion is made to fail with `EndpointUnknown`, the identity
    instead shows `IdentityUnavailable` with no Try again, as §7 says
    in "Its endpoint gone, before a list says so", and
    `crates/human/app-core/tests/roster.rs`
    `an_assertion_answered_endpoint_unknown_reads_unavailable_not_not_hidden`
    checks that the identity then reads `IdentityUnavailable` and not
    `IdentityNotHidden`); made to block, it shows `IdentityStarting`
    and no lease is granted until it returns; made to block past the client's time-out on each of two
    attempts and to succeed on the third, the row and the composer line
    read `IdentityStarting` without a break from before the first
    attempt until the lease, no Try again is shown and focus does not
    move, the notice slot shows the Reconnecting notice until the
    lease, and then the composer line reads
    `ComposerAs` and the notice is gone (§5.2); after a
    daemon restart with the delta removed, the re-lease
    asserts again with the same two results; a trusted peer's directory
    query lists no identity of this device. Needs D1. *(`human-client-ui.md` §13 bullet 19;
    exit gate.)*
16. Notifications, Android, two identities with new messages in both:
    after the unlock, one notification per identity, each naming it in
    its header, in one group; opening B's from A's screens shows the
    transition naming B before any of B's content. On the lock screen,
    both with Android's sensitive content shown on the lock screen and
    with sensitive content hidden: one entry, `MessagesWaitingLocked`,
    no name and no count, and the same entry with news in one identity
    or in both; with notifications not shown on the lock screen, no
    entry. Opening the entry, then unlocking: with news in B only, the
    transition names B, and then B's Chats open; with news in both, the
    switcher opens over A's Chats, naming the identities with news, and
    nothing is switched (#553, §16 Q7 a). Clearing, after the unlock,
    with news in both: the window gaining focus with A in front clears
    A's notification and leaves B's; more news to B while A is in front
    of the focused window updates B's count, and the notification shade
    still holds one notification for B; a switch to B while the window
    is focused clears B's notification and the summary with it, and the
    lock screen then shows no entry; news to B while B is in front of
    the focused window raises no notification; with A in front again,
    news to B raises B's notification. With A in front and B's
    notification shown, Remove of B (§7) from Your identities clears
    B's notification and the summary with it. With the app in the
    background and news in A only, when the person dismisses A's
    notification, the summary is gone too, and the lock screen then
    shows no entry.
    Device row (Pixel
    9a). *(`human-client-ui.md` §13 bullets 13, 16; exit gate.)*
17. With one identity held, the notification after the unlock is as on
    `main`, and the lock-screen entry is the same `MessagesWaitingLocked`
    entry as with two: compared side by side on the device, the lock
    screen with one identity and the lock screen with two look the same,
    both with sensitive content shown on the lock screen and with
    sensitive content hidden, and neither shows a count. Device row.
18. Contact page: on a contact with two routes, each route's menu holds
    Move and Remove from this contact; on a contact with one route, the
    menu holds no Remove, and is absent when Move is not offered either.
    On a contact with two routes on two PeerIds, the two menu buttons'
    accessible names differ, each naming its row's text. Move's picker:
    with two eligible contacts named "Ana" on two PeerIds, the rows read
    `{name} ({peer})` with different PeerIds, as cards §6.1 gives a
    Contacts row; when one of them holds two routes, its `{peer}` is
    that of its first route in cards §6.2's order;
    after a Move, the contact the route was moved to has two
    conversations, and they read `{name} ({peer})` with different
    PeerIds, in Chats and in each conversation's app bar, also when
    another contact of that name is on a third PeerId; when the
    identity in front has a third conversation, on another route of
    one of the two PeerIds, the moved-to contact's conversation with
    that PeerId reads `{name} ({peer}, {route})` with its own PeerId
    and label, and its other conversation reads `{name} ({peer})`
    (cards §6.1), in three runs: the third conversation under another
    contact of that name (another identity on that device), under a
    contact of another name, and under no contact;
    with a contact left out for holding the route's PeerId,
    `MoveRouteNoneSameDevice` stands above the first row, and with none
    left out it is absent; choosing a row opens the confirmation and
    leaves the store unchanged, by a tap or click and by Enter and by
    Space on a focused row; Cancel in the confirmation closes it and
    no picker is shown. The picker's rows are in the Contacts list's
    order, carry the avatar and no radio mark, and show `ContactRoutes`
    for an eligible contact with two routes; a desktop screen reader
    reads such a row as its title, then `ContactRoutes`, and reads
    `MoveRouteNoneSameDevice`, when shown, with the picker's title as
    it opens. A contact that is deleted while the picker is open stays
    listed; when that contact is chosen and Move is
    pressed in the confirmation, nothing moves and `MoveRouteNotMoved`
    shows, with no Undo. The same when, in place of a deletion, a listed
    contact is given a route of this PeerId while the picker is open:
    the contact stays listed, Move to it moves nothing and shows
    `MoveRouteNotMoved`, and the store holds no contact with two routes
    of one PeerId. On a contact with two routes, with the confirmation
    shown without `MoveRouteLast`, the contact's other route is removed,
    and then Move is pressed: the confirmation's sentence stays
    the same, nothing moves, the contact is not deleted, and
    `MoveRouteNotMoved` shows. On a contact with one route, with the
    confirmation shown with `MoveRouteLast`, a route of a contact other
    than the chosen one is moved under that contact, and then Move is
    pressed: nothing moves, the contact keeps both routes, and
    `MoveRouteNotMoved` shows. These four changes are made by a test
    build's hook while the picker or the confirmation shows, as F33's
    runs are, never by the command line, which F33 says is refused
    while the graphical client holds the profile's message store. The
    deletion is made by the hook's
    `delete-only-target`, on a contact whose picker lists only one
    contact, the one the hook deletes. The other three are made by the
    hook's `route-to-listed` (a route of this PeerId given to a listed
    contact while the picker is open), `remove-other-route` (the
    contact's other route removed while the confirmation shows) and
    `move-other-route-in` (another contact's route moved under the
    contact while the confirmation shows), each as F33 gives the hook:
    one value per process; when the state a value needs is missing,
    the hook writes nothing to the store and says so on the client's
    standard error, and the run is set up again, never counted as
    passed.
    On the desktop the four runs are run with the hooked client, and on
    the Pixel with `MOVE_RACE`, as F33 gives it; on the Pixel they are
    not yet run. With
    `MoveRouteNotMoved` showing, opening the Contacts list and then the
    contact page leaves the snackbar shown; switching identity closes
    it, and going to a page other than the Contacts list or a contact
    page closes it too. Move's Undo, with the store degraded before Undo,
    leaves the route at the moved-to contact, closes the snackbar, shows
    the storage notice, and a desktop screen reader announces the
    refusal. Move pressed with the store degraded before it is pressed
    leaves the route under its contact, and that contact in place when
    the confirmation showed `MoveRouteLast`; it closes the confirmation, shows
    no snackbar and no `MoveRouteNotMoved`, shows the storage notice,
    and a desktop screen reader announces the refusal.
19. Remove from this contact: the route and its recorded key leave the
    contact, the conversation stays titled by the short PeerId, trust is
    unchanged, and the snackbar says so when the identity's trust list
    was read, it holds the PeerId, and no trust change of the PeerId is
    unfinished. The snackbar is `ConfirmRouteRemoved` in four runs:
    three with the PeerId trusted before (the list's read held back by
    a test seam, the read made to fail, and a revoke of the PeerId held
    unfinished by a test seam), and one with the PeerId not trusted
    before and a Trust of it held unfinished by a test seam. An Undo
    that the store refuses (the store degraded before Undo) leaves the
    route removed, closes the snackbar and shows the storage notice,
    and a desktop screen reader announces the refusal, as for Move's
    refused Undo (acceptance 18); Remove from this contact chosen with
    the store degraded before it is chosen leaves route and key under
    the contact, shows no snackbar, shows the storage notice, and a
    desktop screen reader announces the refusal; Undo puts route and
    key back; the Undo is withdrawn on each of §10's three events; a kill inside the
    window leaves the route removed. The command line's `contacts route
    delete` and this control leave the store the same. *(Plan §30 step
    2.)*
20. Keyboard: every control of §11's reading-order table is reached by
    Tab in that order on the desktop, and by a hardware keyboard on the
    Pixel; Escape and Back close each menu, sheet and dialog with
    focus on the opener, except the identity Remove dialog while Remove
    runs, which they leave open (13a), and Move's picker and
    confirmation, which F33 governs; no key switches identity without the switcher.
21. Focus table: each row F1–F34 holds, checked as its row says;
    F33's three runs that change a contact or a route while a dialog
    shows are made with the hook F33 names (`INTERWEAVE_TEST_MOVE_RACE`,
    with its values `delete-only-target`, `delete-chosen` and
    `remove-route`) on the desktop, and on the Pixel with its adb form
    `MOVE_RACE`, as F33 gives it. On the Pixel, the three runs' states
    and focus passed on 2026-12-31 with adb key events; the keyboard
    check itself is still owed there, as F33 says.
22. Contrast: one row per mark and surface named in §12, each measured
    at or above its ratio, light and dark.
23. TalkBack: each "as" line is read with its control, and each
    announcement of §12 is spoken once. **Blocked** until the app's
    accessibility tree reaches TalkBack (plan §21); a precondition, not
    a pass.
24. With two identities, a direct message reaching B from a route only A
    holds as a contact is titled by the short PeerId in B's Chats, never
    by A's name; B's Accept of a card on that route creates B's own
    contact and leaves A's unchanged. *(`human-client-ui.md` §13 bullet 15; exit gate.)*
25. With one identity held, on the Stage 22 release: Trust's
    explanation is §13's changed `TrustExplanation`, and revoking a peer
    shows §13's changed `ConfirmRevoke`; with that peer also in the
    device's own list (`transportctl trust allow`), after the revoke its
    connection stays, the identity's route refuses its direct message,
    and its post in a channel the person reads is still shown, which the
    confirmation's text does not contradict. With two identities, the
    same with `ConfirmRevokeAs`. Needs D2. *(§16 Q9, Q10.)*
26. With two identities held, on the desktop's wide layout (the 280 px
    list pane), Chats' bar has two rows: "Conversations" whole on the
    first row, with the network-state line under it; the switch and the
    ⋮ on the second row. The bar has those two rows with a 40-grapheme
    name in front and with a 3-grapheme name in front, and changing the
    identity in front from one of those names to the other leaves the
    bar's height and the title's place unchanged. At 200 % text every
    letter of the title is shown, on one line or wrapped (inside the
    word when the word is wider than its row),
    never ellipsised, and its accessible name is "Conversations"
    either way. On a 360 dp phone at 100 % text, the
    test first measures, in the build, the width of the whole title, of
    the switch at its minimum (the avatar, three graphemes and the ▾,
    the widest of those minimums among the identities held) and of the
    ⋮, with the bar's paddings and gaps, and records how many rows
    the sum needs: one row when the sum is at most the bar's
    width, two rows otherwise. The bar then has that number of rows
    with a 40-grapheme name in front and with a 3-grapheme name in
    front.
    The widest minimum is checked on the desktop's narrow layout at
    100 % text, with three identities: the first, named "iii…", and
    two added ones, named "WWW…" and "ill…", neither of them the
    default. The three-grapheme minimum of "WWW" differs in width
    from those of "iii" and "ill". The window width is one where the
    title, the minimum of "iii" or of "ill", and the ⋮ fit on one row,
    and the title, the minimum of "WWW" and the ⋮ do not. In two runs,
    one with "WWW…" in front and one with "iii…" in front, the bar has
    two rows. After "WWW…" is removed, two identities are left, the
    switch is still shown, and the bar has one row.
    Tab from the title reaches the switch, then the ⋮, in the one-row
    and in the two-row bar, and in a right-to-left window too, where
    the controls stand mirrored. *(§12 "The Chats bar when the switch does
    not fit"; §11 Keys.)*
27. With two identities, switching to one whose list the client has not
    read this session, with the store read made to answer after 1 s:
    from the switch until the read answers, no row of the old identity
    is drawn and a tap on the list opens nothing; no no-reach notice
    and no other empty-list text shows; the progress row shows from
    250 ms on, its accessible name `ChatsLoading`; then the rows show.
    In a second run, with the read made to answer within 250 ms, no
    progress row is drawn. In a third run, with the read made to fail,
    the failure row shows with `ChatsLoadFailed` and Try again, and
    `ChatsLoadFailed` is announced once; Try again moves focus to the
    switch (F23) and reads again. The announcement is checked on the
    desktop; on Android that check waits until the build exposes an
    accessibility tree (acceptance 23). In a fourth run, with the read
    made to answer after 2 s, the test switches back to the old
    identity 0.5 s after the switch: no row of the identity whose read
    is pending is drawn, before or after its read answers. When the
    test switches again to the identity whose read was pending, after
    the read has answered, its rows show at once, and the store
    records one read of its list. In a fifth run, with the read made to
    answer after 2 s, the test switches back to the old identity 0.5 s
    after the first switch, and to the identity whose read is pending
    1 s after the first switch: the progress row shows at once on the
    switch at 1 s, the rows show when the read answers, and the store
    records one read of its list. In a sixth run, with the first read
    made to fail 1 s after the first switch and the second read made
    to answer, the
    test switches back to the old identity 0.5 s after the first
    switch, and again to the identity whose read failed 1.5 s after the
    first switch: no failure row shows at any point in the run, the
    store records a second read of its list, and its rows show when
    that read answers.
    The test needs a store read that it can delay or make fail; the
    builder says how. *(§5.4.)*
28. With two identities A and B, and a message to A that was read in A's
    conversation and not kept: switch to B, then back to A; the message
    is still shown in that conversation, and the store holds no copy of
    it. After the app's process ends and the app starts again, it is not
    shown. *(§5.4; RETENTION.md.)*
29. After a switch the new rows fade in over 150 ms, and a tap on a row
    50 ms into the fade opens it; with the platform's reduced motion on
    (Android's Remove animations; the desktop's setting where the
    toolkit reads one), they appear at once. *(§5.4; §12.)*
30. With two identities, and the data connection of one closed with
    `Overloaded` at the daemon's connection limit (`ipc.max_clients` set
    low enough in the test's profile): its row, its switcher row and its
    composer line read `IdentityUnavailable`, with no Try again; the
    other identity sends. Once room is made, it takes its lease again
    with nothing done by the person, and its composer line reads
    `ComposerAs`. In a second run, with the store made unable to commit,
    `StorageDegraded` shows once on Chats, whichever identity is in
    front, and every identity's row reads `IdentityUnavailable`.
    *(§5.2.)*
31. With three identities held, in a build without §6.1's list, the
    switcher shows its title and the identities' rows, and no Your
    identities button. The two added identities' cards are created
    first, and the first identity's card is created after them. The
    rows are in §6.1's order: the first identity first, then the two
    others in the order their cards were created. In a second run, after a
    discard and recreate (cards §7), the first identity is still first
    and the two others are in the order of their EndpointIds; their
    cards were created in an order that differs from the order of
    their EndpointIds.
    *(§6.1; cards §5.7.1.)*

32. On the desktop, with two identities held, the endpoint overlay is
    replaced by each of these in turn, and the app is started from its
    menu entry: (a) a file that is not JSON; (b) a file whose added
    entry takes the first identity's alias; (c) a file larger than the
    overlay's bound. Each time the start-up refusal window shows
    `RefusalIdentitiesUnreadable` with the overlay's full path, offers
    no Try again and no Delete stored data, only Close, which has
    focus; no Chats, switcher or
    identity is shown; after it is closed the exit status is 78
    (`EX_CONFIG`), and the overlay's bytes and modification time are
    unchanged. (d) The overlay readable but with group read permission:
    `RefusalNotPrivate` with the overlay's path, exit status 77. (e)
    The overlay absent: the app opens with the first identity alone
    and no refusal.
    *(§6.1, "The list cannot be read at start".)*

## 15. Deliberately left out

- **Replacing an identity whose key is lost** (ADR-0067 d. 5: a new
  identity, never a new key under the old name). It is
  `design/2026-10-24-identity-key.md`'s own revision: part 1 (the
  interim, no Make a new key) on 2026-11-22, and part 2 (the
  replacement, in that note's §5) the same day, as a proposal to be
  built once an identity can be created and removed; nothing here
  builds "make a new key".
- **Per-conversation notifications** and any inline reply: the build
  has a count notification, and cards §5.7.5's rule (an inline reply
  names the identity it replies as) stands for later.
- **A desktop system notification** (§9; its rule ruled, §16 Q6).
- **Editing the alias in the graphical clients** (§6.2): the command
  line's.
- **A Copy PeerId that fails** (Details' Copy, cards §6.4): it is told
  nowhere today, while Copy message source (long-message §5.3) and the
  alias's Copy (§6.2) tell theirs. Bringing Details' Copy to the same
  rule is not this note's change.
- **A card's Save while the store is degraded** (rust-ui-dev-02's
  QUESTION 01a21fa9, U6). Cards §5.1's store-degraded state disables
  Your identities' Add an identity and an identity's Remove, with the
  degraded notice above them; Save stays enabled, since cards §5.2
  says that Save is never disabled, and the degraded notice
  (`StorageDegraded`) speaks of messages, not of cards, so a Save shown
  disabled beside it would not say why. What a Save that the store
  refuses shows is not this note's: cards §5.2 designs it ("While Save
  runs, and a Save that writes nothing", j207, 2026-11-28), with the
  editor's other failed writes, and its acceptance 28 checks it.
- **Trusting a peer for several identities at once.** Each identity
  trusts as itself; a "trust for all" control would be the cross-
  identity act the owner's rule forbids.
- **Turning off an added identity** (cards §11).
- **The recovery screens' word for the device's key.** The build's
  `IdCreate`, `IdRestore`, `IdC1Point1`, `IdCreatedTitle`,
  `IdRestoredTitle`, `IdQReasonKey`, `IdQLost` and `IdStorageFailed`
  (`labels.rs`) still call it "identity", which with two identities
  reads as one of them; `design/2026-10-19-android-identity.md` already
  says PeerId in all eight, so that gap is the build's, rust-ui-dev's.
  `IdR1NewKeys` ("each identity gets a new key") contradicted ADR-0067
  d. 5 in that note and in the build alike; that note revised it on
  2026-11-22 with the identity-key note's part 1 (job j159), the words
  language-culture's, and the build's string is rust-ui-dev's.
- **Whether a row moves when its card is saved while the client
  runs** (§6.1, "The order"). An added identity with no card stands
  after those with one; once its card is saved, the next start places
  it in the order of when its card was created. Moving its row at the
  save would put it where the next start will put it, but it would
  move a row while the person is looking at it, as they finish its
  card. This note does not choose between moving the row and leaving
  it where it is. Where a row does move, F34 says where focus goes.
  `human-client-ui.md` §13's order rule does not name an identity with
  no card either.

## 16. Questions

Asked of architect-cto (QUESTION 01a1a69a) and ruled the same day
(REPLY 01a1a69f); the text is PR #553. Each
section above states the ruling where it applies:

- **Q1** `human-client-ui.md` §13's identity-settings criterion against ADR-0067 d. 6:
  amended to §6.1's sentence with a channel clause.
- **Q2** the no-reach rule's trust set: the effective set of the
  identity in front (§5.1).
- **Q3** how a route is shown now the alias stays local: the short
  EndpointId, built as `ShortPeer` (§6.1).
- **Q4** the alias's grammar: the retired label grammar, unique in the
  profile (§1 D3, §6.2).
- **Q5** an origin on an identity's trust rows: none (§5.1).
- **Q6** a desktop notification: always the redacted form (§9).

Asked after rounds 1 and 2 of #552's review (QUESTIONs 01a1a6a8 and
01a1a6b0) and ruled the same day (REPLYs 01a1a6bf-fd48 and
01a1a6bf-ff3f), on #553:

- **Q7** (a) a notification with no one identity opens the switcher
  when two or more identities have news, and switches to the one when
  one has (§9); (b) what counterparties keep of a removed identity is
  said in Remove's dialog alone (§6.2, §7).
- **Q8** the no-reach notice's form depends on the set of the identity
  in front and the address list alone; the Q2 ruling's "or another
  identity's set" is withdrawn (§5.1).

Asked of architect-cto after language-culture-en's pass (j242,
QUESTION 01a1a71f-2302) and ruled the same day (REPLY 01a1a727), from
ADR-0067 d. 6 as it stands, no amendment:

- **Q9** with one identity held, from the Stage 22 release, the first
  identity's set is seeded once from the device's own list (ADR-0067
  d. 6), and the operator's `transportctl trust allow` and revoke write
  the device's list only. Two one-identity strings on `main`, as asked, are
  true only while the two lists hold the same peers: `TrustExplanation`
  ("Only the peers listed here can exchange messages with this
  profile", while a peer only the device's list holds can post in a
  channel) and `ConfirmRevoke` ("Its connections to this profile will
  close now", while the device's list still admits the peer). Asked:
  can the two lists differ with one identity held? Ruled: yes, from the
  seed's first write on either side, so both take a form without the
  claim from the Stage 22 release, each keeping its own key, since
  `TrustScope`'s "each of your other identities" is false with one
  (§5.1, §13). Until that release both are true as on `main`, where the
  client's trust acts write the node's list.

Asked of architect-cto after round 8 of #552's review (QUESTION
01a1a736) and ruled the same day (REPLY 01a1a738):

- **Q10** the revoke confirmations' "no longer exchange messages".
  `ConfirmRevoke` (one identity, as Q9 prescribes its shape) and
  `ConfirmRevokeAs` say the revoked peer "can then no longer exchange
  messages with" the person or {identity}. A peer the device's own
  list still holds (or, with two or more, another identity's set)
  stays in the admission set and can still post in a channel the
  person reads, which Q9 counts as exchanging messages when it removes
  "Only" from `TrustExplanation`. Asked: may the string claim only
  what the identity's route now refuses (its direct messages), or no
  exclusion at all? Ruled: the first. Both confirmations state only
  that the peer's messages to this identity are refused until it is
  trusted again, nothing about channels, connections, the device's
  list or another identity's set (§5.1, §13); the Q9 ruling's shape
  for `ConfirmRevoke` is withdrawn. Worded by language-culture-en
  (REPLY 01a1a73b); §14 case 25 checks the channel post against it.
  architect-cto aligns `human-client-glossary.md`'s Remove trust row
  and `human-client-ui.md`'s eviction warning on their own branch.

Answered by language-culture-en (REPLY 01a1a71c, their j242): the
strings are §13's, and "identity" stays the person's word for a user
identity, the device's being "this device's PeerId" (contact-cards §12
L1); the build's recovery strings that still call the device's key an
identity, and `IdR1NewKeys`, are §15's. `TrustPeerAs` ("Trust as
{identity}", added after that reply) was accepted as final in REPLY
01a1a72b-9f52; the one-identity `TrustExplanation` of §16 Q9 was
worded in REPLY 01a1a730-ee4c, and `ConfirmRevoke`, first worded
there, was replaced under Q10 (REPLY 01a1a73b).

Asked by rust-ui-dev-02 for the step 1 wiring (QUESTION 01a2119d,
2026-11-25) and answered in this note:

- **U1** what Chats shows between a switch and the store read: nothing
  of either identity, a progress row after 250 ms, a failure row if
  the read fails; never the empty-list states (§5.4).
- **U2** a read message not kept, after switching away and back: still
  shown, as with no switch, until what ends a display copy today ends
  it (§5.4).
- **U3** Your identities in the switcher before its page: hidden until
  the page is built (§6.1).
- **U4** an identity refused for lack of room, and every identity when
  the device cannot store new messages: both read `IdentityUnavailable`,
  the second with the device's `StorageDegraded` notice shown once
  (§5.2).
- **U5** the order of the identities: architect-cto's held-list order,
  in §6.1 and cards §5.1.
- **U6** motion on a switch: the new rows fade in, and there is no
  cross-fade; under reduced motion, no fade (§5.4, §12).
- **U7** an endpoint overlay the desktop client cannot read at start
  (rust-ui-dev-02's QUESTION 01a216b7): the start-up refusal window,
  never the first identity alone (§6.1).

Asked of architect-cto with this note's j192 revision (QUESTION
01a2159d-1c32, 2026-11-26), and ruled the same day:

- **Q11** a pending-add record whose delete failed after its add
  answered `added` or `unchanged`: what the store may hold for its id
  meanwhile. Ruled (REPLY 01a2159d-f506): the id is no identity to
  the client until the record is deleted, so the client opens no data
  session for it, holds no lease and admits nothing to the store
  under it, and the settle's empty-key-path branch can destroy nothing.
  §6.2 says what the form shows ("Created, not finished") and that the
  open form retries the delete itself; the decision text is ADR-0061
  decision 7 and `STATE.md` as #767 amends them.

Asked of architect-cto with this note's j200 revision (QUESTION
01a21bc5-586d, 2026-11-27), and ruled the same day:

- **Q12** what the person reads in a run in which no seed was answered
  (plan §30, the note of 2026-11-26 (iii), whose clause "no state is
  drawn for the seed itself" this note quotes whole), asked by
  rust-ui-dev-02 (QUESTION 01a21bbb, T1). Ruled (REPLY 01a21bc6-1ba2):
  (a) the gated control is Create; the form may open and take the
  card's values while no key pair is generated, no record written and
  no add sent before a seed is answered; the words "offers no Add" of
  the plan's note of 2026-11-26 (iii) are restated "offers no Create"
  in the plan's note of 2026-11-27, which lands with this text. (b) The
  form's opening may ask the seed on an administrative connection of
  its own, for the first identity alone; `LOCAL-IPC.md`'s "opened for
  a trust act" is widened by `LOCAL-IPC.md`'s amendment of
  2026-11-27, which also lands with this text; what asks again while
  the form waits is this note's to design (§6.2: Try again, no timer).
  No state is drawn for the seed outside the form, and the answered
  flag stays per process run.

Asked of architect-cto after the review of #975 (j435, QUESTION
01a2b051-6c55, 2026-12-26), and ruled the same day:

- **Q13** what the client does when a list that answered names a
  still-held identity whose assertion or lease was answered
  `EndpointUnknown`. Ruled (REPLY 01a2b052-d4b2): when the list names
  it enabled, the client takes the identity up again, assertion then
  lease, once for each list that answers, with no timer, and the
  `EndpointUnknown` answer does not make the client ask for a list;
  when the list names it disabled, it reads Off; everything else is as
  before (§7, "Its endpoint gone, before a list says so").
  ADR-0061 decision 5's amendment is architect-cto's, supplied to the
  rust-ui-dev login that builds it. The moments at which a person can
  cause a list without a restart are named in §7 ("When a person can
  cause a list without a restart"); no moment is missing there, so no
  further ruling was asked.
