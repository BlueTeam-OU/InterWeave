# Stage 22 on the phones: the runs no pull request records, and what merged after them

Plan §30's close census of 2026-12-10 (ii) read the Stage 22 phone
results from pull-request bodies. Some runs went into release messages
and never into a pull request body. In one case the body names an
earlier build than the last run, and code merged after that run. This
file records them, each with the build it ran. The runs this job makes
are added below as they happen. Every time is UTC.

The phones: a **Pixel 9a** (Android 17, API 37) under the `pixel-9a`
lease, and a **Samsung A40** (Android 11, API 30, One UI) under the
`samsung-a40` lease. Both were reached over wireless debugging on this
login's own adb server. Each install used `install -r` of the debug
APK and the androidTest APK, keeping the app's data, signer `f8b1b43e`.

## What the pull requests record

These records are in the pull requests and are not repeated here:

- `identity_add.rs`: six of its seven cases, both phones, #811.
- `identity_change.rs`'s Remove, Make default and notice cases, A40,
  #840.
- Turn off and the five `channel_join` cases, A40, #849.
- Both replacements, A40, #851.
- The rename at its first form, both phones, #869.
- `contact_routes.rs`, both phones, #874.

## The identity notices after #840's recorded run (A40)

#840's body records all nine cases passing on an APK built at
`f48e59769` (runs 2 and 3, 2026-12-05). Later runs on the A40 were
made during its review:

| run | build | cases | result |
|---|---|---|---|
| 4 to 6 | built in a review-fix worktree, round-1 fixes F1 and F5; its commit was not recorded | the 10 `identity_change.rs` cases | all pass |
| 7 | `3e2e7bc0f`, after round-2 fixes, including the relay's `0954c249d` | the 8 notice cases | all pass |

#840 merged at `3df0d522f`. Two of the commits after run 7 change the
app:

- `fdeef3ebd`: the relay's cancelled set keeps identities' tags only;
- `185982813`: a documentation comment in `post()`.

When this file was first written, the relay as merged, `fdeef3ebd`
included, had run on no phone. It ran on both in this job's run 3,
below.

## Pixel 9a, 2026-12-07 about 03:00

Released in INFO `01a24dab`.

Installed: APKs built at `e2140d9bd`. Their app code is identical to
main `ea0d61dbc`; the case binaries were built at `13b66ece8`. The
owner gave the address and asked for no TalkBack test.

- **Pass**, `identity_change.rs`:
  - `make_default_on_the_phone_writes_the_default_and_takes_the_button_away`
  - `turn_off_on_the_phone_writes_enabled_and_the_first_stays_in_front_across_a_start`
- **Pass**, `channel_join.rs`:
  - `a_join_under_the_second_identity_is_its_row_and_its_alone_across_a_restart`
  - `each_grammar_refusal_leaves_the_page_and_the_chats_rows_as_they_were`
  - `leave_under_the_second_identity_takes_the_empty_channels_row_away`
  - `removing_the_identity_that_joined_a_channel_leaves_the_phone_as_found`
- **Not run:**
  - `chats_menu_opens_on_join_a_channel_with_one_identity_and_with_two`
    refused at its precondition. The Pixel holds four added identities,
    left by #811's cases on 2026-12-03, and the case needs one.
  - #851's two replacement cases each move a key file with `run-as`.
    That needs the owner's word on the Pixel.
- **Left as found:** the four added identities, the default and the
  enabled overlay. The cases' own as-found checks assert it.

## Rename at its changed form, both phones, 2026-12-09

Released in INFO `01a25add`.

Installed: APKs built at `9e52c9896`, which is main `940f31869` (#869
merged) plus `dfcf1d5bc`. Since review finding F6, the case waits for
the renamed identity's own row: focus on `identities-row:<renamed>`
after the Save.

| phone | `a_name_saved_on_an_added_identitys_page_renames_it_on_the_phone` | `make_default_on_the_phone_writes_the_default_and_takes_the_button_away` |
|---|---|---|
| Pixel 9a | pass, 91 s | pass, 181 s |
| Samsung A40 | pass, 114 s | pass, 232 s |

No TalkBack pass was made. Slint's Android backend has no accessibility
tree.

## This job's runs, 2026-12-10

The phones' clocks read four hours ahead of UTC that day; the times
below are UTC. The Pixel ran at `192.168.100.88:45565`, the A40 at
`192.168.100.6:38379` after the owner paired it again (17:03).

### Run 1, Pixel, about 16:20: `db818f244`, main `588a7ed18`'s app code

The merged relay `fdeef3ebd` included. Remove and the eight notice
cases except `with_one_identity_held` (four added identities held).

- **Pass:** Remove (77 s); `each_identity_with_news` (129 s);
  `a_dismissed_last_notification` (9 s);
  `opening_a_notification_from_the_shade` (160 s).
- **Fail, the shed:** `several_identities_posting_at_once_shed_no_update`.
  The platform logged `Package enqueue rate is 5.21. Shedding ...
  tag=summary`. The relay waited after a plan's posts but sent them
  back to back. Fixed in `98c252d1b`: each enqueue at least 250 ms
  after the last.
- **Fail, no flash line:** the two alert cases. The Pixel prints none;
  see run 6.
- **Fail, the swipe:** `a_dismissed_childs_identity_stays_dismissed`.
  See runs 3 and 4.
- Each failed case left its own identity: five in all, removed in run 2.

### Run 2, Pixel, about 16:50: the owner's words (a) and (b)

Same APKs. Two scratch cases, appended to the case file for that
build only, listed the identities and removed them.

- **Removed, nine:** the four added on 2026-12-03 (word (a)) and the
  five run 1 left (the cases' own). Each was taken from the highest
  row, whose Remove the first identity never offers; rows ran in
  creation order. The first identity was not touched; the overlay
  then held it alone.
- **Pass:**
  - `chats_menu_opens_on_join_a_channel_with_one_identity_and_with_two`
    (99 s);
  - `with_one_identity_held_its_notification_names_none_under_the_same_summary`
    (6 s);
  - `replace_on_the_phone_makes_one_new_identity_and_takes_the_old_ones_key_and_entry`
    (163 s);
  - `replace_of_the_first_on_the_phone_turns_it_off_and_makes_the_new_one_the_default`
    (182 s).
- **Word (b), the first identity's key file:**
  - Before the move: `endpoint-keys/<first PeerId>.key` in the profile's
    state directory, 204 bytes, dated 2026-12-04.
  - After the run: the same path, size and date. No
    `case-first-key.kept` was left. The overlay held the first alone,
    enabled and the default.
  - The run did not fail, so no put-back was needed.

### Run 3, both phones, about 17:05: the spaced relay and the settled swipe

Built from the tree, then committed as `98c252d1b` and `d76c8e34e`.

| case | Pixel 9a | Samsung A40 |
|---|---|---|
| `with_one_identity_held_...` | pass, 7 s | pass, 8 s |
| `several_identities_posting_at_once_shed_no_update` | pass, 133 s | pass, 184 s |
| `a_dismissed_childs_identity_stays_dismissed_...` | fail (swipe not taken) | pass, 170 s |
| `a_post_that_does_not_alert_stays_silent_...` | not run (run 6) | fail in clean-up (below) |
| `an_arrival_while_the_service_is_recreated_alerts_once` | not run (run 6) | pass, 137 s |
| Remove | pass, 74 s | pass, 106 s |
| `each_identity_with_news_...` | pass, 110 s | pass, 162 s |
| `a_dismissed_last_notification_...` | pass, 10 s | pass, 11 s |
| `opening_a_notification_from_the_shade_...` | pass, 147 s | pass, 168 s |

So the relay as merged in #840, with `98c252d1b`, has run on both
phones.

### The dismissed child on the Pixel: proved on the A40 only

On the Pixel the swipe was not taken in run 1, run 3 or run 4:
- first from a fifth of the width, inside the row's 189 px
  `alternate_expand_target`;
- then from the row's own text.
Each time SystemUI logged `NotifRow: Magnetic state changed from IDLE
to IDLE on a null swiped listener`, and the shade dumped no nodes
after the swipe. architect-cto ruled (`01a26114`) that the case stays
proved on the A40 only and the Pixel's SystemUI is not dug into.

### The silent case's clean-up: the cards page loses its first focus

On both phones the silent case's alert windows pass, and its clean-up
then fails:
- `open_identities_page` opens the cards page;
- focus stays on `app-own-card` (the menu item that opened it) and
  never reaches `cards-title`.

On the A40 (17:41:55) an endpoint-list answer came 37 ms after
`page=cards`, and focus went back to the opener. This is a client
focus defect, j378, taken apart from this job.

### Run 4 and the probes: a paste into the Add page

Slint 1.18.1 drops Shift and `KEYCODE_PASTE` from key events, but takes
a Ctrl+V chord. The androidTest APK gained:
- `clip-set` and `clip-restore` rows;
- a `CTRL_LEFT+V` chord in `KeySender`.
Both are in `40b9b4fd2`.

| | Pixel 9a | Samsung A40 |
|---|---|---|
| the chord | `input keycombination 113 50` | `KeySender CTRL_LEFT+V` (Android 11 has no `keycombination`) |
| Add, empty field | `note=address-needed` | `note=address-needed` |
| Add after pasting a bare PeerId | `note=refused:grammar` | `note=refused:grammar` |
| the owner's clip kept | no (`kept=false`) | no (`kept=false`; Android 11 has no `--no-restart`) |
| our clip removed | `cleared` | `cleared-unseen` |

`kept=false` says only that `clip-set` read no clip: an empty
clipboard and one hidden from the test code give the same answer, and
these runs do not say which it was. On the Pixel the restore did read
the clip's label (`done=cleared`), so that process could read the
clipboard at the restore. **Whatever either phone's clipboard held
before these runs, if anything, was overwritten and not put back.**

### Run 6, Pixel, about 17:55: the alerts by the platform's record

The Pixel's events buffer has `notification_alert` records in AOSP's
form: the key, then buzz, beep, blink, politeness and mute_reason.
`4ed16fddd` reads them where One UI's flash line is absent, matched to
each post by its key. Each run checks the field order itself: the
arrival's summary alerted (buzz 1) and its child was muted with a
reason.

- **Pass:** `an_arrival_while_the_service_is_recreated_alerts_once`
  (99 s), the control included.
- **`a_post_that_does_not_alert_stays_silent_...`:** both windows pass.
  - After the restart the app posted only the summary, twice. Each post
    was recorded `0,0,0` with mute reason 64. A2's child stayed shown
    and was not posted again.
  - The case then fails in its clean-up, as on the A40 (j378).

The A40's records carry another form, three numbers after the key
(`...,13,13,0`). They are not read, and the A40 keeps its flash line.

### Runs 7 and 9: C1 and C3 against a host daemon

`identity_counterparty.rs`'s two cases, under a case-made identity in
front, with a host transport daemon on the LAN added through the app's
own Add page by a paste (architect-cto `01a260c9`: no owner's word
needed while the case identity is in front, its host rows are removed
before it, and the first identity's trust, contacts and Chats read the
same before and after):

| case | Pixel 9a, run 7 (`1188cb0ca`) | Samsung A40, run 9 (`862b64e56`) |
|---|---|---|
| C3, a new conversation speaks as the case identity at the host | pass, 625 s | pass, 854 s |
| C1, a card shared from the case identity reaches the host as it alone | pass, 618 s | pass, 866 s |

Each case asserts the first identity's reads equal before and after.
Clean-up failures before these runs had left the host's address in
the profile's Peers twice; each was removed through the Peers page's
own Remove, with `config.yaml` read the same after, and the overlay
then read `"peers": []`.

### Run 10, Pixel, 2026-12-10 about 21:55: the switch case fails

`0d59df436`, under the owner's word for the switch case on both phones
(architect-cto `01a26103`). A Create gave the added identity it needs
(pass, 68 s). The switch case failed (438 s): after a switch, the
conversation's row handle it had recorded named no row (40 TABs never
reached `conversation:0`; the first identity's conversation came back
under a new handle). Its clean-up did not run. The case was not run
again and not run on the A40.

The Pixel then held, under the first identity, the host's trust (both
ways), a contact and a conversation from the host's accepted card; the
case-made identity `phone935873`, trusting the host; and the host's
address in Peers.

### Runs 11 and 12, Pixel, 2026-12-11: the switch case's leftovers removed

Under architect-cto's rulings `01a261c3`, `01a261e4` (the owner's word
for deleting the host's contact under the first identity through the
app's own UI) and `01a26512`; the Pixel at `192.168.100.91:34557` from
this day. Each list was read before each act, with a stop on any row
other than the host's.

- **Run 11:** under the first identity, the host untrusted through
  the Trust page; its trust lists in `endpoint-overlay.json` read `[]`
  both ways after. Chats then read **no row**, where the case had
  expected the host's conversation, and the run stopped there.
- **Why Chats was empty** (a desktop check, 2026-12-11, at the level of
  the app-core turn path with the real encrypted store and a fake
  network, nothing rendered): the card arrived as an inbound message;
  accepting it marks it read, and it was not kept, so its stored copy
  goes (`RETENTION.md`). At a relaunch the Chats list holds only
  conversations with an unread or kept message. Run 11 was a fresh
  process, so the row had gone at the relaunch. Untrusting a peer never
  took a conversation off Chats, in one process or across a restart.
  Deleting the contact leaves one `conversation_index` row and one
  `read_pairs` row naming the peer, which nothing lists and only the
  identity's removal clears.
- **Run 12:** Trust and Chats read empty (nothing to hide). Contacts
  held one row, the one the case had saved (the first identity read no
  contact before the case), and it was deleted through the app's own
  Delete. Contacts, Chats and Trust then read empty, the trust lists
  `[]`. `phone935873` was removed, and the host's address removed from
  Peers (`"peers": []`, `config.yaml` read the same before and after).

**What stays:** the first identity's encrypted store keeps the
`conversation_index` and `read_pairs` rows with the host, unlisted; no
hand edit was made (outside every word given). architect-cto carries
them to the Stage 22 close record.

### Runs 13 and 14, Pixel, 2026-12-11: C1 and C3 at #885's review fixes

#885's review changed the counterparty cases' clean-up (a failing case
removes what it recorded making, and names what it made but never
identified) and how they press a contact (only as the identity's sole
one). Both cases were run again:

| run | head | C3 | C1 |
|---|---|---|---|
| 13 | `b2e06c87c` | pass, 823 s | pass, 812 s |
| 14 | `ad70b558b` | pass, 819 s | pass, 833 s |

Each run ended with no added identity and `"peers": []`. The A40 has
not run them since these changes.

### Run 15, Pixel, 2026-12-12 about 18:00 UTC: the switch case fails again

`49c78906e`, which keeps a conversation's and a trust row's handle per
identity across a switch (`29fd430c0`) and makes the case's
conversations from a plain text the host sends, with no card and no
contact (`35a820b1e`), under architect-cto's `01a26103` and `01a261c3`
conditions. A Create gave the added identity (pass, 71 s). The switch
case failed (667 s).

- **Reads.** The first identity at the launch, and each identity before
  the case acted: Chats, Contacts and Trust empty. Contacts read the
  same after.
- **The failure.** After its conversation was hidden, the added
  identity's Chats still listed it. Two causes fit, and **neither was
  checked**: a second delivery of the plain text (the host sends until
  the phone takes it), or the hide not applying.
- **The clean-up.** It removed the first identity's conversation and
  its trust of the host. It did not remove the host's Peers row: that
  row's handle had changed across the switch, which the per-identity
  handles do not cover. The case-made identity `phone98459` was left
  too. The run stopped there (OBSERVATION `01a26b75`).

### Run 16, Pixel, 2026-12-12 about 18:15 UTC: run 15's leftovers removed

Under architect-cto's `01a26b76`, each act read its list first.

- **The first attempt stopped before it acted.** Its check that an
  identity is case-made wanted six digits after the name's letters. A
  case-made name ends in the creation second modulo one million, not
  padded, so one to six digits: `phone98459` has five. Nothing was
  removed.
- **The earlier removal.** The same six-digit check guarded run 12's
  removal of `phone935873`. It held there only because that name's
  number had six digits.
- **The second attempt** (architect-cto `01a26b78`) passed with the
  check taking one to six digits and asserting the added list is
  exactly the one expected:
  - `phone98459` removed (53 s);
  - the host's Peers row removed (224 s), `config.yaml` read the same
    before and after;
  - after a relaunch, the first identity's Chats, Contacts and Trust
    read empty (44 s).

  The overlays then held the first identity only and `"peers": []`.

The switch case was then held until two questions were answered: why
the hidden conversation stayed listed, and how a Peers row's handle can
hold across a switch. PR #903 answered each in code, on the host: a
conversation hidden for the session leaves the windowed Chats list (of
run 15's two candidates, the hide not applying was a product defect),
and a Peers row's handle holds across a switch to an identity holding an
older read and back. The host tests do not rule out run 15's other
candidate, a second delivery of the plain text; run 17 is the case on a
phone after those changes.

### Run 17, Pixel, 2026-12-13 about 12:37 UTC: the switch case passes

`1d1198688`, PR #903's head after its third review round, under
architect-cto's `01a26103` and `01a261c3` conditions; the APK installed
with `install -r`, the phone holding the first identity only, no added
identity and `"peers": []` before the run. A Create gave the added
identity (pass, 69 s). The switch case passed (895 s).

- **Reads.** Chats, Contacts and Trust, as the case prints them: the
  first identity at the launch, each identity before the case acted,
  and each identity after its removals, all read empty (`chats: {}`,
  `contacts: {}`, `trusted: 0`); the first identity read once more at
  the case's end, empty.
- **What the pass shows.** Under each identity the case made a
  conversation from the host's plain text and took the switch and back
  on every acting screen. Then, identity by identity, it hid the
  conversation and removed the host's trust by the handles it had
  recorded before the switch, and read that identity's Chats once: each
  read as before. So the hidden conversation had left the list on the
  phone by that read, and no second delivery had listed it again by
  then. The added identity's Chats were not read after its own read, so
  a later delivery under it would not have been seen. The case then
  removed the host's Peers row once by its handle and read the first
  identity again. That the host cannot deliver the text twice is not
  shown.
- **The owner's clipboard.** The paste that adds the host overwrote it
  (`kept=false` on API 37); the case's end cleared the host's address
  from it.
- **After the case.** The added identity was removed (pass, 55 s), the
  first identity's Chats read empty after a relaunch (8 s), and the
  overlays held what they held before the run: the first identity's
  entry only, `"peers": []`.
- **Not run: the A40.** architect-cto's `01a2687f` put the Pixel first,
  and after this pass their `01a26f7c` sent the case to the A40 under the
  same word and conditions, or, if the phone could not be reached, to be
  carried by name. At about 13:00 UTC the A40 (`192.168.100.6`) answered
  a ping, but its last adb port was closed and no TCP port from 30000 to
  49999 was open: Wireless debugging was off or had moved, which only a
  person at the phone can change. Its lease was free and was not taken.
  The switch case is carried on the A40 by name.

## Still on no phone at this file's writing

These are listed by name with what each needs. The owner decides what
is carried.

- **The switch case**,
  `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`.
  It needs a conversation under each identity, so a host peer. The
  owner's word is given on both phones (architect-cto `01a26103`): the
  host peer trusted under the first identity and one conversation under
  it, for the case's length. It failed in run 10 and, rebuilt on a plain
  text with no card and no contact, again in run 15. After PR #903's
  changes it passed on the Pixel (run 17); it has never run on the A40,
  which could not be reached after run 17 and carries it by name.
  From PR #885's
  review round 3 to `35a820b1e` it refused to run under an identity that
  already held a contact (Contacts' handles are positions, so it could
  not tell the host's contact from the owner's). Since `35a820b1e` it
  makes no contact and acts on no Contacts row, so it no longer refuses:
  it reads each identity's Contacts before and after and fails if they
  differ.
- **The lock screen.** Its drawn entry and the two settings variants
  need the owner's word to change a phone's settings. That word was
  not given.
- **The dismissed child on the Pixel**, above.
- **The silent case end to end**, on both phones, until j378.
- **Replacement edge cases, host only:**
  - a replacement stopped by the service's end;
  - acceptance 44;
  - "after a Save of a name, Replace shows".
  The first two need a debug hook that no build has. architect-cto
  ruled that no such hook is built (REPLY `01a2607b`): all three stay
  host cases and go to the owner to carry by name.
- **Two identities held with a counterparty:** the card shared and a
  new conversation's message under a case-made identity ran on both
  phones (runs 7, 9, 13, 14, above). The Accept under an added
  identity is proved on the desktop and not run on a phone
  (architect-cto `01a260c9`).
- **The earlier device cases at a Stage 22 head:** `human_chat`, `paths`
  and `app_lifecycle`. `human_chat` and `paths` provision their own
  configuration over the profile, which needs the owner's word.
