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

The relay as merged, `fdeef3ebd` included, **has run on no phone**.
The rerun is owed on both phones.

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

## Still on no phone at this file's writing

These are listed by name with what each needs. The owner decides what
is carried.

- **The switch case**,
  `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`.
  It needs a conversation under each identity, so it needs a peer.
- **The lock screen.** Its drawn entry and the two settings variants
  need the owner's word to change a phone's settings.
- **The Pixel:**
  - `identity_change.rs`'s Remove and its notice cases;
  - the one-identity cases, which need the owner's word to remove the
    four added identities;
  - both replacements, which need the owner's word for the `run-as`
    key move.
  The alert cases' evidence is One UI's flash line, and the Pixel may
  not give one.
- **Replacement edge cases, host only:**
  - a replacement stopped by the service's end;
  - acceptance 44;
  - "after a Save of a name, Replace shows".
  The first two need a debug hook that no build has. architect-cto
  ruled that no such hook is built (REPLY `01a2607b`): all three stay
  host cases and go to the owner to carry by name.
- **Two identities held with a counterparty:** a share, an Accept, a
  new conversation. No case exists.
- **The earlier device cases at a Stage 22 head:** `human_chat`, `paths`
  and `app_lifecycle`. `human_chat` and `paths` provision their own
  configuration over the profile, which needs the owner's word.
