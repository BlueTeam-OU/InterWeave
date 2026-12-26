# Contact cards, contacts and discarding the store — desktop and Android

Status: proposal for plan §29 steps 2–4, 2026-10-21, at architect-cto's
request (REQUEST 01a15d2a); revised the same day for plan §30 (Stage 22)
at their request (REQUEST 01a15efd), when the owner made a user identity
an EndpointId of the node with its own card (ADR-0061, ADR-0059 A
2026-10-21 (ii)). rust-ui-dev built the card flows in Stage 21 and
builds the identity flows (§5.7) in Stage 22, which the owner opened on
2026-11-19 (plan §30's opening record).
The rules it answers to: ADR-0059, ADR-0060 decision 6, ADR-0061,
HUMAN-CHAT.md §Contact card, STATE.md (`own_cards` keyed by EndpointId,
`conversation_index.local_endpoint_id` and `card_shared_at`,
`contacts.local_endpoint_id`, §Migrations) and `human-client-ui.md`
§3–§6, §10–§13. This note decides how a person meets those rules, and
changes none of them. Where it needs one changed or settled, §12 asks.

Owner of the design: ux-designer. The words are language-culture's: §10
names each string, where it shows and what it must say; its text is a
proposal for language-culture-en to write. Colours are named as roles of
`design/2026-10-16-android-look.md` §3; a new role is named with the
contrast it must hold, and rust-ui-dev adds it to `app.slint`.

Both clients render the same Slint UI (`crates/human/ui-slint`) from the
same `ui-model`. A screen below is one component; where Android and the
desktop differ, the difference is stated beside it. "Narrow" is the
layout `app.slint` already uses for a phone (one pane); "wide" is the
desktop's two panes.

## 1. What the owner asked, and how it is read

The owner, 2026-10-21, as ADR-0059 quotes:

> create a contact system, internal, absolutely separated from the
> Android contact system … load its own contact data, then send it to a
> counterparty by app with some tag … associated to the id from which
> the contact details are received

> a user should define more than one identity and choose what to send

The same day the owner said what an identity is, and how the app must
treat two of them (ADR-0061's status line):

> An EndpointId should match a user identity. One user of the app can
> have many user identities on the same phone. So for any EndpointId he
> can add a display_name and a photo

> two endpointid are two identities even if they belong to one user.
> Avoid any ux that can let the user think that is operating with one
> while operating instead with the other

Read here as: the person holds one or more **identities** on one device,
each a configured EndpointId with one card of its own (a name, an
optional family name and an optional photo); every conversation speaks
as one identity for life, and the app shows one identity at a time,
names it wherever the person can act, and changes it only when the
person switches (ADR-0061 decisions 1, 3 and 9). The card the person
shares in a conversation is that conversation's identity's card; there
is nothing to choose. What they receive becomes a contact only when they
say so, under the identity that received it (ADR-0059 decision 3).

The word "identity" is now the person's word for one of these. The app
used it until now for the PeerId and its recovery phrase
(`design/2026-10-19-android-identity.md`), and some of this note's own
strings did (§7, §10). Two things one word cannot both mean on one
screen; §12 L1 asks language-culture for the person-facing words of the
two, and every string here that named the device's identity is marked
for that pass.

And, 2026-10-16, for the message swipe (`design/2026-10-16-message-swipe.md` §1):

> Swipe right → Keep / Like / Accept
> Swipe left → Discard / Reject / Skip

At the time nothing could be accepted. A received card can be, so §5.4
gives it that swipe, with two narrowings the owner agreed to (§12 O1,
O2).

## 2. The person's goals

- **Identities:** "Be the right person to the right people, and never
  mix them up." Most people will have one identity and never see the
  word. Some want a work identity and a private one. They need to know,
  at every moment they can send or act, which one they are, and that
  nothing done as one is done as the other. An EndpointId means
  nothing to them; they think of a name and a face.
- **Share:** "Tell this person who I am." They are in a conversation
  that shows the other side as `…x6gY6Eri` and want it to show their
  name instead. They need to see what goes before it goes, and that only
  this person gets it.
- **Receive:** "Is this really Anna? Then save her." They have no way
  to know who is behind a PeerId except what they already know of it.
  Accepting must be one step, but a stranger calling themselves "Anna"
  must not slip into the place of the real Anna.
- **Recognise:** "Find Anna's conversation." Names and faces in the
  list and the title, and a way to tell two Annas apart.
- **Recover the store:** "Get the app working again." The app cannot
  read its own stored data. The person did nothing wrong. They need to
  know what they lose before they lose it, and that their PeerId and
  trust are not part of it.

## 3. Rules every screen here keeps

From the contracts, listed so a reviewer can check each screen:

- **A card is never sent without the person's Share** on one direct
  conversation. No screen sends a card on first contact, on opening a
  conversation, on receiving a card, or to a channel (ADR-0059 d. 2).
  A channel conversation offers no Share at all.
- **Nothing reaches `contacts` or `contact_routes` before Accept**
  (d. 3). Decline and an unanswered proposal leave nothing in the store.
- **The photo of a received card is not decoded before Accept.** Until
  then the proposal shows a neutral placeholder and the words "includes
  a photo" (d. 5).
- **The PeerId is always beside a claimed name** on a proposal, in
  full, in the exact canonical form, copyable (`human-client-ui.md` §3,
  §11).
- **No screen and no message tells a counterparty about the person's
  other identities** (d. 2): a card carries one identity's name and
  photo and nothing else. What the node itself shows is said, not
  hidden: a counterparty who holds two of the person's identities sees
  one PeerId beside both (ADR-0061 d. 5), and the identity pages say so
  (§5.1).
- **One identity in front, named wherever the person can act** (ADR-0061
  d. 9, §5.7): every screen shows only the identity in front's
  conversations, contacts and card; every screen that can send, share,
  accept, create or delete names it, and the send control names it
  beside itself; it changes only on one of the person's acts that §5.7.3
  lists, and is named right after; no list,
  search, chooser or warning draws on another identity's data. While
  the person holds one identity, nothing asks and the identity is shown
  only where asked for (ADR-0061 d. 3).
- **A local edit is never overwritten by a card** (d. 3).
- **A name is plain text.** A received name is never rendered as
  markdown, never a link, and is shown inside a bidirectional isolate
  (Unicode FSI…PDI, or the toolkit's equivalent), so a right-to-left or
  mixed name cannot reorder the words around it. This holds in every
  place a received name appears: the proposal, the same-name note, the
  title, the list, Details, the contact page, an announcement.
- **No contacts permission and no platform contact picker** (d. 6). The
  photo of one's own card comes from Android's Photo Picker, which needs
  no permission, or from the desktop's file dialog.
- **Labels and avatars are not trust** (`human-client-ui.md` §3). A
  photo or initials avatar is decoration; the trust indicator stays tied
  to the PeerId and is shown in words, on the contact page (§6.3).
- **Discarding the store is confirmed, and the confirmation lists what
  goes** (ADR-0060 decision 6, Operational implications). Nothing is
  deleted without the person's word, and the loss is listed once and
  taken once.

## 4. Where things are

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs what the app options and the switch name an identity by (§6.1) where the two differ.

The Chats screen's top app bar is look spec §5's: one overflow button
(⋮, labelled `AppOptions`, never "More options", Android review F12)
whose menu holds "Trust". On main the shield of an earlier revision is
still drawn (`app.slint`); this spec builds on the look spec, not on
that. The menu gains two items after "Trust", in order:

1. **Trust** (as today) → the Trust page
2. **Contacts** (`ContactsTitle`) → §6.2
3. **Your identities** (`IdentitiesTitle`) → §5.1; with one identity
   held, the item reads **Your card** (`OwnCardTitle`) and opens that
   identity's card (§5.2) directly, since a list of one is a step for
   nothing and the word "identity" is not needed yet (ADR-0061 d. 3)

While two or more identities are held, the same bar carries the
**identity switch** (§5.7.1) between the title and the ⋮.

The menu's focus and closing rules stay look spec §5's. The Chats ⋮
keeps its own accessible name, so that on a wide layout, where it and a
conversation's "More options" are on screen together, a screen-reader
user can tell them apart (WCAG 2.4.6, the reason F12 gave). On the
desktop the same bar heads the list
pane, so the same menu is there. Each opens a full-screen page on a
narrow layout and takes the conversation pane's place on a wide one,
with the same back arrow the Trust page uses ("Back to conversations",
`BackToConversations`); Back (Android) and Escape (desktop) do the same.

`human-client-ui.md` §1 lists Contacts as an area beside Chats. A
navigation bar with two destinations on a phone would cost a permanent
80 dp for a page opened rarely, so it is reached from the menu. §11
names this as a choice left open for later.

A direct conversation's overflow (⋮) gains **Share a card**
(`ShareCard`), above Details. A channel's overflow does not.

## 5. Flows

### 5.1 Your identities (list)

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs the list's second line, the shared-device statement and Add an identity (§6.1, §6.2) where the two differ.

Shown while two or more identities are held; with one, the menu opens
§5.2 for it (§4). What is visible, top to bottom:

- the app bar: back arrow, title "Your identities";
- the shared-device statement (`IdentitiesShareDevice`), always, not
  behind a link (ADR-0061 d. 5): your identities use this device's one
  PeerId and its network addresses, so someone who knows two of them
  can tell they are on the same device, as can the network; to stop the
  people they talk to from linking two identities, the person needs a
  separate profile, which the desktop can run and this phone cannot,
  and even then the network sees one computer (ADR-0061 d. 5; the
  Android text ends with what is true there); and, in the same block, that an identity's
  label is no secret from the peers this device trusts: one that learns
  or guesses it can write to that identity, and no setting narrows
  that today: an identity has the device's trust (ADR-0061 d. 5);
- the identities, one row each, in this order: the first identity first,
  then the others in the order they were created; after a discard and
  recreate (§7), the first identity first and the others in an order
  that stays the same from one start to the next
  (`design/2026-11-04-identities.md` §6.1 has the rule). Each row holds
  a 40 dp avatar (the card's photo, or its initials, §6.1, on the hue of
  the identity's EndpointId, so two identities of one PeerId do not look
  alike), the card's name and family name in title medium, and under it
  in body medium the route label (the EndpointId as `DirectTitle`
  shows a route, `IdentityRouteLabel`) and, on one row only, **Default**
  (`IdentityDefault`); the identity in front carries a check mark and
  `IdentityInFront` in its accessible description. An identity whose
  card has no name yet shows its route label in the name's place;
- **Add an identity** (`AddIdentity`), a filled button at the bottom,
  above the gesture inset, the one primary action.

States:

- **Loading**: the store read is local and fast; nothing is drawn until
  it answers.
- **Store degraded** (`StorageDegraded` already shown by the app): the
  list shows what it read; Add and Remove are disabled, with the
  existing degraded notice above them. Save is not disabled (§5.2:
  Save is never disabled); a Save the store refuses shows
  `CardNotSaved` and leaves the editor open with its changes (§5.2,
  "While Save runs, and a Save that writes nothing").
- **At the bound**: when the profile holds 64 endpoints, the
  configuration's bound (ENDPOINTS.md), authored and added counted
  together, agent endpoints included (§12 Q7–Q10), Add an identity opens
  nothing and `IdentityLimit` shows
  under it, focused.

A row opens that identity's page (§5.2). The list is the one place where
identities are shown side by side, and it shows nothing of their
conversations or contacts: it is a list of who the person can be, not of
what each holds. Opening an identity's page does not switch to it; a
page for an identity not in front says so in its app bar (§5.7.2).

**Add an identity** opens §5.2 empty, with one field more: the route
label (`IdentityRouteField`), required, under the name. The label is the
EndpointId; every person this identity talks to sees it beside its
PeerId (`human-client-ui.md` §4: two identities of one device are told
apart by it), so its helper (`IdentityRouteHelp`) says so, and it is
fixed once saved (§12 Q1). It takes ENDPOINTS.md's grammar: lowercase
letters, digits, `.`, `_` and `-`, starting with a letter, at most 64;
typed capitals become lowercase as typed, and a space becomes `-`, so
the person never meets an error for a key they could not avoid. Errors,
on Save, inline: `IdentityRouteNeeded`, `IdentityRouteBadCharacters`,
`IdentityRouteTooLong`, `IdentityRouteTaken` (any endpoint the profile
has uses it: an identity's, or a route's such as an agent's, which Add
never takes over, ADR-0061 d. 1). A label freed by Remove is no
endpoint any more, so it is accepted like a new one; what reusing it
means for the old identity's contacts was said in Remove's dialog
(§5.2), the one moment the client knows it. Save creates the endpoint and its card together
(ADR-0061 d. 2: through the admin connection on the desktop, the
embedded host's configuration path on Android; rust-ui-dev's), the
endpoint with `advertise: false`, as every identity's endpoint has, the
first one's (`human`) included, so the endpoint directory lists none of
the person's identities to a trusted peer; no control changes it
(ADR-0061 d. 5). Save runs with a
progress indicator on Save while it runs; a refusal writes nothing and
shows `IdentityAddFailed` above Save, except a refusal for the limit,
which shows `IdentityLimit` there instead, since "try again" could
never succeed. A new identity is not put in front:
the list returns with the new row focused, and switching is the
person's act (§5.7.3).

### 5.2 An identity's card

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs Remove's dialog, and the trust a turned-off identity keeps (§7); the alias line (§6.2) where the two differ.

Opened from a row of §5.1, from Add an identity (empty, §5.1), from the
menu's Your card while one identity is held (§4), or from Share when the
identity's card has no name yet (§5.3). App bar: back arrow, title
`CardEdit` ("Your card"), and, while two or more identities are held,
the identity's name as the subtitle, so an edit is never made to one
identity while the person believes it is another's. The overflow, with
two or more identities held, has **Make default** (`MakeDefault`) and
**Remove this identity** (`RemoveIdentity`); with one, it has **Add
another identity** (`AddAnotherIdentity`), the way to a second, and,
only while the profile has no default, **Make default** (below).

Fields, in order:

1. **Photo**: a 96 dp circle (accessible label `CardPhotoLabel`, or
   `CardPhotoNone` without a photo) showing exactly what will be sent (the
   prepared photo, below), or the initials of the name as typed so far
   on the identity's hue (§5.1); under it **Add a photo** (`AddPhoto`) or, with
   one, **Change photo** (`ChangePhoto`) and **Remove photo**
   (`RemovePhoto`).
2. **Name** (`CardName`), required.
3. **Family name** (`CardSurname`), optional, marked as optional in its
   label.
4. With two or more identities, the **route label**, read-only, with
   `IdentityRouteHelp`; and the default line: `IdentityIsDefault` on the
   default identity, else nothing.

Then the note `CardSharedStays` (a card already shared stays with the
person who has it; a change here reaches them only when the person
shares it again), and **Save** (`Save`), filled, at the bottom.

Input rules, checked on Save and shown inline:

- Name and surname: after NFC, 1 to 64 Unicode scalar values, no control,
  format or line/paragraph separator characters (HUMAN-CHAT.md). A
  counter `{n} / 64` shows under a field once it holds 56 or more. A
  pasted value with a line break has it replaced by a space on paste,
  since the person cannot see why it would be refused.
- A name of only spaces counts as empty.

On Save with an invalid field: nothing is written, each invalid field
shows its error (`CardNameNeeded`, `CardNameTooLong`,
`CardNameBadCharacters`) under it in `error`, and focus goes to the
first invalid field. Save is never disabled: a disabled button does not
say what is missing.

On a valid Save: the `own_cards` row of this identity is written, the
page closes back to where it was opened from (the list, the Chats
screen, or the share sheet, §5.3), and focus goes to the identity's row
in the list, else to the control that opened the page. When the page
closes back to the share sheet and that control is no longer shown (Add
your name once the card has a name; identity-key's Open your card once
Try again has opened the key), focus goes where it would go if the
sheet opened in the state it now shows (§5.3, "Focus when the sheet
opens"), and so never to a control that sends. No snackbar: the
row, or the sheet's preview, is the confirmation. A card has no Delete
of its own: it is the identity's, and goes only with the identity.

**While Save runs, and a Save that writes nothing** (j207, 2026-11-28;
rust-ui-dev-02's QUESTION 01a21fa9, U6, which `design/2026-11-04-identities.md`
§15 left to this item). The editor's writes are Save and the overflow's
actions; the overflow's keep "When the device refuses" (below), and
this item is Save's. The rule it keeps: the editor closes, and says
the card was saved, only once the store has written it, so a person
who sees the editor close never has to check that their change
was kept (heuristic 1, visibility of system status; heuristic 9,
recovery, which needs the changes still there to retry with).

- **While Save runs.** A valid Save writes the identity's `own_cards`
  row once the photo, if one is being prepared, is ready (the photo
  step, below). Until the store answers, the editor stays open: Save
  shows a progress indicator in place of its label, its accessible
  name `CardSaving`, and focus stays on it; a second activation does
  nothing. The fields, the photo's buttons and the overflow button stay
  shown as they are and are not operable, so what is written is what
  the person saw when they chose Save. The store answers a write with
  done or refused: unlike an identity's Create, a Save has no unknown
  outcome, and so no third case here. The wait for the photo is
  bounded: a Save whose photo is not ready 30 seconds after Save was
  chosen ends having written nothing (the item "A photo not ready
  within 30 seconds", below). The bound ends the Save itself, not only
  the wait: the editor is told "not written" only once nothing that
  Save carried can still be written later. (Hypothesis, 30 s: well
  past the preparations measured above, which no record times;
  falsified, and the bound revisited, if a camera photograph's
  preparation on the Pixel 9a reaches it.) After the photo, the Save
  waits for the commands and turns queued ahead of it on the facade's
  one task (`crates/human/app-core/src/roster.rs`: they run one after
  another; the store's in-process lock adds no wait, since every
  handle of one open runs on that same task). That wait is bounded
  too: a Save whose write has not started 5 seconds after its photo
  was ready (at once, with no photo being prepared) is dropped from
  the queue before its first statement and ends as a Save that wrote
  nothing (`CardNotSaved`), so that outcome is definite. The bound is
  kept where the queue is, never by a timer in the editor, which could
  fire while the write still lands: the queued Save is decided once,
  started or dropped, whichever of its turn and the deadline comes
  first, even while a command ahead of it is still running. Once started, the write's waits
  are SQLite's file lock, which the store's `BUSY_TIMEOUT` (5 s)
  bounds for each statement, one or two, each ending in a refusal,
  and the device's write itself, which no software bound can cut
  without the unknown outcome. (Hypothesis, 5 s: far past a local
  write; falsified if a Save is seen dropped by it on the Pixel 9a
  with nothing else running.) The outcome is the write's: when the
  write landed and the read after it (the page's view read again)
  fails, the Save still shows as written, never as not written.
- **A way of leaving chosen while Save runs** (any of the list under
  "Leaving with unsaved changes", below) is not lost: the editor holds
  the last one chosen, and it acts when Save ends, as it would act
  then. After a Save that wrote, there is no unsaved change, so it acts
  at once and takes the place of Save's own closing, focus going where
  that action puts it; after a Save that wrote nothing, the changes
  are still unsaved, so `CardDiscardChanges` (below) opens over the
  editor and its line, and Continue editing puts focus where that
  Save's ending puts it (the items below): the line above Save, or the
  photo's button after a photo that cannot be used.
- **A Save that wrote.** As "On a valid Save", above.
- **A Save that wrote nothing**, for any reason the store gives, the
  degraded store included (§5.1 "Store degraded", where Save stays
  enabled), or because the queue's 5 s bound (above) dropped it:
  nothing says the card was saved, and the editor stays
  open with its fields, its photo and the overflow as they were before
  Save, so its changes are still unsaved changes (`CardDiscardChanges`,
  below, still asks when the person leaves). `CardNotSaved` shows above Save,
  in `error`, and focus moves to it, so the desktop screen reader reads
  it there; no live announcement is added, since the focus move is
  what presents it. It is one text whatever the store's cause: while
  the store is degraded, the app's `StorageDegraded` notice already
  names the cause, once, as everywhere
  (`design/2026-11-04-identities.md` §5.2). Save stays offered, as it
  always is (above). How long the line stays is the item "The line
  above Save", below.
- **A photo that cannot be used, found while Save waits for it**:
  nothing is written, the name included, since the person chose Save
  for a card that had the new photo. The circle and the photo's buttons
  are as the photo step says for a picture that cannot be used: the
  circle shows what it showed before that picture was chosen, and
  `PhotoUnusable` shows under it. In place of `CardNotSaved`, the line
  above Save is `CardNotSavedPhoto`, which says that nothing was saved
  and why, and what the two ways on are: choose another photo, or
  choose Save to save the card without the new one. Focus goes to the
  photo's button (Add a photo, or Change photo), the first way on, so
  focus does not present the line: it is announced once through the
  live region (WCAG 2.2 SC 4.1.3, as `PhotoAdded` is), and
  `PhotoUnusable`'s own announcement is not made here, since
  `CardNotSavedPhoto` already says the photo cannot be used; nothing
  is read twice.
- **A photo not ready within 30 seconds**: nothing is written, and the
  picture is not dropped, since nothing says it cannot be used: its
  preparation goes on as the photo step says, the circle showing its
  progress, and every control of the editor is operable again (Remove
  photo cancels it, as there). The line above Save is
  `CardNotSavedPhotoSlow`, which says that nothing was saved because
  the new photo is still being prepared, and to choose Save again once
  it is ready; focus moves to it, as for `CardNotSaved`, with no live
  announcement. What happens to the line when the photo then changes
  is the next item.
- **The line above Save**, after any Save that wrote nothing, is one
  line, `CardNotSaved`, `CardNotSavedPhoto` or
  `CardNotSavedPhotoSlow`. It stays until the next Save starts or the
  editor closes. A line that names the photo as the cause never
  outlives that cause. When the photo changes while it shows, the line
  follows the photo: a picture prepared, chosen or removed makes it
  `CardNotSaved` (nothing was saved, the changes are in the editor,
  and Save is the way on); a picture found unusable makes it
  `CardNotSavedPhoto`, since the editor is then in that item's state
  (the new photo gone, Save saving the card without it), but only
  when the photo stopped the Save that left the line (the line showed
  `CardNotSavedPhoto` or `CardNotSavedPhotoSlow`, or shows a
  `CardNotSaved` that one of those two became). A line left by the
  store's refusal or the
  queue's bound never names the photo: it stays `CardNotSaved`, and
  the photo step announces `PhotoUnusable` as usual. The line stays where it is, so focus on it stays
  there. The change of text is not announced, except that a picture
  found unusable that makes the line `CardNotSavedPhoto` announces it
  in place of `PhotoUnusable`, as in the item above; otherwise the photo step's
  own announcement (`PhotoAdded`, or none for a choice or a removal)
  says what changed, and nothing is read twice.
- **A kill while Save runs** leaves the card as the store has it: the
  write is one transaction, so either the card as before or as saved,
  and the editor, showing only progress, has said neither. What
  happens to unsaved changes after a kill is §11's.

**Leaving with unsaved changes.** While the editor holds unsaved
changes, every way of leaving it opens one dialog first,
`CardDiscardChanges`, whichever control was used (rust-ui-dev-02's
QUESTION 01a1757e, 2026-10-26). Whether a change is unsaved is judged
as the last item of the photo step says (below). A way of leaving is
any control that closes the editor or puts another page in its place,
and the rule holds for a control added later too, with two exceptions.
A valid Save closes the editor and saves the changes, so it asks
nothing. Remove this identity opens only its own dialog: that dialog
already lists the card among what is removed (below), so a second dialog
would ask about the same loss twice. Today the ways of leaving
are:

- Back (Android), Escape (desktop) and the page's back arrow;
- an identity switch (§5.7.3);
- a notification opened over the editor, on either layout (opening
  one shows its identity's Chats, §5.7.5);
- Add another identity, an item of the editor's overflow menu when
  the person holds one identity; it opens the add form, another
  editor (§5.1);
- on a wide layout, where the conversation list and the switch stay
  beside the editor (§4, §5.7.3): a conversation picked in the list, a
  page opened from the app options (Trust, Contacts or Your
  identities), and the switcher's Your identities button. With one
  identity, Your card in the app options opens this same editor (§4),
  so choosing it leaves nothing: the editor stays as it is, with
  its changes, nothing is asked, and focus goes to the page title, as
  when the page opens.

The dialog asks about the loss of changes in the same way, whatever
causes it. A change lost without warning, because the person picked a
row beside the editor, is the slip that heuristic 5, error prevention,
asks a design to prevent. The actions are **Close without saving**
(`DiscardChanges`, text button) and **Continue editing** (`KeepEditing`, filled, default
focus), stacked as the proposal's are, for the same reasons (§5.4):
each on a line of its own, the full width of the dialog, Close without
saving above Continue editing, at every width and text scale
(rust-ui-dev-02's INFO 01a17517 on #453, built this way). Enter, with the
initial focus, chooses Continue editing. Escape, Back and a tap outside
the dialog also choose Continue editing, so pressing Back a second time
never drops the changes.

- **Close without saving** drops the changes, and the action that
  opened the dialog continues: Back closes the editor, the identity
  switch takes place, the picked conversation or page opens. Focus then goes
  where that action puts it with no unsaved change: after Back, where
  a saved card's page puts it (the identity's row in the list, else
  the control that opened the page, item 1's table); after a switch,
  as §5.7.3 says; on the opened page, as its own row in item 1's
  table says.
- **Continue editing** closes the dialog and changes nothing: the
  editor keeps its changes, and the list's selection stays where it
  was before the pick. Focus goes back to the control that had focus
  when the dialog opened: an editor field, or the back arrow when it
  was used; the switch; the picked row. If that control no longer exists, as with an item of a
  menu that has closed, focus goes to the control that opened the
  menu: the app options button; after Switch back, whose snackbar
  closed as it was pressed (§5.7.3), it goes to the switch.

The dialog has no body line and no Save. The title says what Close
without saving does, so the person knows what happens to the changes
(a question from language-culture-en's cold read, OBSERVATION
01a17503). Save stays in the editor, because Save can find an invalid
field, whose error belongs under that field (above), where a dialog
cannot show it. With no unsaved change, each of these ways of leaving
acts at once. Closing the desktop window or quitting the app, and the
system ending the app in the background, are not ways of leaving the
editor in this rule; what happens to unsaved changes then is not
specified (§11).

**Two rules every action on an identity keeps**, on both platforms: when
there is a default, it is an identity that is turned on, so peer-only
sends reach one that can receive them, and a profile may have none
(below) (ADR-0028's endpoint overlay and
ENDPOINTS.md: the default references an enabled endpoint or there is
none); and no action leaves the profile with no identity turned on,
which the runtime needs (ADR-0061 d. 7). Where the overlay would clear
the default when it is turned off, the note instead does not offer Turn
off on the default, an interaction choice of its own: a cleared default
silently leaves peer-only senders reaching no one, while asking the
person to choose another default first keeps that decision theirs. Make
default, its Undo, Turn off, Remove and their states below each obey
both; an action or an Undo that would break one is not offered, or is
withdrawn when it would.

**Make default** is offered only on an identity that is turned on (on
one that is off, the page says `IdentityDefaultNeedsOn`: turn it on
first). It runs at once: the default moves to this identity, the
line `IdentityIsDefault` appears, and a snackbar `ConfirmDefaultSet`
with Undo (moves it back), withdrawn — its snackbar closes — as soon as
the previous default is turned off or removed. From **no default**
there is no Undo: no default is the state the action repairs, and no
record names a way to write it back, so the snackbar is
`ConfirmDefaultSet` without its action. A kill inside the
undo window leaves the new default, as the snackbar said. **No
default**: a profile can arrive without one (a configuration edited
outside the app, or the overlay clearing it); then no row in §5.1
carries Default, the list shows `IdentityNoDefault` above the rows
(people who write to this device without using a label reach none of
your identities), and Make default on any identity that is on sets
one. With one identity held there is no list: the identity's card page
(§4's Your card) shows `IdentityNoDefault`'s one-identity form under
its fields, and its overflow holds **Make default** beside Add another
identity, until a default is set; the word "identity" stays out of it,
as everywhere with one (ADR-0061 d. 3): its result is
`ConfirmDefaultSetOne` (people who write to the PeerId now reach the
person), no Undo, the no-default line gone and no default line in its
place (§5.2 field 4 shows only with two or more), and a refusal shows
`IdentityChangeFailed`'s one-identity form. With two or more
identities held, its helper on the page says what the default
is in the person's terms (`IdentityDefaultHelp`: people who write to
this device's PeerId without using one of the person's labels reach the
default; ADR-0061
Operational implications). It does not put the identity in front.

**A default that is no identity** (rust-ui-dev-02's QUESTION 01a22645,
Q-B3). The profile's default endpoint can be a route that is no
identity (an agent's endpoint, "Which identities can be removed",
below). For every rule here the client then has no default: no row
carries Default, `IdentityNoDefault` shows in its form for the number
held, whose words stay true (people who write without a label reach
none of the person's identities), and Make default is offered on any
identity that is on. Unlike a profile with no default, a record names
the way back: the endpoint that the list named the default. So its
snackbar has Undo, `ConfirmDefaultSet` with its action, and with one
identity `ConfirmDefaultSetOne` with Undo; the Undo makes that
endpoint, by its EndpointId, the default again, and the snackbar
names no identity for it. The Undo is withdrawn, its snackbar closed,
as soon as a list that answers no longer holds that endpoint or holds
it turned off, as it is when a previous default that is an identity
is turned off or removed. Nothing on these screens names the route:
the client shows none of the profile's own routes anywhere.
**Left out deliberately:** a line saying that people who write
without a label now reach that route. Whether the person may take the
default from a route at all is architect-cto's (asked in the same
QUESTION); if they rule that Make default is not offered then, this
paragraph is revised and acceptance 25's run with it.

**Which identities can be removed.** An identity is an endpoint the
person holds as one: the first identity, the profile's authored `human`
endpoint (`human-client-ui.md` §2 step 4), or one the client added (the
overlay's `added` member, which only Add an identity writes); any other
configured endpoint, an agent's included, is a route and never an
identity (ADR-0061 d. 1). Only an added identity can be removed. The
first is never removed; it can be turned off instead (below).

**Remove this identity**, on an added identity, is not offered on the
default identity (the page says `IdentityRemoveDefault`: make another
identity the default first), nor when removing it would leave no
identity turned on, on either platform (the rules above; the embedded
runtime needs one to lease, and the desktop's composed profile asks for
one, ADR-0061 d. 7). Elsewhere it opens a confirmation
dialog, `IdentityRemoveTitle` naming the identity, listing what goes
(`IdentityRemoveLoses`: its conversations and their messages, unread,
kept and waiting to be sent; its contacts; its card; and that people
who write to this identity are no longer reached). Messages waiting to
be sent are deleted and tried no further; when any of them was already
tried, so that it may have reached its recipient (RETENTION.md's
`may_have_reached`), the list says so with their number
(`IdentityRemoveMayHaveReached`), since deleting it does not take it
back. The endpoint is deleted from the overlay, so its label is free:
the dialog's last line, `IdentityRemoveLabel`, says that a new identity
may take that label later, and that whoever had this identity as a
contact would then reach the new one, under the contact they saved for
this one, until they accept its card — the one moment the person can
weigh that, since Add an identity cannot tell a freed label from a new
one. A removed identity is gone: it is no longer listed, counted among
the identities held or against the limit, offered in the switcher or
able to come in front. Then **Cancel**
(default focus) and **Remove** (`IdentityRemoveConfirm`, filled in
`error`). Enter on the initial focus cancels; Escape and Back cancel.
Remove has no Undo (ADR-0061 d. 7): the endpoint and every row under it
go together. Where it lands, by what is left:

- **Two or more identities remain**: the list returns, focus on the
  next row, else the previous, and the snackbar `ConfirmIdentityRemoved`
  ("{identity} removed", no Undo). When the removed identity was in
  front, the default comes in front (§5.7.3's act 4) and the one
  snackbar is `ConfirmIdentityRemovedSwitched`, naming both the removed
  identity and the one now in use, in place of the switch's own, which
  could offer Switch back to nothing; focus follows the list's rule,
  not the switch's.
- **One identity remains**: there is no list any more (§5.1), so the
  app shows Chats of the remaining identity, without the switch or any
  "As" line (§5.7), focus on Chats' title, and `ConfirmIdentityRemoved`
  names the removed identity; nothing names the remaining one, since
  with one identity it is shown only where asked for (ADR-0061 d. 3).

**Turn off this identity** (`TurnOffIdentity`), in the overflow of the
first identity's page in place of Remove, with two or more identities
held, offered once another identity is turned on and not on the default
(the rules above) (ADR-0061 d. 7). It runs at once,
nothing is deleted: the endpoint is disabled, the identity stays
listed as off (§5.7.6), its conversations, contacts and card stay, and
people who write to it are not reached while it is off. A snackbar
`ConfirmIdentityOff` with Undo (turns it on again); the overflow then
holds **Turn on this identity** (`TurnOnIdentity`), which runs at once
with `ConfirmIdentityOn`. **Turn on** is in the overflow of the page
of any identity that is off, with two or more held, however it came
to be off — the first identity by Turn off or by its replacement
(identity-key §5.4), an added one in the configuration (§5.7.6) —
beside Remove on an added one, so no state leaves the person without it
and `IdentityDefaultNeedsOn` always has a control to follow. The one
exception is a first identity that a replacement's record names with
its second mark unset (identity-key §5.3): one whose replacement is
unfinished, with Finish replacing on its page, and one whose
replacement's result is not known or whose new identity's key is
missing, with Replace or Open {new} on its page as the way on. Its page offers no Turn on, since
finishing the replacement turns it off (ADR-0067 decision 5, A
2026-12-03), and so does not show `IdentityDefaultNeedsOn` either, whose "turn it on
first" would point to an action the page does not offer; for the
same reason its Turn off, offered while it is on, shows
`ConfirmIdentityOff` without Undo (identity-key §5.3 has the rule).
On a first identity whose replacement is finished, a settle of its
record withdraws the Undo of its Turn off, in two ways: a Turn off
whose end starts the settle shows `ConfirmIdentityOff` without Undo,
and a settle that starts while the snackbar shows closes the snackbar
(identity-key §5.4). One identity held and off is not a state the
app's actions reach (the two rules above), and a profile edited into it
outside the app cannot start the runtime, which needs one identity on
to lease (ADR-0061 d. 7): the app then shows its existing start-up
refusal, not this page, so no string here needs a one-identity form
for Turn on. A
kill inside the undo window leaves it off, as said. While an identity
is off, its messages waiting to be sent stay waiting, shown as any
pending message is (`human-client-ui.md` §5), and are tried when it is
turned on again; nothing is sent as another identity. Turning off is
not a switch: when the first identity is in front it stays in front,
readable, its composer saying it cannot send (§5.7.6). Focus stays on
the overflow button.

**When the device refuses.** Make default, Remove, Turn off and Turn on
write the profile's configuration (ADR-0061 d. 2). A refusal or a
failure changes nothing the person sees as done: no snackbar of
success, the page as it was, and `IdentityChangeFailed` in a snackbar
with the text for that action, naming the identity while two or more
are held (with one, Make default's form names none, as nothing shown
with one identity does), and no Undo, since nothing happened. A refused Remove closes its dialog first,
and focus goes to the overflow button of the identity's page
(identities F29). After a refused Make default, Turn off or Turn on,
or a refused Undo of one, focus moves only as "While a change runs",
below, gives for every end of a change. For a refusal, that rule
gives three cases. When focus is on the overflow button or in its
open menu, an open menu closes, and focus goes to the button when the
page, as it was, still has the button, and to the page's title when
the page has no button (as after a refused Undo of a Make default,
identities F31). Focus on the Undo of a snackbar that the
refusal's own snackbar replaces, or on the Switch back of a switch's
snackbar that the refusal's snackbar replaces, goes as "When a
snackbar goes while its Undo has focus", below, gives. Focus anywhere
else stays where it is. One
exception to this paragraph: a Remove that fails after it has taken the
identity's key has changed something. The identity's page shows the
missing key, and the snackbar is `IdentityRemoveUnfinished` or
`IdentityRemoveUnfinishedRows` (identities
§7).

**While a change runs** (rust-ui-dev-02's QUESTION 01a22645, Q-B2).
Make default, Turn off and Turn on, and the Undo of each, run at once,
with no dialog, but each is a call to the device that can wait as long
as the add's wait (identities §6.2) for its answer. From the moment
one is chosen until it ends:

- The menu has closed and focus stays on the overflow button (§9 item
  1's focus table); for an Undo, its snackbar closes as the Undo is
  pressed (§5.7.3) and focus goes to the overflow button. The overflow button
  shows a progress indicator in place of its icon, and its accessible name is `IdentityChanging`
  ("Changing {identity}"; with one identity, its form that names no
  identity), so a screen reader that reads it says the change is under
  way; nothing is announced when it starts. The button still opens
  its menu, and every item in it is shown disabled until the change
  ends.
- On every identity's page, Make default, Turn off, Turn on and Remove
  are shown disabled, and so is the Undo of a snackbar still shown,
  until the change ends: each of them is offered by the two
  rules above, read from the state before the change, so one started
  beside it could leave a default that is off or no identity on.
  The Undo that this rule holds says why it cannot be used in its
  accessible name, never in visible text: `IdentityUndoWaiting`, its
  label first (WCAG 2.2 2.5.3), then that it cannot be used until
  another change ends; its visible label does not change (§11). The
  name has no other form: a snackbar closes when its Undo is pressed
  (§5.7.3, as Material's does), so an Undo is never held by the
  change that a press of that Undo started. Nothing is announced when
  the hold starts, as for the overflow button above: Make default, Turn
  off and Turn on start from the overflow menu, so focus is not on the
  Undo then, and an Undo of one closes its own snackbar as it is
  pressed (§5.7.3), so with one snackbar at a time (§6.2) no Undo is
  shown when that change starts; the name is read when focus reaches
  the Undo. The held Undo keeps its
  place in the Tab order and keeps focus if focus is on the Undo, and
  a press on it sends nothing. The change that holds an Undo is never
  an Undo: no Undo is shown when an Undo starts (above), and none can
  appear while a change runs, since every action on these pages whose
  snackbar has an Undo is disabled until it ends. So when the change
  ends first, each of its four ends below shows a snackbar of its own,
  which replaces the held Undo's snackbar (§6.2, one at a time),
  unless the change's identity left while it ran, in which case the
  end shows none ("When its identity leaves while it runs", below). The
  snackbar can also close first, and the change then ends with no
  snackbar of the held Undo left to replace. The snackbar closes at
  its 2 minutes (message-swipe §6: whatever focus does, it closes
  then), or by anything else that closes
  or replaces a snackbar on that page, such as a settle of a finished
  first identity's record that starts while the change runs
  (identity-key §5.4), a list that answers and withdraws a Make
  default's Undo (above), or a Copy's snackbar (identities §6.2). When
  the closing snackbar's held Undo has focus, focus goes as the
  paragraph "When a snackbar goes while its Undo has focus" gives, after
  the four ends below. Focus is on the Undo only while the person is on
  that identity's page: leaving the page closes its snackbar (§6.2).
- The rest of the app stays as it is: the card's fields and Save,
  Back, the switch and every other screen. Leaving the page does not
  stop the change. It ends where the person then is, its snackbar
  shown on the screen in front, as every snackbar here names the
  identity while two or more are held. When the change ends, focus
  moves in two cases only. If focus is still on the overflow button of
  the identity's page (the page that is shown), or in that button's
  menu (the person can open the menu while the change runs, the first
  bullet), an open menu closes, and focus goes to the button when the
  button is still there, and to the page's title when the button is
  then gone (identities §6.2, F31). The menu closes even when its
  button is still there,
  as a menu whose items change while it is open closes (identities
  F28): the end
  changes what the menu offers (a Turn off done puts Turn on in its
  place), and a menu left open would take the person's next press on
  an item they did not read. If focus is on the Undo, held or not, of a
  snackbar that the end's snackbar replaces, or on the Switch back of a
  switch's snackbar that the end's snackbar replaces, on whichever
  screen is in front,
  focus goes as the paragraph "When a snackbar goes while its Undo has
  focus", below, gives. In every other case, focus stays
  where it is.

It ends in one of four ways:

- **Done**: the device answers that the change is made; as above, with
  its snackbar and, where this section gives one, its Undo. An Undo
  that ends as done shows no snackbar and announces nothing: its own
  snackbar closed as it was pressed (§5.7.3), a done Undo has nothing
  left to offer (no Undo of an Undo), and the state it brings back is
  what the identity's page showed before the change that the Undo
  reverses. What must be said of an Undo is that it did not happen or
  may not have, and its refused and unknown ends below say it with a
  snackbar of their own (Nielsen's heuristic 1, visibility of system
  status, met where the outcome is not what was asked). A done Undo
  with no snackbar is what the build does today
  (`crates/human/ui-model/src/identity_default.rs`, `end_said`). A
  screen reader's user learns that the Undo has ended from the
  overflow button's name, which is no longer `IdentityChanging` when
  it is read. That this is enough is a hypothesis, not tested with
  people; it is shown false if a screen reader's user who pressed an
  Undo is seen looking for whether it worked.
- **Refused**: the device refuses it; "When the device refuses", above.
- **Its answer is lost**: `Internal`, any other error, the connection
  to the device dropping, or no answer within the add's wait. The
  client cannot tell from these whether the change was made (identities §7, D1), so
  it reads the endpoint list back (`admin.endpoints.list`), waiting at
  most the add's wait, as Remove does (identities §7). When the list
  shows the change made (the default on this identity, or the identity
  off or on), it ends as done; when it shows it not made, it ends as
  refused, the page showing what the list says. A configuration left
  ahead of the running device (the desktop's daemon wrote it and could
  not apply it, ADR-0028) is not made in the list that answers and
  may take effect at the device's next start; the next list that
  answers then shows it, with no snackbar. This limit is carried by
  name, as Remove carries it.
- **Unknown**: the list does not answer either. The snackbar is
  `IdentityChangeUnknown`, with the text for that action, naming the
  identity while two or more are held, and no Undo; the page shows
  what it showed before the change; and the next list that answers
  shows what is true, with no snackbar of its own. Focus is as after a
  refusal. **Alternative named:** `IdentityChangeFailed`, as
  rust-ui-dev-02 proposed. Rejected: its "Nothing was changed" may
  then be false, and this section keeps those words for when they are
  true (Nielsen's heuristic 1, visibility of system status).

**When its identity leaves while it runs** (rust-ui-dev-02's QUESTION
01a2ace6). An added identity stops being held when a list that answers
lacks its id, even while its key file is kept (identities §7, "Kept
rows are not a held identity"), and that list can come while a change
of it runs. A change's identity is the one it acts on: for Make
default and Turn on, the identity whose page it was chosen on; for an
Undo of a Make default, the identity it makes the default again. Turn
off is offered only on the first identity, which is always held, so
this never applies to a Turn off or to an Undo of one.

The client reads whether the identity is held once, when the change
ends, after any list read back for a lost answer has answered. When it
is held then, the change ends as above, whatever lists answered while
the change ran. When it is not held then, the change ends with no
snackbar and nothing announced, whichever of the four ends it reaches.
A lost answer whose list read back lacks the identity's id is such an
end, since that list cannot show whether the change was made. The
reasons:

- The person has already seen the identity leave. The identity has
  gone from Your identities, the switcher and the switch, with F22's
  landing and focus (identities §11), and, when the identity was in
  front, with the snackbar that its leaving shows.
- An end's snackbar would claim a state of an identity the person can
  no longer reach. The Undo of a Make default that is done would ask
  for the default that the device already has, and would change
  nothing.
- One snackbar shows at a time (§6.2), so an end's snackbar would
  replace the snackbar that the leaving shows, which says what the
  person can act on (Nielsen's heuristic 1, visibility of system
  status).

What the change did is not lost: when the identity is held again, its
page shows what the list then says, with nothing announced (identities
§7). The end still releases what "While a change runs" held. Make
default, Turn off, Turn on and Remove are offered again on every page
by the rules above, read from the list that the client now holds, and
an Undo that was held is named `Undo` again, with nothing announced.
Focus does not move at this end, since F22 already moved it when the
identity left (§9 item 1's focus table). A snackbar that closed while
the change ran is not shown again: the change's start closes no
snackbar but the one whose Undo was pressed (§5.7.3), and no rule here
brings a closed snackbar back.

That F22's landing when the identity leaves tells the person enough,
with no words after an action of their own when the identity was not
in front, is a hypothesis, not tested with people. It is shown false
if a person in this case looks for whether the change happened, or
chooses it again on another identity.

**When a snackbar goes while its Undo has focus.** On an identity's
page, when a snackbar closes while focus is on its Undo, held or not,
by anything but a press of that Undo (for example: a new snackbar
replaces it; it reaches its 2 minutes; a list answers and withdraws a
Make default's Undo, as above; or a settle withdraws it, as
identity-key §5.4 gives), focus goes to the new snackbar's Undo when
a new snackbar replaces it and has an Undo; else, when the page still
has its overflow button, to that button; else to the page's title
(identities §6.2, F31). The overflow button is chosen before the
title because it follows the snackbar in the Tab order (identities
§11), so focus lands where Tab from the Undo would have taken it.
Leaving the page also closes its snackbar (§6.2); focus then goes
where the way of leaving puts it, not where this rule puts it. On any
other screen, where the snackbar of a change's end replaces a
snackbar whose Undo has focus, focus goes where that screen's own rule
for its snackbar going while its Undo has focus sends it: in a
conversation and on Chats, message-swipe §11 item 21's row "the
snackbar is swiped away or replaced, focus on its Undo"; on a contact
page or the Contacts list, the title of the page shown, as identities
F16 gives for an Undo withdrawn while focused; and on a screen that
has no such rule, the title of the page shown, the same fallback.
**Switch back** is the only action of a switch's snackbar (§5.7.3),
and no screen's rule for an Undo covers Switch back. When that
snackbar goes while focus is on Switch back, by anything but a press
of Switch back (for example replaced by the snackbar of a change's
end, or at its 2 minutes), focus goes to the switch when the screen
shows the switch, as focus does when Continue editing closes the
unsaved-changes dialog that a Switch back opened (§5.7.3): the switch
then names the identity in front, and from the switch the person can
return to the previous identity with one choice. The switch is always
there to take focus: the snackbar shows only on Chats, beside the
switch, and closes when Chats stops being shown (§5.7.3, "Where the
switch's snackbar shows, and when it closes"). When a switch of
identity, or leaving the screen, closes the snackbar, focus goes where
that switch or that way of leaving puts it, not where this rule puts
it.

**The photo.** Add a photo opens Android's Photo Picker (images only,
one item) or the desktop's file dialog filtered to PNG and JPEG. The
client prepares what will be sent from the picked image:

- first turns the pixels upright by the image's own orientation (an
  EXIF Orientation tag, as a camera writes it), since the tag goes with
  the rest of the metadata below and a photo stripped of it unturned
  would arrive sideways;
- then crops the largest centred square and scales it to exactly
  256 × 256 pixels, HUMAN-CHAT.md's bound, which covers the photo's
  largest use, the 96 dp circle on a contact page and in this editor,
  at common densities (252 px on a 420 dpi phone, 192 px on a desktop
  at 2×; a denser screen scales it up a little); every smaller use (the
  40 dp list avatar, the 36 dp app bar) is drawn from it on the
  receiving device. A picture smaller than 256 px a side is sent at its
  own size, never enlarged. (The owner, 2026-10-21: "my advice for the
  contact image is to resize exactly to the use we do before sending
  it over transport base64 encoded", read as one fixed size and
  confirmed; until then this scaled to at most 256 and stepped down to
  192 and 128 px.) It lays any transparency over plain white and
  encodes it as JPEG, always, with the encoder's chroma subsampling, at
  the highest quality from 90 down to 20 that fits 24,576 bytes
  (HUMAN-CHAT.md). Subsampling is not a rule of this design: every
  decoder reads every subsampling, so the choice is the encoder's.
  Today the image crate's encoder uses 4:4:4, the only subsampling it
  offers; an encoder that offers 4:2:0, if one is adopted later, would
  use 4:2:0 (architect-cto's DECISION 01a173ac, 2026-10-25). At 4:4:4,
  with the image crate 0.25.10 and this preparation, rust-ui-dev-02
  measured seven photographs (from 850 × 772 to 3024 × 4032 pixels
  before preparation) on 2026-10-25: the preparation chose quality 85
  to 90 for them, and the prepared photographs were 13,123 to 24,555
  bytes (recorded in `crates/human/app-core/src/card_photo.rs` at
  4df2fa26, which #449 brought to main;
  `card_photo.rs` names neither the seven photographs nor the generator
  of the noise square that it also measures, below). So with
  today's encoder a camera photograph fits far above quality 50. An
  earlier run at 4:2:0, which recorded neither the photographs nor the
  encoder, found that all 15 photographs at 256 px fit at quality 50,
  and that the largest of them was 17,405 bytes. The lower qualities
  are for a picture of fine texture or noise, which at 256 px can
  exceed the bound at quality 50. The noise is a 256 × 256 RGB square
  whose every channel byte is random. Measured at 4:2:0 with
  libjpeg-turbo through Pillow, with Huffman optimisation off, the
  square was 27,478 bytes at quality 50, 23,260 at 40 and 13,620 at 20;
  #447's review reproduced this measurement byte for byte, with the
  square's bytes from Python's `random.seed(1)`. Measured at 4:4:4 with
  the image crate 0.25.10, with the square's bytes from xorshift64
  (shifts 13, 7 and 17, seed 0x9E3779B97F4A7C15, the state stepped
  before each byte, each byte taken from bits 24 to 31 of the state,
  in row-major RGB order), the square was 56,257 bytes at quality 50,
  47,920 at 40, 24,967 at 22, 23,340 at 21 and 21,626 at 20, so at
  4:4:4 such a picture fits only at quality 21 or below. In
  rust-ui-dev-02's record in `card_photo.rs`, also at 4:4:4 with the
  image crate, the preparation chooses quality 21 for their own noise
  square too (55,940 bytes at quality 50, 47,781 at 40 and
  21,616 at 20). No record says that all the squares come from one generator, so
  these sets of figures cannot be read as one picture measured at two
  subsamplings. So the picture keeps its pixel size (256 × 256, or
  its own smaller square), and the quality is what goes down. An image
  that still does not fit at 20 is unusable (below). JPEG always,
  because a lossless PNG of a photograph seldom fits and has no
  quality to lower.
  The bytes go into the card as HUMAN-CHAT.md's base64, which the
  client never re-encodes in transit;
- the preview shows the prepared bytes, decoded, not the original, so
  the person sees exactly what a counterparty will see;
- the prepared image carries nothing but the picture: no EXIF, no
  location, no camera data, no thumbnail, no file name: the sender
  strips every metadata block before the photo enters the card
  (architect-cto's answer to §12 A3, a rule of HUMAN-CHAT.md §Contact
  card from their next records PR);
- an image that cannot be read or prepared leaves the card as it was
  and shows `PhotoUnusable` under the circle.

Preparing can take a moment on a phone: the circle shows a progress
indicator, and Save waits for the preparation to end, unless Remove
photo cancels the preparation (below); a Save chosen while it runs is
as "While Save runs" says, above. Choosing the crop is deliberately left
out (§11).

**Focus and speech in the photo step** (rust-ui-dev-02's QUESTION
01a17307, 2026-10-25), on both platforms:

- When the Photo Picker or the file dialog closes, whether a picture
  was chosen or not, focus is on the button that opened it (Add a
  photo, or Change photo). A cancel changes nothing and announces
  nothing.
- While a picture is being prepared, the circle's accessible label is
  `CardPhotoPreparing`, and the progress indicator inside it is not
  a separate stop. The start is not announced: the person has just
  chosen, and focus is on the button. The buttons stay as they were
  before the choice and stay usable; a picture chosen while another
  is being prepared replaces the one being prepared, and only the
  last one chosen is shown. During the preparation, Remove photo is
  offered whenever the button was offered before the person chose the
  picture, that is, whenever the circle showed a photo before that
  choice, whether that photo was saved or not. (During the
  preparation, the circle shows the progress indicator instead.)
  Remove photo cancels the preparation: the picture being prepared
  is dropped, nothing is shown or announced when it would have been
  ready, and Save does not wait for it; then Remove photo does what
  the item **Remove photo in this editor** below says.
- When the photo is prepared, the circle shows the photo, and the
  circle's label is `CardPhotoLabel`; focus stays on the same button, which now reads
  Change photo, with Remove photo after it. `PhotoAdded` is announced
  once through the live region, because the result changes a part of
  the page that does not have focus (WCAG 2.2 SC 4.1.3, status messages).
- When the picture cannot be used, `PhotoUnusable` shows under the
  circle and is announced once through the live region (found while
  Save waits for it, or while the line above Save was left by a Save
  the photo stopped, `CardNotSavedPhoto` is announced in its place, "While
  Save runs", above); focus stays
  on the button, so the person can choose another at once. The line
  is read after the circle in the reading order and is not a stop of
  its own. It goes when another picture is chosen or the photo is
  removed.
- **Remove photo in this editor is an unsaved change**, like a chosen
  photo: nothing is written until Save, so there is no snackbar
  and no Undo. To undo the removal, the person uses the `CardDiscardChanges` dialog
  that Back opens, or chooses a photo again. The circle shows the initials, its label
  becomes `CardPhotoNone`, and focus goes to Add a photo, which
  replaces Change photo and Remove photo; nothing is announced,
  since the button that takes focus says there is no photo. The
  contact page's Remove photo (§6.3) is different: that page has no
  Save, so Remove photo there removes the photo at once, with an
  Undo.
- Whether the editor holds unsaved changes is judged against the saved
  card: a photo added and then removed before Save, on a card saved
  with no photo, is no change, and Back closes the editor without the
  `CardDiscardChanges` dialog.

### 5.3 Share a card

Entry: **Share a card** in a direct conversation's overflow, or the
offer in an empty conversation (below).

There is nothing to choose: the card sent is the card of the identity
the conversation speaks as (ADR-0059 d. 2 (ii), ADR-0061 d. 3), which is
the identity in front (§5.7). But a disclosure has no undo, so Share
first shows what goes. The share sheet is one component: a dialog,
centred, over a scrim, on every layout; Back (Android), Escape and a
tap on the scrim close it. While it is up, nothing beneath the scrim
responds to any input: a pointer, a key, or a screen reader's action on
an element beneath the scrim, such as a conversation row's default
action. (rust-ui-dev-02 found, by reading the code, that this action
could be reached under the scrim, REPLY 01a293cb; they fix it on a job
of their own, as a rule for every sheet and dialog.) It is a dialog, not a bottom sheet, because
it asks for a decision whose effect cannot be undone, and Material
uses a dialog for such a decision; the switcher (§5.7.1), a list of
choices, stays a bottom sheet on a narrow layout. (Revised for
question 3 of rust-ui-dev-02's QUESTION 01a27c5d: this note first
asked for a bottom sheet with a drag handle on a narrow layout, which
no build had.) It holds:

- title `ShareCardTitle`, with the conversation's title in it ("Share
  your card with {title}"), so the person sees who gets it;
- with two or more identities held, the line `ShareCardAs` ("as
  {identity}"), the identity's avatar beside it, so the person sees which
  identity's card this is before it goes;
- **What {title} will see** (`ShareCardPreview`): the card's photo and
  name and family name, as the counterparty's client will show them
  after they accept;
- the note, only while the sheet offers a primary that sends the card,
  saying what that primary sends: `ShareCardNote` when the photo goes
  (the counterparty will see this name and photo, and can save them; a
  card cannot be removed from their device once it arrives), and
  `ShareCardNoteNoPhoto` when no photo goes (the card has none, or the
  primary is Share without the photo, below); `ShareCardNoteNoPhoto`
  says the same as `ShareCardNote`, of the name alone. Whether the photo
  goes is decided as it is for `ShareCardPreviewSpokenPhoto` and
  `ShareCardPreviewSpoken` (§8). A sheet whose primary sends nothing
  (No name yet, below; identity-key §4.3) or that offers no primary
  (when even the card without its photo does not fit, below) shows no
  note, since it sends nothing;
- actions: **Cancel** (`Cancel`), **Edit your card** (`EditCard`, a text
  button, which opens §5.2 for this identity and returns to the sheet)
  and **Share** (`ShareCardAction`), filled, at the end. They are
  stacked as the proposal's actions are (§5.4), for the same reasons.
  At every width and text scale, each action is on a line of its own,
  the full width of the dialog, from top to bottom in the order Cancel,
  Edit your card, the primary, so that the reading order, the Tab order
  and the visual order are the same.
  (Added 2026-12-16 for rust-ui-dev-02's QUESTION 01a27ef4: three
  labels do not fit side by side at 360 px and 200 % text.)

**No name yet** (the identity's card is in the state §5.7.6 calls No
name yet): the preview is replaced by `ShareCardNoName` and the primary
becomes **Add your name** (`CreateCard`), which opens §5.2 for this
identity. Edit your card is not offered: it opens the same page
(identity-key §4.3 drops it for the same reason). A valid Save on that
page returns to the sheet with the preview filled, whatever name was
saved, the route label included (§5.7.6); Back on that page returns to
the sheet unchanged. After either, focus follows §5.2's rule for a
page opened from the sheet.

**Too large for this profile.** When the card with its photo is
over the profile's effective payload limit (HUMAN-CHAT.md: the client
offers to send it without the photo), the sheet knows it before any
send: the preview shows the initials instead of the photo, the line
`ShareCardNoPhoto` says the photo cannot be sent in this conversation,
and the primary reads **Share without the photo**
(`ShareCardWithoutPhoto`). If even that does not fit (only a profile
limit below a name's size could do this), the primary is not offered and
`ShareCardTooLarge` says so, in place of `ShareCardNoPhoto`, which it
makes unnecessary. The preview stays, with the initials, so the person
still sees which card cannot be sent. Cancel and Edit your card stay;
Edit your card is the only way to make the card smaller.

**Focus when the sheet opens.** The sheet opens with focus on
**Cancel** whenever its primary would send the card (Share, Share
without the photo) or the sheet offers no primary
(`ShareCardTooLarge`). The person came to the sheet to see what will
be sent, and a disclosure has no undo: if the key press that opened
the sheet is held down or pressed twice, that key press must land on
Cancel, never on a control that sends, just as Remove's dialog opens on
Cancel (§5.2).
When the primary sends nothing and only opens a page (**Add your
name** in this specification, **Open your card** in identity-key
§4.3), the sheet opens with focus on that primary, because the card
cannot be shared until the person completes the step on the page that
the primary opens. Edit your card, where the sheet offers it, is
optional: the card can be shared without it. (Revised 2026-12-16: this note first
named Share as where focus is when the sheet opens, which put sending
the card one key press away from the overflow.)

**After Share.** Once Share has made the card's row, the sheet closes
(the next item, "While Share runs, and a Share that sends nothing",
says what the sheet shows until then, and what it shows when Share
makes no row), focus returns to the control that opened it (the
overflow button, or the offer's Share a card button, which the new row
replaces, so then the conversation's header title),
never to the composer, which would open the keyboard unasked
(message-swipe §7's reason); and the card appears
at the end of the conversation as **one's own card row** (§5.5) with
the status of any outbound message: Sending, then Accepted by remote
transport, or Not sent with Retry and Cancel (`human-client-ui.md` §5,
§6). It leaves from the conversation's identity's lease, as everything
the conversation sends does (ADR-0061 d. 3). It is pending outbound
under RETENTION.md like a text message: it
survives a restart until terminal, and Cancel with its Undo behaves as
for text (§6's cancel rule, the same record restored). The
conversation's `card_shared_at` is set when the card's row reaches
Accepted by remote transport — the strongest evidence the client has
that the counterparty's client holds it (`human-client-ui.md` §3: "that
the card was shared and when"; §5: never "read"). A card that is
cancelled or never accepted leaves the previous value; Details follows
the stored value only. No
snackbar: the row is the confirmation, and there is no undo of a
disclosure, which is why the sheet shows the preview first.

**While Share runs, and a Share that sends nothing** (j343, for
rust-ui-dev-02's QUESTION 01a2801b, from #931's review F1). Here
"Share" means whichever primary sends the card, Share or Share without
the photo. The rule this item keeps is that the sheet closes only once
the card's row exists. So a person who sees the sheet close also sees
the row. A Share that sent nothing is reported on the sheet, where
the person made the decision, and never only in the log (heuristic 1,
visibility of system status; heuristic 9, recovery).

- **While Share runs.** This lasts from the moment Share is chosen
  until the client answers, either that the row is made or that
  nothing was sent. During that time the sheet stays open and
  unchanged. Activating Share a second time on the same sheet does
  nothing (for Share chosen on a sheet over another conversation, see
  "One Share at a time in an identity", below). Cancel and
  Edit your card stay shown but cannot be used, and Tab does not reach
  them. Back (Android), Escape and a tap on the scrim do nothing, so
  the sheet never closes before the person has seen the answer. Focus
  stays where it was. If no answer has come 400 ms after Share was
  chosen, Share shows a progress indicator in place of its label, and
  its accessible name becomes `ShareCardSending`, until the answer
  comes. A faster answer shows no indicator, so a share that finishes
  at once does not flash one. Once the indicator shows, it stays until
  the answer. No minimum time on screen is set for it (§11).
  (Hypothesis, 400 ms: Share's work is local, made of the card's
  encoding and the store's durable write; the signature is made in
  memory and has no wait (rust-ui-dev-02, REPLY 01a28025, correcting
  01a2801d). The hypothesis is falsified, and the threshold is moved,
  if rust-ui-dev-02's timing on the A40, made when they build this, puts
  ordinary shares near 400 ms, where some would flash the indicator.)
  The wait is bounded, as §5.2 specifies Save's ("While Save runs"),
  and for the same reason. The sheet's controls are held while Share
  runs, so an unbounded wait would leave the person with no way out. A
  Share whose work has not started 5 seconds after it was chosen is
  dropped from the facade's queue before it writes anything. That
  Share then ends as a Share that sent nothing. The queue keeps the
  bound, never a timer in the sheet, which could fire while the row is
  still being written. (rust-ui-dev-02 builds the bound from the time
  of the press, which the command carries, as the bound on identity
  changes is built (REPLY 01a28025). Save's bound is built in the
  same way, by the facade's queue, as rust-ui-dev-02 reported in
  QUESTION 01a28d7e; when this item was first written, it was not.)
  Once the work has started, it ends
  when the store answers. The work's waits are then the store's busy
  timeout (5 s, while another connection holds the store file's lock)
  and the durable write, which no software bound can cut without
  leaving the outcome unknown. So the controls stay held for at most
  about 10 seconds, plus the time one write takes.
- **A Share that made the row** ends as "After Share" says, above.
- **A Share that sent nothing** makes no row, whatever the cause, and
  the sheet stays open. Causes include a card that no longer fits in
  the form that was confirmed, a write the store refused, an identity
  key that is no longer open, a card the client cannot build, a route
  the client no longer sends on, and the 5 s bound. Before the sheet
  is drawn again, the card's state is measured again, including whether
  the card fits. The sheet then shows the form that
  state gives. For example, a card that no longer fits with its photo
  now offers Share without the photo; a card that fits in no form
  shows `ShareCardTooLarge` and no primary (the forms above); and a
  key that is no longer open gives identity-key §4.3's state.
  The line `ShareCardNotSent` shows above the actions, in `error`, and
  focus moves to it, so the desktop screen reader reads it there. No
  live announcement is made, as for `CardNotSaved` (§5.2). When the
  form now shown differs from the form in which Share was chosen (the
  primary changed or is gone, the preview lost its photo, or another
  state replaced the preview), the line is `ShareCardNotSentChanged`
  instead. It says that the card was not sent and that what can be
  shared in this conversation has changed. The sheet shows the new
  form. The choice between the two lines is the only way the sheet
  tells the causes apart, and it tells them apart by a change the
  person can see, because the client gives one answer for all
  causes. When the cause is the store, `StorageDegraded` already names
  it once, as it does everywhere.
  The line and the new form are drawn together, from one answer, so
  the line never shows with a form that the new measurement is about
  to replace. Focus goes to the line and never to the primary, so that
  a key held down, or pressed a second time, after Share never sends
  the card in a form the person has not seen ("Focus when the sheet
  opens" gives the reason). The person goes on with the controls the
  sheet now offers: Share again, when the cause has passed (a store
  that refused the write, for example); Edit your card, when the card
  itself is the cause (the editor's Save accepts only a card within
  the limits a share is built for); Open your card in identity-key
  §4.3's state; or Cancel, which is the only way on when the cause
  does not pass.
- **The line above the actions** is a single line, `ShareCardNotSent`
  or `ShareCardNotSentChanged`. It stays until the next Share starts or
  the sheet closes. It also stays across a visit to a page the sheet
  opened (Edit your card, Add your name, Open your card), since it
  says only what the most recent Share did. Its text is chosen once,
  when that Share ends, and does not follow later changes to the sheet's
  form: those changes are the person's own (an edit, a key opened),
  made after they had read it. A later Share that sends nothing
  replaces it and never adds a second line.
- **One Share at a time in an identity** (j367, for rust-ui-dev-02's
  QUESTION 01a293c0, from #941's review R2). While a Share of an
  identity runs, no second Share of that identity runs. Shares of two
  identities may run at once; each is shown on its own sheet. The
  client keeps the state of one running Share for each identity it
  holds (ui-model's `ShareState`), and that state must outlive a window
  made again, the one event that reaches this case (below): the model
  of the new window knows each identity's running Share, as the hub
  already tells it other facts when it attaches. At #941's merge
  (13cacca0d) it does not: on Android each attach makes a new model,
  with no running Share (`apps/human-android/src/activity.rs`,
  `ModelSide::new`), while the Share still runs in the service and
  a second Share would be queued after it (`share_asks` in app-core's
  facade; read in the code by the review of #947, not run). Within one
  identity:
  - A sheet opened over the conversation whose Share runs shows that
    Share as "While Share runs" says, and then its ending, as for any
    Share. Focus goes to Share, which cannot be activated again. So a
    person who opens the sheet there again is never offered a second
    Share of a card that may already be on its way. Share shows its
    progress indicator, with the accessible name `ShareCardSending`,
    from the moment this sheet opens, however soon after the press it
    opens: the 400 ms of "While Share runs" are a wait on the sheet on
    which Share was chosen, so that a Share that finishes at once does
    not flash the indicator there, and this sheet did not see the press.
    Focus lands on Share as the sheet opens,
    and no announcement follows, so the name that Share has at that
    moment is the one the screen reader reads: `ShareCardSending` tells
    the person why Enter does nothing, where the label Share would offer
    an action that does not happen. If the Share answers soon after the
    sheet opens, the indicator shows only briefly; the sheet then
    changes anyway, as the Share's ending says. (Revised for
    rust-ui-dev-02's QUESTION 01a296e2, point 1: this sub-bullet did not
    say when the indicator shows on such a sheet.)
  - A sheet opened over another conversation of that identity shows
    its form as usual, with no line; Share is never shown disabled
    (identity-key §4.3 says the same for every state). A Share chosen
    there sends nothing and ends at once, as "A Share that sent
    nothing" says: the line, with focus on it, after the form is
    measured again. That line belongs to this sheet. The line does not
    take the place of the identity's running Share and does not end
    that Share: the client records the line and the running Share side
    by side (at #941's merge it cannot do so: each model holds one
    `ShareState`, which is either running or not sent), and the
    running Share ends as it would have ended without this sheet. Once
    the running Share has ended, Share on that sheet runs as any Share
    does. This sheet does not show the running Share, so it holds no
    change of the screen, with its line or without it: a notification's
    opening, or the switch of a replacement that finishes, is carried
    out at once and, when it takes this sheet's conversation away,
    closes the sheet with its line ("A line holds no change by itself",
    below). **Alternative named:** hold such a change
    while this line shows. Rejected: no other line holds a change that
    arrives while it shows (heuristic 4, consistency), and a hold for
    this line alone would be a rule for a case that only a window made
    again reaches and that lasts no longer than the running Share's
    held controls, about 10 seconds.
  - A Share's ending is told only on a sheet that showed that Share
    running. A sheet opened later over the same conversation shows no
    line for a Share that ended while no sheet showed it (§11).
  The person reaches a second conversation while a Share runs only
  when the sheet has closed before its Share answered and the window
  still shows the identity's conversations. While the sheet is up,
  nothing beneath it acts (above), and a change of the screen that the
  app makes on its own waits as the paragraph that begins "While the
  sheet shows its Share running" says (below). The only
  event found that closes the sheet before its Share answers, while the
  window still shows the identity's conversations, is the window made
  again (the bullet on that event in "When something other than the person's
  action on the sheet closes the sheet"; rust-ui-dev-02's
  REPLY 01a293cb, read in the code). A Share's controls are held
  for at most about 10 seconds ("While Share runs"), so the case lasts
  no longer than that.
  **Alternatives named**, each rejected:
  (a) do not offer Share a card in the identity's other conversations
  while a Share runs: from those conversations the person cannot see
  the running Share, so the offer would disappear, or the item would
  be greyed out, with no reason on the screen (heuristic 1, visibility
  of system status). (b) open the sheet with Share held and a new line
  saying that a card is still being shared: a new state and a new
  string for a case that lasts no more than 10 seconds and that only a
  window made again reaches, as the stop bullet rejects a line for an
  outcome that is not known. (c) hold the second Share until the first
  ends, then run it: the sheet's controls would be held for the rest of
  the first Share and then for the whole second one, longer than the
  bound "While Share runs" gives. (d) the build at #941's head (the second sheet closes as
  Cancel closes it, with no line): a sheet that closes after Share reads
  as a card sent, and this item's rule is that the sheet closes only
  once the row exists. (Hypothesis: a person who sees `ShareCardNotSent`
  on the second sheet chooses Share again and the card goes; falsified if,
  in a test, the person believes the card was sent, or gives up.)
- **A kill while Share runs** leaves what the store has. The card's
  row is written in one transaction, so after a restart there is
  either no row or the row as pending outbound, which the conversation
  then shows with its status (§5.5), like any pending message. The
  sheet showed only progress, so it had said neither that the row was
  made nor that nothing was sent.
- **When something other than the person's action on the sheet
  closes the sheet, or makes its window again** (j359, for
  rust-ui-dev-02's QUESTION 01a28d7e). This item's rule holds whatever
  happens around the sheet: a Share's outcome is told on the sheet.
  The sheet closes once the row exists, or it shows the line. Where
  the app cannot keep the sheet, the conversation's rows are the only
  record, as after a kill.
  The sheet belongs to the conversation it was opened over and is
  never shown over another conversation: when another conversation,
  Chats, or another identity's screen takes that conversation's place,
  the sheet closes, as Cancel closes it. Five events that close the
  sheet or make its window again were found (by rust-ui-dev-02, who read the
  code and did not run it). Four are in the Android code, and none of
  those was found in the desktop's code (the last bullet says why its
  daemon stop is not one). The fifth, a replacement that finishes, is
  in app-core, which both platforms run. They are examples of these rules, not a
  closed list, and the same rules apply to an event found later, on
  either platform.
  While the sheet shows its Share running, every change of the screen
  that the app makes on its own, and that would take the sheet's
  conversation away, waits until the Share answers (j367). The
  events that the app cannot hold are the only ones that do not wait:
  the identity in front leaving the held list, the window made again,
  and the network service stopping (the bullets below). Once the Share answers:
  - after a Share that made the row, the sheet closes as "After Share"
    says, and the change that waited is then carried out, with focus
    where that change puts it;
  - after a Share that sent nothing, the sheet shows the line. The
    change that waited is dropped if the person can make it again
    themselves (a notification, which they can open again). If they
    cannot, it waits until the sheet closes, however it closes, and is carried out then.
  Two changes that wait for the Share are known: the first two bullets
  below, a notification opened while Share runs and a replacement that
  finishes while Share runs.
  A change waits only while the sheet that shows the running Share is
  up. Once that sheet has closed, a change is carried out at once, even
  while that Share still runs (after the window is made again, for
  example). The bullets below say where this does not hold: a
  window made again, which loses a notification opening held behind
  the Share (the bullet on that event); a stop of the network service,
  after which a change may wait for the service; and the identity in
  front leaving the held list while a replacement's switch waits,
  at which the switch is carried out with the leaving, in one change
  (the sub-bullet on that event).
  A line holds no change by itself. While a line shows on a sheet that
  does not show a running Share, whether it is the line of a Share
  that has ended or a line beside another Share ("One Share at a time
  in an identity", above), a change of the screen that the app makes
  on its own is carried out at once, and when it takes the sheet's
  conversation away it closes the sheet with its line, as Cancel
  closes it. Only a change that already waited behind the Share that
  the sheet showed running goes on waiting, after that Share sent
  nothing, until the sheet closes (the paragraph above and the
  bullets below), and while such a switch waits, a notification
  opening made while the line shows is dropped, as "An opening held
  with the switch" says (below). (Written for rust-ui-dev-02's QUESTION 01a296e2,
  point 2, which read the text this way.)
  Beside the two known changes, two more events were looked for and
  not found to overlap a running Share (rust-ui-dev-02's REPLY
  01a293cb, read in the code; not shown to be impossible): Discard of the store, offered only on R and K,
  where no conversation is shown (§7.1); and a Join that opens its
  conversation (the Join's page is modal and does not respond while
  the Join runs). If either is found to overlap, these rules apply to it.
  - *A notification opened while Share runs*: a notification of any
    identity, the identity in front's included. The opening waits
    until Share answers, as an opening waits behind `CardDiscardChanges` (§5.7.3), but nothing is
    asked: the sheet stays as "While Share runs" says, and no
    transition starts. Since Share's controls are held for at most
    about 10 seconds, the opening waits at most that long too. If Share
    made the row, the sheet closes as "After Share" says, and the
    opening is then carried out as if the person had opened the
    notification at the moment Share answered (§5.7.5, with the transition when the
    notification is another identity's), unless a replacement's switch
    waits behind the same Share ("An opening held with the switch",
    below). Focus goes where the opening
    puts it (§9 item 1's table), not where "After Share" puts it. If
    Share sent nothing, the opening is dropped. The sheet shows what
    "A Share that sent nothing" says, and the person finds the
    notification's news in its identity's Chats, as
    after Continue editing (§5.7.3). The reason: the line is the only
    place where the person learns that the card was not sent. A switch
    would close the sheet, and the line with it, since a switch closes
    whatever is shown of one identity (§5.7.3), and a message about one
    identity's Share shown on another identity's screen is what
    ADR-0061 d. 9 forbids. Dropping the
    opening costs the person a step through Chats, and the line, which
    they then see, says why nothing else happened. (Hypothesis: a person
    who sees the line understands that the notification did not open;
    falsified if, in a test, a person opens the notification again
    and expects it to show something this time, or says the app
    ignored it.) When the sheet closes before Share answers, at any
    event below that closes it except the window made again (a
    service stop, or the identity in front leaving the held list, for
    example), the opening is carried out as if the person had opened
    the notification at the moment the sheet closed, except where a
    replacement's switch waits behind the same Share and is carried out
    (the bullet on that event, "An opening held with the switch"). In a stopped
    window, the opening is then carried out as any opening of that window is,
    and never waits longer than such an opening
    (`ViewSide::notice_open_ready` in `crates/human/android-platform`,
    read in the code, not run). It is therefore carried out at once after the
    screen lock's stop (the stop bullet, below), since the window then
    shows again what it showed before the stop, and still knows its
    identities; after any other stop, the opening waits until the
    service runs again and the window knows the identities. (Revised for
    rust-ui-dev-02's QUESTION 01a29128, point 1: these sentences first
    said that the opening waits for the service at every stop, but no
    opening waits for it after the screen lock's stop.) The
    reason for dropping the opening after a Share that sent nothing
    does not hold once the sheet has closed: no line is left that the
    opening would hide. In a window made again, the opening is
    lost (the bullet on that event, below). (Revised for rust-ui-dev-02's
    QUESTION 01a28fff, point C: they proposed dropping the opening when
    the sheet closes before Share answers too.) A notification
    opened while the line shows, or before any Share was chosen, or
    while a Share runs and no sheet shows it (after the window is made
    again), is carried out at once as §5.7.5 says, except while a
    replacement's switch waits for the sheet to close ("An opening held
    with the switch", below). The sheet closes when the
    opening takes the sheet's conversation away (Chats of the identity
    in front in its place on a narrow layout, or another identity), and
    the line is removed with the sheet: the person has already seen the
    line.
  - *A replacement that finishes while Share runs* (j367), on either
    platform. While Replace (identity-key §5.3) runs, the person can
    leave its page and use the rest of the app (rust-ui-dev-02's
    REPLY 01a293cb, read in the code), so a Share may be running when
    the replacement finishes. Its result, the switch to
    the new identity with `KeyReplaced` on that identity's card page
    (identity-key §5.4), waits until the Share answers. After a Share
    that made the row, the sheet closes, and the switch is then carried
    out, with focus on `KeyReplaced`, as identity-key §5.4 puts it.
    After a Share that sent nothing, the line shows, and the switch,
    which waited behind that Share, waits on until the sheet closes,
    whatever closes it (a replacement that finishes while a line shows
    on a sheet that shows no running Share does not wait: "A line holds
    no change by itself", above): the person
    (Cancel, Back, Escape, a tap on the scrim, or a later Share that
    made the row), or one of the events below. Whatever closes the
    sheet, the switch is carried out only if its new identity is still
    held. The switch is carried out at the moment the sheet closes,
    except where a sub-bullet below says when. The switch is never dropped by
    the wait: `KeyReplaced` is shown only with this switch and is not
    stored, so the person could not get it back, whereas waiting only
    leaves them on the sheet they are already looking at.
    **An opening held with the switch** (architect-cto-01's REPLY
    01a295ac-e396, ruling (c), and REPLY 01a295af-ed2e): whenever a
    notification opening and this switch come to be carried out at
    the same moment, and the switch is carried out, the opening is
    dropped at that moment and not before. The opening can be of any
    identity, the old identity included. The rule covers an opening
    held behind the same Share ("A notification opened while Share
    runs", above),
    wherever the switch is carried out: at the sheet's close, with the
    leaving of the identity in front, or once the service runs again
    after a stop. It also covers an opening made after the sheet
    closed, while the switch waits for the service: that opening waits
    for the service too. And it covers an opening made
    while the line shows and the switch waits for the sheet to close:
    that opening would close the sheet, and the close releases the
    switch at the same moment, so the opening is dropped, the sheet
    closes, and the switch is carried out. Where the switch is not carried
    out, because its new identity is no longer held, the opening is
    carried out as "A notification opened while Share runs" says
    (above). The person finds a dropped opening's news in its
    identity's Chats, as after a Share that sent nothing, except for an
    opening of an added old identity: the replacement removed that old
    identity, and the old identity took its notification with it
    (identity-key §5.3 step 5;
    identities §9). A first identity that was replaced is turned off
    and keeps its notification and its conversations (§5.2), so the
    person finds the news of a dropped opening of that identity in its
    Chats, as for any other identity. The reason is the one above: the person can still reach
    what the notification was for (except for the notification of an
    added old identity), but cannot get `KeyReplaced` back. Carrying
    out the switch and then the opening would show `KeyReplaced` and
    leave it in the same moment; carrying out the opening and then the
    switch would add a switch after the person's own act, which
    ADR-0061 decision 9 does not allow. **Hypothesis:** a person who
    opened a notification and meets `KeyReplaced` instead understands
    that the replacement took the place of the opening; falsified if,
    in a test, the person says the app ignored the notification, or,
    for a notification of an identity other than an added old one, does
    not find its news in Chats. An opening made after the switch
    has been carried out is an ordinary opening (§5.7.5), carried out
    at once, and it leaves `KeyReplaced`'s page as any act of the
    person's does.
    (rust-ui-dev-02 found this switch in the code, `replaced_now` in
    `crates/human/app-core`, which today switches with no regard for
    a running Share; what happens to the Share at that switch was not
    traced, REPLY 01a293cb.) Where the app cannot keep the sheet:
    - a window made again, while the switch waits, carries the switch
      to the new window, as it carries the running Share ("One Share
      at a time in an identity", above). The new window shows no
      sheet, so the switch is carried out at once there, with focus on
      `KeyReplaced`. At #941's merge the switch is kept in the window's
      model (`replaced_owed` in app-core's `ModelSide`) and is lost
      with that model;
    - a stop of the network service, while the switch waits, closes
      the sheet, and the switch is then carried out in the same way as
      a notification opening held behind the Share at a stop (the
      bullet on a notification, above): at once after the screen
      lock's stop, since the window then shows its model again; after
      any other stop, once the service runs again and the window knows
      its identities. Either way, the switch is carried out only if
      its new identity is still held, with focus on `KeyReplaced`. The
      switch can wait for as long as the sheet that shows the line is
      up, with no bound, so a stop must not lose it. At #941's merge,
      a stop carries a held opening to the next model, but not the
      switch (`crates/human/android-platform`'s `ViewSide` takes the
      held opening, but not the switch, from the model it sets aside,
      through `ModelSide::take_opening_owed`; read in the code, not
      run);
    - when the identity in front leaves the held list while the switch
      waits (identities §7's last item: the device's list no longer
      names it and its key path holds no key file), while the Share runs
      or while the line shows: the sheet closes, and the app goes from
      the identity that left straight to the replacement's new identity,
      as `architecture/clients/human/STATE.md` says of that taking (A
      2026-12-20; architect-cto-01's REPLY 01a29514-b929, ruling (a)):
      in one change, with the default never in front between and so
      never named as the identity in use, and with the waiting switch
      spent, so that nothing later (a sheet closing, a stop, a window
      made again) carries it out a second time. This is the case of a
      leaving while the sheet is up; a leaving first seen at the start
      after a stop ends in the same place (the end of this sub-bullet). The person sees the
      switch's own result: the new identity's card page, with focus on `KeyReplaced`, as identity-key
      §5.4 puts it, and not the landing that identities §7 gives where
      no switch waits (the other cases of that design's F22). The
      outcome of the Share is not told, as the next bullet says. The
      identity that left is told by `ConfirmIdentityRemoved`, naming it,
      however many identities remain; the snackbar takes no focus and is
      announced once, after `KeyReplaced`, as identity-key's focus table
      has it for `IdentityRemoveUnfinishedRows` when that snackbar is
      shown with `KeyReplaced`. The person was looking at a conversation
      of the identity that left, and that conversation has gone with it
      (Nielsen's heuristic 1, visibility of system status). `ConfirmIdentityRemovedSwitched` is not shown: the
      {front} that identities §7 gives it is the default, which is not
      in front, and naming the new identity there would say again what
      `KeyReplaced`, focused, has just said. Where the new
      identity is no longer held at that taking, the switch is not
      carried out (the sub-bullet on a stop, above: "only if its new
      identity is still held"), and the leaving is as identities §7
      says: the default comes in front, else the first, with that
      section's snackbar and landing. **Alternative named:** carry the
      switch out after §7's own change, the default first. Rejected:
      every order of the two tried in #947's review rounds 4 to 6 either
      lost `KeyReplaced`, which is not stored, or showed §7's snackbar
      naming the default as the identity in use while the new identity
      was in front, or closed that snackbar with a switch the person did
      not make, before the person had acted. **Hypothesis:** a person who meets
      `KeyReplaced` with this snackbar reads both, that the replacement
      is done and that the identity named in the snackbar is gone;
      falsified if, in a test, the person takes the snackbar as
      something the replacement did, or looks for that identity in the
      switcher. A leaving first seen at the start after a stop of the
      network service, when the sheet closed at the stop and
      the switch waits for the service (the sub-bullet above), ends in
      the same place: the start puts the new identity in front, the
      default never in front between and never named, and the switch
      carried across the stop finds its new identity in front and shows only
      its result (STATE.md, A 2026-12-20, the start while such a switch
      waits; architect-cto-01's REPLY 01a29542-4c15). The person sees
      what this sub-bullet gives at a leaving while the sheet is up,
      with `ConfirmIdentityRemoved` naming the identity that the window
      had in front before the stop. **The condition for this start**,
      which identities §7 and F22 and identity-key §5.4 point to: the
      start reads the row of the identity last in front, the row names
      the new identity, and the new identity is held (STATE.md, A
      2026-12-20, 1ce013e9e). Where any part of the condition fails,
      the start resolves as any start does (§5.7.3, "When the app
      starts"). Two examples of such a failure are a replacement whose
      write of the row failed and a start that cannot read the row;
      they are examples, not a closed list. The
      switch carried across the stop is then carried out, only where its new
      identity is held, with identity-key §5.4's result: the new identity's card page shows with focus on
      `KeyReplaced`. Before the switch, that start shows what any start
      shows when the identity last in front is gone (§5.7.3, item 5 and
      "When the app starts"): the identity it put in front named on the
      identity switch, its Chats, and no snackbar, so no snackbar names
      the identity that left, and the carried switch has no snackbar to
      close. The person
      learns of the leaving from the switcher, as at any such start.
      This follows rust-ui-dev-02's reading of the code at 59faf50d3
      (REPLY 01a295b1-7567, read, not run): a start has no earlier list
      to record a departure from, so identities §7's snackbars are not
      made there.
      **Alternative named:** `ConfirmIdentityRemoved` naming the
      identity that left, as at a start that meets the condition.
      Rejected: no other start tells that the identity last in front
      has gone (§5.7.3), and a snackbar at this start alone would make two
      starts that look the same to the person say different things
      (heuristic 4, consistency); a start that tells such a leaving would
      be a rule for every start, raised with architect-cto, not this
      note's.
  - *The identity in front leaving the held list*, when its endpoint
    is taken out of the configuration by something other than this
    client (`design/2026-11-04-identities.md` §7). The sheet closes with
    every screen of that identity, and the app shows what that section
    says, with its snackbar, except while a replacement's switch waits
    behind the Share (the last sub-bullet of the bullet above). The outcome of a Share that was running is
    not told: its row, if it was made, belongs to an identity that is
    no longer held, and no screen of that identity is left to tell it
    on. The person is told the larger fact, that the identity is no
    longer held.
  - *The window made again while the same start runs* (Android: the
    Activity ends and is made again, in one of the two ways that
    `design/2026-10-22-add-a-peer.md` §5.1 names). The new window
    lands where that section says, on Chats or Connect, whatever screen
    was shown before: no conversation is shown again, so the
    sheet, which belongs to its conversation, is not shown again either.
    This is a known gap, not a choice made for the sheet: the person
    cannot tell this event from leaving with Home and coming back, and
    after Home they would find the sheet as they left it. The outcome
    of a Share that was running is not told: the row, if it was made,
    is in the conversation, as after a kill. Unless a sheet that the
    person opens again over that Share's conversation shows the Share
    running, only the platform log says that the Share sent nothing. A
    notification opening held behind that Share is lost with the
    window. While that Share still runs, the
    person can open its conversation, or another conversation of the
    same identity, from Chats, and open the sheet there: what that sheet shows is
    "One Share at a time in an identity" (above). Changes of the screen
    that the app makes on its own, and that would take the sheet's
    conversation away (a notification's opening, or the
    switch of a replacement that finishes), are not held while no sheet
    shows the Share. Once a sheet that the person opens again over the
    Share's conversation shows the Share running, those changes are
    held under that sheet until the Share
    answers, as the paragraph that begins "While the sheet shows its
    Share running" says. **Alternative named:** show the
    conversation, and its sheet, again in the new window. Rejected for
    this note: it would change what a made-again window shows for every
    screen, beyond add-a-peer §5.1, and it needs a design of its own
    (§11). (Revised for rust-ui-dev-02's QUESTION 01a28fff: this bullet
    first showed the sheet again as it was, and cited the add form as
    keeping its state across this event. The add form does not: it is
    kept across a service stop, and dropped when the window is made
    again.)
  - *The network service stopping or starting under the sheet*
    (Android: whatever stops it, as `design/2026-11-04-identities.md`
    §6.2 lists the causes for the add form). While the service is not
    running, the window holds no rows and offers nothing that sends
    (`crates/human/android-platform`'s `ViewSide`, from a review's
    finding F3). So the sheet closes at every stop, whether a Share is
    running or not, as Cancel closes it. The line, if it showed, is
    removed with the sheet. Focus goes where the window puts it for the
    screen it shows after the stop, never on the composer. The sheet
    closes at every stop also when it is not on top: when a page the
    sheet opened (Open your card, for example) is in front of it at the
    stop, the sheet closes behind that page, and if the page is still
    shown after the stop, closing the page shows the screen beneath
    without the sheet (rust-ui-dev-02's QUESTION 01a29128, point 2). The outcome
    of a Share running at the stop is not told: the sheet does not show
    `ShareCardNotSent` for that Share, since its row may have been
    written. Once the service runs again, the conversation shows what
    the store holds, as after a kill.
    The sheet closes in the same way at a stop after which the restart
    is refused until the person authenticates, because of the device's
    screen lock (`design/2026-11-05-unlock-policy-pending.md` §11).
    After that stop
    the window shows the conversation again, as it was before the stop,
    but without the sheet; focus is then where the window puts it when
    it shows that conversation again. The app learns that a stop is of
    this kind only once the restart is refused, after the stopped window
    has already been drawn. A rule that kept the sheet only at this
    kind of stop would therefore have to keep showing the sheet at every
    stop until the kind is known, and for that time the sheet would
    offer Share over a stopped window that cannot send. Once the kind
    is known, the sheet would be taken away at a stop of any other
    kind, and at a stop of this kind it would go on showing over the
    conversation once that conversation is shown again. Closing the
    sheet at every stop costs
    the person one step: they open the sheet again, and nothing they
    typed is lost, since the sheet holds no typed input (heuristic:
    error prevention, Nielsen 5; a Share is never offered where it
    cannot be sent). A Share chosen on a sheet while the service is not
    running sends nothing, and ends at once as "A Share that sent
    nothing" says.
    **Alternative named:** keep the conversation, and the sheet over
    it, in every stopped window, as the add form is kept
    (`design/2026-11-04-identities.md` §6.2). Rejected: it would reverse
    that review's decision that a stopped window shows nothing that
    sends, and the add form is kept only because a form's typed input
    is carried across a stop as drafts are. **Alternative named:** keep
    the sheet at the stop after which the restart is refused until the
    person authenticates, and close it at any other stop. Rejected for
    the reason above: when the stop happens, the app cannot yet tell
    which kind it is, and no bound says when it will know.
    **Alternative named:**
    keep the sheet and show a line saying that the outcome is not
    known, as the add form shows `IdentityAddUnknown`. Rejected: it
    would add a state and a string for a case that lasts no longer than
    one Share's work, and the row is written in one transaction, so the
    conversation's rows show whether the card was sent when the service
    next starts.
    (Revised for rust-ui-dev-02's REPLY 01a28d8c: this bullet first
    kept the sheet across every stop, which a stopped window cannot
    show. Revised again for their QUESTION 01a28fff: it then kept the
    sheet at the screen lock's stop when no Share was running.)
  - *The desktop's daemon stopping or starting under the sheet* is not
    one of these events, and the sheet stays (rust-ui-dev-02's reading
    of the desktop's code, QUESTION 01a29128, point 3). The desktop
    window goes on showing the conversation across a daemon stop, so
    the reason the sheet closes at an Android stop, a window that holds
    no rows, does not hold there. A Share running at the stop, or
    chosen while the daemon is not running, ends by its outcome as
    "After Share" says: the sheet closes once the row exists, and
    otherwise the sheet shows the line. The stop rule above follows
    from a principle that is not Android's alone: an event that takes
    the conversation away closes the sheet. The desktop's daemon stop
    is not such an event, because the desktop window goes on showing
    the conversation. A desktop event found later that takes the
    conversation away closes the sheet by the rules at the top of this
    item.

**The offer in an empty conversation.** While a direct conversation
shows no item and no card has been shared in it (both conditions are
set out below), its message area shows,
centred where the empty list is: `ShareCardOffer` (let {title} see your
name instead of a PeerId) and a text button **Share a card**, which opens
the share sheet. "No item" is about what the conversation shows, not
what the store holds: a conversation whose only stored row is a card
that was set aside as damaged shows the offer (start-window §10 item 13b
(e)). The rule also covers everything else the message area shows,
not items alone: while the area shows any line or row that
start-window gives it (a `ReadNotShown` line, an `EarlierUnread` line
or the limit row, for example), the area is not empty and the offer
does not show. The offer shows only once the read that opens the
conversation (start-window §4) has returned its rows and no stored row
of the conversation is older than the rows it returned, so the offer
never shows while that read is still running. Start-window designs no
loading state for that read (its §3; its §12 leaves one out until a
measurement shows that one would be visible) and no failure state for
it, and the offer adds neither: while the read runs, or if it fails,
the area shows what the build showed there before the offer existed,
never the offer. (Revised 2026-12-16: this sentence first pointed at
start-window §4 for what the area shows while the read runs or if it
fails, and §4 defines neither state.) The offer also shows only while
the conversation's `card_shared_at` holds no value: once a card has been
shared in the conversation, the conversation shows no offer when it is
empty again (after a restart, for example), since the offer's text
would ask for what was already done; Share a card stays in the
overflow. The offer is centred on both axes. When the offer is taller
than the area (large text, the on-screen keyboard up), it starts at
the area's top and the area scrolls; Share a card is never cut off or
out of reach. The offer disappears when the area starts to show the
first item, sent or received (a shared card's row included), or
anything else. It shows again whenever the area is empty again and
`card_shared_at` still holds no value: for example after a Decline or
a Dismiss of the only item, or after a Cancel of the only pending
message (one's own card row included). When the offer shows again, it
takes no focus: focus follows the rule of the action that removed the
item (message-swipe §7's removal rule, which puts focus on the header
title when no row is left; §9 item 1's table). The offer is never a
dialog and sends nothing. It has no control that closes it, so the app
stores no flag that keeps the offer hidden. The offer takes no focus
when the conversation opens; in the Tab order it comes after the
header and before the composer. When the offer disappears
because the conversation starts to show an item (one arrives, or an
Undo brings one back), focus goes to the conversation's header title in
two cases. In the first, the offer's button has focus at that moment.
In the second, the share sheet that the offer opened is up at that
moment, and focus goes to the header title when the sheet later closes
without Share. In both cases focus never goes to the composer, which
would open the keyboard unasked (message-swipe §7's reason; §9 item 1's
table).

### 5.4 A received card: the proposal

A received `contact_card` is a row of its own in the conversation, at
its place in time, distinct from a text bubble so that the peer's claim
never looks like a message the app wrote:

- full width of the message column (not a bubble), on
  `surface-container`, 12 dp corners, a 1 dp `outline-variant` border
  (decoration only; the heading says what it is in words);
- a 40 dp neutral avatar: a person glyph on `surface-variant`, the same
  for every proposal, never initials or a colour derived from the claim;
- the heading `CardProposal`: "This peer says they are {name}", the name
  in title medium, isolated (§3), wrapping to at most three lines, then
  ellipsised; the whole name is in the row's accessible description and
  on Details;
- `CardIncludesPhoto` when the card carries one that Accept would
  write: it includes a photo, shown after you accept. It is not shown
  when the contact's photo is a local choice, or the contact has no
  photo by a local choice (§5.4.1), since the person never sees the
  card's photo; the kept line (`CardKeepsPhoto` or `CardKeepsNoPhoto`)
  says so instead;
- **PeerId** (a label of its own, `CardPeerIdLabel`, beside the app's
  existing `OwnPeerId`) and the
  full PeerId under it in the code font, wrapping, selectable, with
  **Copy PeerId** (`CopyPeerId`);
- the **context line**, exactly one of (§5.4.1);
- `CardReceivedAt`, in body small: when the card reached this app,
  "Card received {date} at {time}", `{date}` in the `DateFull` form
  (§10) and `{time}` the time of day as a bubble shows it. This line is
  the row's time, which the paragraph after this list names. It wraps
  rather than being cut, and its `{time}` is never broken across lines
  (the look note's §9, design/2026-10-16-android-look.md);
- `CardGoesAtClose`, in body small: if you do not accept it, it is removed
  when InterWeave stops;
- actions at the end: **Decline** (`Decline`, text button) and **Accept**
  (`Accept`, filled; its label changes by case, §5.4.1), **stacked**:
  each on a line of its own, the full width of the content column,
  Decline above Accept, at every width and every text scale; in case
  S, only Close is shown. A label that does not fit wraps inside its
  button, which grows in height and is never under 48 dp. The buttons are
  stacked at every scale rather than only when they do not fit side by
  side, because the toolkit (Slint 1.18) cannot choose a layout from the
  width of a label's text (rust-ui-dev-02's finding while building the row,
  QUESTION 01a170cb, 2026-10-25), and a translated case label ("Accept
  as a new contact") may not fit beside Decline even at 100 %; one
  layout everywhere also keeps the reading and focus order the same in
  every locale.

The row carries the time (`CardReceivedAt`, above) and the status
words of any received item (Unread, Read) under `human-client-ui.md` §5–§6. It has no Keep: Accept
is how a card is saved, and saving an unanswered claim would add a state
the person cannot use (architect-cto confirmed, §12 A2).

#### 5.4.1 What Accept will do, said before it is done

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs the identity Accept's context line names (§5, N4) where the two differ.

The client compares the card with the store and shows one context line
and one Accept label.

**Same name.** What is compared is the name the card would give the
contact — its `name`, then a space and its `surname` when it has one
(ADR-0059 d. 3's `display_name`) — against each contact's
`display_name`. Three keys are made from each name. Here `skeleton` is
the confusable skeleton of Unicode TS #39 (TS #39's §4), "fold" is full
case folding, and "spaces" means every run of whitespace (any `Zs`
character, a no-break space included, and tabs) collapsed to one space
and trimmed:

- the **case key**: NFKC, then spaces, then fold, then `skeleton`;
- the **shape key**: spaces, then `skeleton`, then fold, then
  `skeleton` again;
- the **compatibility shape key**: NFKC, then the shape key's steps.

Two names are the same when their case keys are equal, **or** their
shape keys are equal, **or** their compatibility shape keys are equal.
Each key is compared only with the same key of the other name. The keys decide only whether the warning shows
and whether titles carry the PeerId (§6.1); they are never displayed
and never stored in place of the name. The reason is the threat
ADR-0059 makes visible: a peer naming itself "Аnna" with a Cyrillic А,
"Anna Rossi" with a no-break space, "Ａnna" in fullwidth letters,
"Βob" with a Greek capital Beta, "ꓮda" with a Lisu letter or "Alſie"
with a long s — each allowed by HUMAN-CHAT.md's name rules — must meet
the same warning as "Anna", "Anna Rossi", "Bob", "Ada" or "Alfie".

Why these keys. TS #39's prototypes are case-sensitive: a capital
lookalike maps to a capital Latin letter (Greek "Β" and Lisu "ꓮ" to
"B" and "A"). Folding first turns such a letter into one that no
longer looks Latin (Greek "Β" folds to "β"), or leaves the letter as it
is, so that its prototype is still a capital (Lisu "ꓮ" has no case).
So the case key misses them; the shape key reads the name as written
and catches them. The shape key alone would miss what the case key
catches: "Ian" and "ian" differ only in case, yet their shape keys
differ, because a capital I looks like a small l and a small i does
not. A match on any one key is enough for the warning, because a missed
lookalike lets a peer pass as a contact, while an extra warning costs
the person one comparison of PeerIds. The rule warns on every pair
that the case key alone warns on. There are two shape keys, one without
NFKC and one with it, because each catches lookalikes that the other
misses.
NFKC rewrites some lookalikes before `skeleton` sees them: long "ſ"
becomes "s", so "Alſie" would be compared as "Alsie"; the shape key
reads "Alſie" as written, and `skeleton` maps "ſ" to "f". Other characters look Latin only after NFKC: a fullwidth digit zero
becomes "0", whose skeleton is "O", so only the compatibility shape
key joins "J０hn" and "John". The rule is not transitive: "Ian" is
the same name as "ian" and as "lan", but "ian" and "lan" are not the
same name. Nothing here needs the rule to be transitive, because the
warning and
§6.1's titles compare one pair of names at a time.

The cost of the shape keys is a few false warnings. Each shape key
folds after `skeleton`, so each joins a capital I, which `skeleton` turns into a
small l, with a capital L, which the fold turns into a small l. "Ian"
and "Lan" are the same name
by this rule though they do not look alike. Such a warning costs the
person one comparison of PeerIds, and the contact is still saved on
Accept.

Evidence (`confusables.txt` of Unicode 16.0.0, SHA-256
95bd0aad6dced5ebc63436f459c06ab21a8d107cd842fb57f5c3a1e91bca8611; the
script and its name list are in PR #438's comment
https://github.com/BlueTeam-OU/InterWeave/pull/438#issuecomment-6395097730,
and the script prints every figure below). A pair is a
source character of the file against one form of its prototype. A
source character counts when its prototype has at least one letter
and is made only of code points that are below U+0250 or are
combining marks. Its forms are the distinct ones among four: the
prototype as listed, in lower case, in upper case, and with its first
letter capital. That gives 3,765 pairs. The case key
alone missed 949 of them. The first fix proposed for this gap
(rust-ui-dev-02's observation), fold, then `skeleton`, then fold,
missed 435, among them "ꓟax" against "Max" (a small m's skeleton is
"rn") and "Βob" against "Bob". The rule above misses 17, each a pair
that `skeleton` itself does not join (such as "ȧ" and "å"). Without
the compatibility shape key, the rule would also miss 45 pairs of a
compatibility character against a Latin form, found by comparing every
code point that NFKC changes with the Latin forms of that code point's
compatibility shape key. In 15 of them the character's NFKC form looks
like the Latin form with its case as written (the fullwidth digit zero
against "O", a circled number twenty against "2O"); the other 30 join
only after the fold, and some of the 30 are false warnings of the I
and L kind above (a circled capital I against "L"). Among 106
common given names, the rule joins only one pair, "Ian" and "Lan", the
false warning above.

| case | context line | Accept label | Accept does |
|---|---|---|---|
| **P** the route is under no contact; another route of the same PeerId is under contact X | `CardSharesDevice`: "This card comes from the same device as your contact {X}." (or `CardSharesDeviceMany`, naming X and the number of other contacts on that PeerId) and, under it, `CardSharesDeviceNote`: a device can hold several identities; you can save this one as a contact of its own | **Accept as a new contact** (`AcceptAsNew`) | creates a contact {name [surname]}, its photo, and the route; X is unchanged, and never gains a second route of one PeerId (ADR-0059 d. 4 (ii), ADR-0061 d. 4) |
| **N** the route is under no contact; no route of its PeerId is under one; no contact has this name | none | **Accept** (`Accept`) | creates a contact {name [surname]}, its photo, and the route |
| **D** the route is under no contact; no route of its PeerId is under one; a contact on another PeerId has the same name | `CardSameName`, in `error`, with a warning icon: "One of your contacts is named {name} and has a different PeerId. Compare the two PeerIds before you accept.", `{name}` being the existing contact's name as stored, so the person sees both spellings; and **Open your contact {name}** (`ShowContact`), which opens that contact's page | **Accept as a new contact** (`AcceptAsNew`) | creates a separate contact; never merges (ADR-0059 d. 4) |
| **U** the route is under contact X; the card differs from X's values and neither is a local edit | `CardUpdates`: "If you accept, your contact {X} is updated." with the values that change named (`CardUpdatesName`, `CardUpdatesPhoto`, `CardUpdatesPhotoRemoved`) | **Update contact** (`UpdateContact`) | writes the card's values to X |
| **E** as U, but a value that differs is a local edit | `CardKeepsEdit`: "You named this contact {X} yourself. That name stays." (and/or a photo line: `CardKeepsPhoto` when X holds a photo the person chose, `CardKeepsNoPhoto` when the card carries a photo and the person removed X's photo), and, for each value that Accept writes, that value's change line as in case U (`CardUpdatesName`, `CardUpdatesPhoto`, `CardUpdatesPhotoRemoved`) | **Update contact** if any value would change, else see S | writes only the values not locally edited |
| **S** the route is under X and the card changes nothing | `CardSame`: "This card matches your contact {X}." when the card's name is X's name, character for character (not by the same-name rule), and neither the card nor X has a photo; otherwise, when the card differs only in values that are local choices, the kept lines of case E in its place (`CardKeepsEdit`, `CardKeepsPhoto`, `CardKeepsNoPhoto`), never `CardSame` | **Close** (`Close`) in place of Accept; Decline is not shown | removes the row from the session, as Decline does, without a snackbar |

Every contact compared here is a contact of the identity the
conversation speaks as, which is the identity in front; another
identity's contacts are never read for a case, a warning or a link
(ADR-0061 d. 9), and the same counterparty saved under two identities
is two contacts (d. 4).

When a line names one contact and more than one contact matches (X in
case P's `CardSharesDevice` and `CardSharesDeviceMany`, and the contact
that `CardSameName` and its Open your contact link name), the line
names the first of them in the Contacts list's order (§6.2), read from the store,
whatever the list has loaded (start-window §11). The facts the line
states hold for each of them: in case D no route of the card's PeerId
is under any contact, so each contact of that name has a different
PeerId.

The cases are tested in this order: the route under X (S, E, U), then P,
then D, then N. E applies per value (name, photo). A card whose route
is already under X updates X rather than creating a contact, since X is
that identity of that peer; but X being that identity says nothing about
whether it is naming itself as someone else. So **whenever Accept would
write a name** — in case P, and in cases U and E when the name changes
and is not a local edit — and that name is the same name, by the rule
above, as the name of a contact on another PeerId, `CardSameName` is shown too, in `error`, above the
case's own line, naming that contact, with its Open your contact link
(ADR-0059 Security implications: a second contact with an existing name
is shown as such before acceptance). The Accept label stays the case's.
A contact on the same PeerId with the same name is not a lookalike
warning: it is the same device, which case P's line already says, and
their titles are told apart by the route label (§6.1). A photo is a
local choice when the store records that the person, not a card,
decided it on this device (Remove photo, §6.3, records one). Every
other photo is not a local choice, including one whose source the
store did not record. The absence of a photo is a local choice too
when the person made it: Remove photo leaves the contact with no photo
and records that the person chose to have no photo. When the card
carries a photo, and X's photo is a local choice or X has no photo by
a local choice, the card's photo is not used: X keeps the
photo the person chose (`CardKeepsPhoto`) or stays without one
(`CardKeepsNoPhoto`), and `CardIncludesPhoto` is not shown (§5.4).
When the card carries no photo and X holds a photo the person chose,
X keeps that photo in this case too, and the proposal says so with
`CardKeepsPhoto`, so that a case S row shows a line that is true.
(When the card has no photo and X has no photo by a local choice, the
card differs in nothing, and no photo line shows.) `CardKeepsPhoto` is never shown for a contact that has no photo,
since it says that the contact has one (rust-ui-dev-02's finding,
OBSERVATION 01a17304, 2026-10-25). A photo is a
"value that changes" whenever the card carries one and X's photo is not
a local choice, since the client cannot compare a photo it has not
decoded (`CardUpdatesPhoto`). It is one too when the card carries no
photo and X holds a photo that is not a local choice: Accept writes the
card's photo or its absence, so X's photo is removed, and the proposal says so before Accept, with `CardUpdatesPhotoRemoved`.
The later card has no photo, and the person sees a removal before
Accept, as they see a new photo (rust-ui-dev-02's finding on
#433, QUESTION 01a171a0, 2026-10-25). If the card has no photo, and X has no photo or has a photo that the
person chose, no photo changes.

#### 5.4.2 Accept

Runs at once: the contact (and route) is written, and the photo is
decoded only now, with the memory-safe decoder, to the fixed display
size. The proposal row is replaced in place by a short confirmation row
(`CardAccepted`: "You saved {name} as a contact." in cases N, D and P;
`CardUpdated` in cases U and E; each with the name as saved and the new
avatar), so the conversation holds a trace of what
happened in this session. The title and the list take the name (§6.1).

Snackbar with Undo: `ConfirmContactSaved` in cases N, D and P,
`ConfirmContactUpdated` in U and E. Undo is the reverse: a created
contact is deleted with its route; an updated one gets back the values
it had. The proposal row returns,
read, as it was. A kill inside the window leaves the contact saved,
which is what the snackbar said.

Accept is not announced through the live region (§8 Announcements):
focus moves to the confirmation row, whose text is the result. So that
a person who hears the row can still find the Undo, these hold
while the Accept's snackbar is open:

- the confirmation row's accessible description is `CardUndoHint`,
  read after the row's text; it goes when the snackbar closes;
- the snackbar's time waits as message-swipe §6 says for every
  snackbar with an action, its span starting at the confirmation row
  where Accept puts focus: the timeout does not run while focus is
  anywhere from the confirmation row to the snackbar in the reading
  order (the row, any message or control after it, the snackbar), so
  the snackbar does not time out while the person moves focus from
  the row to the Undo that the hint names (within the cap below); it
  starts, in full (message-swipe §6's 6 s, or the platform's longer
  recommendation), when focus leaves that span (to something before
  the row; past the snackbar, to the composer or to the line a
  channel shows in its place, which Tab reaches after the snackbar;
  or out of the conversation's content) while the pointer is off the
  snackbar, as message-swipe §6 has it; and it stops again if focus
  comes back into the span or the
  pointer onto the snackbar. A
  line or row the conversation's window places after the confirmation
  row (`EarlierUnread`, `ReadNotShown`, a gap's line, a gap's failure,
  progress or limit row: start-window §5, §5.1, §6 and §7.1) is in the span like
  any message there, so focus on it, or on its Try again or
  `EarlierShowAnyway`, does not start the timeout; one placed before
  the row is outside the span (QUESTION 01a18cfc, Q2);
- whatever focus and the pointer do, the snackbar is never shown for more than
  message-swipe §6's 2 minutes, counted from Accept, and then closes
  as by its timeout; so a person who accepts with a pointer or a touch
  and moves no focus sees it close by then;
- its other closers (message-swipe §5) are unchanged.

A photo that fails to decode, or decodes larger than 256 × 256, is
discarded and the contact is saved without it (HUMAN-CHAT.md);
`CardPhotoNotUsed` is added to the confirmation row. The accept is not
refused for a photo. In cases U and E, when X held a photo that was
not a local choice, that photo is removed too, because the card's unusable photo is saved
as no photo. The row then says `CardPhotoNotUsedRemoved`
in place of `CardPhotoNotUsed`, and the snackbar's Undo gives the old
photo back, as it gives back every other value.

A store refusal (degraded store): nothing is written, the proposal stays,
and the app's existing `StorageDegraded` notice explains; Accept stays
available for a retry.

#### 5.4.3 Decline

Removes the proposal from the session at once and writes nothing (its
durable unread copy went at read, as for any item). Snackbar
`ConfirmCardDeclined` with Undo; Undo returns the row to the session.
Once the window closes it does not come back; the peer can send the card
again. A kill inside the window leaves it gone, as said.

#### 5.4.4 Gestures

The proposal row takes the owner's swipe (§1): **swipe right (start→end)
= Accept** with the label the case gives it, **swipe left = Decline**,
with the message-swipe spec's region, thresholds, reveal, haptics, RTL
mirroring, reduced-motion rules and Undo snackbar (its §3–§8), as a new
row kind E there. The reveal's label is the button's label of the case,
never a bare "Accept". **Whenever the row shows `CardSameName`, the
right swipe is withheld.** It is withheld in case D, and in cases P, U and E
when Accept would write a name that clashes with a contact on another
PeerId (§5.4.1). These are the owner's answers: §12 O1 for case D, and
O2 for cases P, U and E. The row does not move to the right and shows
no accept reveal. On such a row, only a deliberate choice of
Accept with its case label saves the card: the button, the menu's
Accept item (below) or the screen reader's custom action (§8), never a
swipe. This is the owner's answer, §12 O3. The reason is that a swipe can happen without reading, while
each of the three names what Accept will do before it is chosen. If an
accidental swipe saves a stranger under an existing contact's name, or
renames a contact to that name, that is the impersonation ADR-0059
makes visible, and Undo helps only a person who noticed. Whether the
swipe is withheld is decided by what the row shows when the drag
starts, after any recomputation of §5.4.5. So a row never accepts by
swipe while it shows the warning, and never withholds a swipe that
starts without the warning. If the warning appears during a right drag, the drag is
cancelled: the row returns to rest as it does after a release below
the threshold, and nothing is accepted. If the warning disappears during a
right drag that started withheld, the row stays still until the
release, which accepts nothing. A left drag is not affected when the
warning appears or disappears, since Decline is the same with or
without it. The left
swipe still declines. In case S neither direction moves (Close is not a
swipe action). The buttons are
the non-gesture equivalent, always present.

**A difference from message-swipe §7, on purpose.** There, as revised by
Android review F2, a row at rest shows no buttons and puts its actions
in a menu. A proposal shows Accept and Decline at rest, because
it exists to be answered: a claim whose answer is hidden in a menu reads
as a message, and the case's label (§5.4.1) is what tells the person what
Accept will do before they do it. The row also has §7's menu.
The menu holds the actions that the row shows, with the case's labels:
Accept and Decline, or in case S, only Close. Copy PeerId comes after
them. A row that shows `CardSameName` has the same menu, because only
the right swipe is withheld there. The menu has no Show source, because
a card has no markdown source to show. The menu opens with a long press
on the row, on the desktop by a secondary click on the row, or by §7's
Menu key or Shift+F10 while focus is on any control that the row has
(Copy PeerId, Open your contact, Decline, Accept or Close). It does not open with Enter: unlike a message row, whose bubble is its focus stop, the
proposal has no focus stop of its own, and Enter on each of its
controls is that control's action. A focus stop for the
card would add one more focus stop to every proposal, and that stop would
only repeat what the visible buttons already do (rust-ui-dev-02's finding while building the menu,
QUESTION 01a1718c, 2026-10-25). For the same reason, no accessible
default action opens the menu: each of the row's controls keeps its own default action, and
a screen reader reaches the menu's actions as the row's custom actions
(§8). Once open, the menu behaves as §7's and §4's (focus on its first
item; Escape, Back or a touch outside closes it; a press released on
the item it started on chooses it), with three differences that follow
from the missing bubble and the warning:

- when the menu closes with nothing chosen, focus goes to one of two
  places. If a key opened the menu, focus goes back to the control
  where that key was pressed. If a key did not open it (a long press or
  a secondary click did), focus goes to the row's first control, Copy
  PeerId;
- when a chosen item leaves the row in place (Copy PeerId, or an Accept
  that the store refuses, §5.4.2), focus goes to the same place as when
  the menu closes with nothing chosen;
- on a row showing `CardSameName`, a press-drag-release onto Accept
  chooses nothing (message-swipe §4's release that ends the long press
  already chooses nothing on every row). On that row, Accept is chosen
  only by a press that starts and ends on Accept after the menu has
  opened (a tap, Enter or Space). Onto any other item of that row's
  menu, and onto any item on every other row, a press-drag-release
  chooses the item the finger ends on. The menu is anchored to the
  card, as message-swipe §7 anchors a message's menu to its bubble. It
  opens under the card when it fits in the visible area there; else
  above the card when it fits there; else over the card, at the top of
  the visible area (when neither the space below the card nor the
  space above it holds the menu, as with a tall card at a large text
  size). The visible area is the
  window inside the system bars; the menu may cover the app bar or the
  composer. The menu's place depends on the card alone, never on
  where the press was made. So a
  long press that slides from the card onto the menu can end on
  Accept, the menu's first item, before the person has read the card. Without
  this rule, a warned card could be saved that way unread. This rule
  is the designer's reading of §12 O3's reason (a deliberate choice of
  Accept, never one that can happen without reading), not a separate
  answer from the owner.

§9's focus table holds each of these.

**A difference from message-swipe §7 for Accept, on purpose.** Accept's result is not announced through the live region,
as §7's Announcement would have it, because focus moves to the
confirmation row and reads the result there (§8 Announcements); and the
row's description points to the Undo (§5.4.2), so the person can
still find the Undo, though the snackbar is not announced. Its
snackbar's timeout waits while focus is between that row and the
snackbar, for at most 2 minutes, as message-swipe §6 has every
snackbar with an action wait.
Decline and every Undo (with "Action undone", message-swipe §9) are
announced as §7 says.

#### 5.4.5 Several proposals, and a proposal while away

- Each card is its own row. A later card from the same route does not
  replace an earlier one (d. 3); each row's context line is computed
  when it is shown, and again after **any action or Undo that changes
  which contact holds a route or what a contact's values are** — an
  Accept and its Undo, Details' Add as a contact, a Move and its Undo,
  a Delete and its Undo, a name edit, Remove photo — so an older card under a just-accepted newer one reads as
  case U, E or S against the new values, and a row never shows a label
  whose case no longer holds.
- A card that arrives while the conversation is not shown is unread
  content: it counts in the unread badge and survives a restart as any
  unread item does.
- **List preview** of a conversation whose last item is a card:
  `CardPreviewReceived` ("Contact card") or, for one's own,
  `CardPreviewSent` ("Your contact card"). Never the claimed name: the
  list has no PeerId beside it to frame the claim.
- **Notification** (`human-client-ui.md` §10): the conversation's title
  (the short PeerId until Accept) and `CardNotification` ("You received
  a contact card."), never the claimed name or photo, for the same
  reason, and the identity it arrived on (§5.7.5). Where identities §9
  differs (a notification names an identity and a count, never a
  conversation), identities §9 governs, as §5.7.5 says. A tap does
  what §5.7.5 says: it shows that identity's Chats, after the
  transition for another identity, and opens no conversation.

### 5.5 One's own card row

An outbound card is shown as a row at the end side in the sent bubble's
colour (`primary-container`), holding the card as sent (avatar or photo,
name and surname) and the line `CardSentLabel`: "Your contact card",
then the status and time as for any sent message. The card shown is the
one that was sent, not the identity's card as it is now: an edit after
the share does not rewrite the row (`CardSharedStays`).

**Its actions** are those of a sent message in its state, as
`UiModel::actions` gives them (message-swipe §3): Retry and Cancel
while it is pending (kind C), with the same swipes, results, snackbar,
announcements and Undo as message-swipe §5, §6 and §8, the
may-have-reached text of a Cancel included. The Undo restores the
cancelled record itself, the card exactly as it was signed and sent,
never the identity's card as it is now. The row's menu (message-swipe
§7) holds those actions in that order and **no Show source**: a card
has no markdown source to show, like the proposal's menu (§5.4.4).
Keep is not offered, as on any outbound row (message-swipe §7).

**Accepted.** Once the row reaches Accepted by remote transport it
stays as any accepted outbound message does (kind D): the card,
`CardSentLabel`, the status and the time, kept as long as such a
message is kept (`RETENTION.md`). It offers no action, so it has **no
menu**: a long press, a secondary click, Enter, the Menu key,
Shift+F10 and the screen reader's activate do nothing on it, with no
haptic tick, and its role is not announced as one that can be
activated, since a control that opens nothing would tell the person
something false (a target the toolkit cannot meet yet, §9 item 27).
The bubble stays a focus stop, read as §8 says. If the row becomes
Accepted while its menu is open, message-swipe §7's rule for a status
that changes the actions applies: the menu closes and focus goes to
the bubble.

**Focus** follows message-swipe §7's rules for a sent message in every case:
after a Cancel, by its removal rule; after the Undo, to the restored
row's bubble; after a refused Undo, as message-swipe §7 says; after Retry from the
menu, to the bubble. §9 item 1 lists them.

### 5.6 Naming a contact by hand

The person can also type a name (`human-client-ui.md` §3). Details
(§6.4) of a conversation whose route is under no contact of its
identity offers **Add as a contact** (`AddAsContact`), which opens the
contact page's name field empty, for that route; Save creates the
contact under the conversation's identity. The name is a local edit
from the start (it is never overwritten by a card). When another route
of the same PeerId is under a contact X, Details says so above the
action (`DetailsSharesDevice`, as case P's line, §5.4.1), and Add as a
contact still makes a contact of its own: a contact holds at most one
route per PeerId (ADR-0061 d. 4), so there is no "add to X".

### 5.7 The identity in front, and switching

ADR-0061 decision 9 and the owner's rule (§1): the app operates as one
identity at a time and says which, everywhere the person can act. The
failure this section exists to prevent is one the person does not
notice: a message, a card, an Accept or a deletion done as one identity
while they believe they are the other. So the design rests on three
things, each checkable: what is shown is only the identity in front's
(no screen mixes two); every place that acts names it in words, not only
by a face or a colour; and it changes only on one act of the person's
that is named as such and confirmed by what follows.

Everything here applies while **two or more identities** are held. With
one, nothing in this section is shown: no switch, no "as {identity}"
lines, no question when a conversation starts (ADR-0061 d. 3); the
identity's card is reached as Your card (§4).

#### 5.7.1 The switch

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs what the switch and the switcher's rows name an identity by, the rows' order and when Your identities shows (§6.1) where the two differ.

On the Chats screen's top app bar, between the title and the ⋮ (§4):
the **identity switch**, a control showing the identity in front's
24 dp avatar, its name (the card's name, else its route label), and a
▾. It is the only control whose purpose is to change the identity in
front; §5.7.3 lists the other acts of the person's that change it as a
consequence. Its accessible name is `IdentitySwitch` ("Identity: {identity}.
Switch identity"); its target is at least 48 dp high; its name takes
what width is left on its row and ellipsises at the end, never below
the avatar and three graphemes; the accessible name holds the full
name. On the desktop the switch is in the list pane's bar, where the
same menu is. When the title, the switch at its minimum and the ⋮ do
not fit on one row, the bar has two rows.
`design/2026-11-04-identities.md` §12 ("The Chats bar when the switch
does not fit") sets out how the switch's minimum is measured and what
each of the two rows holds.

When another identity has unread items or a message that was not sent,
the switch carries a badge: a dot with the count of unread items in the
other identities (`IdentityOthersUnread`, read as part of its accessible
name). With nothing unread there but a message not sent, the dot has no
count and the accessible name carries `IdentityOthersNotSent`; with
both, the count, and the name carries both strings. It counts and shows
nothing else — no name, no preview — so the person knows to look
without the screen showing another identity's content. (A suggestion
resting on visibility of system status, Nielsen's first heuristic: a
person in front of one identity must not lose messages to the other;
falsified if people in a test switch to see why the badge is there and
find it says too little.)

Activating it opens the **switcher**: a modal bottom sheet on a narrow
layout, a menu-anchored dialog on a wide one; Back, Escape and a tap on
the scrim close it with nothing changed. It holds:

- title `IdentitySwitchTitle` ("Switch identity");
- the identities as single-choice rows (56 dp) in §5.1's order, each
  with its avatar, name, route label, and at the end the row's unread
  count and, when any message of that identity was not sent,
  `IdentityNotSent`; the identity in front is the chosen row;
- at the bottom, **Your identities** (`IdentitiesTitle`, a text
  button), which opens §5.1 without switching; shown only in a build
  where §5.1 exists (`design/2026-11-04-identities.md` §6.1).

Choosing another row switches at once (§5.7.3) and closes the sheet;
choosing the row already chosen closes it with nothing changed.

#### 5.7.2 Where the identity in front is named

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs this table whole (§5): trust is the identity's since ADR-0067 where the two differ.

| screen | what it can do | how it names the identity |
|---|---|---|
| Chats | open, start or delete a conversation | the switch (§5.7.1) |
| a conversation | send, share a card, accept or decline a card, delete messages | `ComposerAs` ("As {identity}"), one line in body small at the end side directly above the send control, with the 24 dp avatar; the send control's accessible name is `SendAs` ("Send as {identity}"); Details' `DetailsIdentity` (§6.4). Where the conversation has no composer, the line stands where the composer would |
| the share sheet | share | `ShareCardAs` (§5.3) |
| Contacts, a contact | delete, move, rename, remove a photo | the identity as the app bar's subtitle (§6.2, §6.3) |
| an identity's card | save, make default, remove | that identity as the subtitle (§5.2); when it is not the identity in front, `IdentityNotInFront` under the app bar ("You are using {front}. What you change on this page applies to {identity}.") |
| Trust | trust, untrust | not an identity: trust is the device's, held for every identity (ADR-0061 d. 1); `TrustAllIdentities` says so under the title, so no one trusts a peer for "this identity only" by mistake |
| recovery, discard (§7) | delete stored data | not an identity: the dialog says it is every identity's data (§7.2) |

The "As {identity}" line is text, not a control: a conversation never
changes identity (ADR-0061 d. 3), and a switch reached from inside one
would read as changing who speaks in it. It is always the identity in
front, because only its conversations are shown.

#### 5.7.3 Switching

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs which pages a switch closes on a wide layout, Trust and Peers included (§5.3), and what the Chats list shows across a switch (§5.4) where the two differ.

**What changes the identity in front**, all of it and nothing else,
each an act of the person's and each named to them right after:

1. choosing another identity in the switcher (§5.7.1);
2. **Switch back** on the snackbar a switch shows (below);
3. opening a notification of another identity (§5.7.5), named by the
   transition before anything is shown;
4. removing the identity in front (§5.2), named by Remove's snackbar
   while two or more identities remain; with one left there is no
   identity in front to name (ADR-0061 d. 3), and the snackbar names
   the removed one;
5. at the app's start, the default comes in front only when the
   identity last in front is gone (below), and the switch names it.

Starting the app otherwise, opening a contact, Your identities or an
identity's page, adding an identity and Make default change nothing.
A switch, by any of these, changes everything shown at the same
moment, except the new identity's conversations: the old identity's
rows leave the Chats list, the switch shows its name, and on a wide
layout, where the switch stays on screen beside the second pane (§4),
whatever that pane holds of one identity closes — a conversation,
Contacts, a contact page, an identity's page, Trust, Peers — and the
pane shows the new identity's empty-pane placeholder. The new identity's
conversations show in the list as `design/2026-11-04-identities.md`
§5.4 says. One page in that pane belongs to no identity and stays: Your
identities, whose check mark moves. Trust and Peers belong to an
identity, and close with that identity's other pages (identities §5.3).
(Until 2026-12-25 this paragraph had Trust stay open across a switch,
as a page of the device; identities §5.3 had already replaced that
rule.) On a narrow layout the pages of that pane cover Chats, so the
switcher is reached only from Chats; a sheet or a dialog covers the switch on
either layout. **An unsaved card edit** (an identity's page with changes,
§5.2) is asked about before any switch: `CardDiscardChanges` opens
first; Close without saving lets the switch go on, and Continue editing cancels it,
leaving everything as it was — for a notification's switch too, whose
news the person then finds in that identity's Chats once they switch.
Switch back is asked about the same way, and its snackbar closes as
Switch back is pressed, before the dialog opens, as a snackbar closes
on its action: Continue editing does not bring it back, and focus goes
to the switch, from which the same switch is one choice away (§5.2).
A snackbar shown again would announce a switch that had not just
happened, and offer again the act the person had just declined
(heuristic 1, visibility of system status; Material's snackbar
closes when its action is pressed, the convention both apps follow).
What
the person had in hand stays with its
identity: a draft stays in its conversation's composer, sends in
progress go on under their own lease, and nothing of the old identity's
is carried into the new one's screens.

A snackbar shown before the switch closes with it: its Undo belonged to
a screen of the old identity, and what it confirmed stays done, as a
kill inside its window would leave it.

Feedback: the old rows leave at once and the new rows fade in, as
`design/2026-11-04-identities.md` §5.4 says, which also says what the
list shows until the new rows are read; the snackbar
`ConfirmIdentitySwitched` ("You are now using {identity}") with **Switch
back** (`SwitchBack`), which switches to the
previous identity by the same rule; its text is announced. Focus goes to
the switch, which now names the new identity. A switch is not a
destructive act, so it is not confirmed beforehand; its result is named
right after, and undone by the same act.

**Where the switch's snackbar shows, and when it closes.** The snackbar
shows with the switch, at the foot of Chats: the whole screen on a
narrow layout, the list pane on a wide one. It also closes when Chats
stops being shown, as any snackbar closes when its screen is left
(§5.2): on a narrow layout, when a conversation, Contacts, Trust, Your
identities or a page covers Chats; and when a wide window is made narrow
while its second pane holds something, since what that pane holds then
covers Chats; and when, on a wide layout, the list steps aside while the
on-screen keyboard is up (android-review F9, step 1, which applies when
the room above the keyboard is too little for the messages, as on a
phone in landscape), since the conversation then takes the whole width
and Chats is not shown, though the layout is still wide and nothing was
opened over Chats. The list coming back when the keyboard closes is a
return to Chats like any other: it brings back everything that stepped
aside and changes nothing else (android-review F9, step 4), so the
snackbar, which closed when the list stepped aside, is not brought back.
Returning to Chats does not show the snackbar again, and nothing about
the switch is shown on the screen that covered Chats. A sheet or a
dialog over Chats does not close the snackbar, and on a wide layout
opening something in the second pane does not close it either, since
Chats is still shown beside it. The on-screen keyboard opening while the
list stays beside the conversation does not close the snackbar either.
So Switch back is offered only beside the switch, and from the switch
the person can return to the previous
identity with one choice (§5.2). The reason: the result of switching was
named and announced on the screen where the person switched, and the
switch goes on naming the identity in front. A snackbar kept hidden
under a covering screen would come back later announcing a switch that
had not just happened (heuristic 1, visibility of system status). And a
Switch back shown in a conversation that the person opened after
switching would offer an act that closes that conversation
(rust-ui-dev-02's QUESTION 01a2a923, option (b)).

**When the app starts**, the identity in front is the one that was in
front when it last closed, named on the switch as always; if that
identity is gone or the setting cannot be read, the default identity.
Where that setting is kept is rust-ui-dev's (it holds no content).

**When the identities change**: a second identity added shows the switch
and the "as" lines, and switches nothing; going back to one removes
them. Removing the identity in front (§5.2) brings the default in front,
with Remove's own snackbar and focus (§5.2), not this section's.

#### 5.7.4 Starting a conversation, and what never changes identity

A conversation started by the person is the identity in front's
(ADR-0061 d. 9), and a conversation started by a peer is the identity
whose endpoint it reached. Neither ever changes identity, and nothing
moves a conversation, a contact or a card from one identity to another.
The new-conversation flow is plan §18 carry 11's, not designed here
(§11); what it must do, while two or more identities are held, is name
the identity in front at its top before anything can be sent
(`NewConversationAs`, "You are starting this conversation as
{identity}."),
and ask nothing: no choice of identity, since a chooser that could pick
another identity while this one is in front is the confusion the
owner's rule forbids (ADR-0061 d. 3). To start as another identity, the
person switches first, on Chats (§5.7.1); nothing on this screen
switches.

#### 5.7.5 Notifications

**Since ADR-0067 (A 2026-10-28):** where this note and `design/2026-11-04-identities.md` differ on notifications, identities §9 governs: the grouping, the lock screen, the desktop form, the title, which no longer leads with the identity's name, and the group's summary, which names no identity.

What a notification shows is identities §9's, which governs every
detail; in brief: on Android, with two or more identities held, each
identity with news has its own notification, which names that identity
in its visible text and not only by an icon, and all of them are in one
group whose summary names no identity; the lock screen shows one entry
that names no identity, whatever the number of identities with news;
and the desktop has no system notification, and one added later is
always the redacted form (`human-client-ui.md` §10; ADR-0061 d. 9).
The switch happens on opening, after the unlock. The service's
persistent notification names no identity: there is one runtime
(ADR-0061 d. 9).
(Until 2026-12-25 this paragraph gave the desktop a title that led with
the identity's name, and on Android one group for each identity, with a
summary that named that identity; identities §9 had already replaced
both.)

A notification names an identity and a count, never a conversation
(identities §9), so opening one shows an identity's Chats and opens no
conversation. Opening a notification of the identity in front shows
its Chats, with no transition. Focus then goes as for any return to
Chats. Where the control that had focus is still shown (on a wide
layout, a conversation in the second pane stays shown beside Chats),
focus stays on it, as look spec §5, "Back to Chats", and
channel-join-leave F17 say. Where Chats now takes the place of a
conversation on a narrow layout, focus goes to that conversation's
row, else to the title of Chats ("Back to Chats"), also where a page
of this note or a sheet over that conversation closed with it. Where
a share sheet stays up over its conversation, as on a wide layout, and
a page opened from it closes, focus goes to the sheet's control that
opened the page (Edit your card, for example), as after Back from that
page. Anywhere else, for example where a page of this note opened from the menu
closed, focus goes to the title of Chats. Item 1's table has the runs.
Opening one of **another identity** switches first, visibly, before anything of that identity is shown: a
full-screen transition with that identity's 96 dp avatar and
`SwitchingTo` ("Switching to {identity}"), held for at least one second
and until that identity's Chats is ready, announced; then its Chats
shows, with the snackbar `ConfirmIdentitySwitched` and Switch back, as
after any switch (§5.7.3), and focus on the title of that Chats
(identities F18). Under
reduced motion the transition has no movement and keeps its duration.
(Until 2026-12-24 this paragraph had the notification open its
conversation, with the switch's snackbar in it; identities §9 had
already replaced that, and the build follows identities §9.)
(The one second is a hypothesis: long enough to read a name and a face,
short enough not to be a wait; falsified if people in a test reply as
the identity they were in before, or do not say which identity they are
in when asked right after.) A notification offers no action that sends
(an inline reply) unless its field names the identity it replies as;
none is specified here (§11).

#### 5.7.6 States of an identity

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs the Starting, Could not start and No room at the daemon states, an identity unable to send because the device cannot store new messages, and an identity named by its alias (§5.2, §6.1) where the two differ.

- **Cannot send or receive** (its session holds no lease, or its
  endpoint is turned off, by the first identity's Turn off, §5.2, or in
  the configuration): its row in the switcher and
  §5.1 shows `IdentityUnavailable`; it can still come in front, its
  conversations readable, and its composer line reads
  `IdentityUnavailable` in place of "As {identity}", the send control
  disabled with that as its reason. Turning an added identity off is
  not designed here (§11).
- **No name yet**: the identity's card holds the name the client made
  for it, its route label (ADR-0061 d. 1: "named by its label until
  the person writes a name"), and the person has not saved the card
  since the client made it. The client makes such a card for the first
  identity before the person writes its card (every further identity
  is made with its card, §5.1), and again for every identity at the
  next open after a discard (§7). It is named by its route label
  everywhere a name would be, and Share asks for the name first (§5.3).
  The state ends with the person's first valid Save of the card (§5.2),
  whatever name that Save holds, the route label included: a person who
  wants the label as their name saves it once and is never asked
  again. Every "has no name" in these notes means this state.
  (Revised 2026-12-16 for rust-ui-dev-02's QUESTION 01a27ef4, question
  1: this item first split it into "No card yet", which asked for the
  name, and "Named by its label" after a discard, which let Share send
  the label as the name. A client cannot tell those two apart, and a
  label sent as a name is what the asking exists to prevent. How the
  client knows the card was saved is for the store to define, not this
  note.)
- **Key cannot be used**: its identity key file was refused at open,
  or is missing after it shared its card. It sends and receives as
  before; Share and the card page show the state and the way to a new
  key, which `design/2026-10-24-identity-key.md` defines.

## 6. Showing contacts

### 6.1 Name and avatar

- **Title** (conversation app bar, list row): the contact's
  `display_name` in place of the short PeerId. `human-client-ui.md` §4's
  route rule is unchanged: when two conversations with the same peer on
  different routes exist, the title is `DirectTitle` with the name in
  `{peer}`.
- **Two contacts with the same name** (of the identity in front, by
  §5.4.1's rule, so a lookalike spelling counts): each title (of a
  conversation, on the contact's row, and of its contact page, §6.3)
  carries what tells it apart from every other contact of that name,
  both when both are needed (`human-client-ui.md` §4, §13):
  - another contact of that name on **another PeerId** → the short
    PeerId, never a route label alone, which another device can forge;
  - another contact of that name on **the same PeerId** (another
    identity of that device) → the route label;
  - both at once (three or more contacts) → both, PeerId first.
  So `ContactTitleTwin` is "{name} ({peer})", "{name} ({route})" or
  `ContactTitleTwinBoth` "{name} ({peer}, {route})", and no two titles
  are one line twice. Never told apart by colour alone.
- **A contact with two or more routes** (after a Move, §6.3), on a
  contact's own row (the Contacts list, Move's picker) and on its
  contact page's title (§6.3), is told apart
  by its first route in §6.2's order, the route it sorts by: `{peer}`
  and `{route}` are that route's, and another contact of that name is
  on **the same PeerId** when it holds any route of that route's
  PeerId, and on **another PeerId** otherwise. With one route each,
  this is the rule above unchanged. No two titles become one line: two
  titles of the short form `{peer}` would need two contacts whose first
  routes share a PeerId, and then each holds a route of the other's
  PeerId, so neither takes that form; two of the form `{route}` need
  each contact to hold a route of the other's first PeerId, and since
  a first route is the smallest, both first routes are then on one
  PeerId, and two routes of one PeerId differ in their label. Without
  a same-name contact, the row and the page's title show the name
  alone, never marked for holding several routes (`human-client-ui.md`
  §13, A 2026-12-05, which applies the same-name bullet to the
  Contacts row and the contact page's title alike; architect-cto's
  REPLY 01a25479-8f80).
  **Alternative named:** the PeerId of
  every route the contact holds. Rejected: a row grows with each
  device and the one mark needed to tell two contacts apart is hard to
  find among them.
  (rust-ui-dev-02's QUESTION 01a25464, U1.)
- **The conversations of a contact with two or more routes** are each
  titled by the contact's name and the short PeerId of that
  conversation's own route, never by the name alone and never by a
  route label alone (`human-client-ui.md` §13, A 2026-12-05, which
  leaves the form to this section). This bullet, not the first
  bullet's `DirectTitle` form, titles these conversations. The title
  of each conversation depends on its own route, not on the contact's
  first route, and on whether the identity in front has another
  conversation with that route's PeerId, under any contact or under
  none:
  - no other conversation with the route's PeerId →
    `ContactTitleTwin` "{name} ({peer})", `{peer}` the route's own
    short PeerId. Where another contact of that name is on another
    PeerId, the mark that `human-client-ui.md` §13 asks for beside a
    contact of the same name is that same short PeerId, so it is shown
    once and not twice;
  - another conversation with the route's PeerId, on another route →
    `ContactTitleTwinBoth` "{name} ({peer}, {route})", `{peer}` and
    `{route}` the route's own. This is the route label that
    `human-client-ui.md` §4 asks for on every title for a peer with two
    conversations on two routes. It applies alike whether the other
    conversation with the PeerId is under a contact of that name
    (another identity on that device), under a contact of another
    name, or under no contact.

  No two titles are one line, judged title by title: two routes of
  one contact have two PeerIds (a contact holds at most one route per
  PeerId); a conversation's title is "{name} ({peer})" only when no
  other conversation of the identity in front is with its PeerId, so
  two such titles differ in their PeerId; and where two conversations
  are with one PeerId, the title this bullet gives each of them
  carries its route's label, and two routes of one PeerId differ in
  their label. For example, after a Move, with no other conversation
  with either PeerId, the two conversations read "Ana (P1)" and
  "Ana (P2)", P1 and P2 standing for two short PeerIds.
  **Alternatives named:** the name alone where no other contact
  shares it. Rejected: the two conversations would read as one line,
  and the person could not tell which device each reaches
  (`human-client-ui.md` §13's ruling). Second, where another
  conversation is with the PeerId, the first bullet's `DirectTitle`
  form: the name and the route label. Rejected: it leaves out the short
  PeerId that §13 asks for, and a route label alone is what another device
  can forge.
- **Long names**: one line, ellipsised at the end (the logical end, so
  RTL ellipsises on the left); the full name is in the accessible label
  and on Details.
- **Avatar**: the accepted photo, circle-cropped, at the fixed sizes the
  look spec uses (40 dp list, 36 dp app bar, 96 dp contact page); else
  initials: the first grapheme of the first word and of the last word of
  the name (one grapheme for a one-word name), uppercased where the
  script has case, on the hue the PeerId already picks (look spec §5.1),
  so a contact keeps its colour when it gains a name. A photo is never a
  trust signal, as the look spec says of the hue.
- **Screen reader**: the row's label is the title text; the avatar is
  not read.

### 6.2 Contacts (list)

App bar: back arrow, title "Contacts" and, while two or more identities
are held, the identity in front as the subtitle (§5.7.2): the list is
that identity's contacts and no other's. Rows sorted by name in the
locale's collation; contacts whose names collate equal are ordered by
the smallest of their routes, a route compared by its full PeerId in
canonical form and then by its route label, each by code point (byte
order of the text, case-sensitive, not by collation) (two contacts never
share a route, so no two contacts tie). Each row: avatar, name, and under it `ContactRoutes` ("{n}
conversations") only when there is more than one. A row opens the contact page.

- **Empty**: `ContactsEmpty`: no contacts yet; a contact is added when
  someone shares their card and you accept it, or when you name a
  conversation from its Details.
- Nothing here creates a contact without a route: a contact always
  starts from a conversation.
- **Snackbars on these pages** (Delete contact, Remove photo, Move, and
  an identity page's Make default): a snackbar shown on the Contacts
  list or a contact page lives while the person moves between those
  two, and one shown on an identity's page lives while they stay on it;
  each closes when the person leaves its pages or switches identity
  (§5.7.3, which closes the pages too on a wide layout), as a conversation's
  closes when they leave it (message-swipe §6: one at a time, a new one
  replaces the old).

### 6.3 A contact

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs where Move sits and the route's Remove from this contact (§10) where the two differ.

App bar: back arrow, the contact's title as §6.1 gives it for the
contact's own row (the name, with the mark that tells it apart from
another contact of that name when such a contact exists; never a mark
for holding several routes), the identity in front as the subtitle
while two or more are held, and an overflow button (⋮, accessible name
`ContactOptions`) whose menu holds **Delete contact** (`DeleteContact`).
The button has a name of its own, never `AppOptions` (the Chats ⋮) or
`MoreOptions` (a conversation's ⋮): on a wide layout the Chats ⋮ is on
screen beside it (§4), and on this page a route row can have a menu
button of its own, `RouteMenu` (the identities note's §10, which says
when the row has none), so a screen-reader user
can tell this button, the Chats ⋮ and a route row's menu button apart
(WCAG 2.4.6, the reason §4 gives).

- the 96 dp avatar; under it, the photo's provenance line when one
  applies (below), and **Remove photo** when there is a photo;
- **Name** (`ContactName`), an editable field with **Save** beside it on
  a wide layout and under it on a narrow one; saving marks the name a
  local edit; the same input rules as §5.2 (the name is local only, but
  one rule is easier to learn and keeps a later card comparable);
- the name's provenance line, `ContactNameFromCard` ("Name from their
  card, {date}") or `ContactNameTyped` ("Name you entered, {date}");
- **Routes**, one row each: the short PeerId and the route label as
  `DirectTitle` builds it, the trust state in words
  (`ContactRouteTrusted` "Trusted" / `ContactRouteNotTrusted` "Not
  trusted", from the PeerId's trust, never inherited from another route,
  ADR-0043), and **Open conversation**, which opens that route's direct
  conversation — empty when nothing of it is held any more, and then
  with §5.3's offer unless a card was shared in it (a conversation whose messages were read and not kept is
  gone after a restart, look spec §5.2, while the contact stays,
  ADR-0059 d. 3); such a conversation is listed in Chats only once it
  holds a message, as any conversation is; a row expands to the full PeerId
  with Copy PeerId;
- **Shares a device**: under a route whose PeerId also holds a route
  of another contact of this identity, `ContactSharesDevice`: "Same device
  as your contact {name}", one line for each other contact, each a
  link to its page,
  and once on the page the plain statement `ContactSharesDeviceNote`:
  one device can hold several identities, so these contacts may be one
  person; InterWeave never combines them (ADR-0061
  d. 4 and d. 5). Only the identity in front's contacts are named.
- **Your side of it**, with two or more identities held, once on the
  page under the routes: `ContactYourIdentitiesNote`, that this contact
  sees the PeerId all of the person's identities share, so a contact
  who knows another of them can tell both are on this device
  (`human-client-ui.md` §4; ADR-0061 d. 5). It names no other identity.
- **Move to another contact** on a route row (`MoveRoute`) when there
  are other contacts that hold no route of this route's PeerId. Move
  takes this one route (ADR-0061 d. 4, ADR-0059 d. 4 (ii)): a contact
  holds at most one route per PeerId, so a contact that already holds
  a route of this PeerId when the picker opens is not offered (a
  contact given such a route after the picker opens stays in the
  picker, and a Move to it is refused when Move is pressed in the
  confirmation, identities §10), and the picker says why when that
  leaves it shorter (`MoveRouteNoneSameDevice`). First a picker of
  contacts (a dialog titled `MoveRoutePickerTitle`, the eligible
  contacts as rows, with Cancel; the identities note's §10, "Move's
  picker and confirmation", gives its rows, where
  `MoveRouteNoneSameDevice` stands, what Cancel ends, and what happens
  when a contact or the route changes while the picker or the
  confirmation shows),
  then a confirmation
  dialog `MoveRouteConfirm` naming both contacts and the route's
  conversation in its sentence, saying that trust does not carry
  across, with the full PeerId under it in the code font and Copy
  PeerId. This is the only way two PeerIds come under one contact
  (ADR-0059 d. 4: one person's several devices, ADR-0043); no screen
  suggests it from a name or a photo. When the route is all the
  contact has, moving it deletes that contact, and the dialog says so
  (`MoveRouteLast`). When what the confirmation said no longer holds,
  Move moves nothing (the identities note's §10, `MoveRouteNotMoved`).
  Otherwise Move runs at once and shows `ConfirmRouteMoved`
  with Undo, which moves the route back and, when the move deleted the
  contact, writes it back with its values and their sources; a kill
  inside the window leaves the move done, as said. The Undo is
  withdrawn — its snackbar closes — as soon as its reverse would
  break a rule or lose a write: a card on the moved route is accepted
  (the Accept may have written its name and photo to the target, which
  no Move undo can tell apart from the target's own; the Accept's own
  Undo is then the way back), or another route of the same PeerId comes
  under the source contact (§6.2 on how long a snackbar on these pages
  lasts). After Move the moved-to contact's page opens, and its Back
  goes to the Contacts list, since the source page may no longer exist.
  Undo opens the source contact's page again, its Back to the Contacts
  list. A Move and its Undo change which contact holds a route, so the
  proposals in the session are recomputed (§5.4.5), as after a delete.
  It is in v1 on both graphical clients and the command line
  (architect-cto, §12 A4). A route never moves between identities: a
  contact belongs to the identity that accepted it (ADR-0061 d. 4), and
  the picker lists the identity in front's contacts only.

**The provenance lines** say where the name and the photo came from,
and when, so the person can tell what a later card would change
(§5.4.1). Each `{date}` is the `DateFull` form (§10) of the day that
value was last written, by Accept or by the person. Which photo line
shows depends on the photo's state (§5.4.1 defines a local choice):

- the contact shows a photo that a card wrote: `ContactPhotoFromCard`;
- the contact shows a photo that is a local choice: `ContactPhotoChosen`.
  This page has no control that chooses a photo, so the line shows only
  for a photo the store records as the person's;
- the contact has no photo by a local choice (after Remove photo):
  `ContactPhotoRemoved`, which also says that a photo on a card this
  contact shares later is not added;
- any other state, such as a contact that never had a photo or a photo
  whose source the store did not record: no photo line. A photo with no
  recorded source is not a local choice (§5.4.1), and the store does not
  record that it came from a card either, so neither line would be true.

A line whose time the store does not hold is not drawn, rather than
drawn with an empty `{date}` ("Name you entered, "). In the store as
built on main on 2026-12-18 (`crates/human/store`, contacts), each
write of a name or a photo records its time, Remove photo included. An
Accept that removes a card's photo does not: it clears the photo's
source and time with the photo. The contact then has no photo and no
recorded source, the last state in the list above, which shows no
photo line. The two time columns came with schema v9, so a line has no
time only for a contact stored before v9.

**Remove photo**: at once, snackbar `ConfirmPhotoRemoved` with Undo
(writes the bytes back). After Remove photo, the contact has no photo by a local
choice, so a later card's photo is not used and the proposal says
`CardKeepsNoPhoto` (case E, or case S when nothing else changes,
§5.4.1).

**Delete contact**: at once (contact and its routes deleted), with no
dialog before it: the Undo is the way back. Snackbar
`ConfirmContactDeleted` with Undo (writes them back with the same
values and provenance). The Undo is withdrawn — its snackbar closes —
as soon as a route the deleted contact held comes under another contact
of this identity (an Accept, or Details' Add as a contact), so it can
never put one route under two contacts. An Undo the store refuses
changes nothing: the contact stays deleted, its snackbar closes, and
the app's existing storage notice and refusal announcement apply, as
for a refused Undo of Remove or of Move (the identities note's §10);
focus goes as §9 item 1 says. The page closes to the list. Conversations stay;
their titles return to the short PeerId. The proposals in the session
are recomputed (§5.4.5).

### 6.4 Details

**Since ADR-0067 (A 2026-10-28):** `design/2026-11-04-identities.md` governs what `DetailsIdentity` shows beside the avatar (§6.1) where the two differ.

The conversation's Details dialog (look spec §6) gains, above the
PeerId:

- with two or more identities held, `DetailsIdentity`: "You write as
  {identity} in this conversation", with its avatar and route label: the conversation's
  identity, fixed for its life (ADR-0061 d. 3);
- the name and its provenance (§6.3), or for a route under no contact
  **Add as a contact**, with `DetailsSharesDevice` above it by §5.6's
  rule; with a contact, **Open contact** (`OpenContact`);
- `DetailsCardShared`: "You shared your card here on {date}", from
  `card_shared_at`, or `DetailsNoCard` ("You have not shared your card
  here."). This is the person's own record and is never sent.

## 7. Discard and recreate

### 7.1 Where it is offered

| condition (ADR-0060 d. 6 order) | screen | Discard and recreate is |
|---|---|---|
| key invalidated (Android only) | **K**, key no longer accepted | the primary action, still confirmed |
| a key that does not open the file, no key file, an unlisted combination of names, a failed migration | **R**, the recovery screen | a third action, on the desktop on its own line at the start side, above Close and Try again at the end |

**Desktop**: R is today's `RefusalWindow` page for
`RefusalStoreRecovery`. Its actions become, from the start: **Delete
stored data…** (`DiscardStore`, an outlined button in `error`) on a
line of its own at the start side, then, on the line below it, at the
end, **Close** (text) and **Try again** (filled, the initial focus). The
two lines hold at every width: the three do not fit one line of the
window's 320 px minimum, and a layout that moved the button only when
narrow would have to read the window's width, which Slint 1.18 refuses
as a binding loop (rust-ui-dev-01, 2026-10-22). Above rather than below
keeps Close and Try again where a desktop dialog's actions sit, at the
bottom end, and keeps the destructive action apart from the primary one
by its line and its side; a press on it only opens the confirmation
(§7.2), so its place cannot lose data. Tab follows the reading order:
the file path, then Delete stored data…, Close, Try again. The ellipsis says a further step
follows.
`RefusalStoreRecovery`'s text ("Nothing was changed…") stays
true until the person confirms; its sentence on
replacing the file with a backup copy no longer fits an encrypted
store; §10 gives what the new text must say (architect-cto, §12 A5).

**Android**: there is no store-recovery screen today (`jni.rs` maps the
refusal to code −5; nothing presents it as a page). This spec gives it
one, built on the identity screens' frame
(`design/2026-10-19-android-identity.md` §3): heading `StoreRecoveryTitle`,
the reason (`StoreRecoveryBody`), and at the bottom **Try again** (filled), then **Delete stored
data…** (outlined, `error`), then **Close** (text; closes the app's
task). No file path: the person cannot reach it. **K** has heading
`StoreKeyLostTitle`, body `StoreKeyLostBody` (the phone no longer accepts
the key that protects the app's stored data, which happens after some
changes to the screen lock; the stored data cannot be read again; the
device's PeerId and recovery phrase are not affected; and the way forward: Delete stored
data, which shows what is lost before anything is deleted), primary **Delete stored data…**, then
**Close**. K has no Try again: the platform has said the key is gone.

### 7.2 Building the confirmation

Pressing **Delete stored data…** first tries `human.sqlite.encrypted`
read-only under the key when that file exists (ADR-0060 d. 6). While it
tries, the button shows a progress indicator and is inert; past 300 ms
the screen also shows `StoreChecking`. Then one of two dialogs opens:

**Full discard** (no copy, or a copy that cannot be opened for any
reason):

- title `DiscardStoreTitle`: "Delete all stored data?";
- `DiscardStoreLoses`, a list, each item its own line, for **every
  identity** on this device and not only the one in front, which the
  list's lead-in says (ADR-0061 d. 9: no action whose scope the person
  cannot see): your contacts and their routes; messages waiting to be
  sent; unread and kept messages; your conversation list; the names and
  photos of your identities; the app's settings other than your network
  settings; and the record of the
  messages you already received (without it, one of them might show
  again; it is an item of the list because the lead-in says what is
  deleted);
- `DiscardStoreKeeps`: this device's PeerId and recovery phrase, the
  peers you trust, and your network settings are not affected; your
  identities stay, since they are the profile's endpoints (ADR-0061
  d. 1), and their cards are made again at the next open with each
  identity's label as its name, until the person names it again
  (§5.7.6). With one identity
  held, neither list speaks of identities: the lead-in is the plain one
  and the item reads "the name and photo on your card" (ADR-0061 d. 3);
- `DiscardStoreRemains`: copies the system made earlier may stay on the
  disk (RETENTION.md's disclaimer, ADR-0060 d. 6);
- actions **Cancel** (default focus) and **Delete stored data**
  (`DiscardStoreConfirm`, filled in `error`).

**Unfinished file only** (a copy exists and opened):

- title `DiscardPartialTitle`: "Delete the unfinished file?";
- `DiscardPartialBody`: an update to how your data is protected was
  interrupted; a complete copy of your data exists; this removes only
  the unfinished file, and the app opens with your data;
- actions **Cancel** (default focus) and **Delete the unfinished file**
  (`DiscardPartialConfirm`, filled, not in `error`: nothing the person
  has is lost).

Escape, Back and a tap outside are Cancel. Enter activates the focused
button, which starts on Cancel, so Enter alone never discards. There is
no second confirmation after either dialog (the loss is listed once).

### 7.3 Doing it

Confirm: the dialog closes, the screen shows `StoreDiscarding` with an
indeterminate indicator, every action inert, Back ignored (a half-done
discard cannot be left). It is short; it is not cancellable.

- **Done**: the app opens as on any start. Chats shows a notice banner
  (the existing notice slot) `StoreDiscarded` ("The stored data
  was deleted. This device's PeerId and the peers you trust did not
  change.") after a full
  discard, or `StoreRestored` ("Your data was restored from the complete
  copy.") after the partial one, with **Close** to dismiss it; it is
  shown once and not stored.
- **Failed** (a file could not be removed): back on R or K with the line
  `StoreDiscardFailed` under the heading and the same actions; what was
  removed is not re-listed, since the next press rebuilds the dialog
  from the files as they then are.

## 8. Accessibility

TalkBack does not reach the Android app yet (Slint 1.18.1's Android
backend has no accessibility bridge; look spec §7). Every Android
screen-reader check below is a **blocked precondition**, not a pass,
until it does; the desktop's screen readers (through Slint's
accessibility tree) are checked now.

**Reading order.**

- Proposal (§5.4): one group, read as heading (the claim, with the full
  name), "includes a photo" (when shown, §5.4), "PeerId" and the PeerId, the context line,
  the time (`CardReceivedAt`), the "goes at close" line, and the status; then Copy PeerId, Open
  your contact {name} (when the row shows `CardSameName`), Decline,
  Accept (its case label) as controls. The PeerId is read character by
  character only on request (the platform's own); the label says what
  it is. The row's custom actions (Android) are Accept and Decline with
  the case labels, as message-swipe §7 sets for its rows. Accept is also a custom action on a row that shows `CardSameName`
  (§5.4.4, §12 O3). In case
  S, the only custom action is Close, as in the row's menu.
- Confirmation row (§5.4.2): one focusable group, read as
  `CardAccepted` or `CardUpdated` (with the name as saved), then
  `CardPhotoNotUsed` or `CardPhotoNotUsedRemoved` when one shows, then, while the Accept's snackbar
  is open, `CardUndoHint` as its description.
- Own card row: "Your contact card", the name and surname as sent,
  `CardSentPhoto` when the card as sent carried a photo (the photo
  itself is not described: what matters is that it is in the card;
  it is read in every state of the row, Sending and Not sent included,
  so it claims no delivery, which the status after it states), then the
  status and the time. Its custom actions (Android) are those of its
  menu, Retry and Cancel while pending, as message-swipe §7 sets for a
  sent message; none once it is Accepted.
- Share sheet: title, the "as {identity}" line when shown, then the
  preview as one item (`ShareCardPreviewSpoken`, or
  `ShareCardPreviewSpokenPhoto` when the photo goes), the line that
  replaces the preview or follows it in the sheet's state
  (`ShareCardNoName`, `ShareCardNoPhoto`, `ShareCardTooLarge`), the
  note where §5.3 shows one, the line `ShareCardNotSent` or
  `ShareCardNotSentChanged` after a Share that sent nothing, then the
  actions shown, in their order (§5.3). Share's accessible name is
  `ShareCardSending` while its progress indicator shows (§5.3, "While
  Share runs").
- The switch: one control, its name `IdentitySwitch` with the badge's
  count in it. The switcher: title, then each identity as "{name},
  {route label}, {unread} (`IdentityRowUnread`), selected/not selected,
  n of m", then Your
  identities.
- A conversation, with two or more identities: the "As {identity}"
  line is read just before the send control, and the send control's
  name says the identity again (`SendAs`), so a person who moves
  straight to it hears who sends.
- Discard dialog: title, each lost item as a list item, the keeps line,
  the remains line, Cancel, Delete stored data.

**Announcements** (the app's two alternating live strings): a card
arriving in the shown conversation is announced as `AnnounceCard` ("New
contact card"), never with the name; Decline, photo removed,
contact deleted, a Move, Make default and a switch announce their
snackbar text (the photo removed snackbar shows on the contact page only, §6.3; the
editor's Remove photo announces nothing, §5.2); in the card editor,
a prepared photo announces `PhotoAdded` and an unusable one
`PhotoUnusable`, except one found while Save waits for it, or while
the line above Save was left by a Save the photo stopped, which announces
`CardNotSavedPhoto` in its place (§5.2, "The line above Save"), and
the start of preparing announces nothing (§5.2); Accept announces nothing of its own. Focus moves to the confirmation
row (§9 item 1's focus table), and the screen reader reads that row:
`CardAccepted` or `CardUpdated`, and `CardPhotoNotUsed` or
`CardPhotoNotUsedRemoved` when one shows. So the person hears the result once, and does not hear it again
as "Contact saved" or "Contact updated". The snackbar with its Undo is
shown without an announcement and is reached after the conversation's
last row, before the composer (message-swipe §6;
language-culture-en's observation 01a16df9, 2026-10-24); the transition of §5.7.5 announces `SwitchingTo`; the
sheet's Share announces nothing extra (focus moves, and the row
appears with "Sending"). Nothing that arrives for an identity not in
front is announced in the app: its notification is the platform's.

**Targets**: every control at least 48 × 48 dp (Android) and keyboard
reachable (desktop and a hardware keyboard on Android); radio rows 56 dp
high. **Text scaling** to 200 % reflows: the sheets and the proposal
scroll rather than clip; the proposal's actions, stacked at every
scale (§5.4), grow in height as their labels wrap;
the switch keeps its avatar and three graphemes and the "As {identity}"
line wraps to two lines before it ellipsises, since it is the one
naming that must stay readable where the person sends.

**New colour roles.** Four roles here are not in look spec §3's table,
and rust-ui-dev adds them to `app.slint` with these needs (Material 3's
names, so a reader recognises them):

- `outline-variant`: the proposal's 1 dp border; decoration only, with no
  contrast need, since the heading says in words what the row is;
- `surface-variant`: the neutral avatar's fill; its glyph needs 3:1
  against it;
- `surface-container-low`: the share sheet's surface; text on it 4.5:1,
  the focus ring 3:1;
- `on-error`: text on an `error` fill (the full discard's confirm);
  4.5:1.

**Contrast** (WCAG 2.2; one row per surface a mark can sit on, both
schemes; rust-ui-dev measures and reports the figures):

| mark | on | needs |
|---|---|---|
| proposal heading and body text | `surface-container` | 4.5:1 |
| `CardSameName` in `error` and its icon | `surface-container` | 4.5:1 text, 3:1 icon |
| neutral avatar glyph | `surface-variant` | 3:1 |
| focus ring | `surface-container` (proposal), `primary-container` (own card row), `surface-container-low` (the switcher), `surface-container-high` (every dialog, the share sheet included) | 3:1 each |
| Discard outlined button text and outline in `error` | `surface` (R, K) | 4.5:1 text, 3:1 outline |
| Discard confirm, `on-error` on `error` | the button | 4.5:1 |
| the code-font PeerId | `surface-container`, dialog | 4.5:1 |
| the switch's name and ▾, and its focus ring | the top app bar's `surface` | 4.5:1 text, 3:1 ▾ and ring |
| the switch's badge: count on its dot, and the dot | the dot's fill; the app bar's `surface` | 4.5:1 count, 3:1 dot |
| "As {identity}" line | the composer's surface | 4.5:1 |
| `SwitchingTo` text | the transition's surface | 4.5:1 |

**Motion**: the switcher slides in, the proposal's in-place replacement
cross-fades, a switch's new rows fade in
(`design/2026-11-04-identities.md` §5.4), and §5.7.5's transition
fades; under
reduced motion each appears without movement, the transition keeping
its duration.

**Never colour alone**: an identity's hue (§5.1) helps recognition and
tells nothing by itself: every place that names an identity names it in
words (§5.7.2).

**Focus**: §9's table, item 1 of the acceptance.

## 9. Acceptance

Each item is observable in the running build on both clients unless it
says otherwise. "Checked by keyboard" means what message-swipe §11
item 21 calls "Keyboard": focus is placed with a hardware keyboard or
`adb shell input keyevent` on Android, or with the keyboard on the
desktop, and is read from the drawn focus ring. A case that ends with
a touch or a pointer press leaves no ring drawn
(`design/2026-10-16-android-look.md` §7), so it is checked by the one
Tab that item 21 names, unless the row names another way to read
focus. "Two identities" means a profile with endpoints `human`
and `work`, each with a card ("Anna Rossi" and "A. Rossi").

1. **Focus**, every case in one table:

   | case | focus goes to | check |
   |---|---|---|
   | Your identities / Your card / Contacts opened from the menu, or Your identities from the switcher | the page title (focusable heading) | keyboard |
   | Trust opened from the menu | its title (look spec §5) | keyboard |
   | a conversation opened by Close without saving in the card editor's unsaved-changes dialog, after a row was picked in the list (§5.2); or Chats shown when Close without saving lets the opening of a notification of the identity in front go on (a notification opens no conversation, §5.7.5) | the conversation's header title, never the composer (the reason message-swipe §7 gives); for the notification, where the row "a notification of the identity in front opened" below puts it, as if the editor had held no change (§5.2); a conversation opened any other way is outside this spec (§11) | keyboard: on a wide window, with a name changed in the card editor, pick a conversation row, then Close without saving: focus on the header title, the on-screen keyboard closed; with the card editor opened from Your card in the menu and a name changed, open a notification of the identity in front by keyboard, then Close without saving: Chats shows, focus on its title; then each run of that row which opens a page from the share sheet, again with a name changed in the editor and Close without saving chosen: focus as that run says. These notification runs are on Android, as that row's are |
   | a card saved | the identity's row in the list, else the control that opened the page (on the share sheet, for example Edit your card, Add your name, or identity-key §4.3's Open your card); back on the share sheet with that control no longer shown, where focus would go if the sheet opened in the state it now shows (§5.2, §5.3) | keyboard: from a sheet whose card has no name, Add your name, type a name, Save: focus on Cancel, Share shown; the same with the route label left as the name: focus on Cancel, Share shown; on the desktop, with the identity's key file at mode 0000 (identity-key acceptance 2's `KeyDamaged`), from the share sheet, Open your card, change the name, Save: the sheet still shows identity-key §4.3's state, focus on Open your card |
   | a card's Save with an invalid field | the first invalid field | keyboard |
   | a card's valid Save while it runs (§5.2, "While Save runs") | stays on Save, its accessible name `CardSaving`; the fields, the photo's buttons and the overflow button are not reached | keyboard, with item 28's held preparation; desktop screen reader: Save read as `CardSaving` |
   | a card's Save that wrote nothing (§5.2) | the line above Save: `CardNotSaved` (the store's refusal, or the write not started within 5 s) or `CardNotSavedPhotoSlow` (the photo not ready within 30 s); when the cause was a photo that cannot be used, the photo's button (Add a photo, or Change photo), with `CardNotSavedPhoto` announced once and `PhotoUnusable` not announced | keyboard, with item 28's runs; desktop screen reader: `CardNotSaved` and `CardNotSavedPhotoSlow` read when focus moves to them, and in 28 (d) `CardNotSavedPhoto` heard once, then "Change photo", and `PhotoUnusable` not heard; TalkBack blocked (§8) |
   | a way of leaving chosen while Save runs (§5.2) | after a Save that wrote: where that way of leaving puts focus with no unsaved change; after one that wrote nothing: Continue editing in `CardDiscardChanges`, then, on Continue editing, the line above Save (`CardNotSaved` or `CardNotSavedPhotoSlow`), or, after a photo that cannot be used, the photo's button, as the row above says | keyboard, with item 28's held runs |
   | the editor's Photo Picker or file dialog closes, a picture chosen or cancelled (§5.2) | the button that opened it (Add a photo, or Change photo) | keyboard on desktop: open the file dialog from Add a photo, cancel it, focus on Add a photo; choose a picture, focus on the same button. Keyboard on Android: open the Photo Picker from Add a photo, press Back (`adb shell input keyevent KEYCODE_BACK`), focus on Add a photo; choose a picture, focus on the same button |
   | the editor's photo prepared | stays on that button, which now reads Change photo; `PhotoAdded` announced once | keyboard; desktop screen reader: `PhotoAdded` heard once, and the circle reads `CardPhotoPreparing` while the picture is being prepared, then `CardPhotoLabel`; TalkBack blocked (§8) |
   | the editor's picture unusable | stays on that button; `PhotoUnusable` announced once | keyboard, choosing a file named `.png` that holds no image; desktop screen reader: heard once; TalkBack blocked (§8) |
   | the editor's Remove photo, also while a picture is being prepared (§5.2) | Add a photo; nothing is announced, also when the dropped picture would have been ready | keyboard; on a card with a saved photo, choose a large picture and press Remove photo before it is ready: focus on Add a photo, the circle shows the initials, and Save leaves the card with no photo; the same steps and results on a card saved with no photo, after a first picture is prepared and the person chooses a second one with Change photo |
   | unsaved-changes dialog opens / closes on Continue editing (whichever control asked it, §5.2) | Continue editing / the control that had focus when it opened (an editor field, or the back arrow when it was used; the switch; the picked row), else the app options button when a menu item asked, and the switch when Switch back asked; on Close without saving, wherever the action that asked would put focus if there were no unsaved change (§5.2) | keyboard: from an editor field press Escape (desktop) or Back; on a wide window move focus to a conversation row and press Enter; open the app options and choose Contacts; each time Continue editing returns focus as this row says and the editor keeps its change; on a wide window, switch, open the new identity's card, change a field and, while the switch's snackbar shows, Tab to Switch back and press Enter: Continue editing puts focus on the switch, and the switch's snackbar does not show again; then the same three with Close without saving: after Back, focus on the identity's row or the control that opened the editor; after the picked row, on the conversation's header title; after Contacts, on its page title |
   | an identity added | its new row in the list | keyboard |
   | Add an identity at the bound | `IdentityLimit` | keyboard |
   | Make default, and its Undo | stays on the overflow button while Make default runs (the row below); when Make default ends done with focus still there: the page's title when the page's overflow menu is left with no item (identities F31), else the overflow button; its Undo: the snackbar closes as it is pressed and focus goes to the overflow button, which is drawn again with Make default in its menu (F31), and stays there when the Undo ends done; an Undo the device refuses: the page's title, with no button drawn, when Make default had left the page's overflow menu with no item (F31), else the overflow button | keyboard, with identities acceptance 14a; its refused-Undo run blocked, not passed, as item 25's refused call is |
   | Make default, Turn off, Turn on or an Undo while it runs (§5.2, "While a change runs") | stays on the overflow button, its accessible name `IdentityChanging`; when the change ends: if focus is still there, or in the button's menu opened while the change runs, an open menu closes, and focus is on the button when the button is still there, else on the page's title (identities F31), as the row for its end says, unless the change's identity left while it ran (the row "a change that ends after its identity left while it ran"); if focus is on the Undo of a snackbar that the end's snackbar replaces, held or not, as the row "a snackbar goes while its Undo has focus" says; if focus is on the Switch back of a switch's snackbar that the end's snackbar replaces, as the row "a switch's snackbar goes while focus is on Switch back" says; else focus stays where the person moved it | keyboard and desktop screen reader, both blocked, not passed, until a hook can hold Make default's answer, and for the Turn on run until a hook can hold Turn on's answer (item 25; no build has either, rust-ui-dev's to add); then, keyboard: item 25's held run; item 25's run of Turn on with its answer held, with the menu opened from the overflow button before the answer is released: the menu closes and focus is on the overflow button, which is still drawn because the identity turned on is not the default and is offered Make default; with two identities held, both on and the first the default, item 25's held Make default run on the other one's page, with the menu opened before the answer is released: the menu closes, no button is drawn and focus is on the page's title (the view's closing of the menu when its button goes is the build's F28 rule in `app.slint`, `changed own-overflow-shown`, on the card editor; no test yet covers an identity's page, nor a menu closing while its button stays); desktop screen reader: the button read as `IdentityChanging` while it runs |
   | a snackbar's Undo reached while Make default, Turn off, Turn on or an Undo of one runs (§5.2, "While a change runs") | stays on the Undo, which is shown disabled and named `IdentityUndoWaiting`, nothing announced when the hold starts; a press sends nothing; its Tab stop kept; when the change ends, the snackbar that the end shows replaces the Undo's snackbar, except at an end that shows none because the change's identity left while it ran (§5.2), when the Undo is named `Undo` again and focus stays; the snackbar can also close first, for example at its 2 minutes or when a settle that starts while the change runs withdraws it (§5.2); however it closes, focus moves as the row "a snackbar goes while its Undo has focus" says | keyboard and desktop screen reader, both blocked, not passed, until a hook can hold Turn on's answer, and for the run at the snackbar's 2 minutes the endpoint list read back too (item 25); then, keyboard: the two Turn on runs of item 25; desktop screen reader: the Undo's name `IdentityUndoWaiting` and its unavailable state, not yet read over AT-SPI by any window check, rust-ui-dev's (on Linux the toolkit reported a disabled button as usable until Slint 1.19.1, as rust-ui-dev-01's OBSERVATION 01a29e05 found; from that release on the toolkit does not, as the plan's §18 records); TalkBack blocked (§8); the view's part has tests in `crates/human/ui-slint/tests/identities.rs`: `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end` (the name while held, and focus when Turn on's end replaces the snackbar), `a_held_undos_snackbar_closing_at_two_minutes_moves_focus_to_the_button` (the close at 2 minutes), `a_held_undo_on_another_page_gives_focus_to_the_new_undo` (the end's snackbar with an Undo of its own; the test holds the Undo of one identity's snackbar while another identity's page is shown, a setting that the build allows today and §5.2 does not, since leaving a page closes its snackbar: changing that setting is rust-ui-dev's, and the focus target the test checks is still right); and the model test `a_change_ending_under_a_held_undo_asks_focus_from_it`, in `crates/human/ui-model/src/identity_default.rs`, checks the focus that a done or refused end asks for; none replaces the keyboard and screen-reader runs above |
   | a change that ends unknown (§5.2) | as after a refusal: the same three cases that the row "a change refused" gives for Make default, Turn off, Turn on and an Undo of one | keyboard, blocked, not passed, until a hook can hold Turn on's answer and the endpoint list read back, or make the answer to Make default `Internal` and hold the list read back (item 25; no build has either, rust-ui-dev's to add); then item 25's two runs whose list is held: the Turn on run at the snackbar's 2 minutes, and the run with Make default's answer made `Internal` and the list read back held as well; both reach only the case where focus stays on the overflow button; the case where focus goes to the page's title is blocked, not passed, until a hook can make an Undo's answer `Internal` and hold the list read back, with focus on the overflow button of a page that a Make default left with no item (no build has one, rust-ui-dev's to add); the replaced Undo's case is item 25's first held-Undo Turn on run, with Turn on chosen within 30 seconds of `ConfirmIdentityOff` appearing, so that the change ends within the snackbar's 2 minutes, and with Turn on's answer not released and the endpoint list read back held as well: `IdentityChangeUnknown`, which has no Undo (§10), replaces the held Undo's snackbar and focus is on the overflow button; this case is blocked, not passed, in the same way as the Turn on run at the snackbar's 2 minutes; the replaced Switch back's case is the change's-end run of the row "a switch's snackbar goes while focus is on Switch back" with Turn on's answer not released and the endpoint list read back held as well, so that the change ends unknown: focus on the switch when `IdentityChangeUnknown` replaces the switch's snackbar; the case of focus anywhere else is the same run with focus moved, before the change ends, to a control that is neither a snackbar's Undo nor Switch back: focus stays there; these last two runs are blocked, not passed, in the same way as the Turn on run at the snackbar's 2 minutes |
   | a change that ends after its identity left while it ran (§5.2, "When its identity leaves while it runs") | does not move: focus stays where F22 put it when the identity left (identities §11), or where the person moved it since; no snackbar and nothing announced | keyboard, desktop only (identities acceptance 13's take-out, since identity-key item 47 records no way to remove an identity outside the app on Android), blocked, not passed, until a hook can hold Turn on's answer (item 25; rust-ui-dev's to add); then, with three identities held, the first one in front and the default, and the third an added identity that is off: Turn on chosen on the third's page with its answer held, the third's endpoint taken out outside the app with its key file kept (the third is not the default, so the remove is not refused), a reconnection made so that the list answers, and focus then where F22 puts it, then the answer released as done: no snackbar, focus where it was before the release, the third not listed; the control run, the same until the list has answered without the third, then the third's endpoint configured again and a second reconnection made, so that a list that answered holds the third's id again (identities §7), before the answer is released as done: `ConfirmIdentityOn` naming the third. Both runs release the answer within 30 seconds of choosing Turn on (the add's wait, identities §6.2), as item 25's held Turn on run does, because an answer released after that wait is lost (§5.2, "Its answer is lost"). A reconnection here is a daemon restart (identities acceptance 13's take-out run), and a restart drops a call that the device has not answered. Each run is therefore blocked, not passed, until item 25's hook holds Turn on's answer after the device has given it: a restart cannot drop an answer that the device has already given. A run is blocked as well if its change ends before the answer is released: in either run with `IdentityChangeUnknown`, or in the control run with no snackbar. In that case, what the client showed is reported to rust-ui-dev. Make default's case cannot be set up with its answer held: once the device has made the third its default, `admin.endpoints.remove` refuses the take-out with `default` (`LOCAL-IPC.md`, the endpoint set's methods; identities acceptance 13). Make default's two runs, one with the call released and one with the call answered `Internal` and the list read back lacking the third's id, each ending with no snackbar, are blocked, not passed, until a hook can hold Make default's call before the device takes it (no build has one, rust-ui-dev's to add); in both runs, the take-out is then sent while the call is held |
   | a snackbar goes while its Undo has focus, held or not, by anything but a press of that Undo: on an identity's page, for example replaced by a new snackbar, at its 2 minutes, or withdrawn by a settle (identity-key §5.4) or, for a Make default's Undo, by a list that answers; on another screen, replaced by the snackbar of a change's end (§5.2, "When a snackbar goes while its Undo has focus") | on an identity's page: the new snackbar's Undo when a new snackbar replaces it and has an Undo; else the page's overflow button when the page still has it; else the page's title (identities F31); on another screen: that screen's own rule (message-swipe §11 item 21's row "the snackbar is swiped away or replaced, focus on its Undo" in a conversation and on Chats; the title of the page shown, as identities F16 gives, on a contact page or the Contacts list), else the title of the page shown | keyboard: item 25's two Turn on runs (blocked as their row above says); with two identities held, the other one turned on and the default, turn the first off on its page, Shift+Tab to the snackbar's Undo, and wait: at the snackbar's 2 minutes focus is on the overflow button; a settle's withdrawal with focus on the Undo, as identity-key's acceptance 47 (e) with Shift+Tab to the Undo before the reconnection: focus on the overflow button; the same with Turn on chosen, its answer held, before the reconnection (the held Undo withdrawn by the settle), blocked as item 25's Turn on runs are; on another screen, a change chosen on an identity's page with its answer held, the person then in a conversation, a message's swipe action taken there and Shift+Tab to its Undo before the answer is released: focus as message-swipe §11 item 21's row gives, and this last run is blocked, not passed, until a hook can hold the change's answer, as above; the same run on Chats (a hide's Undo), on a contact page or on the Contacts list (a Remove's or Move's Undo) is blocked in the same way; for the page's title as the target: with two identities held, Make default chosen on the one that is not the default (its overflow button is then removed, identities F31), Tab to the snackbar's Undo, and wait: at the snackbar's 2 minutes focus is on the page's title; a Make default's Undo withdrawn by a list that answers, on desktop only, since identity-key item 47 records no way to remove an identity outside the app on Android: with three identities held and on, the first one in front (so that the identity removed is not in front, and no `ConfirmIdentityRemovedSwitched` can replace the Undo's snackbar) and the second one the default, Make default chosen on the third, Tab to the snackbar's Undo, then the second identity's endpoint removed outside the app and a reconnection made, as identity-key's acceptance 47 (e) does: the snackbar and its Undo close and focus is on the page's title. The view's and model's part of the identity page's targets has tests, none of which replaces the runs above: in `crates/human/ui-slint/tests/identities.rs`, `an_undo_not_held_closing_at_two_minutes_moves_focus_to_the_button`, `a_make_default_undo_closing_at_two_minutes_moves_focus_to_the_title`, `a_make_default_undo_withdrawn_by_a_list_moves_focus_from_the_undo` and, for a conversation, `a_changes_end_replacing_the_swipe_snackbar_under_its_undo_focuses_the_kept_row`; in `crates/human/ui-model`, `an_undos_snackbar_closing_at_its_time_says_it_went_held_or_not` and `an_undo_withdrawn_or_replaced_says_it_went` (`src/identity_default.rs`) and, for a settle's withdrawal, in the model only, `a_marked_settle_keeps_turn_on_disabled_and_withdraws_the_undo` (`src/identity_replace.rs`) |
   | Remove this identity: the dialog opens / is cancelled | Cancel / the overflow button | keyboard |
   | an identity removed, two or more left (in front or not) | the next row, else the previous | keyboard |
   | an identity removed, one left | Chats' title | keyboard |
   | Turn off / Turn on this identity, and Turn off's Undo | Turn off or Turn on: stays on the overflow button while it runs (the row "Make default, Turn off, Turn on or an Undo while it runs") and, when it ends done, there as long as the button is still drawn. The button is still drawn because an identity turned on is not the default and is offered Make default, and an identity turned off is offered Turn on (§5.2). The exception is the first identity while a replaces record names it with its second mark unset: that identity is offered no Turn on (§5.2; identity-key acceptance 46(h)), so when it is turned off its overflow holds no item, no button is drawn and focus goes to the page's title, as the row "Make default, Turn off, Turn on or an Undo while it runs" says; Turn off's Undo: the snackbar closes as the Undo is pressed and focus goes to the overflow button, and stays there when the Undo ends done | keyboard: with two identities held and on, the second the default, Turn off the first on its page: focus on the overflow button; Shift+Tab to the snackbar's Undo and press Enter: the snackbar closes and focus is on the overflow button; Turn off again and choose Turn on from the menu: focus on the overflow button; the first identity named by a replaces record with its second mark unset: identity-key acceptance 46(h)'s Turn off, focus on the page's title |
   | a change refused (Make default, Remove, Turn off, Turn on, or an Undo of one) | Remove: the identity page's overflow button, its dialog closed first (identities F29); the others, as §5.2's "When the device refuses" gives: focus on the overflow button, or in its open menu, is on the button when the page, as it was, still has the button, the menu closed, and goes to the page's title when the page has no button (as after a refused Undo of a Make default, identities F31); focus on the Undo of a snackbar that the refusal's own snackbar replaces goes as the row "a snackbar goes while its Undo has focus" says, and on the Switch back of a switch's snackbar that the refusal's snackbar replaces, as the row "a switch's snackbar goes while focus is on Switch back" says; focus anywhere else stays where it is | keyboard; for Make default, Turn off, Turn on and an Undo of one, blocked, not passed, as item 25's refused call is; the page's title: identities acceptance 14a's refused-Undo run, blocked in the same way; focus on a replaced snackbar's Undo or Switch back, or anywhere else, when the refusal comes: blocked, not passed, until a hook can hold a change's answer and then refuse it (item 25; no build has one, rust-ui-dev's to add); the view's part of the replaced Undo's case has the test `a_held_undo_is_named_waiting_and_its_focus_goes_to_the_button_at_the_end` in `crates/human/ui-slint/tests/identities.rs`, which runs a refused end as well as a done one, and does not replace the keyboard run |
   | the switch activated | the switcher's chosen row | keyboard |
   | the switcher closed with nothing changed | the switch | keyboard |
   | a switch, from the switcher or Switch back | the switch, naming the new identity | keyboard |
   | a notification of another identity opened | the transition's text, then the title of that identity's Chats (identities F18; §5.7.5) | keyboard; TalkBack blocked (§8) |
   | a notification of the identity in front opened (§5.7.5) | the control that had focus, where it is still shown; on a narrow layout where Chats takes a conversation's place, also where a page or a sheet over that conversation closes with it, that conversation's row, else the title of Chats (look spec §5, "Back to Chats"); where a share sheet stays up over its conversation (a wide layout) and a page opened from it closes, the sheet's control that opened the page, as after Back from that page; anywhere else, the title of Chats | keyboard, on Android, the notification raised by a post that arrives while the shade is down, then opened: on a narrow window, from a conversation with focus on its header title: Chats shows, focus on that conversation's row; on a narrow window, from Contacts opened from the menu: Chats shows, focus on its title; on a wide window, with a conversation in the second pane and focus on its composer: the conversation stays shown, and focus stays on the composer; on a narrow window, with the share sheet over a direct conversation and the editor opened by its Edit your card, nothing changed: Chats shows, focus on that conversation's row; on a wide window, the same: the sheet still shows over its conversation, focus on Edit your card; on a wide window, from a sheet whose card has no name, the editor opened by Add your name, nothing changed: focus on Add your name; on a wide window, from a sheet in identity-key §4.3's state, the page opened by Open your card, nothing changed: the sheet still shows over its conversation, focus on Open your card, blocked, not passed, until a recorded method puts an identity's key in one of identity-key §3's states on Android (identity-key's acceptance names the states, not a way to set one on a phone; rust-ui-dev's to name). The post that raises the notification arrives in a conversation of the identity in front, and never in a conversation that the run shows. The desktop has no system notification (identities §9), so this row has no desktop run; TalkBack blocked (§8) |
   | while the switch's snackbar shows (§5.7.3, "Where the switch's snackbar shows, and when it closes"): a conversation, Contacts, Trust, Your identities or a page opened over Chats on a narrow layout, or, on a wide layout, the list stepping aside while the on-screen keyboard is up | where that way of opening puts it; when the list steps aside, focus stays in the composer (android-review F9); the snackbar closes, and going Back to Chats, or the list coming back, does not show it again | keyboard: on a narrow window with two identities held, switch from the switcher, then, within its 2 minutes, open a conversation from Chats and go Back within 3 s of opening it, before the snackbar's own time could have run out while focus was off Chats (message-swipe §6), so that a snackbar only hidden under the conversation would still show: no snackbar on Chats, and Tab and Shift+Tab reach no Switch back; on the desktop, a second run: on a wide window, with a conversation open in the second pane while the snackbar shows, make the window narrow within 2 s of opening the conversation and wide again within 2 s of narrowing it, for the same reason (the snackbar's time has run from the moment focus left Chats for the conversation, because Tab reaches the second pane after the list pane and its snackbar, so focus there is outside the snackbar's span, message-swipe §6; before narrowing, pressing Tab repeatedly from Switch back reaches the second pane's controls before it comes back to the list pane's title, and that order is the check that the second pane is outside the span): the snackbar closes when the window is made narrow, and making the window wide again does not show it again; on Android, a third run: with the phone in landscape on a wide layout and a conversation open in the second pane while the snackbar shows, tap the composer within 2 s of opening the conversation, so that the on-screen keyboard opens and the list steps aside, and close the keyboard with Back within 2 s of its opening, for the same reason as the second run: while the keyboard is up, focus is in the composer, and when the keyboard closes, the list is back with no snackbar at its foot and no Switch back anywhere; if the list does not step aside on the phone at its current font size (the room above the keyboard is enough for the messages), the run is blocked, not passed; the desktop has no on-screen keyboard that steps the list aside, so only Android has this run |
   | a switch's snackbar goes while focus is on Switch back, by anything but its press: for example replaced by the snackbar of a change's end, or at its 2 minutes (§5.2, "When a snackbar goes while its Undo has focus") | the switch, which is on every screen that shows the snackbar (§5.7.3, "Where the switch's snackbar shows, and when it closes"); when a switch of identity, or leaving the screen, closes the snackbar, focus goes where that switch or that way of leaving puts it | keyboard: with two identities held, switch from the switcher, move focus to Switch back with Tab or Shift+Tab, and wait: at the snackbar's 2 minutes focus is on the switch; replaced by a change's end: with two identities held, the first one in front, and the first turned off on its page, Turn on chosen there with its answer held, then a switch from the switcher, focus moved to Switch back, and the answer released: focus on the switch, blocked, not passed, as item 25's Turn on runs are; both runs again with the first identity in front and a notification of the second opened on Android in place of the switch: focus on the switch, the change's-end run blocked as above |
   | the share sheet opens | Cancel when the primary would send the card (Share, Share without the photo) or no primary is offered; Add your name when the card has no name (§5.3, "Focus when the sheet opens") | keyboard: open the sheet from the overflow with Enter, press Enter again: the sheet closes and nothing is sent (no own card row appears); open it again, Tab: focus on Edit your card, Tab: focus on Share; open the sheet in the same way for an identity whose card has no name: focus on Add your name |
   | the sheet closes after Share | the control that opened it; the header title when that was the empty conversation's offer | keyboard |
   | a Share, or Share without the photo, while it runs (§5.3, "While Share runs") | stays where it was; from 400 ms, Share's accessible name is `ShareCardSending`; Cancel and Edit your card are not reached, and Back, Escape and a tap on the scrim do nothing | keyboard, with item 31's held Share; desktop screen reader: Share read as `ShareCardSending` once the indicator shows |
   | a Share that sent nothing (§5.3) | the line above the actions, `ShareCardNotSent` or `ShareCardNotSentChanged`, never the primary | keyboard, with item 31's runs: after the line has focus, Enter does nothing and no own card row appears; desktop screen reader: the line read when focus moves to it, with no other announcement; TalkBack blocked (§8) |
   | a notification opened while a Share runs (§5.3, "When something other than the person's action on the sheet closes the sheet") | while it runs on a sheet that shows it, stays where it was, as the row for a Share while it runs says; while it runs and no sheet shows it, or on a sheet that shows a line and no running Share, as the opening's own row says, at once (§5.3, "A line holds no change by itself"), except while a replacement's switch waits for the sheet to close, where the replacement's row below holds; after a Share that made the row, as the opening's own row says (the transition's text, then the title of that identity's Chats, for another identity's notification), except while a replacement's switch waits behind the same Share, where the replacement's row below holds; after a Share that sent nothing, the line, as the row for a Share that sent nothing says | keyboard, with item 31 (g) and (l); TalkBack blocked (§8) |
   | the share sheet's window made again while the same start runs (§5.3, the same bullet as the row above), which shows no sheet | where `design/2026-10-22-add-a-peer.md` §5.1 lands the new window, as for any screen | keyboard, with item 31 (h) |
   | the share sheet opened over the conversation whose Share still runs, after its earlier sheet closed (§5.3, "One Share at a time in an identity") | Share, which shows its indicator and is named `ShareCardSending` from the moment the sheet opens, and cannot be activated again; then, at the Share's ending, as the row "the sheet closes after Share" or the row "a Share that sent nothing" says | keyboard, with item 31 (l) |
   | Share chosen on a sheet over another conversation of an identity whose Share runs (§5.3, the same bullet as the row above) | the line, as the row for a Share that sent nothing says | keyboard, with item 31 (l) |
   | a replacement that finishes while a Share runs (§5.3, "A replacement that finishes while Share runs") | while the Share runs on a sheet that shows it, stays where it was; on a sheet that shows a line and no running Share, or with no sheet, `KeyReplaced` at once (§5.3, "A line holds no change by itself"); after a Share that made the row, `KeyReplaced` (identity-key §5.4); after a Share that sent nothing, the line, and `KeyReplaced` once the sheet closes; when the identity in front leaves the held list while the switch waits, `KeyReplaced` on the new identity's card page at the leaving (the first case of identities' F22), with `ConfirmIdentityRemoved` taking no focus and announced once after it; after the window is made again while the switch waits, `KeyReplaced` in the new window, at once; wherever the switch is carried out, a notification opening that the rule drops (held behind the same Share, made while the line shows, or made while the switch waits for the service) moves no focus (§5.3, "An opening held with the switch") | keyboard, with item 31 (m) |
   | the network service stopping while a replacement's switch waits behind a Share (§5.3, "A replacement that finishes while Share runs") | after the screen lock's stop, `KeyReplaced`, at once; after any other stop, `KeyReplaced` once the service runs again, never the composer; when the identity in front left the held list while the service was stopped and the start after the stop meets the condition of §5.3's sub-bullet on that event, `KeyReplaced` on the new identity's card page at that start, with `ConfirmIdentityRemoved` taking no focus and announced once after it (§5.3, the end of the sub-bullet on the identity in front leaving while the switch waits) | keyboard, with item 31 (m) |
   | the network service stopping with the sheet up (§5.3, "When something other than the person's action on the sheet closes the sheet"), at any stop, which closes the sheet whether a Share is running or not, also behind a page the sheet opened | where the window puts it for the screen it shows after the stop (with a page the sheet opened still shown, that page; once that page is closed, where the window puts it for the screen beneath, without the sheet); at a stop after which the restart is refused until the person authenticates (`design/2026-11-05-unlock-policy-pending.md` §11), then where the window puts it when it shows the conversation again, without the sheet; never the composer | keyboard, with item 31 (i) |
   | the sheet closes without Share, in any way (Cancel, Back, a tap on the scrim, Escape), also after a Share that sent nothing | what opened it (the overflow button or the offer's button); when that was the offer's button and the offer disappeared while the sheet was up (the conversation started to show an item), the conversation's header title, never the composer (§5.3) | keyboard: open the sheet from the offer, Cancel: focus on the offer's Share a card; open it from the offer again, have the peer send a message, then Cancel: focus on the header title, the on-screen keyboard closed; both steps again with Escape (desktop) or Back (Android) in place of Cancel; on both platforms, the second step again with a tap on the scrim in place of Cancel, then one Tab, which lands on the stop after the header title |
   | the offer's Share a card has focus and the offer disappears (the conversation starts to show an item: one arrives, or an Undo brings one back, §5.3) | the conversation's header title, never the composer | keyboard: in an empty direct conversation, Tab to Share a card, have the peer send a message: focus on the header title, the on-screen keyboard closed |
   | Accept (button, menu item, custom action or swipe) | the confirmation row (focusable), read once with `CardUndoHint`: no live announcement of `ConfirmContactSaved` or `ConfirmContactUpdated` follows (§8 Announcements); the snackbar's timeout waits while focus is between the row and the snackbar, for at most 2 minutes (§5.4.2) | keyboard: with three or more rows after the confirmation row, wait past 6 s on the row, then move one stop at a time, more than 6 s apart, to Undo, and Undo is still reached; move focus to something before the row, then back to the row within 6 s, wait past 6 s, and Undo is still reached; with start-window's test ceiling (its §10 item 14) page up in a conversation until a gap forms below a card proposal, and accept the proposal; then make the gap's read fail (the hook of its §10 item 7) and move focus down from the confirmation row until the gap's failure row shows; wait past 6 s on its Try again, then move on to Undo, and Undo is still reached; pointer Accept with no further input: the snackbar closes by 2 minutes; desktop screen reader: in a case N and a case U accept, the row is read with `CardUndoHint` and neither "Contact saved" nor "Contact updated" follows; TalkBack blocked (§8); swipe with TalkBack cannot occur |
   | Decline, by button, menu item or keyboard | message-swipe §7's removal rule: only if focus was in the row, to the next row's first control, else the previous row's, else the conversation's header title; never the composer | keyboard |
   | Decline by a touch swipe | message-swipe §7's removal rule, as in the row above: focus moves only if it was in the row; focus anywhere else stays where it was | keyboard focus set elsewhere first, then a swipe, then one Tab (message-swipe §11 item 21); once more with keyboard focus set on the row's Decline button first |
   | own card row: Cancel from its menu or by keyboard (§5.5) | message-swipe §7's removal rule: only if focus was in the row, to the next row's first control, else the previous row's, else the conversation's header title | keyboard: Shift+F10 on a Not sent card row, Cancel; once with a row after it, once as the conversation's last row |
   | own card row: Cancel by a touch swipe | message-swipe §7's removal rule, as in the row above, when the Cancel succeeds: focus moves only if it was in the row; focus anywhere else stays where it was | keyboard focus set on another row first, then a swipe, then one Tab (message-swipe §11 item 21); once more with keyboard focus set on the row's bubble first |
   | own card row: the Cancel's Undo | the restored row's bubble, its first control | keyboard: after the Cancel above, Undo from the snackbar |
   | own card row: the Cancel's Undo refused | the next row's first control, else the previous row's, else the conversation's header title (message-swipe §7) | keyboard, with the store degraded before Undo |
   | own card row: Retry from its menu | the row's bubble | keyboard: Shift+F10 on a Not sent card row, Retry |
   | own card row Accepted while its menu is open | the row's bubble, the menu closed | keyboard, with a test seam holding the row until the menu is open |
   | own card row Accepted: Enter, Menu key or Shift+F10 on its bubble | stays on the bubble; no menu opens | keyboard |
   | Undo of Accept or Decline | the proposal row's Accept | keyboard |
   | case S Close | as Decline | keyboard |
   | the proposal's menu opens (Menu key or Shift+F10 on a row control, long press, secondary click) | its first item | keyboard: Menu key and Shift+F10 from each of Copy PeerId, Open your contact (a warned row), Decline, Accept, and Close (case S); long press (Android) and secondary click (desktop), each after a Tab has put keyboard focus on Copy PeerId. After the press no ring is drawn, because the press hid it (look §7). Enter then chooses the menu's first item, Accept (Close in case S), and the confirmation row shows (in case S, the row leaves, as after Decline). An Enter that reached Copy PeerId instead would copy the PeerId and leave the row in place. Choosing Accept or Close answers the proposal, so the checks in the next line of this table run on a new proposal |
   | the proposal's menu closes with nothing chosen (Escape, Back, outside) | the control where the key that opened it was pressed; after a long press or secondary click, Copy PeerId | keyboard: opened from Accept, Escape returns focus to Accept; after a secondary click (desktop) or a long press (Android), Escape (desktop) or Back (Android) closes the menu with no ring drawn, because the press hid it (look §7). One Tab then draws the ring on the control after Copy PeerId: Open your contact on a row that shows `CardSameName`, Close in case S, and Decline on any other row |
   | a menu item that leaves the row in place: Copy PeerId, or Accept refused by a degraded store | as the row above | keyboard: Shift+F10 on Decline, choose Copy PeerId, focus on Decline; with the store degraded, Shift+F10 on Accept, choose Accept, focus on Accept |
   | snackbar appears (except after Accept, above) | stays where it was; the snackbar is reached after the page's content, and it is last in the order except in two places: in a conversation, the composer, or the line a channel shows in the composer's place, comes after the snackbar (message-swipe §6); on an identity's page, the overflow button comes after the snackbar (identities §11) | keyboard |
   | Open your contact {name} on a row showing `CardSameName`, or a shares-a-device link | the contact page title; Back returns to the control that opened it | keyboard |
   | contact deleted | the Contacts list's first row, else its empty text | keyboard |
   | Undo of Delete contact | the restored contact's row on the Contacts list; when the list is not the page shown (the snackbar stays on screen when the person opens a contact page, §6.2), the title of the page shown, and the page shown does not change; when the Undo is withdrawn while it has focus, or refused when pressed, the title of the page shown, as the identities note's §11, F16, gives for the Undo of Remove and the Undo of Move | keyboard: delete a contact, then Undo on the Contacts list: focus on the restored row, at its place in the sort; delete a contact, open another contact's page from the list, then Undo there: that page stays, focus on its title; on the Contacts list, Undo pressed with the store degraded: focus on the list's title. A withdrawal while Undo has focus is not checked: the events that withdraw it (an Accept, or Details' Add as a contact) happen in a conversation, and leaving the Contacts list and the contact pages closes the snackbar first |
   | Move: the picker opens | the first eligible contact | keyboard |
   | Move: the picker or the confirmation cancelled, or Move refused (`MoveRouteNotMoved`) | the identities note's §11, F33 | as F33 says |
   | Move route dialog | Cancel; after Move, the moved-to contact's page title, and after a refused Move, as F33 says; its Undo withdrawn or refused, the identities note's §11, F16 | keyboard |
   | Undo of a Move | the moved route's row on the source contact's page, recreated if needed | keyboard |
   | R or K raised by a refused start, at a launch or over another screen (Android) | its heading (`design/2026-10-19-android-identity.md` §8) | the identity note's §10 item 15, its bullet on R; K waits on a hook, as K1 over a screen already showing does |
   | A start refused again while R is showing, R staying (Android): Try again's start or a platform restart | stays where it was (`design/2026-10-19-android-identity.md` §8) | the identity note's §10 item 15, its bullet on R; for Try again with its prompt cancelled, unlock note A15 |
   | Discard pressed (R or K) | the dialog's Cancel | keyboard |
   | dialog cancelled | the Discard button | keyboard |
   | discard failed | the failure line (focusable) | keyboard |
   | after a discard, Chats opens | the notice banner | keyboard |

2. Sharing sends only on Share: opening a conversation, receiving a card,
   connecting and the offer itself send nothing (check: the peer's
   receiving client shows no card; the sender's conversation shows no
   own card row).
3. A channel's overflow has no Share a card; no share sheet is
   reachable from a channel.
4. The share sheet shows the conversation's identity's card and no
   choice; with two identities, a share from a `work` conversation
   arrives at the counterparty as "A. Rossi" with `source_endpoint`
   `work`, and from a `human` conversation as "Anna Rossi" with
   `human`, measured at the counterparty.
5. Two identities sharing their cards to one counterparty: the
   counterparty's proposals each show only their own card's name, the
   second is case P naming the first contact, and no screen of theirs
   names an identity of the sender that did not write to them.
6. A proposal shows the claim, the full PeerId (copy gives the exact
   canonical form), "includes a photo" when Accept would write the
   card's photo (§5.4), and the
   "goes at close" line; before Accept no decoded photo appears anywhere,
   and a test pins that the decoder is not called (rust-ui-dev).
7. Each case P, N, D, U, E and S of §5.4.1 shows its context line and Accept
   label, and Accept does what the table says. On every row that shows
   `CardSameName` (case D, and the case P, U and E fixtures below that
   show it), a right swipe past the commit threshold does not move the
   row, shows no accept reveal and does not accept, and the store is
   unchanged; a left swipe declines. On the case P fixture without
   `CardSameName` ("Carol"), the right swipe accepts (§5.4.4). In case
   E, a locally edited name is unchanged after Accept. A later card with no photo
   arrives on a route of a contact whose photo came from an earlier card: the proposal is case U and shows `CardUpdatesPhotoRemoved`;
   after Accept the contact has no photo, and Undo gives it back. When the
   name matches, the same later card, against a contact whose photo
   the person chose, is case S: it shows `CardKeepsPhoto` and no
   `CardSame`, and Accept is not offered. A later
   card whose photo fails to decode, against a contact whose photo came
   from a card, shows `CardPhotoNotUsedRemoved` on the confirmation row and
   leaves no photo; against a contact with none, `CardPhotoNotUsed`.
   Case E: a contact the person named themselves, whose photo came from
   an earlier card, meets a later card with another name and no photo:
   the proposal shows `CardKeepsEdit` and `CardUpdatesPhotoRemoved`,
   and after Accept the name is unchanged and the photo is gone. The
   same contact, as it was before that Accept, meets a later card with
   another name and a photo that fails to decode: the proposal shows
   `CardKeepsEdit` and `CardUpdatesPhoto`, and the confirmation row
   shows `CardPhotoNotUsedRemoved`.
   After Remove photo (§6.3) on a contact whose name came from a card,
   a later card with the same name and a photo is case S: it shows
   `CardKeepsNoPhoto` and Close, and shows none of `CardSame`,
   `CardKeepsPhoto` and `CardIncludesPhoto`; after Close the contact
   still has no photo. A later card with the same name and no photo
   is case S too: it shows `CardSame` and no photo line. When a later card with another name and a photo
   arrives for the same contact, the proposal is case E and shows
   `CardUpdatesName` and `CardKeepsNoPhoto`, and neither
   `CardKeepsPhoto` nor `CardIncludesPhoto`; after Accept the name is
   the card's and the contact still has no photo. Control: the same
   card against the contact as it was before Remove photo is case U
   and shows `CardIncludesPhoto` and `CardUpdatesPhoto`.
   Fixtures for D against a contact "Anna Rossi": a card "Anna" +
   "Rossi"; "Аnna" (Cyrillic А) + "Rossi"; a name "Anna Rossi" with
   U+00A0 between the words and no surname; "Ａnna" (fullwidth) +
   "Rossi" — each shows `CardSameName`. Fixtures for D that the case key does
   not join, each card against a contact of the plain name, on
   another PeerId: "ꓮda" (Lisu U+A4EE) against "Ada"; "Ꭰave"
   (Cherokee U+13A0) against "Dave"; "ꓟax" (Lisu U+A4DF) against
   "Max"; "Βob" (Greek U+0392) against "Bob"; "Alſie" (long s,
   U+017F) against "Alfie"; "J０hn" (fullwidth digit zero U+FF10)
   against "John" — each shows `CardSameName`. "Alſie" is joined only
   by the shape key and "J０hn" only by the compatibility shape key, so
   a build that leaves out either shape key fails one of these fixtures. A card "Ian" against a contact "ian", a pair that only
   the case key joins, also shows `CardSameName`. Controls: a card "Mia" against a
   contact "Max", and "Hanna" + "Rossi" against "Anna Rossi", are case
   N and show no `CardSameName`. Each pair is also checked by §5.4.1's
   three keys directly, as a unit test of the store's comparison
   (rust-ui-dev). A card from a second endpoint
   of contact Carol's PeerId is case P: Accept leaves two contacts, each
   holding one route, Carol unchanged, and each contact page naming the
   other as sharing its device. A card naming itself "Anna Rossi" from
   a new route of Carol's PeerId (case P), and one from Carol's own route
   (case U), each show `CardSameName` naming the "Anna Rossi" on another
   PeerId before Accept; a card naming itself "Carol" on another route
   of Carol's PeerId shows case P's line and no `CardSameName`. A
   contact named Dan has a photo the person chose locally and a name
   that is not a local edit. A card naming itself "Anna Rossi", with a
   photo, from Dan's route is case E: the name changes and the photo
   stays. It shows `CardSameName` and
   `CardKeepsPhoto`, and no `CardIncludesPhoto`, and its right swipe is withheld. While a right
   drag is held past the threshold and not yet released, an action of
   §5.4.5 adds the warning to the row: the row returns to rest, and
   the later release accepts nothing. On desktop, with no contact
   named "Anna Rossi", the person drags the row of a card naming itself
   "Anna Rossi" right with the pointer past the threshold and holds it
   there, and then, from the keyboard, accepts another proposal that saves a contact "Anna
   Rossi" on another PeerId. While a withheld right
   drag is held, an action of §5.4.5 removes the warning: the row
   stays still, and the release accepts nothing. On desktop, again
   with no contact named "Anna Rossi" at the start, the person first
   accepts, from the keyboard, the proposal that saves a contact
   "Anna Rossi" on another PeerId, so that the row shows the warning.
   Then the person starts a right drag on the row with the pointer,
   moves the pointer past the threshold and holds it there, and then
   chooses, from the keyboard, the Undo of that Accept. A left drag held past the
   threshold while the warning appears or disappears still declines on
   release. The right swipe is withheld on the case D row and on case
   E's "Anna Rossi" row. On each of them, the menu holds Accept with
   the case label ("Accept as a new contact" for case D, "Update
   contact" for case E), Decline and Copy PeerId. Choosing that
   Accept saves the card exactly as the button does, with the same
   confirmation row and snackbar. The row's Accept custom action on
   Android does the same (TalkBack blocked, §8). The menu opens by the
   Menu key and by Shift+F10 with focus on each of Copy PeerId, Open
   your contact, Decline and Accept, by a long press, and on the
   desktop by a secondary click. Enter on each of those controls does
   that control's action and opens no menu. On Android,
   on the case D row and on case E's "Anna Rossi" row, a long press
   that slides onto Accept and lifts there leaves the menu open with
   nothing saved. Then a tap on Accept saves the card. On a case N row,
   the same slide and lift accepts the card. On each of these rows the
   menu opens under the card when there is room below it, above the
   card when there is not, and over the card at the top of the visible
   area when there is room on neither side (a case D card at 200 %
   text). In each of the three places, two long presses at different points
   of the card open the menu at the same place.
8. Delete contact Carol, then accept a card on one of Carol's routes
   (case N): Delete's Undo is gone. An Undo of Delete contact that the
   store refuses (the store degraded before Undo) leaves the contact
   deleted, closes the snackbar and shows the storage notice, and a
   desktop screen reader announces the refusal (§6.3; TalkBack blocked,
   §8). Move a route, then accept a card on
   it: the Move's Undo is gone. No action and no Undo leaves a contact
   holding two routes of one PeerId (the Move picker omits a contact
   that holds a route of that PeerId when the picker opens, and a Move
   to a contact given one after the picker opened is refused with
   `MoveRouteNotMoved`). Accept then Undo leaves the store as before
   the Accept; Decline then restart leaves nothing of the card in the store;
   an unanswered, shown proposal is gone after a restart; an unshown one
   survives it.
9. The title and the list show the accepted name; two contacts with one
   name on two PeerIds each show `{name} ({peer})`, two on one PeerId
   `{name} ({route})`; three named "Anna Rossi", two on PeerId A (routes
   `x` and `y`) and one on B, show A's two as `{name} ({peer}, {route})`
   with different routes and B's as `{name} ({peer})`, each the same on
   its Contacts row and on its contact page's title (§6.3); a contact
   with two routes and no other contact of its name shows the name
   alone on its row and on its page's title; the list preview and the
   notification of a card never contain the claimed name.
10. A right-to-left name inside the proposal heading and the same-name
    note does not reorder the surrounding words (a fixture with an
    Arabic name and a name containing U+202E, which must be refused as a
    format character, HUMAN-CHAT.md).
11. The photo sent is exactly 256 × 256 (or the picture's own smaller
    square, never enlarged), at most 24,576 bytes, and carries no
    metadata block (EXIF, XMP, text chunks), checked on the bytes a test
    captures before send; a JPEG fixture stored with Orientation 6
    arrives with its marker in the corner where a viewer that honours the
    tag shows it. In the card editor, Remove photo writes nothing: with
    a saved photo, Remove photo then Back shows `CardDiscardChanges`,
    and Close without saving leaves the saved photo; Remove photo then Save leaves
    the card with no photo; no snackbar shows in either.
12. A card too large for a low-limit profile is offered "Share without
    the photo" and nothing is sent before the person presses it.
13. R shows Delete stored data… as a third action on both clients (on
    the desktop on its own line at the start side, above Close and Try
    again at the end side, at every width, Try again focused at open,
    Tab running the file path, Delete stored data…, Close, Try again);
    K (Android, key invalidated) shows it as the primary with no Try
    again; both confirm before deleting.
14. The full-discard dialog's two lists are §10's `DiscardStoreLoses`
    and `DiscardStoreKeeps` in the form for the number of identities
    held, and nothing more: with two or more, the lead-in says "for all
    your identities" and the keeps list says every identity stays,
    named by its label until renamed; with one, neither list names
    identities (the lead-in without "for all your identities", the item
    "the name and photo on your card", the keeps list only that this
    device's PeerId and recovery phrase, the peers you trust and your
    network settings are not affected); with a complete
    `human.sqlite.encrypted` the partial dialog shows instead and the
    data is present after the next open; with that copy unopenable the
    full dialog shows and no second dialog follows.
15. In every confirmation dialog of this spec Enter with the initial
    focus cancels; Escape/Back cancels.
16. After a discard, the PeerId, trust and every identity are
    unchanged, each identity's card named by its label, and Chats shows
    `StoreDiscarded` once; in a conversation of any identity, the share
    sheet then shows `ShareCardNoName` and Add your name, never Share,
    until the person saves that identity's card (§5.7.6, "No name
    yet").
17. Every control in this spec is labelled in the accessibility tree
    (desktop now; Android blocked on the bridge), and each swipe has its
    buttons. The proposal's actions are stacked (§5.4): at 100 % and
    at 200 % text, in English and with a case label long enough to
    wrap, on the narrow layout and the wide one, Decline and Accept
    each fill the content column's width on a line of their own,
    Decline above Accept (Close alone in case S); a wrapped label
    shows whole inside its button, each button at least 48 dp high;
    keyboard focus moves in this order: Copy PeerId, Open your contact
    {name} (when the row shows `CardSameName`), Decline, Accept
    (in case S: Copy PeerId, Close). Desktop screen reader: on the
    wide layout, with a contact page open for a contact holding two
    routes, the contact page's overflow is read as `ContactOptions`,
    the Chats ⋮ beside it as `AppOptions`, and each route row's menu
    button as `RouteMenu`; TalkBack blocked (§8).
18. §8's contrast table measured, every row at or above its threshold,
    in both schemes.
19. **One identity in front.** With two identities, `human` in front:
    Chats, Contacts, a contact page and the Move picker show none of
    `work`'s conversations or contacts; a same-name contact under
    `work` raises no `CardSameName` under `human`; the same counterparty
    accepted under both is two contacts, each seen only under its own
    identity. Every screen of §5.7.2's table shows its naming, checked
    screen by screen; with one identity none of it shows and no
    question is asked.
20. **Only §5.7.3's five acts switch.** Starting the app with the
    identity last in front still held, opening a contact, opening Your
    identities or an identity's page, adding an identity and Make
    default each leave the identity in front unchanged; each of the
    five acts switches and names the identity right after, except act 4
    with one identity left, where `ConfirmIdentityRemoved` names the
    removed one and nothing else; choosing another identity in the
    switcher, at once, removes the old identity's rows from the list,
    changes the switch's name and every "As" line, and shows
    `ConfirmIdentitySwitched` (the new rows show as
    `design/2026-11-04-identities.md` §5.4 says); Switch back
    returns. On a wide layout a
    switch closes an open conversation, Contacts, a contact page and an
    identity's page to the placeholder, and leaves Trust and Your
    identities open; with a card's unsaved changes, the
    unsaved-changes dialog comes first and Continue editing cancels the
    switch; on a wide window, with the switch's snackbar showing beside
    the editor, Switch back opens the same dialog with the snackbar
    gone, and Continue editing leaves it gone, focus on the switch, the
    editor's change kept and the identity in front unchanged. On a
    narrow layout the switch's snackbar closes when a conversation is
    opened from Chats, and going Back to Chats does not show it again;
    on a wide window opening a conversation leaves the snackbar showing,
    and the list stepping aside while the on-screen keyboard is up
    closes the snackbar (§5.7.3, "Where the switch's snackbar shows, and
    when it closes"; item 1's row for it has the runs).
21. **A conversation never changes identity.** Messages and a card sent
    from a `work` conversation all carry `source_endpoint` `work`,
    measured at the counterparty, before and after any switch; nothing
    in the app moves a conversation, contact or card to another
    identity.
22. **Notifications.** A message to `work` while `human` is in front
    posts a notification naming `work`; opening it shows the transition
    naming `work` for at least a second, then `work`'s Chats with the
    switch's snackbar, and opens no conversation (§5.7.5); with content
    hidden on the lock screen, the redacted notification names no
    identity.
    The switch's badge counts the unread item, and names nothing.
23. **Removing an identity** is offered on added identities only,
    never on the first (`human`) or the default; it is confirmed by a
    dialog listing §5.2's losses and the freed label's line with focus
    on Cancel, and lands by §5.2's cases: with two or more left,
    the list and `ConfirmIdentityRemoved`, or
    `ConfirmIdentityRemovedSwitched` naming the identity now in use when
    the removed one was in front; with one left, Chats with no switch
    and no "As" line, and `ConfirmIdentityRemoved`.
24. **No directory lists an identity.** Every identity's endpoint, the
    `human` one included, has `advertise: false`, and a trusted peer's
    directory query lists none of the person's identities; no screen
    offers a control for it, or one that narrows who can write to an
    identity. With a pending message already tried, Remove's dialog
    names it as one that may have reached. Add an identity refuses an
    agent's label with `IdentityRouteTaken`.
25. **Turning the first identity off** is offered only once another
    identity is turned on and not on the default; Make default is not
    offered on an identity that is off; on both platforms no sequence of
    Make default, Turn off, Remove and their Undos leaves a default that
    is off or no identity on (the sequence: Make default X, Turn off
    `human`, then Make default `human` is not offered and Remove X is
    not offered); a refused call shows `IdentityChangeFailed` and
    changes nothing (this run is blocked, not passed, until a hook can
    make the device refuse Make default, Turn off, Turn on or an Undo
    of one; no build records a way to make it refuse, rust-ui-dev's to
    add; meanwhile `crates/human/transport-client/tests/endpoint_admin.rs`
    proves that a refusal is read as a refusal, with no list read back
    (`a_default_set_is_done_and_a_refusal_changed_nothing`,
    `an_enabled_change_is_done_or_refused_by_name`), and the model tests
    `a_refused_change_and_a_refused_undo_each_name_their_identity` and
    `a_refused_or_unknown_turn_names_its_identity_and_its_direction`,
    in `crates/human/ui-model/src/identity_default.rs`, prove the
    snackbar's text; that no Undo is offered, for a refused Make
    default or Turn off only; and that the model leaves the page as
    it was, for a refused Undo of Make default only; none proves
    what the view shows); with the device's answer to Make
    default held for 10 seconds, the overflow button shows its progress indicator
    and reads `IdentityChanging`, its menu's items and Remove on every
    identity's page are disabled, and Back leaves the page while the
    change goes on, its snackbar shown on the screen in front (this
    run is blocked, not passed, until a hook can hold Make default's
    answer; no build has one, rust-ui-dev's to add; meanwhile the
    view test `while_a_change_runs_the_overflow_button_is_named_changing_and_shows_its_progress`
    in `crates/human/ui-slint/tests/identities.rs` proves the button's
    name and progress, and the model test
    `while_a_change_runs_its_items_remove_everywhere_and_undo_are_disabled`
    in `crates/human/ui-model/src/identity_default.rs` proves that Back
    does not stop the change and that the snackbar of its end follows;
    no test yet proves that the view draws that snackbar on the screen
    in front); an Undo that ends as done shows no snackbar (§5.2,
    Done): Turn off, then its Undo, and Make default, then its
    Undo: the snackbar of each Undo closes as the Undo is pressed, and
    no snackbar follows; with two
    identities held, the first one turned off on its page and
    `ConfirmIdentityOff`'s snackbar still shown, and then Turn on
    chosen on the same page within a minute of `ConfirmIdentityOff`
    appearing, with its answer held, the snackbar's Undo
    is reached by Shift+Tab from the overflow button (message-swipe §6)
    before the snackbar's time ends, is disabled and is named
    `IdentityUndoWaiting`, and a press on it sends nothing; once Turn
    on's answer is released, within the add's wait (30 seconds,
    identities §6.2) of choosing Turn on, `ConfirmIdentityOn` replaces
    that snackbar and focus is on the page's overflow button. The same
    run for the snackbar's 2 minutes, which a change can reach only when
    it starts late in the snackbar's 2 minutes, since it ends within
    twice the add's wait (its answer, then the list read back, §5.2):
    with focus on the overflow button, wait 70 seconds after
    `ConfirmIdentityOff` appears, then choose Turn on with its answer
    and the list read back both held, and Shift+Tab to the Undo;
    2 minutes after the snackbar appeared it closes and focus is on the
    overflow button; then the change ends unknown,
    `IdentityChangeUnknown` shows, and focus stays on the overflow
    button. These
    Turn on runs are blocked, not passed, until a hook can hold Turn on's
    answer, and, for the run at the snackbar's 2 minutes, the endpoint
    list read back too; no build has either (rust-ui-dev's to add). The
    hook holds Turn on's answer in the client, after the answer
    arrives from the device and before the call keeps the answer in
    the call's answer cell. The hook holds the answer before the answer
    is in that cell because `admin_call.rs` keeps an answer in the cell
    the moment the answer arrives, and at the add's wait an answer that was kept is
    the call's answer. So two things are true, as these runs and
    item 1's rows on a held Turn on need: a daemon restart cannot drop
    the held answer, and an answer still held at the add's wait is
    lost. The
    runs with Make default's answer made `Internal` (three runs: the
    list read back shows the new default, does not show it, or is held
    as well) are
    blocked, not passed, until a hook can make that answer `Internal`
    and, for the third, hold the list read back; no build has either
    (rust-ui-dev's to add). Meanwhile
    `crates/human/transport-client/tests/endpoint_admin.rs`
    (`a_default_change_whose_answer_is_lost_is_read_back`) proves what
    the client layer does in these three runs, against a fake device;
    it does not prove what the page shows. With Make
    default's answer made `Internal`, the list read back decides, done when
    it shows the new default and `IdentityChangeFailed` when it does
    not; with the list held past the add's wait as well,
    `IdentityChangeUnknown` shows, the page as before, and the next
    list that answers shows the true default with no snackbar; with
    the profile's default on an agent's endpoint, `IdentityNoDefault`
    shows, Make default is offered on an identity that is on, its
    snackbar has Undo, and the Undo makes the agent's endpoint the
    default again (the list read back names it); with one identity and
    no default, its card page shows `IdentityNoDefault` and Make
    default, which then has no Undo,
    and its snackbar and any refusal use their one-identity
    forms, without the word "identity"; it deletes nothing,
    lists the identity as off, leaves it in front if it was, refuses
    messages to it while off, and its Undo and Turn on bring it back.
26. **Every way off the card editor with unsaved changes asks**
    (§5.2). With a name changed and not saved, each of these opens
    `CardDiscardChanges`, its two actions stacked, Close without saving
    above Continue editing, each the dialog's full width at 100 % and
    200 % text on a 360 dp phone: Back; Escape on the desktop; an
    identity switch; a notification opened; and on a wide
    window, a conversation picked in the list, Trust, Contacts and
    Your identities from the app options and the switcher's Your
    identities; and, with one identity, Add another identity in the
    editor's overflow (with one identity, Your card
    from the app options keeps the editor open with the change and asks
    nothing). For each, Continue editing
    leaves the editor open with the changed name, the list's selection
    as it was, and focus as item 1's table says; Escape and Back on the
    dialog do the same; Close without saving opens what was asked, focus
    as item 1's table says for it, and the card reopened shows the saved name. With no
    change, each opens what was asked at once, with no dialog. A valid
    Save with the change closes the editor with no `CardDiscardChanges`;
    on an added identity with the change, Remove this identity opens
    only its own dialog, and its Cancel returns to the editor with the
    change still there.
27. **One's own card row offers only what §5.5 gives it.** On a Not
    sent card row, the menu opened by each of long press (Android),
    secondary click (desktop), the Menu key and Shift+F10 holds Retry
    then Cancel and nothing else, no Show source; the Android custom
    actions are the same two. On an Accepted card row, a long press
    opens nothing and plays no haptic tick (a long press on a message
    row beside it plays one, the control), and a secondary click and
    the desktop screen reader's activate open nothing and say nothing.
    That its role is not announced as activatable is **blocked by the
    toolkit**, not passed: Slint 1.18 advertises a default action for
    every element that declares a handler, whatever the handler does
    (stated by rust-ui-dev on 2026-10-27, and in
    `crates/human/ui-slint/README.md` on their branch for the row,
    commit 72e58dbe, not yet on main), so the desktop screen reader still offers one; it is
    checked again when the toolkit lets an action be offered
    conditionally. TalkBack offers no custom action and no "double tap
    to activate" (TalkBack blocked, §8, until the device run). The
    desktop screen reader reads the row as §8 says, with
    `CardSentPhoto` for a card sent with a photo, on a Sending, a Not
    sent and an Accepted row, and without it for one sent with none.
28. **A card's Save closes the editor only once it is written** (§5.2,
    "While Save runs, and a Save that writes nothing"). Each run starts
    from a saved card "Anna Rossi" with a photo, and changes the name
    to "Anna Bianchi". (a) The store made to refuse writes, once with
    `StorageDegraded` shown (as the identities note's acceptance 11d)
    and once without it: Save leaves the editor open with
    "Anna Bianchi" in the field, `CardNotSaved` above Save, focused, no
    snackbar and nothing that says saved; the card read back is "Anna
    Rossi"; Back then opens `CardDiscardChanges`; once the store accepts
    writes, Save closes the editor and the card read back is "Anna
    Bianchi". In a second run of (a), with `CardNotSaved` shown, a
    picture is chosen that cannot be used (a file named `.png` that
    holds no image): the line stays `CardNotSaved`, and `PhotoUnusable`
    is heard once, `CardNotSavedPhoto` never. (b) A picture chosen and its preparation held (a test
    hook, or a large picture), then Save: Save shows `CardSaving` and
    keeps focus, the fields and photo buttons are not operable, and a
    second Save writes nothing more; when the preparation ends, the
    card is written once, with the new photo, and the editor closes.
    (c) As (b), with Back pressed while Save runs: nothing happens
    until Save ends, then the editor closes as after a valid Save, with
    no `CardDiscardChanges`; the same with the store refusing: the
    dialog opens, and Continue editing puts focus on `CardNotSaved`.
    (d) As (b), with the held picture one that cannot be prepared (a
    file named `.png` that holds no image): nothing is written (the
    card read back is "Anna Rossi" with its old photo), the circle
    shows the old photo, `PhotoUnusable` and `CardNotSavedPhoto` show,
    `CardNotSaved` does not, focus is on Change photo, and Save then
    writes "Anna Bianchi" with the old photo. (d2) As (b), with the
    preparation held past 30 seconds (a test hook): at 30 seconds and
    not before, the Save ends with nothing written,
    `CardNotSavedPhotoSlow` focused, the circle still showing progress
    and the controls operable; the hook then releases a usable
    picture: `PhotoAdded` is announced, the line above Save now reads
    `CardNotSaved`, focus still on it, with no second announcement,
    the card read back is still "Anna Rossi" with its old photo (the
    timed-out Save is never written), and Save then writes "Anna
    Bianchi" with the new photo. In (d), choosing another picture
    turns `CardNotSavedPhoto` into `CardNotSaved` at once, and only
    `PhotoAdded` is announced when it is ready (a second run of (d));
    in a third run of (d), the other picture is one that cannot be
    used: the line becomes `CardNotSavedPhoto`, focus stays where it
    was, and `CardNotSavedPhoto` is heard once, `PhotoUnusable` never;
    in a second run of (d2), Remove photo while `CardNotSavedPhotoSlow`
    shows does the same, with nothing announced; in a third run of
    (d2), the held picture is released as one that cannot be used: the
    line becomes `CardNotSavedPhoto`, focus stays on it,
    `CardNotSavedPhoto` is heard once and `PhotoUnusable` is not.
    (d3) A Save whose write is held from starting for more than 5
    seconds after its photo was ready (a test hook on the facade's
    queue): at 5 seconds and not before, the Save ends with
    `CardNotSaved` focused, and the card read back after the hook is
    released is still "Anna Rossi" (the dropped Save is never
    written).
    (e) A kill while (b)'s
    Save waits leaves the card "Anna Rossi"; a kill after it wrote
    leaves "Anna Bianchi". Desktop screen reader: `CardSaving` and
    `CardNotSaved` read as item 1's table says; TalkBack blocked (§8).
29. **The empty-conversation offer shows only on an empty area, and
    until a card is shared** (§5.3). Representative checks, on both
    platforms unless one is named:
    (a) Open a direct conversation that holds nothing: once its first
    page has returned its rows, the offer shows, centred; focus stays where
    the opening puts it, and Share a card is the first Tab stop after
    the header's last stop.
    (b) Send a message while the peer is offline, so that it is the
    conversation's only item and ends Not sent, then Cancel it: the
    offer shows again and does not take focus (focus is where
    message-swipe §7 puts it after that Cancel). Undo the Cancel: the
    message's row is back and the offer is gone.
    (c) With the peer online and a contact (named by hand, §5.6, for
    example), share a card in that conversation, so that its row
    reaches Accepted by remote transport. Then restart the app and
    open the conversation from the contact's page (§6.3), with nothing
    of it held: no offer shows, and the overflow still has Share a
    card.
    (d) Text at 200 %, narrow layout, the on-screen keyboard up (on
    Android, with the composer focused): the area scrolls, and Share
    a card is reached by scrolling and by Tab, never cut off.
    (e) Two conversations show no offer: one showing a `ReadNotShown`
    line and no item, and one whose opening read has not returned
    yet. No recorded step puts a running app's conversation in either
    state (start-window §10 item 7's hook fails a later page, not
    the opening read), so both are checked in tests through the
    model's state (ui-model or
    ui-slint), not on a device.

30. **Provenance lines and the card's time** (§5.4, §6.3). A proposal
    shows `CardReceivedAt` between the context line and the "goes at
    close" line, and TalkBack reads it in that place. Its date is in
    `DateFull` form for a card received today too ("Card received
    Friday, 18 December 2026 at 1:05 PM"), never "Today". On a
    contact's page: after Accept of a card with a photo,
    `ContactNameFromCard` and `ContactPhotoFromCard` with that day;
    after a name saved on the page, `ContactNameTyped` with the day of
    the save; after Remove photo, the avatar shows no photo and
    `ContactPhotoRemoved` shows with that day; a contact whose card
    carried no photo and that was never given one shows no photo line.
    Two of the states, a photo with no recorded source and a value
    with no recorded time, cannot be reached by any step on a device
    in the build of 2026-12-18. Each is checked in a test through the
    model's state (ui-model or ui-slint): no photo line for the first;
    no line at all, never a line ending in ", ", for the second. A
    third state, a photo the store records as chosen by the person,
    has no step in either graphical client (the page's only photo
    control is Remove photo, and its Undo restores the photo's earlier
    source). On the desktop the command line reaches it: with the
    desktop client closed, run `interweave-human --profile <name>
    contacts photo <contact-id> <image-file>`, then start the desktop
    client and open that contact's page, which shows
    `ContactPhotoChosen` with the day of the command. With two or more
    identities held, each contact belongs to one identity (STATE.md,
    schema v14), and the command-line step above changes in two ways.
    The command also takes `--endpoint <identity>`, the EndpointId or
    local alias of the identity holding the contact. And after the
    desktop client starts, whichever identity the start put in front
    (§5.7.3), the identity holding the contact is brought in front
    with the switcher (§5.7.1) before the contact's page is opened, so
    that the Contacts list on screen is that identity's and shows the
    contact. On Android
    the third state is checked in a test through the model's state,
    with the same line.
    On main at 72ba0f428 (rust-ui-dev-01's #933), the `{date}` in
    `CardReceivedAt` and in each provenance line is `DateFull`, a
    provenance line whose time is not recorded is not drawn, and a
    photo with no recorded source has no provenance line
    (`crates/human/ui-slint/src/cards.rs`; the test is
    `a_provenance_line_with_no_time_or_source_is_not_drawn` in
    `crates/human/ui-slint/tests/cards.rs`). That test is not a
    device run: the screen and TalkBack parts of this item, which are
    all its checks except those it says are checked in a test through
    the model's state, are not met until a device run is made.

31. **A Share closes the sheet only once its row is made** (§5.3,
    "While Share runs, and a Share that sends nothing"). Its hooks,
    built into test-hooks builds only: `INTERWEAVE_TEST_SHARE_HOLD_FILE`
    holds a Share after it was chosen, and writing `made` or `nothing`
    to the file releases it as a Share that made its row or as one that
    sent nothing; `INTERWEAVE_TEST_SHARE_START_HOLD_FILE` holds a Share
    in the facade's queue, so that the Share does not start;
    `INTERWEAVE_TEST_PAYLOAD_LIMIT_FILE` lowers the profile's effective
    payload limit, and the facade reads that file again at each of its
    turns, so the limit can be lowered while the sheet is open. The
    desktop runs of (a) to (f) are in
    `tests/desktop-e2e/tests/human_app/card_share.rs`.
    No record yet says how these hooks are set in the app on the phone;
    until one does, (g) and the runs of (h) and (i) with (b)'s Share
    held are blocked, not passed. (i) stops and starts the service
    with the debug build's broadcasts `org.interweave.human.debug.STOP`,
    `START` and `RESTART` (`apps/human-android/android/app/src/debug/kotlin/org/interweave/human/DebugHooks.kt`;
    the release build registers none), sent as identities acceptance
    11f sends them. (a) uses item 28 (a)'s way of making the store
    refuse writes. Each run starts in a direct conversation with
    the sheet open on a card "Anna Rossi" with a
    photo that fits, with focus moved to Share and Enter pressed,
    except where a run says that no Share is chosen.
    (a) With the store refusing writes: the sheet stays open in the
    same form, `ShareCardNotSent` shows above the actions with focus
    on it, and no own card row appears. Pressing Enter again sends
    nothing. Then, once the store accepts writes, Tab to Share and
    press Enter: the sheet closes and the row appears, as "After Share"
    says. Item 28 (a)'s refusal cannot be lifted inside one process, so
    this second Share is run after the next start of the client, on the
    sheet opened again. That run shows that a Share after a refused
    Share makes its row. It does not show that a Share on the same sheet
    as the refused Share makes its row: on the built client, that case
    stays unchecked until a way to lift the refusal inside one process
    is named. In the client's lower layers, two tests check this case
    in one process, where the earlier Share sent nothing, but not
    because a store refused writes: ui-model's test
    `a_share_runs_until_its_ending_and_a_second_asks_nothing` checks
    that a Share chosen on the same sheet after one that sent nothing
    runs and ends as a Share that made its row, and app-core's test
    `a_held_share_ends_as_its_file_says_and_writes_nothing_while_held`
    checks that the facade writes the row for a Share after one that
    sent nothing.
    (b) With the Share held: for the first 400 ms after Share is chosen,
    Share keeps its label, and from 400 ms on it shows the indicator,
    read as `ShareCardSending`. The 400 ms threshold is checked by
    ui-slint's test `the_share_indicator_shows_from_400_ms`, on a mock
    clock, at 399 ms and at 400 ms. A run on the built client checks
    that the indicator shows while the Share is held, but not when it
    starts to show, since reading the screen takes longer than 400 ms.
    A second Enter, Cancel by pointer, Back or Escape, and a tap on
    the scrim all leave the sheet open with nothing more sent. Once
    released, the sheet closes and exactly one own card row appears.
    (c) As (b), released as a Share that sent nothing: `ShareCardNotSent`
    is focused, and the sheet is in its form from before.
    (d) With the limit lowered, after the sheet opened, so that the card
    fits only without its photo: Share sends nothing, the sheet shows
    Share without the photo with the initials and `ShareCardNoPhoto`,
    and the line reads `ShareCardNotSentChanged`, with focus on it. No
    row appears until Share without the photo is chosen. With the
    limit lowered so that nothing fits: `ShareCardTooLarge`, no
    primary, and `ShareCardNotSentChanged` focused.
    (e) A Share that sent nothing on a sheet opened from the empty
    conversation's offer, then a message from the peer, then Cancel:
    focus goes to the header title (item 1's row for the sheet closing
    without Share).
    (f) With the Share held from starting: at 5 seconds and not before,
    `ShareCardNotSent` is focused, and after the hook releases, no row
    appears (the dropped Share is never written). A kill while (b)'s
    Share is held leaves no row after a restart.
    (g) Android, two identities, with (b)'s hold. A message to `work`
    posts a notification. While `human`'s Share is held, a person at
    the phone opens that notification from the notification shade: no
    transition starts, and the sheet stays as in (b). Released as a
    Share that made the row: the sheet closes, the row is in `human`'s
    conversation, and then the transition to `work` shows and `work`'s
    Chats shows with `ConfirmIdentitySwitched`. Run again, with
    the Share released as one that sent nothing: no transition,
    `ShareCardNotSent` focused, `human` still in front, and `work`'s
    conversation is in `work`'s Chats after a switch. Both again with a
    notification of `human`, with no transition in either: after a
    Share that made the row, on a narrow window, the sheet closes and
    `human`'s Chats shows in the conversation's place, focus on that
    conversation's row (§5.7.5); on a window wide enough for both
    panes, the sheet closes, the conversation stays shown beside Chats,
    and focus is on the title of Chats, since Share, which had it, is
    gone; after one that sent nothing, `ShareCardNotSent` focused
    and the conversation still shown. On
    a sheet showing `ShareCardNotSent` after (a), opening `work`'s
    notification shows the transition at once, and the sheet is closed.
    At no point in these runs does the sheet show over a conversation
    other than the one it was opened over.
    (h) Android, the window made again while the same start runs, in
    one of add-a-peer §5.1's two ways, with Stay reachable on and the
    logcat halves add-a-peer §8 item 12 requires (a new
    `android_main: the Activity's views start` line, the same start);
    a run without both halves is void, not failed. With no Share
    chosen: the new window lands where add-a-peer §5.1 says, with no
    sheet and no conversation shown, and focus as that section puts it.
    With (b)'s Share held, released as a Share that made the row
    while no window is shown, then the app opened again: no sheet, and
    the row is in the conversation once it is opened from Chats.
    (i) Android, the network service stopping and starting under the
    sheet, with `STOP`, then `START`. With no Share chosen: at the
    stop the sheet closes, no `ShareCardNotSent` shows, and focus is
    where the stopped window puts it, never on the composer. The same
    with `ShareCardNotSent` showing after (a): the sheet closes, and
    the line with it. With (b)'s Share held at the stop: the sheet
    closes, no `ShareCardNotSent` shows, and after the start the
    conversation shows a row exactly when the store holds one. With
    (b)'s Share held and a notification of `work` opened while it is
    held (as in (g)), then the stop: after the start, the transition
    to `work` shows, then `work`'s Chats, as if the notification had
    been opened at the moment the sheet closed. With Edit your card
    chosen on the sheet, so that its page is in front of the sheet, then
    the stop and the start: if the page still shows after the start,
    close it; either way, the conversation then shows without the
    sheet. The rest of (i) uses a
    stop after which the restart is refused until the person
    authenticates
    (`design/2026-11-05-unlock-policy-pending.md` §11), made with
    `RESTART` on a profile that asks for the person's presence, past
    its 60 s user-presence window (ADR-0042). No run has yet shown that
    `RESTART` makes this stop; until one does, this part is blocked, not passed. With no
    Share chosen: the sheet closes at the stop; once the conversation
    shows again, it shows without the sheet, and focus is where the
    window puts it then, never on the composer. If that conversation
    offers Share a card while the service is not running, open the
    sheet and choose Share: `ShareCardNotSent` focused at once, and no
    row. With (b)'s Share held and a notification of `work` opened
    while it is held, then this stop: once the window shows again,
    the transition to `work` starts at once, then `work`'s Chats shows,
    without waiting for the service to run again.
    (j) The identity in front leaving the held list with the sheet up,
    in the run of identities acceptance 13 in which something other
    than this client takes the endpoint out of the configuration
    (needs that item's D1; blocked, not passed, until then): the sheet
    is closed, and the app shows what identities §7 says, with its
    snackbar, and nothing about the Share.
    (k) Desktop, the daemon stopped under the sheet, with
    `systemctl --user stop interweave-daemon@<profile>`
    (`packaging/linux/DEPLOYING.md`), then started again: with no Share
    chosen, the sheet stays, as it was, through the stop and the start.
    With the daemon stopped, choose Share: the sheet closes if the
    conversation then shows the card's row, and otherwise
    `ShareCardNotSent` shows and is focused, with no row. With (b)'s
    Share held, stop the daemon, then release the Share as one that
    made the row: the sheet closes as after Share, and the row is in
    the conversation. Run that again, with the Share released as one
    that sent nothing: `ShareCardNotSent` is focused, with no row.
    (l) One Share at a time in an identity (§5.3), Android, in
    `human`, with a conversation with P and one with Q: in P's
    conversation, (b)'s Share held, then the window made again as in
    (h), with (h)'s logcat halves (a run without both is void). While
    the Share is held: open P's conversation from Chats and open the
    sheet. Share shows the indicator, read as `ShareCardSending`, with
    focus on it, and Enter sends nothing more. As in (b), the run checks
    that the indicator shows, not when it starts to show: that it shows
    from the moment this sheet opens, and not 400 ms later, is checked
    only by a lower-layer test, and stays unchecked until rust-ui-dev-02
    names one (the end of this item). Press Back: the sheet does not close while the
    Share runs, as (b) says. With the Share released as one that made
    the row, the sheet closes and exactly one own card row is in P's
    conversation. Run again; this time, while the Share is held, open
    Q's conversation instead and open the sheet: it shows its form,
    with no line, and focus as item 1's row for the sheet opening says.
    Choose Share: `ShareCardNotSent` is focused at once, with no row in
    Q's conversation. Release P's Share as one that made the row: P's
    row appears in P's conversation, and nothing changes on Q's sheet.
    Then choose Share on Q's sheet again: the sheet closes and the row
    appears in Q's conversation. Run the second run again, and with
    Q's line showing while P's Share is held, open a notification of
    `work`: the transition shows at once, and Q's sheet is closed.
    Run a third time, with P's Share
    released as one that sent nothing while no sheet shows it; then
    open P's sheet: it shows no line. And in one of these runs, while
    P's Share is held and no sheet shows it, open a notification of
    `work`: the transition shows at once. In another of these runs,
    open P's sheet again while P's Share is held, then open a
    notification of `work`: no transition starts while the Share is
    held, and what follows the Share's release is as in (g). And in
    another of these runs, open P's sheet again while P's Share is
    held, then release the Share as one that sent nothing:
    `ShareCardNotSent` is focused on that sheet, with no row. This
    item, like (h) with (b)'s Share held, is blocked until a record
    says how the hooks are set on the phone (the preface). In the
    client's lower layers, the same rules are checked by the tests
    that rust-ui-dev-02 names when they build "One Share at a time in
    an identity"; until those tests are named, those layers are
    unchecked. Desktop:
    no event was found that takes the desktop to another conversation
    while a Share runs, so the desktop runs only this part: with the
    sheet up and (b)'s Share held, the screen reader's default action on
    a conversation row beneath the scrim changes nothing.
    (m) A replacement that finishes while a Share runs (§5.3), with
    (b)'s Share held in a conversation of `human` and a Replace of
    `work` (identity-key §5) running. While the Share is held, the
    replacement finishes: no switch happens, and the sheet stays as in
    (b). Released as a Share that made the row: the sheet closes, the
    row is in the conversation, and then the new identity's card page
    shows, with focus on `KeyReplaced`. Run again, released as a Share
    that sent nothing: `ShareCardNotSent` is focused, and `human` is still in
    front; choose Cancel: the new identity's card page shows, with
    focus on `KeyReplaced`. Run again, with the replacement finishing
    while the Share is held, then the window made again as in (h):
    the new window shows the new identity's card page, with focus on
    `KeyReplaced` (Android only). Run (l)'s second run with a Replace
    of `work` running, and let the replacement finish while Q's line
    shows and P's Share is held: Q's sheet closes at once and the new
    identity's card page shows, with focus on `KeyReplaced` (Android
    only, as (l)'s window made again is). Run (l)'s first setup with a
    Replace of `work` running, and let the replacement finish while P's
    Share is held and no sheet shows it: the new identity's card page
    shows at once, with focus on `KeyReplaced` (Android only, as (l)'s
    window made again is). On both platforms, with (m)'s first setup:
    release the Share as one that sent nothing before the replacement finishes,
    then, with the line showing and no switch waiting, let the
    replacement finish: the sheet closes at once and the new identity's
    card page shows, with focus on `KeyReplaced` (§5.3, "A line holds
    no change by itself"); this run, too, is blocked until a recorded
    method makes a replacement finish at a chosen moment. Three runs, Android only (the desktop
    has no system notification, identities §9), check an opening
    dropped with the switch (§5.3, "An opening held with the switch"),
    with a third identity, `team`, added and in front, (b)'s Share held
    in one of `team`'s conversations, and a message received for
    `human`, so that `human`'s notification shows. In the first, open
    `human`'s notification while the Share is held, let the replacement
    finish, then release the Share as one that made the row. In the
    second, release the Share as one that sent nothing after the
    replacement finishes, and with the line showing open `human`'s
    notification. The third run is the second run with these steps in place of
    opening the notification while the line shows: run `STOP` as in
    (i) with the line showing, open `human`'s notification while the
    service is stopped, and then run `START`; the checks that follow
    hold after the start. In all three, the new identity's card page shows with
    focus on `KeyReplaced`, and up to the person's next act no
    transition naming `human` shows and `human`'s Chats is not shown
    (identities §9: opening another identity's notification shows that
    transition, then its Chats). Run (m)'s first setup again (`human` in
    front, no `team`), with the Share released
    as one that sent nothing; then, with the line showing, run `STOP`
    and `START` as in (i): after the start, the new identity's card
    page shows, with focus on `KeyReplaced` (Android only). Run that
    once more with the screen lock's stop of (i) in place of `STOP`
    and `START`: `KeyReplaced` shows at once, without waiting for the
    service (Android only). This last run is blocked, not passed, for
    as long as the part of (i) that uses that stop is. On the
    desktop, (m) runs the first two runs, the run with the line of an
    ended Share and no switch waiting, and the three runs below;
    the runs with the window made again and with (i)'s stops are
    Android only. Three runs check the identity in front leaving the
    held list while the switch waits (§5.3, the sub-bullet on that
    event), on both platforms, with three identities: `human` the
    default, an added identity `team` in front with (b)'s Share held in
    one of its conversations, and `work`, the identity that the Replace
    replaces, which has one contact, saved before the Replace;
    identity-key §5.3 step 2 copies that contact to the new identity.
    In each, `team`'s endpoint is taken out of the device's list and its
    key file deleted by something other than this client, and a reconnection to the
    device then makes `admin.endpoints.list` answer, as identities
    F22's check does. With the Share still held when the list
    answers: the sheet closes, the new identity's card page shows with
    focus on `KeyReplaced`, and `ConfirmIdentityRemoved` naming `team`
    shows, read after `KeyReplaced`; no screen and no snackbar names
    `human` as the identity in use; open that contact's conversation
    from the new identity's Contacts, open the share sheet there and
    choose Cancel: the card
    page does not show again; quit the app and start it again: the new
    identity is in front. Run again, with the Share released as one that
    sent nothing and `team` taken out while the line shows: the same
    checks, without quitting the app and starting it again. Run the
    first of the three again (the Share still held), with the new
    identity's endpoint taken out and its key file deleted as well, in
    the same way as `team`'s, before `admin.endpoints.list` answers:
    `human` comes in front and no `KeyReplaced` shows. `work`, an added identity, was
    removed by the replacement (identity-key §5.3 step 5), so `human` is
    the only identity that remains, and the leaving is as identities §7
    says when one identity remains: `ConfirmIdentityRemoved` naming
    `team`, and Chats of `human`, without the identity switch (§5.2).
    One more run, Android only: the setup of the second of the three
    runs on the identity in front leaving, with the line showing; run
    `STOP` as in (i); while the service is stopped, take `team`'s
    endpoint out of the device's list and delete its key file by
    something other than this client, with no reconnection (no
    `admin.endpoints.list` answers while the service is stopped); then
    run `START`, whose `admin.endpoints.list` is the first to answer
    after the stop. In this run, the start meets the condition of
    §5.3's sub-bullet on the identity in front leaving: nothing in the
    run makes the store refuse the row's write or its read. After the start, the new
    identity's card page shows with focus on `KeyReplaced`, and
    `ConfirmIdentityRemoved` naming `team` shows, read after
    `KeyReplaced`; no screen and no snackbar names `human` as the
    identity in use. No
    recorded method
    yet takes an identity's endpoint out of the list and deletes its key
    file by something other than this client while the switch waits;
    these four runs are blocked, not passed, until rust-ui-dev-02 names
    one. No
    recorded method yet makes a replacement finish while a Share is
    held on the built client; this item is blocked, not passed, until
    rust-ui-dev-02 names one.
    Desktop screen reader: the line read as item 1's table says;
    TalkBack blocked (§8).

### 9.1 `human-client-ui.md` §13 criteria

architect-cto ruled on this section's first proposal on #335
(REPLY 01a15d98): §13 holds the criteria for contacts, cards and the
store's discard, read with ADR-0061 and ADR-0059 A 2026-10-21 (ii), and
they are the ones a build answers to. This section's earlier list is
not repeated here, so that there is one source. Two of §13's items
already carry ADR-0061 decision 9 (the identity in front named on every
acting screen; no screen in front of one identity showing the other's
data). Offered for the Stage 22 list, which plan §30 step 4 has
rust-ui-dev propose and architect-cto rule, the person-facing ones this
note adds:

- the identity in front changes only on the person's acts of §5.7.3
  (the switcher, Switch back, opening a notification of another
  identity, removing the identity in front, and at start the default
  when the last one is gone), and the change is named right after it;
- a notification of another identity is opened only after a transition
  naming that identity;
- no notification summary, badge or announcement mixes the content of
  two identities;
- Trust and the store's discard say that they cover every identity;
- an identity is removed only after a confirmation listing what goes,
  and only an added one: never the first or the default;
- when there is a default it is an identity that is turned on, and no
  action leaves no identity turned on.

## 10. Strings

Every string a person reads here, for language-culture-en to write.
The Text column is a proposal that shows what the string must say;
the third column is what it must communicate and where. Key names are
suggestions; rust-ui-dev names them. Placeholders: `{name}` (a received
or saved name, plain text, isolated), `{title}` (a conversation's title),
`{identity}` and `{front}` (an identity's card name, else its route
label; `{front}` the identity in front), `{route}` (a route label),
`{peer}` (a short PeerId),
`{n}` (a number in digits), `{time}` (a time of day in the look
note's `Time24`, `TimeAm` or `TimePm` form), `{date}` (a date in the `DateFull` form
of the look note's date table, design/2026-10-16-android-look.md §9,
such as "Saturday, 17 October 2026"; today's date and yesterday's take
that form too and never say `Today` or `Yesterday`; a `{date}` never
takes the short row forms, `DateRowThisYear` and `DateRowOtherYear`).
No string uses "keep" as an ordinary verb (Keep is a message action).
"Identity" is the person's word for a user identity (§1); a string that
used it for the device's PeerId and recovery phrase is marked **L1**
(§12) for language-culture's word for the device. Rows marked "new
text, proposal" or "revised, proposal" replace language-culture-en's
final text of the first round where the records changed what it says,
and are for them to write.

| Key | Text (proposal) | Where, and what it must say |
|---|---|---|
| `ContactsTitle` | Contacts | menu item and page title |
| `CardEdit` | Your card | an identity's card page title (§5.2) |
| `AddPhoto` / `ChangePhoto` / `RemovePhoto` | Add a photo / Change photo / Remove photo | editor and contact page |
| `CardName` | Name | editor field |
| `CardSurname` | Family name (optional) | editor field; must say optional |
| `CardSharedStays` | People who already have this card still see it as it was. To show them your changes, share the card with them again. | editor note |
| `Save` | Save | editor, contact page |
| `CardNameNeeded` | Enter a name. | field error |
| `CardNameTooLong` | Use 64 characters or fewer. | field error; "characters" for scalar values |
| `CardNameBadCharacters` | Remove line breaks and invisible characters. | field error for Cc/Cf/separators |
| `CharCount` | {n} / 64 | field counter |
| `CardDiscardChanges` | Close without saving your changes? | unsaved-changes dialog |
| `KeepEditing` / `DiscardChanges` | Continue editing / Close without saving | its actions; stacked, Close without saving above (§5.2) |
| `PhotoUnusable` | This photo cannot be used. Choose another one. | editor, under the circle; announced once (§5.2) |
| `CardSaving` | Saving your changes | new text, proposal (j207); the accessible name of Save while it runs (§5.2, "While Save runs"); says the save is under way, never that it is done |
| `CardNotSaved` | Your changes were not saved. They are still on this page. Choose Save to try again. | new text, proposal (j207); the line above Save after a Save the store refused, whatever the store's cause, or a Save whose write did not start within 5 s, and in place of `CardNotSavedPhoto` or `CardNotSavedPhotoSlow` once the photo is prepared, chosen or removed (§5.2, "The line above Save"); in each, "try again" holds: Save writes the editor as it then is; must say nothing was saved, that the edits are still in the editor, and that Save is the way on; must not name a cause, since the degraded store's notice names its own, once |
| `CardNotSavedPhoto` | Your changes were not saved, because the new photo cannot be used. Choose another photo, or choose Save to save your card without the new photo. | new text, proposal (j207); the line above Save after a Save whose new photo could not be prepared (§5.2), announced once; must say nothing was saved, that the photo is the cause and cannot be used, and both ways on, so that Save is not read as a retry of the same card; follows the photo when it changes (§5.2, "The line above Save") |
| `CardNotSavedPhotoSlow` | Your changes were not saved, because the new photo is still being prepared. When the photo is ready, choose Save. | new text, proposal (j207); the line above Save after a Save whose photo was not ready within 30 seconds (§5.2); must say nothing was saved, that the photo is still being prepared (not that it cannot be used), and that Save once it is ready is the way on; follows the photo when it changes (§5.2, "The line above Save") |
| `CardPhotoPreparing` | Preparing the photo… | new text, proposal; the editor's photo circle, accessible label while a chosen picture is being prepared (§5.2); must say the photo is not ready yet |
| `PhotoAdded` | Photo ready | new text, proposal; announced once in the editor when a chosen picture has been prepared (§5.2); must not say it is saved or sent, since that happens only on Save and Share |
| `ShareCard` | Share a card | conversation overflow, empty-conversation offer |
| `ShareCardTitle` | Share your card with {title} | share sheet title |
| `ShareCardPreview` | What {title} will see | share sheet preview heading |
| `ShareCardNote` | They will see this name and photo, and they can save them. You cannot remove a card from their device after it arrives. | share sheet note, when the photo goes |
| `ShareCardNoteNoPhoto` | They will see this name, and they can save it. You cannot remove a card from their device after it arrives. | share sheet note, when no photo goes (the card has none, or Share without the photo); must say what `ShareCardNote` says, of the name alone and with no photo |
| `ShareCardAction` | Share | share sheet primary |
| `CreateCard` | Add your name | share sheet primary when the identity's card has no name |
| `ShareCardNoPhoto` | The photo is too large to send in this conversation. | share sheet, over the limit |
| `ShareCardWithoutPhoto` | Share without the photo | share sheet primary, over the limit |
| `ShareCardTooLarge` | This card is too large to send in this conversation. | share sheet, nothing fits |
| `ShareCardSending` | Sharing your card | new text, proposal (j343); the accessible name of Share, or Share without the photo, while its progress indicator shows (§5.3, "While Share runs"); says the share is under way, never that it is done |
| `ShareCardNotSent` | Your card was not sent. | new text, proposal (j343); the line above the share sheet's actions after a Share that made no row, whatever the cause, while the sheet's form is the one Share was chosen in (§5.3); must not say why, since the client gives no cause |
| `ShareCardNotSentChanged` | Your card was not sent. What you can share in this conversation has changed. | new text, proposal (j343); in place of `ShareCardNotSent` when the sheet's form changed after the Share that sent nothing (§5.3): the primary changed or is gone, the preview lost its photo, or another state replaced the preview; must say both that nothing went and that what the sheet shows has changed |
| `ShareCardOffer` | Let {title} see your name instead of a PeerId. | empty conversation |
| `CardProposal` | This peer says they are {name} | proposal heading; must keep "says": a claim, not a fact |
| `CardIncludesPhoto` | This card has a photo. You see it after you accept. | proposal, when Accept would write the card's photo; not shown when the contact's photo is a local choice, or the contact has no photo by a local choice (§5.4) |
| `CardPeerIdLabel` | PeerId | proposal, above the PeerId |
| `CopyPeerId` | Copy PeerId | existing (#313) |
| `CardGoesAtClose` | If you do not accept this card, it is removed when InterWeave stops. | proposal; Android's "closes" includes the system ending the app: language-culture to find the word that is true there |
| `CardReceivedAt` | Card received {date} at {time} | proposal (§5.4): when the card reached this app, the row's time; `{time}` the time of day as a bubble shows it (`Time24`, `TimeAm` or `TimePm` of the look note's §9). Final (language-culture, 2026-12-18) |
| `Accept` / `Decline` | Accept / Decline | proposal actions, case N |
| `AcceptAsNew` | Accept as a new contact | cases D and P |
| `UpdateContact` | Update contact | cases U, E |
| `ShareCardPreviewSpoken` | {title} will see the name {name}. | share sheet preview, accessible description, no photo |
| `ShareCardPreviewSpokenPhoto` | {title} will see the name {name} and your photo. | the same, with the photo |
| `MoveRoutePickerTitle` | Choose a contact for this conversation | the move-route picker's title. One route moves, this conversation's (ADR-0061 d. 4); the text must say what the person picks a contact for |
| `CardPhotoLabel` | Photo for this card | editor photo circle, accessible label |
| `CardPhotoNone` | No photo for this card | the same, with no photo |
| `CardSameName` | One of your contacts is named {name} and has a different PeerId. Compare the two PeerIds before you accept. | case D, and cases P, U and E when Accept would write a name that clashes with a contact on another PeerId (§5.4.1); `{name}` the other contact's name; must name both facts |
| `ShowContact` | Open your contact {name} | the link beside `CardSameName`: case D, and cases P, U and E when `CardSameName` shows |
| `CardUpdates` | If you accept, your contact {name} is updated. | case U |
| `CardUpdatesName` / `CardUpdatesPhoto` | New name: {name} / New photo | cases U and E, the changes written |
| `CardKeepsEdit` | You named this contact {name} yourself. That name stays. | case E, name |
| `CardKeepsPhoto` | You chose this contact's photo yourself. That photo stays. | cases E and S, when the contact holds a photo the person chose, whether or not the card carries a photo (§5.4.1); never for a contact with no photo |
| `CardKeepsNoPhoto` | You removed this contact's photo yourself. The contact stays without a photo, and the photo on this card is not used. | new text, proposal; cases E and S, when the card carries a photo and the person removed the contact's photo (§5.4.1, §6.3); must say that the contact stays without a photo by the person's own choice and that the card's photo is not used, and must not name a photo the contact has |
| `CardSame` | This card matches your contact {name}. | case S, only when the card's name is the contact's, character for character, and neither the card nor the contact has a photo (§5.4.1); must not show when the card differs in a value the person chose |
| `CardAccepted` | You saved {name} as a contact. | confirmation row, cases N, D and P |
| `CardUpdated` | You updated your contact {name}. | confirmation row, cases U and E (language-culture-en's text) |
| `CardUpdatesPhotoRemoved` | Your contact's photo will be removed. | cases U and E, the change when the card carries no photo and the contact's photo is not a local choice (§5.4.1); must say that the contact's current photo goes, not that the card's is missing, and that the contact's photo has not gone yet: the line shows before Update contact (language-culture-en's final English, 2026-10-25) |
| `CardPhotoNotUsedRemoved` | The card's photo could not be used, so the contact no longer has a photo. | confirmation row addition in place of `CardPhotoNotUsed`, cases U and E, when the contact's previous photo was not a local choice (§5.4.2); must say the previous photo is gone too |
| `CardPhotoNotUsed` | The card's photo could not be used, so the contact was saved without it. | confirmation row addition, in both cases of §5.4.2 (the photo fails to decode, or decodes larger than 256 × 256); must not say the photo was shown, since it is decoded only at Accept (language-culture-en's final English, 2026-10-24) |
| `ConfirmContactSaved` / `ConfirmContactUpdated` | Contact saved / Contact updated | snackbars, with Undo; not announced (§8 Announcements) |
| `CardUndoHint` | You can undo this change. Undo comes after all the messages in this conversation. | accessible description of the confirmation row while the Accept's snackbar is open (§5.4.2), never shown as text; must say that the save can be undone and where the Undo is, in a phrase read after `CardAccepted` or `CardUpdated` |
| `ConfirmCardDeclined` | Card declined | snackbar, with Undo |
| `CardPreviewReceived` / `CardPreviewSent` | Contact card / Your contact card | list previews |
| `CardNotification` | You received a contact card. | notification body; never the name |
| `AnnounceCard` | New contact card | live announcement |
| `CardSentLabel` | Your contact card | own card row |
| `CardSentPhoto` | The card includes your photo. | own card row, accessible description only, when the card as sent carried a photo (§8), read in every state of the row, so it claims no delivery |
| `AddAsContact` / `OpenContact` | Add as a contact / Open contact | Details |
| `DetailsNoCard` | You have not shared your card here. | Details |
| `ContactsEmpty` | One identity: You have no contacts yet. Someone becomes a contact when you accept a card they share, or when you use Add as a contact in a conversation's Details. Two or more: {front} has no contacts yet. Someone becomes a contact when you accept a card they share, or when you use Add as a contact in a conversation's Details. | §6.2 empty; with two or more identities it is this identity's list that is empty, and the text must not suggest the person has no contacts at all (language-culture to judge whether it needs saying) |
| `ContactRoutes` | {n} conversations | contact row, n ≥ 2: the number of the contact's conversations, called conversations as every other string does (plural rules language-culture's) |
| `ContactTitleTwinBoth` | {name} ({peer}, {route}) | title of a contact sharing a name both with a contact on another PeerId and with one on its own PeerId, and of a conversation of a contact with two or more routes when the identity in front has another conversation with that conversation's PeerId (§6.1) |
| `ContactTitleTwin` | {name} ({peer}) | title of a contact sharing a name: `{peer}` the short PeerId across devices, the route label within one device; and of each conversation of a contact with two or more routes, `{peer}` that conversation's own short PeerId, unless `ContactTitleTwinBoth` applies (§6.1) |
| `ContactName` | Name | contact page field |
| `ContactNameFromCard` | Name from their card, {date} | the name's provenance (§6.3): a card wrote it; `{date}` the day the card that wrote it was accepted |
| `ContactNameTyped` | Name you entered, {date} | the name's provenance (§6.3): the person wrote it; `{date}` the day they last wrote it. Revised: the first round's text had no date. Final (language-culture, 2026-12-18) |
| `ContactPhotoFromCard` | Photo from their card, {date} | the photo's provenance (§6.3): a card wrote the photo shown; `{date}` the day the card that wrote it was accepted. Final (language-culture, 2026-12-18) |
| `ContactPhotoChosen` | Photo you chose, {date} | the photo's provenance (§6.3): the photo shown is a local choice; `{date}` the day it was set. Final (language-culture, 2026-12-18) |
| `ContactPhotoRemoved` | You removed the photo on {date}. If this contact shares a card with a photo later, that photo is not added. | the photo's provenance (§6.3): no photo by a local choice; `{date}` the day of Remove photo; must say that a later card's photo is not used (§5.4.1). Final (language-culture, 2026-12-18) |
| `ContactRouteTrusted` / `ContactRouteNotTrusted` | Trusted / Not trusted | route trust in words |
| `OpenConversation` | Open conversation | route row |
| `MoveRoute` | Move to another contact | route row |
| `MoveRouteConfirm` | Move this conversation from {name} to {other}? Moving does not change whether you trust {peer}. | dialog; `{other}` the target contact's name; must say one conversation moves and trust does not follow |
| `MoveRouteLast` | {name} has no other conversations, so moving this one deletes the contact {name}. | dialog addition, when the route is all {name} has; must say moving it deletes the contact |
| `ConfirmRouteMoved` | Conversation moved to {other} | snackbar after Move, with Undo |
| `Move` | Move | dialog primary |
| `DeleteContact` | Delete contact | contact overflow |
| `ContactOptions` | Contact options | the contact page, its overflow button's accessible name (§6.3); never visible text; new text, proposal, like identities §13's `IdentityOptions`; the options of this contact, told apart from `AppOptions` (the Chats ⋮), `MoreOptions` (a conversation's ⋮) and a route row's `RouteMenu` |
| `ConfirmContactDeleted` / `ConfirmPhotoRemoved` | Contact deleted / Photo removed | snackbars, with Undo; `ConfirmPhotoRemoved` on the contact page only, never in the card editor (§5.2) |
| `IdentitiesTitle` | Your identities | menu item, page title, the switcher's link |
| `OwnCardTitle` | Your card | menu item with one identity |
| `IdentitiesShareDevice` | Desktop: Your identities use this device's PeerId and network addresses. Someone who talks to two of your identities can see that these identities are on the same device. Anyone who sees your network traffic can also see this. To stop the people you talk to from linking two identities, use a separate InterWeave profile for each. The network can still see that both profiles are on this device. Any peer you trust who knows an identity's label can write to that identity. There is no setting to limit this. Android: Your identities use this device's PeerId and network addresses. Someone who talks to two of your identities can see that these identities are on the same device. Anyone who sees your network traffic can also see this. On this phone, any two of your identities can be linked in this way. Any peer you trust who knows an identity's label can write to that identity. There is no setting to limit this. | §5.1; each platform's whole text is in this column (the Android ending once proposed here, "This phone cannot keep two identities fully apart.", is withdrawn: language-culture's Android form ends "On this phone, any two of your identities can be linked in this way."; identities §13). Must state the shared PeerId and addresses, who can see it, the separation that exists, and that a label is no secret from a trusted peer (ADR-0061 d. 5). The last sentence was changed by ux-designer when the reach control was withdrawn |
| `IdentityRouteLabel` | Seen by others as {route} | §5.1 row, under the name |
| `IdentityDefault` | Default | §5.1 row |
| `IdentityInFront` | In use | §5.1 row's accessible description; the check mark's meaning |
| `AddIdentity` | Add an identity | §5.1 primary |
| `AddAnotherIdentity` | Add another identity | §5.2 overflow while one identity is held (language-culture-en's text) |
| `IdentityLimit` | You cannot add more identities on this device. | §5.1 at the profile's endpoint limit, and on a Save refused for it |
| `IdentityRouteField` | Label that others see | §5.1 new identity's field |
| `IdentityRouteHelp` | Everyone you talk to as this identity sees this label next to your PeerId. You cannot change the label after the identity is created. | under that field and on §5.2; must say who sees it and that it is fixed |
| `IdentityRouteTooLong` | Use 64 characters or fewer. | route label over 64 (language-culture-en's text, as `CardNameTooLong`) |
| `IdentityRouteNeeded` / `IdentityRouteBadCharacters` / `IdentityRouteTaken` | Enter a label. / Use only lowercase letters, digits, dots (.), hyphens (-) and underscores (_), and start with a letter. / Another identity on this device already uses this label. | field errors |
| `IdentityAddFailed` | The identity could not be added. Try again. | §5.1 above Save |
| `MakeDefault` | Make default | §5.2 overflow |
| `IdentityIsDefault` | This is your default identity. | §5.2 line |
| `IdentityDefaultHelp` | People who write to your PeerId without using one of your labels reach your default identity. | §5.2 helper, with two or more identities only; ADR-0061: "which identity a stranger reaches" |
| `ConfirmDefaultSet` | {identity} is now your default identity | snackbar, with Undo; without Undo when there was no default before (a default on a route that is no identity counts as one before, so the snackbar then has Undo, §5.2) |
| `ConfirmDefaultSetOne` | People who write to your PeerId without using your label now reach you. | snackbar after Make default with one identity held, no Undo, except after a default on a route that is no identity, when it has Undo (§5.2, "A default that is no identity"); must not use the word "identity" |
| `RemoveIdentity` | Remove this identity | §5.2 overflow |
| `IdentityRemoveDefault` | To remove this identity, first make another identity the default. | §5.2, on the default identity |
| `IdentityRemoveTitle` | Remove {identity}? | dialog title |
| `IdentityRemoveLoses` | This deletes from this device: the conversations of {identity}, with their unread and kept messages and the messages waiting to be sent; the contacts of {identity}; the card of {identity}, with its name and photo. People who write to {identity} will no longer reach you. This cannot be undone. | dialog list, one item per line; must list exactly §5.2's items and say there is no undo |
| `IdentityRemoveMayHaveReached` | One: 1 of the messages waiting to be sent may already have arrived. Deleting it does not take it back. Other: {n} of the messages waiting to be sent may already have arrived. Deleting them does not take them back. | Remove dialog, when pending rows were already tried (RETENTION.md `may_have_reached`); plural forms language-culture's; must say they may have arrived and that deleting does not recall them |
| `ConfirmIdentityRemoved` | {identity} removed | snackbar after Remove, no Undo; also, however many identities remain, for the identity in front that leaves the held list while a replacement's switch waits, shown with `KeyReplaced` on the new identity's card page and read after it (§5.3, j369), and there {identity} is never the new identity |
| `ConfirmIdentityRemovedSwitched` | {identity} removed. You are now using {front}. | snackbar after Remove of the identity in front with two or more left; must name both; where the two names are the same, each as identities §6.1's `IdentityNameTwin` (2026-12-07, j265) |
| `IdentityRemoveLabel` | The label {route} can then be given to a new identity. If that happens, people who have {identity} as a contact will reach the new identity through the contact they saved for {identity}, until they accept the new identity's card. | Remove dialog, last line; must say the label is freed and what reusing it would mean for this identity's contacts |
| `TurnOffIdentity` / `TurnOnIdentity` | Turn off this identity / Turn on this identity | Turn off: the first identity's overflow; Turn on: the overflow of any identity that is off (§5.2); language-culture-en's final English (REPLY 01a23d9b to rust-ui-dev-02, 2026-12-03; carried by #830's labels.rs, 6aa92c0c1) |
| `ConfirmIdentityOff` / `ConfirmIdentityOn` | The identity {identity} is now turned off / The identity {identity} is now turned on | snackbars; the first with Undo, except in two cases: without Undo on a first identity that a replacement's record names with its second mark unset (§5.2; identity-key §5.3); and without Undo, or with its Undo withdrawn, where a settle of a finished first identity's record starts (§5.2; identity-key §5.4); language-culture-en's final English (REPLY 01a23d9b to rust-ui-dev-02, 2026-12-03; carried by #830's labels.rs, 6aa92c0c1) |
| `IdentityDefaultNeedsOn` | To make this identity the default, first turn it on. | §5.2, on an identity that is off |
| `IdentityChangeFailed` | Make default, one identity: Could not set the default. Nothing was changed. Make default, two or more identities: Could not make {identity} the default. Nothing was changed. Remove: Could not remove {identity}. Nothing was changed. Turn off (`IdentityChangeFailedOff`): Could not turn off the identity {identity}. Nothing was changed. Turn on (`IdentityChangeFailedOn`): Could not turn on the identity {identity}. Nothing was changed. | snackbar when the device refuses Make default, Remove, Turn off or Turn on, or refuses the Undo of one of them, where an Undo of Turn off takes the Turn on form (not a Remove that fails after its key is taken: identities §7's `IdentityRemoveUnfinished` and `IdentityRemoveUnfinishedRows`); one whole text per action, each saying nothing was changed and, with two or more identities, naming the identity (language-culture-en: a button's words placed into a sentence cannot be translated or reordered); with one identity, Make default's form names no identity and does not use the word; the one-identity Make default form added in round 5; the Turn off and Turn on forms are language-culture-en's final English (REPLY 01a23d9b to rust-ui-dev-02, 2026-12-03; carried by #830's labels.rs, 6aa92c0c1) |
| `IdentityNoDefault` | One identity: People who write to your PeerId without using your label do not reach you. To let them reach you, choose Make default in the menu on this page. Two or more identities: You have no default identity. People who write to your PeerId without using one of your labels do not reach any of your identities. To set a default, open an identity that is turned on and choose Make default. | §5.1, when the profile has no default; must say who is not reached; with one identity, a one-identity form on the card page, naming no identity, saying people who write to the PeerId without the label do not reach the person and that Make default in the page's menu fixes it; the one-identity form added in round 4 |
| `IdentityChanging` | Two or more identities: Changing {identity}. One identity: Setting the default | the overflow button's accessible name while Make default, Turn off, Turn on or an Undo of one runs (§5.2, "While a change runs"); never visible text; the one-identity form is reached only by Make default and its Undo, and does not use the word "identity"; new text, proposal, as identities §13's `IdentityRemoving` |
| `IdentityUndoWaiting` | Undo (cannot be used until another change ends) | the accessible name of a snackbar's Undo, never visible text, while Make default, Turn off, Turn on or an Undo of one runs and the snackbar of an earlier change is still shown (§5.2, "While a change runs"); `Undo` comes first, as the visible label; must say the Undo cannot be used yet, that another change is the reason and that the wait ends by itself, and claim no outcome of that change; must not use the words "in progress", which `SnackActionUnderWay` uses for the change that an action's own press sent; new text, proposal, the sibling of add-a-peer §9's `SnackActionWaitingOther`, which names the list of addresses and so is not reused |
| `IdentityChangeUnknown` | Make default, one identity: Could not tell whether the default was set. This page shows the result once it is known. Make default, two or more identities: Could not tell whether {identity} is now the default. This page shows the result once it is known. Turn off (`IdentityChangeUnknownOff`): Could not tell whether the identity {identity} is now turned off. This page shows the result once it is known. Turn on (`IdentityChangeUnknownOn`): Could not tell whether the identity {identity} is now turned on. This page shows the result once it is known. | snackbar when a change's answer is lost and the list read back does not answer (§5.2, "While a change runs"), no Undo; one whole text per action, as `IdentityChangeFailed`; an Undo of Turn off takes the Turn on form; must not say that nothing was changed, nor that it was; must say the page will show which; new text; the two Make default forms are language-culture-en's final English (a3d8ef33a, identities §13), and the Turn off and Turn on forms are language-culture-en's final English (REPLY 01a23d9b to rust-ui-dev-02, 2026-12-03; carried by #830's labels.rs, 6aa92c0c1) |
| `IdentityRemoveConfirm` | Remove | dialog primary, in `error` |
| `IdentitySwitch` | Identity: {identity}. Switch identity | the switch's accessible name |
| `IdentityOthersUnread` | One other identity: 1 unread message in your other identity / {n} unread messages in your other identity. Two or more other identities: 1 unread message in your other identities / {n} unread messages in your other identities. | the switch's badge, accessible; plural rules language-culture's |
| `IdentitySwitchTitle` | Switch identity | switcher title |
| `IdentityOthersNotSent` | One other identity: A message in your other identity was not sent. Two or more other identities: A message in one of your other identities was not sent. | the switch's accessible name when the badge has no count (language-culture-en's text, OBSERVATION 01a211a6; where the build keeps one form, it reads "A message in another identity was not sent.") |
| `IdentityRowUnread` | 1 unread message / {n} unread messages | a switcher row's unread count, spoken (language-culture-en's text) |
| `IdentityNotSent` | A message was not sent | switcher row, when a message of that identity was not sent |
| `ConfirmIdentitySwitched` | You are now using {identity} | snackbar after a switch; must say which identity is now in use, not only that it changed |
| `SwitchBack` | Switch back | that snackbar's action |
| `SwitchingTo` | Switching to {identity} | §5.7.5 transition |
| `ComposerAs` | As {identity} | the line above the send control |
| `SendAs` | Send as {identity} | the send control's accessible name with two or more identities |
| `ShareCardAs` | as {identity} | share sheet, under the title |
| `EditCard` | Edit your card | share sheet |
| `ShareCardNoName` | Your card has no name yet. Add your name, then share the card. | share sheet, no name |
| `IdentityNotInFront` | You are using {front}. What you change on this page applies to {identity}. | §5.2 when the page's identity is not in front; where the two names are the same, each as identities §6.1's `IdentityNameTwin` (2026-12-07, j265: a replacement's new identity has the old one's name, and the line read "You are using Ada. What you change on this page applies to Ada.") |
| `TrustAllIdentities` | When you trust a peer, you trust them for all your identities on this device. | Trust page with two or more identities |
| `NewConversationAs` | You are starting this conversation as {identity}. | new-conversation flow, when built |
| `IdentityUnavailable` | {identity} cannot send or receive right now. | §5.7.6 |
| `CardSharesDevice` | This card comes from the same device as your contact {name}. | case P |
| `CardSharesDeviceMany` | This card comes from the same device as your contact {name} and 1 other contact. / This card comes from the same device as your contact {name} and {n} other contacts. | case P, several |
| `CardSharesDeviceNote` | One device can hold several identities. You can save this card as a separate contact. | case P, under it |
| `DetailsSharesDevice` | The person in this conversation uses the same device as your contact {name}. | Details, a route under no contact |
| `DetailsIdentity` | You write as {identity} in this conversation. | Details |
| `DetailsCardShared` | You shared your card here on {date}. | Details, from `card_shared_at` |
| `ContactSharesDevice` | Same device as your contact {name} | contact page, under a route |
| `ContactSharesDeviceNote` | One device can hold several identities, so these contacts may be one person. InterWeave does not combine them. | contact page |
| `ContactYourIdentitiesNote` | This contact sees your PeerId, which all your identities share. If this contact also talks to another of your identities, this contact can see that both identities are on the same device. | contact page with two or more identities; must say the PeerId is shared by all the person's identities and what a contact who knows two can tell; names no identity |
| `MoveRouteNoneSameDevice` | Contacts that already have a conversation with this conversation's device are not listed. A contact can have only one conversation with each device. | Move picker, under its title and above the rows, when a contact was left out (the identities note's §10) |
| `StoreRecoveryTitle` | InterWeave cannot read its stored data | Android R heading |
| `RefusalStoreRecovery` (revised) | InterWeave cannot read its stored data, which includes your messages and contacts. Nothing was changed. The data opens only with its key on this device, so there is no copy of it that you can put back. You can try again, close InterWeave, or choose Delete stored data. InterWeave shows what you lose before it deletes anything. If a newer version of InterWeave wrote this data, install and start the newest version that you have used, or a newer one. Restoring this device's PeerId from its recovery phrase does not bring back this data. | desktop R body (Android R has its own, `StoreRecoveryBody`): its backup-copy sentence assumes a plaintext file a person can swap; the store is now encrypted and a copy opens only with its key. Must still say the file was not changed until the person chooses. Since architect-cto's A5 (§12) it must also say: the stored data opens only with its key on this device, and a copy without its key opens nothing, so there is no backup copy to put back; the way back is Try again, Close, or Delete stored data, which loses what it lists; the recovery phrase restores the identity alone, never this data. It must not say to replace the file with a backup, and must not suggest moving the key or the data between devices (ADR-0060 d. 8). **L1**: "this device's PeerId" is the device's identity, which the recovery phrase restores; not a contact-card identity |
| `StoreRecoveryBody` | InterWeave cannot read its stored data, which includes your messages and contacts. Nothing was changed. The data opens only with its key on this phone, so there is no copy of it that you can put back. You can try again, close InterWeave, or choose Delete stored data. InterWeave shows what you lose before it deletes anything. Restoring this device's PeerId from its recovery phrase does not bring back this data. | Android R body (new key): Android cannot install an older version over a newer one, so the desktop's newer-version advice is not true here, and Android shows no path. Since architect-cto's A5 (§12) it must also say: the stored data opens only with its key on this device, and a copy without its key opens nothing, so there is no backup copy to put back; the way back is Try again, Close, or Delete stored data, which loses what it lists; the recovery phrase restores the identity alone, never this data. It must not say to replace the file with a backup, and must not suggest moving the key or the data between devices (ADR-0060 d. 8). **L1**: "this device's PeerId" is the device's identity, which the recovery phrase restores; not a contact-card identity |
| `StoreKeyLostTitle` | The key to your stored data no longer works | K heading |
| `StoreKeyLostBody` | This phone no longer accepts the key that protects InterWeave's stored data. This can happen after some changes to the screen lock. The data cannot be read again. This device's PeerId and recovery phrase are not affected. To use InterWeave again, choose Delete stored data. InterWeave shows what you lose before it deletes anything. | K body; **L1**: "This device's PeerId" is the device's identity, not a contact-card identity |
| `DiscardStore` | Delete stored data… | R, K action |
| `StoreChecking` | Checking the stored data… | §7.2 progress |
| `DiscardStoreTitle` | Delete all stored data? | full dialog title |
| `DiscardStoreLoses` | Two or more identities: This deletes from this device, for all your identities: your contacts and their routes; messages waiting to be sent; unread and kept messages; your conversation list; the names and photos of your identities; the app's settings, other than your network settings; the record of the messages you already received (one of them might show again). One identity: This deletes from this device: your contacts and their routes; messages waiting to be sent; unread and kept messages; your conversation list; the name and photo on your card; the app's settings, other than your network settings; the record of the messages you already received (one of them might show again). | full dialog list; one item per line; must list exactly these, and say it is every identity's (§7.2); with one identity, no "for all your identities", and the item reads "the name and photo on your card" |
| `DiscardStoreKeeps` | One identity: This device's PeerId and recovery phrase, the peers you trust and your network settings are not affected. Two or more identities: This device's PeerId and recovery phrase, the peers you trust and your network settings are not affected. All your identities are kept. Each one shows its label as its name until you give it a new name. | full dialog; with two or more, must say every identity stays and is named by its label until renamed; the one-identity form is unchanged; ADR-0061 at #335's 74d05203 withdrew the rule the second-round text followed |
| `DiscardStoreRemains` | Earlier copies that your device made outside InterWeave might still be on it. | full dialog |
| `DiscardStoreConfirm` | Delete stored data | full dialog primary |
| `DiscardPartialTitle` | Delete the unfinished file? | partial dialog title |
| `DiscardPartialBody` | An update to how your data is protected was interrupted. A complete copy of your data exists. This deletes only the unfinished file. Then InterWeave opens with your data. | partial dialog |
| `DiscardPartialConfirm` | Delete the unfinished file | partial dialog primary |
| `StoreDiscarding` | Deleting… | §7.3 progress |
| `StoreDiscarded` | The stored data was deleted. This device's PeerId and the peers you trust did not change. | Chats notice after a full discard; **L1** |
| `StoreRestored` | Your data was restored from the complete copy. | Chats notice after a partial discard |
| `StoreDiscardFailed` | The stored data could not be deleted. Try again. | R/K after a failure |

Existing keys reused unchanged: `AppOptions` (look spec §9; the Chats
⋮), `MoreOptions` (the conversation's ⋮ only), `BackToConversations`,
`Cancel`, `Close`, `Undo`, `TryAgain`, `Details`, `DirectTitle`, `OwnPeerId`,
`ShortPeer`, `StorageDegraded`.

## 11. Deliberately left out

- **Visible words on a snackbar's held Undo** (§5.2, "While a change
  runs"): the words for the hold are in its accessible name only
  (`IdentityUndoWaiting`), its visible label unchanged, as add-a-peer
  §10 leaves out visible words for its snackbar's held actions: a
  snackbar's action has no room for a sentence beside the snackbar's
  line. To be designed if a device run shows a sighted person missing
  the hold.
- **Telling a Share's outcome anywhere but on the sheet** (§5.3, "When
  something other than the person's action on the sheet closes the
  sheet"): no
  snackbar, notification or line elsewhere says what a Share did once
  its sheet is gone, and neither does a sheet opened again over the same
  conversation after that Share ended (j367). Where the sheet closes while a Share runs (a kill,
  a service stop, a window made again on Android), the conversation's
  rows are the record, as for any pending message. Where the identity
  in front leaves the held list, nothing tells the person what its
  Share did, since no screen of that identity is left. (Revised for j359: this item first left out the sheet
  closed by anything but the person, since no record said such a
  closing was reachable; rust-ui-dev-02 found such closings on
  Android, QUESTION 01a28d7e, and §5.3 now designs them.) Added if a test shows
  a person sharing a card twice after one of these, or not knowing
  whether it was sent.
- **Showing the conversation, and its sheet, again in an Android
  window made again while the same start runs** (§5.3, "The window
  made again while the same start runs"): the new window lands where
  `design/2026-10-22-add-a-peer.md` §5.1 says, whatever screen was
  shown before. So after an event that the person cannot tell from
  leaving with Home and coming back, they can lose their place and not
  learn a Share's outcome. It is left out of this
  note because it changes every screen, not the sheet alone; it needs
  a design of its own, for the app as a whole.

- **A minimum time on screen for Share's progress indicator** (§5.3,
  "While Share runs"): an answer just past the 400 ms threshold shows
  the indicator only briefly. A minimum time is added if rust-ui-dev-02's
  A40 timing shows ordinary shares ending within about 200 ms after the
  threshold, which would make the indicator flash.

- **Choosing the photo's crop**: a centred square is taken. A crop step
  is a later addition if people's photos are cut badly (hypothesis: most
  are portraits whose face is centred; falsified by a test where people
  reject the preview).
- **Contacts as a navigation destination** (bar or rail): reached from
  the menu until it is used often enough to earn the space.
- **Search or sort in Contacts and Your identities**, a contact's notes
  and device labels: not asked for; the store has the columns. A search,
  when one comes, searches the identity in front only (ADR-0061 d. 9):
  a search across identities is excluded by the record, not left out.
- **Turning an added identity off**, and per-identity notification
  settings (an Android channel per identity, to mute one): the overlay
  and the platform allow them; not asked for. The first identity's Turn
  off exists because it cannot be removed (§5.2); §5.7.6 says what a
  turned-off identity shows.
- **A shortcut that switches identity** (a key, a gesture on the
  switch): left out on purpose, since a switch made without looking is
  the failure §5.7 exists to prevent.
- **Unsaved card edits when the app itself ends**: closing the desktop
  window, quitting the app, or the system ending it in the background
  with the card editor holding unsaved changes is not specified (§5.2):
  whether it asks, or what the build keeps, is open for rust-ui-dev to
  raise with a platform constraint.
- **An inline reply from a notification**: not specified; if it comes,
  its field names the identity it replies as (§5.7.5).
- **Focus when a conversation opens in another way.** Item 1's table
  names where focus goes when a conversation opens by Close without
  saving in the card editor's unsaved-changes dialog, or by the share
  sheet closing on an empty conversation's offer. A notification opens
  no conversation (§5.7.5). The other ways a conversation opens are:
  from the list, and by §6.3's
  Open conversation on a contact's route row. Where focus goes for
  these two ways is not specified here. It belongs to the conversation's own
  design, and §6.3's Open conversation follows whatever that design
  says for an opened conversation.
- **Starting a conversation with a PeerId no contact or conversation
  holds**: plan §18 carry 11's own flow, not designed here. A contact
  starts from a conversation and may outlive it; for its routes, §6.3's
  Open conversation is the way back.
- **The command-line client's words and output**: its implementer's
  (ADR-0059 d. 9). Its discard needs an explicit confirmation flag and
  refuses without it; this spec's lists are what it should print.
- **Anything about a third party's card** (introductions): ADR-0059
  rejects it for v1.
- Required versus suggested: everything in §3, §5.4.1's table, §7 and
  §9 is required; the dp sizes, colours and the ordering of menu items
  are suggestions rust-ui-dev may change within the look spec and §8's
  contrasts.

## 12. Questions

For the owner:

- **O1** — §1's swipe: right on a proposal accepts. In case D (a contact
  of the same name already exists on another PeerId), should the right
  swipe be withheld, so that only the button "Accept as a new contact"
  saves it? Proposed: withheld, because a second "Anna" accepted by a
  stray thumb is the impersonation ADR-0059 makes visible, and Undo
  only helps if the person noticed. **Answered 2026-10-21**, the owner:
  "i agree with your reccomandation" — withheld in case D (§5.4.4); the
  left swipe still declines, and every other case keeps the owner's
  swipe as given.
- **O2** — `CardSameName` also shows in cases P, U and E when Accept
  would write a name that clashes with a contact on another PeerId
  (§5.4.1), and O1's answer covered case D only. Should the right swipe
  be withheld there too? Proposed: withheld whenever the warning shows,
  judged when the swipe starts. **Answered 2026-10-25**, the owner, who
  chose "Whenever warned" over "Case D only": withheld whenever the row
  shows `CardSameName` (§5.4.4); a row without it keeps the swipe.
- **O3** — on a row showing `CardSameName`, should the proposal's menu
  and the screen reader's custom action keep Accept, under the case's
  label, or should only the button save the card, as O1's question
  had worded it before the row had a menu? Proposed: keep them, since
  choosing "Accept as a new contact" from a menu is as deliberate as
  the button and only a swipe can happen without reading.
  **Answered 2026-10-25**, the owner, who chose "Keep menu + TalkBack"
  over "Button only": the menu's Accept and the custom action stay on
  a warned row (§5.4.4, §8).

For architect-cto, asked with this revision (the shape of ADR-0061
decision 9 and the records around it; the note is built on the reading
given until they answer):

- **Q1–Q3**, settled by the records on #335 at 6a2896be before they
  were sent: renaming an identity renames its card, never the EndpointId
  (ADR-0061 d. 7; §5.1 fixes the route label); the identity controls
  appear with the second identity, none with one (d. 3 and d. 9;
  §5.7); a new conversation speaks as the identity in front, named
  before the first send, and nothing asks (d. 3; §5.7.4).
- **Q4–Q6**, ruled by architect-cto as read here (REPLY 01a15f0e, on
  #335 at 9746baa4): the redacted lock-screen notification names no
  identity (d. 9; §5.7.5); Remove is always confirmed with the list of
  what goes, deletes pending outbound and tries it no further, has no Undo, is absent on
  the only identity and on the default (d. 7; §5.2); its "only turns
  off an endpoint the configuration file authors" was withdrawn at
  74d05203 (Q7–Q10 below: Remove exists for added identities only); an identity's endpoint
  is created with `advertise: false` and no control, its label is no
  secret from a trusted peer (d. 5; §5.1). Corrected at #335's
  1f9fdbb2 (INFO 01a15f17): the authored `human` endpoint has
  `advertise: false` too; no control narrows who can reach an identity
  in Stage 22, a reach subset being a revisit condition of ADR-0061, so
  the note's "who can reach this identity" control is withdrawn; and
  pending outbound on Remove is "tried no further", one that may have
  reached named as such.

- **Q7–Q10**, ruled by architect-cto (REPLY 01a15f29, then REPLY
  01a15f2d on #335 at 74d05203, which withdrew the first answer's
  card-row rule): an identity is the first, authored `human` endpoint or
  an endpoint the client added (the overlay's `added` member); any other
  configured endpoint, an agent's included, is a route, offered to no
  one; the card is the presentation, made again after a discard with the
  label as its name (d. 1; §5.7.6, §7.2). Remove exists for added
  identities only, deletes the endpoint from `added` and frees its label;
  the first identity is never removed, only turned off once another is
  enabled (d. 7; §5.2). Add never takes a configured endpoint's label
  (§5.1). The limit is the configuration's bound of 64 endpoints, authored and
  added counted together, refused by name (d. 2; §5.1; corrected at
  #335's 29ae9c38, INFO 01a15f30: ENDPOINTS.md's default of 16 was a
  value nothing applied).

For language-culture:

- **L1** — two meanings of "identity". The owner's word is now the
  person's for a user identity (§1). The app used "identity" for the
  PeerId and its recovery phrase: the recovery and discard strings
  marked L1 in §10, and `design/2026-10-19-android-identity.md`'s
  screens. One word cannot mean both on one screen. Asked: the
  person-facing word for the device's identity, and the text of every
  L1 string with it. Proposed: "this device's PeerId and recovery
  phrase" where the restore is meant, as `human-client-ui.md` §2 already
  calls the PeerId a device identity, never a person's.

For architect-cto, answered 2026-10-21 (REPLY 01a15d51); each answer
lands in architect-cto's next records PR, not on #332:

- **A1** — where a value came from. STATE.md's `contacts` gains, for
  the name and for the photo, its source (card or person) and when,
  added by plan §29 step 2's migration. §6.3 and §6.4 are built as
  written.
- **A2** — a proposal has no Keep. Confirmed: Accept is the only way a
  card outlives the session; `human-client-ui.md` §3 will say so.
- **A3** — the photo carries pixels and nothing else. A rule of
  HUMAN-CHAT.md §Contact card: the sender re-encodes and strips every
  metadata block (EXIF, XMP, GPS, thumbnails, file name); a receiver
  treats any that arrives as absent and never shows it; a fixture
  case with a GPS block the sender strips. §5.2 and acceptance 11.
- **A4** — moving a route between contacts is in v1, on both
  graphical clients and the command line. §6.3 keeps Move, of one route
  (A6).
- **A5** — `RefusalStoreRecovery`'s new content is given in §10's row.
- **A6** (asked after round 2's review, QUESTION 01a15d68; answered
  in REPLY 01a15d6a, then withdrawn by ADR-0061 the same day) — the
  first answer was that Move takes every route of a PeerId together and
  a PeerId is never under two contacts. ADR-0061 decision 4 and
  ADR-0059 A 2026-10-21 (ii) replaced it: a contact is one remote
  identity, holds at most one route per PeerId, and Move moves one
  route (§5.4.1 case P, §5.6, §6.3).
