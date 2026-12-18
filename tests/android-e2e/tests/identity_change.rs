// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Changing and ending an identity on a phone, and the notices of the
//! identities that have news (plan section 30 step 3, android holds;
//! design/2026-11-04-identities.md acceptance 13, 14a, 16 and 17; cards
//! acceptance 25; design/2026-10-24-identity-key.md acceptance 21 to 23),
//! for what only the OS proves: a Remove that takes the key file, the
//! overlay entry and the Keystore alias with it across a process death, a
//! Make default and its Undo written to the overlay, a Turn off and a Turn
//! on written there and the first kept in front across a start, Replace
//! with a new identity of an added identity and of the first, the
//! notification records the system holds for a group of identities, and
//! what opening one does.
//!
//! The helpers (the phone's files by `run-as`, the Keystore's aliases,
//! the audit line, the unique name) are COPIED from `identity_add.rs`
//! rather than shared: that file is a test target, not a library, and
//! moving them out would rewrite its cases.
//!
//! The notice cases take the window's focus away with the notification
//! shade (as `app_lifecycle.rs` does) and never send the app to the
//! background, so the window stays and the network service, whose debug
//! receiver the `ARRIVE` hook needs, keeps running on a profile that is
//! not Stay reachable. They read the records the system HOLDS
//! (`dumpsys notification --noredact p <package>`, this app's alone,
//! through `platform::dump`) and the
//! shade's own nodes (uiautomator); they do NOT read what a lock screen
//! draws. That the secret children are hidden there and the public
//! summary is the one entry is read here only as the visibility each
//! record carries (`vis=SECRET`, `vis=PUBLIC`), which is what the
//! platform decides the lock screen from; the lock screen itself is the
//! Pixel's own device check.
//!
//! Each parser below says, in its own doc, where the form it reads comes
//! from: a form measured on the Samsung A40 (API 30, One UI) on
//! 2026-12-05, which its host test is fed verbatim (the notification
//! record, the shade's nodes, the flash line, the shed line, the window
//! focus line), or one taken from the platform's source and not yet seen
//! on a phone. A form that is not what a phone prints fails the case that
//! reads it, naming it.
//!
//! The phones hold a person-made profile (the first identity and added
//! ones, no peer). No case provisions a configuration, clears the app or
//! changes a system setting. Each case Creates the identities it needs
//! beyond the first, and Removes them before it ends, so the phone is left
//! as found; a case that fails midway leaves its identities (the next run
//! sees them in its `before`). The first identity's Replace case moves
//! the first's key file aside, puts it back by a guard however the case
//! ends, and leaves a name on the first's card where it had none; a
//! failure after its Replace is confirmed also leaves the first turned off,
//! the new identity the default and held, which a person puts back by hand
//! (Turn on and Make default on the first's page, then Remove the new
//! identity) before either Replace case runs again: both refuse to start
//! from a phone whose default is not the first identity.
//!
//! Every case is `#[ignore]`d: it needs the debug APK, the androidTest APK
//! (`INTERWEAVE_ANDROID_INSTRUMENTATION`, for the Keystore's aliases),
//! `ANDROID_SERIAL`, a phone whose app holds an identity and whose
//! notifications prompt was answered, and one phone so `--test-threads 1`.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::adb::{self, PACKAGE};
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::{Screens, Step};
use interweave_human_android_platform::messages_title;
use interweave_human_ui_model::{Identities, placeholder_en};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a Create or a Remove may take (the daemon's own wait is 30 s).
const LONG: Duration = Duration::from_secs(90);

/// How long a thing that must not happen is watched for.
const QUIET: Duration = Duration::from_secs(3);

const PROFILE: &str = "human-android";
const OVERLAY: &str = "interweave/state/profiles/human-android/endpoint-overlay.json";
const KEY_DIR: &str = "interweave/state/profiles/human-android/endpoint-keys";
const CONFIG: &str = "interweave/config/profiles/human-android/config.yaml";
const KEY_INFO: &str = "key-info";
const ARRIVED: &str = "arrival hook: an arrival counted";
const ARRIVE: &str = "org.interweave.human.debug.ARRIVE";

/// The app's notices of waiting messages (`NetworkService.kt`'s
/// `MESSAGES_ID`), and the tag of the group's summary.
const NOTICE_ID: &str = "id=2 ";
const SUMMARY_TAG: &str = "summary";

/// Where the shade's nodes are dumped on the phone: the shell's own
/// scratch directory, removed after each read.
const UI_DUMP: &str = "/data/local/tmp/iw-shade.xml";

/// The app's name, as the shade's header of its notifications shows it.
const APP_NAME: &str = "InterWeave";

// --- the cases: Remove and Make default --------------------------------

/// Acceptance 13's Android key half: an added identity Removed from its
/// page by keys (its row, `own-options`, `own-remove`, the dialog with
/// first focus on Cancel, then Remove) is gone from the phone. It proves:
///
/// - the dialog's first focus is `id-remove-cancel`; after Remove, focus
///   is on a row of Your identities;
/// - the runtime's audit record of `admin.endpoints.remove` for the
///   identity's id answers `removed`;
/// - the overlay no longer lists it and its key file is gone, and both
///   stay so after a process death (a force-stop and a launch);
/// - last, the Keystore holds no alias of that identity (reading the
///   Keystore restarts the app, so it is read last).
///
/// What this does NOT prove: that the conversations, contacts and trusted
/// set of the identity are gone (no peer here); the daemon's list.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION naming it; Creates an identity and Removes it"]
fn a_remove_on_the_phone_deletes_the_key_file_the_overlay_entry_and_the_keystore_alias() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "gone", &held_ids());
    assert!(
        disk().added.contains(&id),
        "the Create left the overlay without {id}"
    );

    remove_from_list(&mut s, base, &id);

    let after = disk();
    assert_eq!(after, before, "the Remove left the phone as it was found");
    // A process death: the next launch reads what the Remove left.
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(disk(), before, "a restart brought something back");

    // Last: reading the Keystore restarts the app.
    let aliases = keystore_aliases();
    let mine = alias_of(&id);
    assert!(
        !aliases.iter().any(|(a, _)| *a == mine),
        "the Keystore still holds {mine:?}: {aliases:?}"
    );
}

/// Acceptance 14a's first half on a phone: with the first identity the
/// default and an added one held, on the added identity's page Make
/// default from the overflow writes the overlay's `default` as that
/// identity, puts focus on the page's title (`cards-title`), and the
/// page's Tab ring holds no overflow button any more (F31). The default
/// is then put back by Make default on the first identity's page, the
/// same write the other way, and the added identity Removed.
///
/// What this does NOT prove: the snackbar's Undo (14a's second step) and
/// the Undo whose write is made to fail (its second run). Each key over
/// adb takes about 2.2 s on the A40 (measured 2026-12-05), and the
/// snackbar then lasted a fixed 6 s at the phone's accessibility timeout,
/// so the run reached two stops before it went. Since message-swipe
/// section 6's wait it holds while focus is between the title and its
/// Undo, which no phone run has yet exercised. The Undo's intent and the title's
/// focus after Make default are asserted in the view (ui-slint
/// `make_default_done_shows_its_undo_and_moves_focus_to_the_title`), and
/// focus on the overflow button after the Undo in the model (ui-model
/// `focus_goes_to_the_pages_title_when_the_overflow_is_left_empty`).
#[test]
#[ignore = "a phone with the debug APK and an identity as default, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn make_default_on_the_phone_writes_the_default_and_takes_the_button_away() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let first = first_identity();
    let start = overlay_default(&run_as_cat(OVERLAY)).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        default_is_first(&start, &first),
        "the case starts from a phone whose default is the first identity: {start:?}"
    );

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "dflt", &held_ids());

    open_row(&mut s, base);
    passed(&s.press_control("own-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("own-make-default", &["focus=cards-title"], PATIENCE),
        &s,
    );
    assert_eq!(s.focus(), "cards-title", "focus on the page's title");
    until("the overlay's default naming the identity", LONG, || {
        overlay_default(&run_as_cat(OVERLAY)) == Ok(OverlayDefault::Id(id.clone()))
    });
    let ring = s.tab_cycle(40);
    passed(&ring, &s);
    let cycle = cycle_of(&ring);
    assert!(
        !cycle.contains(&"own-options"),
        "F31: the default's page draws no overflow button: {cycle:?}"
    );

    // The first identity made the default again, from its own page.
    to_list(&mut s);
    open_row(&mut s, 0);
    passed(&s.press_control("own-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("own-make-default", &["focus=cards-title"], PATIENCE),
        &s,
    );
    until(
        "the overlay's default back on the first identity",
        LONG,
        || overlay_default(&run_as_cat(OVERLAY)).is_ok_and(|d| default_is_first(&d, &first)),
    );

    to_list(&mut s);
    remove_from_list(&mut s, base, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// The rename of an identity on a phone (plan section 30, the Android
/// half of the rename): on an added identity's page, its name changed
/// and saved is written by the phone's own store and runtime, and the
/// identity is shown by the new name -- the log's class
/// `identity change: an identity's own card renamed it`, which
/// android-platform's `ViewSide` says only when the name the identity is
/// shown by changes (`an_own_card_save_logs_a_rename_and_a_refusal_naming_nothing`).
/// The Save lands on the identity's row of Your identities (ui-slint
/// `cards.rs`'s `save_own`); no refused Save is logged.
///
/// What this does NOT prove: which name is shown, since the trace names
/// none; that the identity in front and no other is renamed, which the
/// host test does against the real embedded host (android-platform
/// `changing.rs`'s
/// `a_card_saved_after_the_switch_renames_the_identity_in_front_and_no_other`);
/// and the name across a restart, which is the store's.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn a_name_saved_on_an_added_identitys_page_renames_it_on_the_phone() {
    const RENAMED: &str = "identity change: an identity's own card renamed it";
    const REFUSED: &str = "identity change: the own card's save refused, nothing changed";
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "rnm", &held_ids());

    open_row(&mut s, base);
    let (renamed, refused) = (count(&s, RENAMED), count(&s, REFUSED));
    // Typed after the name the Create gave it: another name.
    passed(&s.type_into("own-given", "-r"), &s);
    passed(&s.press_control("own-save", &[], PATIENCE), &s);
    wait_count(&mut s, RENAMED, renamed + 1, LONG);
    until("the Save landed on the identity's row", PATIENCE, || {
        refresh(&mut s);
        s.focus() == format!("identities-row:{base}")
    });
    assert_eq!(count(&s, REFUSED), refused, "no Save refused");

    // Already on the list: the Save closed the page to the identity's row.
    remove_from_list(&mut s, base, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Cards §5.2 and cards acceptance 25 on a phone (plan section 30, the Android
/// Turn off): with an added identity made the default, Turn off on the
/// first identity's page writes the overlay's `enabled` as `false` for
/// it, focus staying on `own-options`; Turn on takes that back; turned
/// off again, a process death (a force-stop and a launch, so the service
/// starts from the overlay) leaves the first, which was in front, in
/// front and off (acceptance 25: Turn off "leaves it in front if it
/// was"; the roster's start puts the last held in front, off or not).
/// The first is then turned on and made the default again, and the added
/// identity Removed.
///
/// What this does NOT prove: the list row's drawn off state and the
/// snackbar's text, which ui-slint asserts in
/// `turn_off_and_turn_on_are_drawn_on_the_first_and_ask_their_acts`, and
/// the row state over the real embedded host, which android-platform
/// asserts in
/// `the_first_turned_off_is_listed_off_and_a_start_with_no_front_recorded_puts_the_default_in_front`,
/// which also proves that a start whose row names no identity held puts
/// the default in front; nor that the runtime stops serving the first's endpoint (no
/// peer here).
#[test]
#[ignore = "a phone with the debug APK and an identity as default, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn turn_off_on_the_phone_writes_enabled_and_the_first_stays_in_front_across_a_start() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let first = first_identity();
    let start = overlay_default(&run_as_cat(OVERLAY)).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        default_is_first(&start, &first),
        "the case starts from a phone whose default is the first identity: {start:?}"
    );
    assert_eq!(
        overlay_enabled(&run_as_cat(OVERLAY), &first),
        Ok(None),
        "the case starts from a phone whose first identity is as configured"
    );

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "off", &held_ids());
    // The first recorded in front by a switch away and back, so the start
    // below reads a recorded front rather than falling to the default.
    passed(&s.launch(PATIENCE), &s);
    passed(&s.switch_to(base, PATIENCE), &s);
    passed(&s.switch_to(0, PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);

    // The added identity made the default: the first may then be turned
    // off (never the default, cards §5.2).
    open_row(&mut s, base);
    passed(&s.press_control("own-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("own-make-default", &["focus=cards-title"], PATIENCE),
        &s,
    );
    until("the overlay's default naming the identity", LONG, || {
        overlay_default(&run_as_cat(OVERLAY)) == Ok(OverlayDefault::Id(id.clone()))
    });
    to_list(&mut s);

    open_row(&mut s, 0);
    turn_first(&mut s, &first, false);
    turn_first(&mut s, &first, true);
    turn_first(&mut s, &first, false);

    // A process death: the service starts from what the overlay holds.
    passed(&s.launch(PATIENCE), &s);
    passed(&s.front_is(0, PATIENCE), &s);
    assert_eq!(
        overlay_enabled(&run_as_cat(OVERLAY), &first),
        Ok(Some(false)),
        "the first stays off across the start"
    );

    // Put back: the first on and the default, the added Removed.
    passed(&s.open_identities_page(PATIENCE), &s);
    open_row(&mut s, 0);
    turn_first(&mut s, &first, true);
    passed(&s.press_control("own-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("own-make-default", &["focus=cards-title"], PATIENCE),
        &s,
    );
    until(
        "the overlay's default back on the first identity",
        LONG,
        || overlay_default(&run_as_cat(OVERLAY)).is_ok_and(|d| default_is_first(&d, &first)),
    );
    to_list(&mut s);
    remove_from_list(&mut s, base, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
    assert_eq!(
        overlay_default(&run_as_cat(OVERLAY)),
        Ok(start),
        "the overlay's default as it was found"
    );
    assert_eq!(
        overlay_enabled(&run_as_cat(OVERLAY), &first),
        Ok(None),
        "the overlay's enabled as it was found"
    );
}

// --- the case: Replace with a new identity -----------------------------

/// identity-key acceptance 21 to 23 for an ADDED identity on a phone
/// (plan section 30, the Android replacement): an added identity whose
/// key file is removed (`run-as rm`, then a process death so the start
/// reads it "missing") offers `own-key-replace` on its page. Pressed, the
/// dialog opens with focus on `id-replace-cancel`, and Enter there
/// cancels, focus back on `own-key-replace`. Pressed again and
/// confirmed, the replacement runs (`identity change: replace running`)
/// and ends (`identity change: replaced`) on the new identity's page,
/// focus on `own-key-replaced`, the new identity in front at the old
/// one's held place. On the phone's files: the runtime's audit records
/// an `admin.endpoints.add` of one new id answered `added` and an
/// `admin.endpoints.remove` of the old id answered `removed`; the
/// overlay lists the new identity and not the old, a key file is at the
/// new id's place and none at the old's. After a process death the new
/// identity's page does not show `own-key-replaced` (acceptance 23,
/// "after a restart, `KeyReplaced` is not shown"). The new identity is
/// then Removed, leaving the phone as found, and last the Keystore holds
/// no alias of either (reading it restarts the app).
///
/// What this does NOT prove: the conversations, contacts and trust the
/// old identity carried and the share-again list (no peer here;
/// app-core's `an_added_identity_is_replaced_whole` and the desktop's
/// window test); a replacement cut short on the phone (acceptance 24:
/// one stop, after the key is sealed and before the add, over the
/// embedded host in android-platform's
/// `tests/replacing.rs`; every cut point over app-core's scripted device
/// in `a_cut_after_each_point_leaves_what_the_next_start_reads`); the
/// first identity's replacement, a case of
/// its own; what a screen reader reads (Android's screen-reader checks
/// are blocked, identity-key §8).
#[test]
#[ignore = "a phone with the debug APK and an identity as default, ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION naming it; Creates an identity, Replaces it and Removes the new one"]
fn replace_on_the_phone_makes_one_new_identity_and_takes_the_old_ones_key_and_entry() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let first = first_identity();
    assert!(
        overlay_default(&run_as_cat(OVERLAY)).is_ok_and(|d| default_is_first(&d, &first)),
        "the case starts from a phone whose default is the first identity"
    );

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let old = create_identity(&mut s, "rplc", &held_ids());
    let old_file = format!("{KEY_DIR}/{old}.key");
    run_as(&["rm", &old_file]);
    assert!(
        !key_file_ids(&run_as_ls(KEY_DIR)).contains(&old),
        "the old key file is gone"
    );
    // A process death: the start reads the key "missing".
    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    open_row(&mut s, base);

    // Acceptance 22: the dialog opens on Cancel, and Enter cancels.
    passed(
        &s.press_control("own-key-replace", &["focus=id-replace-cancel"], PATIENCE),
        &s,
    );
    assert_eq!(s.focus(), "id-replace-cancel", "the dialog's first focus");
    passed(
        &s.press_control("id-replace-cancel", &["focus=own-key-replace"], PATIENCE),
        &s,
    );

    let known = held_ids();
    let replaced = count(&s, "identity change: replaced");
    passed(
        &s.press_control("own-key-replace", &["focus=id-replace-cancel"], PATIENCE),
        &s,
    );
    passed(&s.press_control("id-replace-confirm", &[], LONG), &s);
    wait_count(&mut s, "identity change: replaced", replaced + 1, LONG);
    until("focus on KeyReplaced", LONG, || {
        refresh(&mut s);
        s.focus() == "own-key-replaced"
    });
    assert!(
        count(&s, "identity change: replace running") > 0,
        "the run was told: {:?}",
        s.app_log()
    );
    let (new, added) = s
        .app_log()
        .iter()
        .filter_map(|l| audit_record(l, "admin.endpoints.add"))
        .find(|(id, _)| !known.contains(id))
        .expect("the replacement's add of a new id");
    assert_eq!(added, "added", "the add's outcome: {:?}", s.app_log());
    let removed = until_some("the old identity's remove", LONG, || {
        refresh(&mut s);
        s.app_log()
            .iter()
            .find_map(|l| audit_record(l, "admin.endpoints.remove").filter(|(e, _)| *e == old))
    });
    assert_eq!(removed.1, "removed", "the remove: {:?}", s.app_log());
    passed(&s.front_is(base, PATIENCE), &s);

    let after = disk();
    assert_consistent(&after, "after the replacement");
    let mut expected = before.added.clone();
    expected.insert(new.clone());
    assert_eq!(after.added, expected, "the new listed, the old not");

    // Acceptance 23: after a restart `KeyReplaced` is not shown.
    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    open_row(&mut s, base);
    let ring = s.tab_cycle(40);
    passed(&ring, &s);
    assert!(
        !cycle_of(&ring).contains(&"own-key-replaced"),
        "KeyReplaced after a restart: {:?}",
        cycle_of(&ring)
    );

    to_list(&mut s);
    remove_from_list(&mut s, base, &new);
    assert_eq!(disk(), before, "the phone is as it was found");

    // Last: reading the Keystore restarts the app.
    let aliases = keystore_aliases();
    for id in [&old, &new] {
        let mine = alias_of(id);
        assert!(
            !aliases.iter().any(|(a, _)| *a == mine),
            "the Keystore still holds {mine:?}: {aliases:?}"
        );
    }
}

/// The first identity's key file moved back from where the case kept it,
/// when the case ends with it still kept: a failure after the move leaves
/// the phone's first identity with its key, as found. Nothing here
/// panics, since it runs in a failing case's unwind.
struct KeyPutBack {
    kept: &'static str,
    file: String,
}

impl Drop for KeyPutBack {
    fn drop(&mut self) {
        // One argument: `adb shell` joins its words into one command line,
        // so the script is quoted for the phone's shell here.
        let _ = platform::adb()
            .args(["shell", "-T"])
            .arg(format!(
                "run-as {PACKAGE} sh -c 'test -e {kept} && mv {kept} {file}'",
                kept = self.kept,
                file = self.file
            ))
            .output();
    }
}

/// Where [`replace_of_the_first_on_the_phone_turns_it_off_and_makes_the_new_one_the_default`]
/// keeps the first identity's key file while the case runs: outside
/// `endpoint-keys/`, so the app reads the key "missing", and in the app's
/// own state so `run-as` moves it back.
const FIRST_KEY_KEPT: &str = "interweave/state/profiles/human-android/case-first-key.kept";

/// identity-key acceptance 21 to 23 for the FIRST identity on a phone
/// (ADR-0067 decision 5, A 2026-12-03; plan section 30, the Android
/// replacement): with the first identity the default and its key file
/// moved out of `endpoint-keys/` (then a process death, so the start
/// reads it "missing"), its page offers `own-key-replace`; the dialog
/// opens on `id-replace-cancel`; confirmed, the replacement ends
/// (`identity change: replaced`) on the new identity's page, focus on
/// `own-key-replaced`, the new identity in front at the next held place.
/// On the phone's files: one `admin.endpoints.add` of a new id answered
/// `added` and NO `admin.endpoints.remove` of the first; the overlay
/// lists the new identity, names it the default, and names the first
/// `enabled: false` -- turned off, never removed. After a process death
/// the first identity's page offers no second `own-key-replace`. The
/// phone is then put back: the first turned on and made the default
/// from its page, the new identity Removed, the first's key file moved
/// back, and a launch; the overlay and key files are as found. A first
/// identity with no card (one made at onboarding) is given a name on its
/// page first, which Replace needs and which stays on the phone
/// (acceptance 21: a Save of a name on its page closes the page, as
/// cards 5.2 says, and the page, when it is opened again, shows Replace).
///
/// What this does NOT prove: that the first's conversations stay
/// readable and its trusted peers and contacts are carried (no peer
/// here; app-core's `replacing_the_first_turns_it_off_marks_and_keeps_the_record`);
/// `KeyReplacedBy` drawn on the first's page (a line, not a focus stop,
/// so the trace does not name it; ui-slint's
/// `a_replaced_first_identitys_block_reads_replaced_by_and_offers_nothing`);
/// the record's second mark, which the store holds encrypted (android-platform's
/// `tests/replacing.rs`); what a screen reader reads (identity-key §8).
#[test]
#[ignore = "a phone with the debug APK and an identity as default, ANDROID_SERIAL naming it; Replaces the first identity, then turns it back on, makes it the default, Removes the new one and restores the first's key file"]
fn replace_of_the_first_on_the_phone_turns_it_off_and_makes_the_new_one_the_default() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let first = first_identity();
    let start = overlay_default(&run_as_cat(OVERLAY)).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        default_is_first(&start, &first),
        "the case starts from a phone whose default is the first identity: {start:?}"
    );
    assert_eq!(
        overlay_enabled(&run_as_cat(OVERLAY), &first),
        Ok(None),
        "the case starts from a phone whose first identity is as configured"
    );
    let first_file = format!("{KEY_DIR}/{first}.key");
    assert!(
        key_file_ids(&run_as_ls(KEY_DIR)).contains(&first),
        "the first identity's key file is at {first_file}"
    );
    assert!(
        run_as_cat(FIRST_KEY_KEPT).is_empty(),
        "no key kept by an earlier run at {FIRST_KEY_KEPT}: put it back first"
    );

    run_as(&["mv", &first_file, FIRST_KEY_KEPT]);
    // From here on a failure puts the key file back as it unwinds.
    let _key_back = KeyPutBack {
        kept: FIRST_KEY_KEPT,
        file: first_file.clone(),
    };
    // A process death: the start reads the first's key "missing".
    passed(&s.launch(PATIENCE), &s);
    // Held alone, the first's own card is the page Your identities opens
    // (cards section 4); among others, its row on that list opens its
    // page. Either way the case stands on the first's page.
    passed(&s.open_identities_page(PATIENCE), &s);
    if base > 1 {
        open_row(&mut s, 0);
    }
    // A first identity made at onboarding has no card, and an identity
    // with no card's name is offered no Replace (identity-key 5.1 and
    // acceptance 21): a name saved on the page offers it.
    let ring = s.tab_cycle(40);
    passed(&ring, &s);
    if !cycle_of(&ring).contains(&"own-key-replace") {
        passed(&s.type_into("own-given", &unique_name("first")), &s);
        // A valid Save closes the page: Your card opened from the app's
        // options to Chats, an identity's page to its row of Your
        // identities (ui-slint `cards.rs`'s `save_own`).
        passed(&s.press_control("own-save", &[], PATIENCE), &s);
        let deadline = Instant::now() + LONG;
        loop {
            until("the page closed after the Save", PATIENCE, || {
                refresh(&mut s);
                if base > 1 {
                    s.focus().starts_with("identities-row:")
                } else {
                    s.trace()
                        .iter()
                        .rev()
                        .find(|l| l.starts_with("ui-trace page="))
                        == Some(&"ui-trace page=conversations".to_owned())
                }
            });
            if base > 1 {
                open_row(&mut s, 0);
            } else {
                passed(&s.open_identities_page(PATIENCE), &s);
            }
            let ring = s.tab_cycle(40);
            passed(&ring, &s);
            if cycle_of(&ring).contains(&"own-key-replace") {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "Replace offered after the Save: not within {LONG:?}: {:?}",
                cycle_of(&ring)
            );
            // Not yet: back where the Save landed, and look again.
            passed(&s.press_control("close-cards", &[], PATIENCE), &s);
        }
    }
    passed(
        &s.press_control("own-key-replace", &["focus=id-replace-cancel"], PATIENCE),
        &s,
    );
    assert_eq!(s.focus(), "id-replace-cancel", "the dialog's first focus");
    let known = held_ids();
    let replaced = count(&s, "identity change: replaced");
    passed(&s.press_control("id-replace-confirm", &[], LONG), &s);
    wait_count(&mut s, "identity change: replaced", replaced + 1, LONG);
    until("focus on KeyReplaced", LONG, || {
        refresh(&mut s);
        s.focus() == "own-key-replaced"
    });
    let (new, added) = s
        .app_log()
        .iter()
        .filter_map(|l| audit_record(l, "admin.endpoints.add"))
        .find(|(id, _)| !known.contains(id))
        .expect("the replacement's add of a new id");
    assert_eq!(added, "added", "the add's outcome: {:?}", s.app_log());
    passed(&s.front_is(base, PATIENCE), &s);
    until("the overlay naming the first off", LONG, || {
        overlay_enabled(&run_as_cat(OVERLAY), &first) == Ok(Some(false))
    });
    assert_eq!(
        overlay_default(&run_as_cat(OVERLAY)),
        Ok(OverlayDefault::Id(new.clone())),
        "the new identity is the default"
    );
    assert!(
        !s.app_log()
            .iter()
            .filter_map(|l| audit_record(l, "admin.endpoints.remove"))
            .any(|(id, _)| id == first),
        "the first identity is never removed: {:?}",
        s.app_log()
    );
    let mut expected = before.added.clone();
    expected.insert(new.clone());
    assert_eq!(
        disk().added,
        expected,
        "the new one listed beside the first"
    );

    // No second replacement of the first across a start.
    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    open_row(&mut s, 0);
    let ring = s.tab_cycle(40);
    passed(&ring, &s);
    let cycle = cycle_of(&ring);
    assert!(
        !cycle.contains(&"own-key-replace"),
        "a second Replace offered on the replaced first: {cycle:?}"
    );

    // Put back: the first on and the default, the new one Removed, the
    // first's key file where it was.
    turn_first(&mut s, &first, true);
    passed(&s.press_control("own-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("own-make-default", &["focus=cards-title"], PATIENCE),
        &s,
    );
    until(
        "the overlay's default back on the first identity",
        LONG,
        || overlay_default(&run_as_cat(OVERLAY)).is_ok_and(|d| default_is_first(&d, &first)),
    );
    to_list(&mut s);
    remove_from_list(&mut s, base, &new);
    run_as(&["mv", FIRST_KEY_KEPT, &first_file]);
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(disk(), before, "the phone's identities are as found");
    assert_eq!(
        overlay_enabled(&run_as_cat(OVERLAY), &first),
        Ok(None),
        "the overlay's enabled as it was found"
    );
    assert!(
        key_file_ids(&run_as_ls(KEY_DIR)).contains(&first),
        "the first's key file is back"
    );
}

// --- the cases: notices ------------------------------------------------

/// Acceptance 16, the posted records. With the first identity A and
/// a created A2 held and the window's focus taken by the shade, an
/// arrival for each is counted by the `ARRIVE` hook. The records the
/// system holds are then: one child per identity tagged by its key, each
/// `vis=SECRET` with a sub-text, and the group's summary tagged `summary`
/// with `vis=PUBLIC`, the public text as its title, no sub-text and no
/// count. The window taking focus (A in front) withdraws A's child and
/// leaves A2's; another arrival for A2 leaves one child for it, counting
/// two; a switch to A2 withdraws A2's child and the summary. A2 is then
/// Removed (acceptance 17's one identity is
/// [`with_one_identity_held_its_notification_names_none_under_the_same_summary`]).
///
/// What this does NOT prove: what a lock screen draws, and the
/// notification's look; those are the device check.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the ARRIVE hook; Creates an identity and Removes it"]
fn each_identity_with_news_has_its_own_secret_notification_under_one_public_summary() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let a = first_identity();
    let public = public_text();

    passed(&s.launch(PATIENCE), &s);
    first_in_front(&mut s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let a2 = create_identity(&mut s, "newsb", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);
    assert!(notices().is_empty(), "control: no notice before an arrival");

    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a, 1);
    arrive(&mut s, &a2, 1);
    let posted = until_some("both children and the summary", PATIENCE, || {
        let n = notices();
        (n.len() == 3).then_some(n)
    });
    let children: Vec<&Notice> = posted.iter().filter(|n| !n.is_summary()).collect();
    let tags: BTreeSet<&str> = children.iter().map(|n| n.tag.as_str()).collect();
    assert_eq!(
        tags,
        BTreeSet::from([a.as_str(), a2.as_str()]),
        "one child per identity, tagged by its key: {posted:#?}"
    );
    for child in &children {
        assert_eq!(child.vis.as_deref(), Some("SECRET"), "{child:#?}");
        assert!(child.messages_channel, "{child:#?}");
        assert!(
            child.subtext.is_some(),
            "with two held a child names its identity: {child:#?}"
        );
        assert_eq!(child.title.as_deref(), Some(messages_title(1).as_str()));
    }
    let summary = posted.iter().find(|n| n.is_summary()).expect("a summary");
    assert_eq!(summary.vis.as_deref(), Some("PUBLIC"), "{summary:#?}");
    assert_eq!(
        summary.title.as_deref(),
        Some(public.as_str()),
        "{summary:#?}"
    );
    assert_eq!(
        summary.subtext, None,
        "the summary names no one: {summary:#?}"
    );

    // The window taking focus with A in front reads A's news.
    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    until(
        "A's child withdrawn, A2's and the summary left",
        PATIENCE,
        || tags_of(&notices()) == BTreeSet::from([a2.clone(), SUMMARY_TAG.to_owned()]),
    );

    // News to A2 while A is in front: still one child, counting two.
    arrive(&mut s, &a2, 1);
    until("A2's count of two", PATIENCE, || {
        let n = notices();
        let own: Vec<&Notice> = n.iter().filter(|x| x.tag == a2).collect();
        own.len() == 1 && own[0].title.as_deref() == Some(messages_title(2).as_str())
    });
    assert_eq!(
        notices().iter().filter(|n| !n.is_summary()).count(),
        1,
        "still one child"
    );

    // A switch to A2 reads its news: its child and the summary go.
    passed(&s.switch_to(base, PATIENCE), &s);
    until("A2's child and the summary withdrawn", PATIENCE, || {
        notices().is_empty()
    });
    passed(&s.switch_to(0, PATIENCE), &s);

    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base, &a2);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Acceptance 17's posted half: with one identity held, an arrival posts
/// one child naming no identity (no sub-text), `vis=SECRET`, under the
/// same public summary as with several, and the window taking focus
/// clears both. Run on a phone that holds its first identity alone.
///
/// What this does NOT prove: that the lock screen with one identity
/// looks as it does with two (the side-by-side the acceptance asks), a
/// person's comparison of the two screens.
#[test]
#[ignore = "a phone with the debug APK holding ONE identity, ANDROID_SERIAL naming it; the ARRIVE hook; changes nothing on the phone"]
fn with_one_identity_held_its_notification_names_none_under_the_same_summary() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    assert!(
        before.added.is_empty(),
        "a phone holding its first identity alone: {:?} are added",
        before.added
    );
    let a = first_identity();
    let public = public_text();
    passed(&s.launch(PATIENCE), &s);
    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a, 1);
    let posted = until_some("the child and the summary", PATIENCE, || {
        let n = notices();
        (n.len() == 2).then_some(n)
    });
    let child = posted.iter().find(|n| !n.is_summary()).expect("a child");
    assert_eq!(child.vis.as_deref(), Some("SECRET"), "{child:#?}");
    assert_eq!(
        child.subtext, None,
        "one identity held, none named: {child:#?}"
    );
    let summary = posted.iter().find(|n| n.is_summary()).expect("a summary");
    assert_eq!(summary.vis.as_deref(), Some("PUBLIC"), "{summary:#?}");
    assert_eq!(
        summary.title.as_deref(),
        Some(public.as_str()),
        "{summary:#?}"
    );
    assert_eq!(summary.subtext, None);

    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    until("the notices cleared", PATIENCE, || notices().is_empty());
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Acceptance 16's last clause: with news in A only, the child swiped away
/// from the shade takes the summary with it. The shade is opened over the
/// window (so the service keeps running), the node whose text is the
/// child's title is found by uiautomator and swiped sideways.
///
/// What this does NOT prove: that the lock screen then shows no entry.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the ARRIVE hook; changes nothing on the phone"]
fn a_dismissed_last_notification_takes_the_summary_with_it() {
    let mut s = screens();
    let a = first_identity();
    passed(&s.launch(PATIENCE), &s);
    assert!(notices().is_empty(), "control: no notice before an arrival");

    let _shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a, 1);
    until("the child and the summary", PATIENCE, || {
        notices().len() == 2
    });

    let title = messages_title(1);
    let node = until_some("the child's title in the shade", PATIENCE, || {
        find_text(&shade_nodes(), &title)
    });
    swipe_away(&node);
    until("the child and the summary gone", PATIENCE, || {
        notices().is_empty()
    });
}

/// A post that does not alert stays silent: with A2's arrival having
/// alerted, the network service stopped and started (`STOP`, `START`) is
/// re-posted by the relay's first plan as it is now, which asks no alert,
/// so the platform alerts no more after the arrival's alert.
///
/// The alert evidence is [`alerts_in`]'s count in the system log, of the
/// alerts attributed to this app's own posts, each measured window
/// starting at a mark in the log ([`log_mark`]). The case FAILS, saying
/// so, when the arrival itself is not counted (a silent or do-not-disturb
/// phone, or one that never says the line), since it would then prove
/// nothing, and when any alert in a window is not attributed to this app:
/// another app's alert is neither counted nor ignored.
#[test]
#[ignore = "a phone with the debug APK and an identity, sound on and not in do-not-disturb, ANDROID_SERIAL naming it; the ARRIVE, STOP and START hooks; Creates an identity and Removes it"]
fn a_post_that_does_not_alert_stays_silent_across_a_service_stop_and_start() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let a2 = create_identity(&mut s, "quiet", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);

    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    let mark = alert_mark();
    arrive(&mut s, &a2, 1);
    until("A2's child", PATIENCE, || {
        notices().iter().any(|n| n.tag == a2)
    });
    until("the arrival's alert in the log", PATIENCE, || {
        alerts_since(&mark) > 0
    });
    record_control(&mark, &a2);

    // A second window, from a new mark: the restart's posts alert none.
    stop_service(&mut s);
    let mark = alert_mark();
    start_service(&mut s);
    until("A2's child posted again", LONG, || {
        notices().iter().any(|n| n.tag == a2)
    });
    std::thread::sleep(QUIET);
    let after = alerts_since(&mark);
    assert_eq!(after, 0, "a post after the restart alerted {after} times");
    if alert_form() == AlertForm::Records {
        // No record is a failure, not silence: each post the restart made
        // (the summary's; A2's child, still shown as drawn, is not posted
        // again) has a record of what the platform did with it, read by
        // the post's key. Measured on the Pixel 9a, 2026-12-10: two
        // summary posts, each recorded 0,0,0 with a mute reason.
        let window = events_since(&mark);
        let posted = enqueued_tags_in(&window, PACKAGE);
        let records = alert_records_in(&window, PACKAGE).unwrap_or_else(|line| {
            panic!("an alert record not of the form read: {line}");
        });
        assert!(!posted.is_empty(), "control: the restart posted nothing");
        let missing = posts_without_records(&posted, &records);
        assert!(
            missing.is_empty(),
            "posts of the restart with no alert record, as (tag, posts, records): {missing:?}\n{window}"
        );
    }

    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base, &a2);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// An arrival counted just after the service was recreated alerts once:
/// the child and the summary it posts make exactly one alert, and no
/// second follows within a few seconds. The alert evidence is
/// [`alerts_in`]'s count of this app's own alerts in the system log over a
/// window that starts at a mark in the log; a count that never moves fails
/// the case, which then proves nothing, and so does an alert in the
/// window that is not attributed to this app.
#[test]
#[ignore = "a phone with the debug APK and an identity, sound on and not in do-not-disturb, ANDROID_SERIAL naming it; the ARRIVE, STOP and START hooks; Creates an identity and Removes it"]
fn an_arrival_while_the_service_is_recreated_alerts_once() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let a2 = create_identity(&mut s, "once", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);
    assert!(
        notices().is_empty(),
        "control: no notice before the arrival"
    );

    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    stop_service(&mut s);
    start_service(&mut s);
    let mark = alert_mark();
    arrive(&mut s, &a2, 1);
    until_some("the child and the summary", LONG, || {
        let n = notices();
        (n.len() == 2).then_some(n)
    });
    until("the arrival's alert in the log", PATIENCE, || {
        alerts_since(&mark) > 0
    });
    record_control(&mark, &a2);
    std::thread::sleep(QUIET);
    assert_eq!(alerts_since(&mark), 1, "one alert for the arrival");

    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base, &a2);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Three identities' arrivals in a burst (ten each) shed no update: the
/// system's own log holds no "Shedding" line for the app's package (its
/// enqueue-rate refusal), and each identity's child ends counting ten.
///
/// What this does NOT prove: the count of posts the system took (only
/// that none was refused and the last is what stands).
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the ARRIVE hook; Creates two identities and Removes them"]
fn several_identities_posting_at_once_shed_no_update() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let a = first_identity();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let b1 = create_identity(&mut s, "burstb", &held_ids());
    let b2 = create_identity(&mut s, "burstc", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);

    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    let ids = [a.clone(), b1.clone(), b2.clone()];
    let said = count(&s, ARRIVED);
    for _ in 0..10 {
        for id in &ids {
            broadcast_arrive(id);
        }
    }
    wait_count(&mut s, ARRIVED, said + 30, LONG);
    let ten = messages_title(10);
    until("each child counting ten", LONG, || {
        let n = notices();
        ids.iter().all(|id| {
            n.iter()
                .any(|r| &r.tag == id && r.title.as_deref() == Some(ten.as_str()))
        })
    });
    let shed = shed_lines(&logcat(), PACKAGE);
    assert!(shed.is_empty(), "the system shed posts: {shed:#?}");

    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base + 1, &b2);
    remove_from_list(&mut s, base, &b1);
    assert_eq!(disk(), before, "the phone is as it was found");
}

// --- the cases: opening a notification ---------------------------------

/// Acceptance 16's open half, by the shade: with A in front and the window
/// without focus, an arrival for A2 is tapped in the shade (its title node
/// found by uiautomator among InterWeave's own nodes): the trace says
/// `front=` A2's row and the transition's focus (`id-transition`), and
/// A2's notice is gone. The A40 said `front=` first, and the case asks
/// both, in either order: the trace cannot tell what the screen drew
/// first. Then, with A back in front and news for both A and A2, the
/// collapsed group's line tapped opens the summary's intent, the
/// switcher (focus `identity-switcher-title`), and the front stays A. On
/// One UI the shade draws no node of the summary's own: the collapsed
/// group shows a line per child, and a tap on one opens the group's
/// summary (measured on the A40, 2026-12-05).
///
/// What this does NOT prove: the lock screen's entry opened and then
/// unlocked; that the transition names A2 before any of A2's content
/// (the trace names no text); a shade that draws the group otherwise.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the ARRIVE hook; Creates an identity and Removes it"]
fn opening_a_notification_from_the_shade_opens_the_identity_or_the_switcher() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let a = first_identity();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let a2 = create_identity(&mut s, "opens", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);
    first_in_front(&mut s);

    // One child, A2's: tap it.
    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a2, 1);
    until("A2's child", PATIENCE, || {
        notices().iter().any(|n| n.tag == a2)
    });
    let title = messages_title(1);
    let node = until_some("the child's title in the shade", PATIENCE, || {
        find_text(&shade_nodes(), &title)
    });
    let at = s.mark();
    tap(&node);
    passed(
        &s.lines_after(
            at,
            &[&format!("front={base}"), "focus=id-transition"],
            PATIENCE,
        ),
        &s,
    );
    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    until("A2's notice gone", PATIENCE, || notices().is_empty());

    // Back to A, news for both, the summary tapped.
    passed(&s.switch_to(0, PATIENCE), &s);
    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a, 1);
    arrive(&mut s, &a2, 1);
    until("both children and the summary", PATIENCE, || {
        notices().len() == 3
    });
    let node = until_some("the collapsed group's line in the shade", PATIENCE, || {
        find_text(&shade_nodes(), &messages_title(1))
    });
    let at = s.mark();
    tap(&node);
    passed(
        &s.lines_after(at, &["focus=identity-switcher-title"], PATIENCE),
        &s,
    );
    assert_eq!(
        s.identity_in_front(),
        Some(0),
        "the summary switched nothing: {:#?}",
        s.trace()
    );
    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    // The tap on the summary cancels no child (`NetworkService.post`'s
    // doc: the summary is not auto-cancelled). The switcher opens over
    // A's Chats in the focused window, so A's news is read there and its
    // child goes (identities section 9; the A40, 2026-12-05); A2's child,
    // still counting one, and the summary remain.
    until(
        "A's child withdrawn, A2's and the summary left",
        PATIENCE,
        || tags_of(&notices()) == BTreeSet::from([a2.clone(), SUMMARY_TAG.to_owned()]),
    );
    let left = notices();
    let own = left.iter().find(|n| n.tag == a2).expect("A2's child");
    assert_eq!(
        own.title.as_deref(),
        Some(messages_title(1).as_str()),
        "{own:#?}"
    );

    // Put the phone back: choose A in the open switcher, read A2's news
    // by switching to it and back, Remove A2.
    passed(
        &s.press_control("identity-row:0", &["focus=identity-switch"], PATIENCE),
        &s,
    );
    passed(&s.switch_to(base, PATIENCE), &s);
    passed(&s.switch_to(0, PATIENCE), &s);
    until("the notices cleared", PATIENCE, || notices().is_empty());
    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base, &a2);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Acceptance 16 with section 9's "until the person dismisses the
/// notification": a child the person swiped away stays away while another
/// identity has news, and comes back with its own identity's news. With
/// two identities having news the shade draws the group collapsed: it is
/// expanded first (the node with id `expand_button`), A2's child is found
/// by its sub-text (its identity's name) and swiped, then the ARRIVE for A
/// leaves A2's child away (the relay's rule, `NetworkService.post`), and
/// the ARRIVE for A2 posts it again, counting two.
///
/// Run on the A40 (2026-12-05): its shade draws the expanded group with
/// `expand_button` and each child's sub-text as a node of its own; a
/// shade that draws otherwise fails the case naming the node it did not
/// find.
///
/// What this does NOT prove: a dismissal of the summary or of the whole
/// group ("Clear all").
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the ARRIVE hook; Creates an identity and Removes it"]
fn a_dismissed_childs_identity_stays_dismissed_until_its_own_news() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();
    let a = first_identity();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let a2 = create_identity(&mut s, "dismissed", &held_ids());
    passed(&s.back_to_conversations(PATIENCE), &s);
    first_in_front(&mut s);

    let shade = Shade::open();
    until("the window giving up focus", PATIENCE, || !app_focused());
    arrive(&mut s, &a, 1);
    arrive(&mut s, &a2, 1);
    let posted = until_some("both children and the summary", PATIENCE, || {
        let n = notices();
        (n.len() == 3).then_some(n)
    });
    let name = posted
        .iter()
        .find(|n| n.tag == a2)
        .and_then(|n| n.subtext.clone())
        .expect("A2's child names its identity");

    // The group is drawn collapsed: expand it, then swipe A2's row.
    let expand = until_some("the group's expand button", PATIENCE, || {
        shade_nodes().into_iter().find(|n| n.id == "expand_button")
    });
    tap(&expand);
    // The place read twice and the same: the expanding group moves its
    // rows while it animates, and a swipe at a place read mid-way finds
    // no row (the Pixel 9a's SystemUI: "on a null swiped listener",
    // 2026-12-10).
    let row = until_some(
        "A2's row by its sub-text, its place settled",
        PATIENCE,
        || {
            let first = find_text(&shade_nodes(), &name)?;
            let again = find_text(&shade_nodes(), &name)?;
            (first == again).then_some(again)
        },
    );
    let width = shade_nodes().iter().map(|n| n.right).max().unwrap_or(0);
    swipe_row_away(&row, width);
    until(
        "A2's child gone, A's and the summary left",
        PATIENCE,
        || tags_of(&notices()) == BTreeSet::from([a.clone(), SUMMARY_TAG.to_owned()]),
    );

    // News for A: A's child updates; A2's, dismissed, does not return.
    arrive(&mut s, &a, 1);
    until("A's count of two", PATIENCE, || {
        notices()
            .iter()
            .any(|n| n.tag == a && n.title.as_deref() == Some(messages_title(2).as_str()))
    });
    let at = Instant::now();
    while at.elapsed() < QUIET {
        assert!(
            !tags_of(&notices()).contains(&a2),
            "A2's dismissed child came back with A's news"
        );
    }

    // News for A2 itself: its child comes back, counting two -- the one
    // before the dismissal and this one, since a dismissal reaches no
    // count -- and stays at two.
    arrive(&mut s, &a2, 1);
    let two = || {
        notices()
            .iter()
            .any(|n| n.tag == a2 && n.title.as_deref() == Some(messages_title(2).as_str()))
    };
    until("A2's child back, counting two", PATIENCE, two);
    let at = Instant::now();
    while at.elapsed() < QUIET {
        assert!(two(), "A2's child moved off a count of two");
    }

    drop(shade);
    until("the window taking focus", PATIENCE, app_focused);
    passed(&s.switch_to(base, PATIENCE), &s);
    passed(&s.switch_to(0, PATIENCE), &s);
    until("the notices cleared", PATIENCE, || notices().is_empty());
    passed(&s.open_identities_page(PATIENCE), &s);
    remove_from_list(&mut s, base, &a2);
    assert_eq!(disk(), before, "the phone is as it was found");
}

// --- steps shared by the cases -----------------------------------------

/// A Create from Your identities, the way `identity_add.rs` steps it: the
/// form opened, a unique name typed, Create pressed and waited for, the
/// new id read off the runtime's audit record (the one in no set of
/// `known`) and answered `added`, focus on a row. Returns the id.
fn create_identity(s: &mut Screens, stem: &str, known: &BTreeSet<String>) -> String {
    refresh(s);
    let offers = count(s, "identity add: create offered");
    let made = count(s, "identity add: created, card saved");
    passed(&s.open_add_identity(PATIENCE), s);
    wait_count(s, "identity add: create offered", offers + 1, PATIENCE);
    passed(&s.type_into("add-name", &unique_name(stem)), s);
    passed(&s.press_control("add-create", &[], PATIENCE), s);
    wait_count(s, "identity add: created, card saved", made + 1, LONG);
    let (id, outcome) = s
        .app_log()
        .iter()
        .filter_map(|l| audit_record(l, "admin.endpoints.add"))
        .find(|(id, _)| !known.contains(id))
        .expect("the add's audit record of a new id");
    assert_eq!(outcome, "added", "the add's outcome: {:?}", s.app_log());
    until("focus on a row after the Create", LONG, || {
        refresh(s);
        s.focus().starts_with("identities-row:")
    });
    id
}

/// From an identity's page back to Your identities by its close control,
/// focus on a row.
fn to_list(s: &mut Screens) {
    passed(&s.press_control("close-cards", &[], PATIENCE), s);
    until("focus on a row of Your identities", PATIENCE, || {
        refresh(s);
        s.focus().starts_with("identities-row:")
    });
}

/// From Your identities, the identity at held place `row` opened.
fn open_row(s: &mut Screens, row: usize) {
    passed(
        &s.press_control(&format!("identities-row:{row}"), &[], PATIENCE),
        s,
    );
}

/// The identity `id` at held place `row` Removed from Your identities:
/// its page opened, then [`remove_on_page`], which says where it ends.
fn remove_from_list(s: &mut Screens, row: usize, id: &str) {
    open_row(s, row);
    remove_on_page(s, id);
}

/// On an identity's page: `own-options`, `own-remove`, the dialog (first
/// focus Cancel, asserted), Tab to Remove and Enter; waits for focus where
/// the Remove lands -- a row of Your identities, or Chats' heading when
/// one identity is left (F11) -- and the runtime's audit of the remove for
/// `id` answered `removed`.
fn remove_on_page(s: &mut Screens, id: &str) {
    passed(&s.press_control("own-options", &[], PATIENCE), s);
    passed(
        &s.press_control("own-remove", &["focus=id-remove-cancel"], PATIENCE),
        s,
    );
    assert_eq!(
        s.focus(),
        "id-remove-cancel",
        "the dialog's first focus is Cancel"
    );
    // Where the Remove lands depends on what is left (F11): with two or
    // more held, Your identities on a row; with one, Chats.
    let left = held_ids().len() - 1;
    passed(&s.press_control("id-remove-confirm", &[], LONG), s);
    until("focus where the Remove lands", LONG, || {
        refresh(s);
        if left > 1 {
            s.focus().starts_with("identities-row:")
        } else {
            s.focus() == "conversations-heading"
        }
    });
    let outcome = until_some("the remove's audit record", LONG, || {
        refresh(s);
        s.app_log()
            .iter()
            .find_map(|l| audit_record(l, "admin.endpoints.remove").filter(|(e, _)| e == id))
    });
    assert_eq!(
        outcome.1,
        "removed",
        "the remove's outcome: {:?}",
        s.app_log()
    );
}

/// On the first identity's page: `own-options`, then Turn off (`on`
/// false) or Turn on, focus staying on `own-options` (cards §5.2); waits
/// for the overlay's `enabled` to say it: `false` for off, and for on
/// no entry, the overlay holding only what differs from the
/// configuration, which turns the first on.
fn turn_first(s: &mut Screens, first: &str, on: bool) {
    let item = if on { "own-turn-on" } else { "own-turn-off" };
    passed(&s.press_control("own-options", &[], PATIENCE), s);
    passed(&s.press_control(item, &["focus=own-options"], PATIENCE), s);
    until(
        &format!("the overlay's enabled saying {first} on={on}"),
        LONG,
        || match overlay_enabled(&run_as_cat(OVERLAY), first) {
            Ok(Some(said)) => !on && !said,
            Ok(None) => on,
            Err(e) => panic!("{e}"),
        },
    );
}

/// The first identity: the one the configuration names.
fn first_identity() -> String {
    configured_ids(&run_as_cat(CONFIG))
        .into_iter()
        .next()
        .expect("the configuration names the first identity")
}

/// Every identity held: the configured and the added.
fn held_ids() -> BTreeSet<String> {
    let mut all = configured_ids(&run_as_cat(CONFIG));
    all.extend(disk().added);
    all
}

/// Whether an overlay's `default` leaves the first identity the default.
fn default_is_first(default: &OverlayDefault, first: &str) -> bool {
    match default {
        OverlayDefault::Absent => true,
        OverlayDefault::Id(id) => id == first,
        OverlayDefault::Null => false,
    }
}

/// The first identity put in front, by the switch when another is: the
/// cases that read A's notice as the one in front start from it, whatever
/// an earlier run left in front.
fn first_in_front(s: &mut Screens) {
    if s.identity_in_front() != Some(0) {
        passed(&s.switch_to(0, PATIENCE), s);
    }
}

/// The public text of the summary (the locked entry's text).
fn public_text() -> String {
    placeholder_en::text(Identities::locked_entry().text).to_owned()
}

/// The `ARRIVE` hook broadcast `n` times for `id`, each waited for.
fn arrive(s: &mut Screens, id: &str, n: usize) {
    let said = count(s, ARRIVED);
    for _ in 0..n {
        broadcast_arrive(id);
    }
    wait_count(s, ARRIVED, said + n, PATIENCE);
}

fn broadcast_arrive(id: &str) {
    let out = platform::shell(&[
        "am",
        "broadcast",
        "-a",
        ARRIVE,
        "-p",
        PACKAGE,
        "--es",
        "identity",
        id,
    ]);
    assert!(
        out.contains("Broadcast completed"),
        "the ARRIVE broadcast did not complete: {out}"
    );
}

/// The network service stopped by `STOP`, the window staying; returns once
/// the app says it is down.
fn stop_service(s: &mut Screens) {
    let said = count(s, "stop hook: stopped");
    passed(&s.fire_hook("STOP"), s);
    wait_count(s, "stop hook: stopped", said + 1, PATIENCE);
}

/// The service started again by `START`; returns once a start answered.
fn start_service(s: &mut Screens) {
    let answered = count(s, "start answered");
    passed(&s.fire_hook("START"), s);
    wait_count(s, "start answered", answered + 1, PATIENCE);
}

// --- the shade -----------------------------------------------------------

/// The notification shade over the window while held: put away when
/// dropped, a failing case's unwind included. The window loses focus, the
/// network service keeps running.
struct Shade;

impl Shade {
    fn open() -> Self {
        platform::shell(&["cmd", "statusbar", "expand-notifications"]);
        Self
    }
}

impl Drop for Shade {
    fn drop(&mut self) {
        // Never a second panic while unwinding: the result is not asserted.
        let _ = platform::adb()
            .args(["shell", "cmd", "statusbar", "collapse"])
            .output();
    }
}

/// Whether the app's window has the platform's input focus, read by
/// `platform::input_focus`, whose host tests hold the forms a phone
/// prints: a dump with no `mCurrentFocus=` is an error here, never
/// "unfocused", which the cases wait for.
fn app_focused() -> bool {
    window_focused(&platform::dump(&["window"]))
}

fn window_focused(dump: &str) -> bool {
    let (window, _) = platform::input_focus(dump).unwrap_or_else(|e| panic!("{e}"));
    window.is_some_and(|w| w.starts_with(&format!("{PACKAGE}/")))
}

/// The shade's nodes of InterWeave's own notifications, read through a
/// file on the phone by uiautomator. What reaches the host from the shade
/// is the whole screen's nodes, read in this function and cut to
/// InterWeave's own by [`ours`] before any case matches or prints them;
/// the person's other notifications' text is never matched or printed.
/// From the notification service only this app's records come
/// ([`NOTICE_DUMP`]), so a dump cut short, whose panic prints all it got
/// (`platform::dump_ended`, not this file's), holds no other app's text.
fn shade_nodes() -> Vec<UiNode> {
    platform::shell(&["uiautomator", "dump", UI_DUMP]);
    let xml = platform::shell(&["cat", UI_DUMP]);
    platform::shell(&["rm", "-f", UI_DUMP]);
    ours(ui_nodes(&xml))
}

/// The nodes from the header naming InterWeave (`app_name_text`) to the
/// next app's header: one notification, a group collapsed or expanded,
/// as the shade draws them (measured on the A40, One UI, 2026-12-05).
fn ours(nodes: Vec<UiNode>) -> Vec<UiNode> {
    let mut inside = false;
    nodes
        .into_iter()
        .filter(|n| {
            if n.id == "app_name_text" {
                inside = n.text == APP_NAME;
            }
            inside
        })
        .collect()
}

fn tap(node: &UiNode) {
    let (x, y) = node.center();
    platform::shell(&["input", "tap", &x.to_string(), &y.to_string()]);
}

/// A swipe along the node's own row, to its right edge: the shade
/// dismisses a notification swiped sideways.
fn swipe_away(node: &UiNode) {
    let (_, y) = node.center();
    let from = node.left + (node.right - node.left) / 4;
    platform::shell(&[
        "input",
        "swipe",
        &from.to_string(),
        &y.to_string(),
        &node.right.to_string(),
        &y.to_string(),
        "250",
    ]);
}

/// A swipe along the row of `node` across the shade's whole `width`: for
/// a node (a sub-text) too narrow to be swiped on its own. Made over
/// 600 ms: one of 250 ms dismissed the row on One UI (2026-12-05) and
/// nothing on the Pixel 9a (2026-12-10), a slower drag being the
/// gesture a person makes.
fn swipe_row_away(node: &UiNode, width: i32) {
    let (_, y) = node.center();
    platform::shell(&[
        "input",
        "swipe",
        &(width / 5).to_string(),
        &y.to_string(),
        &(width - 10).to_string(),
        &y.to_string(),
        "600",
    ]);
}

/// Where a measured window of a count starts: the log's last line now.
/// The log is never cleared for it: `Screens` reads the app's own lines
/// from the same log, and a clear loses its place (a cleared log hid the
/// ARRIVE hook's line from the cases on the A40, 2026-12-05).
fn log_mark() -> String {
    last_line(&logcat())
}

/// A log's last line, past the `---------` buffer headers.
fn last_line(log: &str) -> String {
    log.lines()
        .rev()
        .find(|l| !l.starts_with("---------"))
        .unwrap_or_default()
        .to_owned()
}

/// The lines of `log` after the last line equal to `mark`; `None` when no
/// line is, the window's start having rotated out of the ring buffer. An
/// empty mark (an empty log when it was taken) is the whole log.
fn after_mark<'a>(log: &'a str, mark: &str) -> Option<&'a str> {
    if mark.is_empty() {
        return Some(log);
    }
    let mut end = None;
    let mut at = 0;
    for line in log.split_inclusive('\n') {
        at += line.len();
        if line.trim_end_matches('\n') == mark {
            end = Some(at);
        }
    }
    end.map(|e| &log[e..])
}

/// What tells a phone's alert: One UI's flash line in the system log
/// ([`alerts_in`]), or, on a phone without One UI, the platform's own
/// alert record in the events buffer ([`alert_records_in`]). The Pixel 9a
/// prints no flash line; the A40's events buffer has a record of
/// another form (three numbers after the key, 2026-12-10), so the A40
/// keeps its flash line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlertForm {
    Flash,
    Records,
}

fn alert_form() -> AlertForm {
    static FORM: std::sync::OnceLock<AlertForm> = std::sync::OnceLock::new();
    *FORM.get_or_init(|| {
        if platform::shell(&["getprop", "ro.build.version.oneui"])
            .trim()
            .is_empty()
        {
            AlertForm::Records
        } else {
            AlertForm::Flash
        }
    })
}

/// Where an alert window starts: the system log's last line and the
/// events buffer's.
struct AlertMark {
    main: String,
    events: String,
}

fn alert_mark() -> AlertMark {
    AlertMark {
        main: log_mark(),
        events: last_line(&events_log()),
    }
}

/// This app's alerts since `mark`, by the phone's [`AlertForm`]; panics
/// when a buffer rotated past the mark, on a flash line not attributed to
/// this app ([`alerts_in`]), and on a record not of the form read
/// ([`alert_records_in`]).
fn alerts_since(mark: &AlertMark) -> usize {
    match alert_form() {
        AlertForm::Flash => {
            let log = logcat();
            let window = after_mark(&log, &mark.main).unwrap_or_else(|| {
                panic!("the log rotated past the window's start {:?}", mark.main)
            });
            alerts_in(window).unwrap_or_else(|other| {
                panic!("an alert not attributed to {PACKAGE}: {other:#?}");
            })
        }
        AlertForm::Records => records_since(mark).iter().filter(|r| r.alerted()).count(),
    }
}

/// This app's alert records since `mark` ([`alert_records_in`]).
fn records_since(mark: &AlertMark) -> Vec<AlertRecord> {
    alert_records_in(&events_since(mark), PACKAGE).unwrap_or_else(|line| {
        panic!("an alert record not of the form read: {line}");
    })
}

/// The events buffer since `mark`; panics when it rotated past it.
fn events_since(mark: &AlertMark) -> String {
    let log = events_log();
    after_mark(&log, &mark.events)
        .unwrap_or_else(|| {
            panic!(
                "the events buffer rotated past the window's start {:?}",
                mark.events
            )
        })
        .to_owned()
}

/// The field order's control, in each run on a phone read by records:
/// the arrival's summary alerted (`GROUP_ALERT_SUMMARY` puts the alert on
/// it) and A2's child, posted with it, was muted with a reason. A record
/// read with its fields in another order fails one of the two.
fn record_control(mark: &AlertMark, a2: &str) {
    if alert_form() != AlertForm::Records {
        return;
    }
    let records = records_since(mark);
    assert!(
        records.iter().any(|r| r.tag == SUMMARY_TAG && r.alerted()),
        "control: the arrival's summary alerted: {records:#?}"
    );
    assert!(
        records
            .iter()
            .any(|r| r.tag == a2 && !r.alerted() && r.mute_reason != 0),
        "control: A2's child muted with a reason: {records:#?}"
    );
}

/// One `notification_alert` record of the events buffer, as AOSP's
/// `EventLogTags` names its fields: the notification's key
/// (`<user>|<package>|<id>|<tag>|<uid>`), then buzz, beep, blink,
/// politeness and `mute_reason`. Fields after those (two on the Pixel 9a's
/// Android 17) are not read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AlertRecord {
    tag: String,
    buzz: bool,
    beep: bool,
    blink: bool,
    mute_reason: u32,
}

impl AlertRecord {
    fn alerted(&self) -> bool {
        self.buzz || self.beep || self.blink
    }
}

/// `package`'s alert records in an events buffer `log`; `Err` holds the
/// first of its records whose fields are not that form (fewer than five
/// numbers after the key, or a buzz, beep or blink other than 0 or 1).
/// Measured on the Pixel 9a, 2026-12-10.
fn alert_records_in(log: &str, package: &str) -> Result<Vec<AlertRecord>, String> {
    let mut records = Vec::new();
    for line in log.lines() {
        let Some((_, rest)) = line.split_once("notification_alert: [") else {
            continue;
        };
        let inner = rest.trim_end().trim_end_matches(']');
        let mut fields = inner.split(',');
        let key: Vec<&str> = fields.next().unwrap_or_default().split('|').collect();
        if key.get(1) != Some(&package) {
            continue;
        }
        let numbers: Vec<u32> = fields.filter_map(|f| f.trim().parse().ok()).collect();
        let flag = |at: usize| match numbers.get(at) {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        };
        let (Some(buzz), Some(beep), Some(blink), Some(&mute_reason), Some(tag)) =
            (flag(0), flag(1), flag(2), numbers.get(4), key.get(3))
        else {
            return Err(line.to_owned());
        };
        records.push(AlertRecord {
            tag: (*tag).to_owned(),
            buzz,
            beep,
            blink,
            mute_reason,
        });
    }
    Ok(records)
}

/// The tags of `package`'s posts in an events buffer `log`: its
/// `notification_enqueue` records, `[<uid>,<pid>,<package>,<id>,<tag>,...]`
/// (measured on the Pixel 9a, 2026-12-10).
fn enqueued_tags_in(log: &str, package: &str) -> Vec<String> {
    log.lines()
        .filter_map(|l| l.split_once("notification_enqueue: [").map(|(_, r)| r))
        .filter_map(|r| {
            let fields: Vec<&str> = r.splitn(6, ',').collect();
            (fields.get(2) == Some(&package)).then(|| fields.get(4).map(|t| (*t).to_owned()))?
        })
        .collect()
}

/// The tags whose posts outnumber their alert records, each as (tag,
/// posts, records): a post with no record of what the platform did with
/// it. Counted per tag, so two posts of one tag need two records.
fn posts_without_records(
    posted: &[String],
    records: &[AlertRecord],
) -> Vec<(String, usize, usize)> {
    let mut tags: Vec<&String> = posted.iter().collect();
    tags.sort();
    tags.dedup();
    tags.into_iter()
        .filter_map(|tag| {
            let posts = posted.iter().filter(|t| *t == tag).count();
            let recorded = records.iter().filter(|r| &r.tag == tag).count();
            (recorded < posts).then(|| (tag.clone(), posts, recorded))
        })
        .collect()
}

fn events_log() -> String {
    let out = platform::adb()
        .args(["logcat", "-b", "events", "-d"])
        .output()
        .expect("adb");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn logcat() -> String {
    let out = platform::adb()
        .args(["logcat", "-d"])
        .output()
        .expect("adb");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

// --- the notification records -------------------------------------------

/// The app's posted notices of waiting messages, by package and id; only
/// this app's records come off the phone ([`NOTICE_DUMP`]).
fn notices() -> Vec<Notice> {
    let dump = platform::dump(&NOTICE_DUMP);
    notice_records(&dump)
        .iter()
        .map(|r| parse_notice(r))
        .collect()
}

/// The dump's arguments: `dumpsys notification --noredact p <package>`
/// prints only that package's records, so no other app's notification
/// text reaches the host, in a record read or in the panic of a dump cut
/// short, which prints the whole of what came (measured on the A40,
/// 2026-12-05: the filtered dump holds no other package).
const NOTICE_DUMP: [&str; 4] = ["notification", "--noredact", "p", PACKAGE];

/// What `NotificationRecord.dump` prints, one record per element: the
/// text after `NotificationRecord(` up to the end of its own block. A
/// record is this app's id-2 notice by its OWN first line (an archived
/// `StatusBarNotification(` line or another record's text further down
/// is not its), and its block ends at a blank line, a line that is not
/// indented, a following `StatusBarNotification(` or `NotificationRecord(`
/// or a section header (a line ending in `:` with no `=`). A cut dump
/// panics in `platform::dump` and never reads as no notice.
fn notice_records(dump: &str) -> Vec<String> {
    let own = format!("pkg={PACKAGE} ");
    dump.split("NotificationRecord(")
        .skip(1)
        .filter_map(|chunk| {
            let (first, rest) = chunk.split_once('\n').unwrap_or((chunk, ""));
            if !(first.contains(&own) && first.contains(NOTICE_ID)) {
                return None;
            }
            let mut record = first.to_owned();
            for line in rest.lines() {
                let trimmed = line.trim();
                let header = trimmed.ends_with(':') && !trimmed.contains('=');
                if trimmed.is_empty()
                    || !line.starts_with(char::is_whitespace)
                    || trimmed.starts_with("StatusBarNotification(")
                    || header
                {
                    break;
                }
                record.push('\n');
                record.push_str(line);
            }
            Some(record)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Notice {
    tag: String,
    /// `PRIVATE`, `PUBLIC` or `SECRET`, the `vis=` of the notification.
    vis: Option<String>,
    title: Option<String>,
    subtext: Option<String>,
    messages_channel: bool,
    raw: String,
}

impl Notice {
    fn is_summary(&self) -> bool {
        self.tag == SUMMARY_TAG
    }
}

fn tags_of(notices: &[Notice]) -> BTreeSet<String> {
    notices.iter().map(|n| n.tag.clone()).collect()
}

/// A record read: its first line is
/// `0x..: pkg=<p> user=.. id=2 tag=<tag> importance=.. key=..: Notification(channel=messages .. vis=SECRET ..)`
/// and its extras print `android.title=String (<text>)` and
/// `android.subText=String (<text>)`.
fn parse_notice(record: &str) -> Notice {
    let first = record.lines().next().unwrap_or("");
    let word = |from: &str| {
        first
            .split_once(from)
            .map(|(_, rest)| {
                rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                    .next()
                    .unwrap_or("")
                    .to_owned()
            })
            .filter(|w| !w.is_empty())
    };
    Notice {
        tag: word(" tag=").unwrap_or_default(),
        vis: word(" vis="),
        title: extra(record, "android.title"),
        subtext: extra(record, "android.subText"),
        messages_channel: first.contains("channel=messages"),
        raw: record.to_owned(),
    }
}

/// The text of an extra the dump prints as `<name>=String (<text>)`.
fn extra(record: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=String (");
    record.lines().find_map(|l| {
        let rest = l.trim().strip_prefix(&prefix)?;
        Some(rest.strip_suffix(')').unwrap_or(rest).to_owned())
    })
}

/// How far from a flash line, either side, a line naming this package may
/// stand to attribute the alert to it. On the A40 (2026-12-05) the
/// launcher's lines of one post (its listener hears the post
/// asynchronously) came 4 ms before the flash line one time and 14 and
/// 16 ms after it another; the host test carries both.
const ATTRIBUTION_MS: u32 = 100;

/// Whether `line` names this app's package itself: not as the start of a
/// longer name (the debug hooks' `org.interweave.human.debug.<HOOK>`
/// actions, which the app logs as its service starts).
fn names_package(line: &str) -> bool {
    line.match_indices(PACKAGE).any(|(at, _)| {
        !line[at + PACKAGE.len()..]
            .starts_with(|c: char| c == '.' || c == '_' || c.is_ascii_alphanumeric())
    })
}

/// The alerts of this app in `log` (sound, vibration): One UI's system
/// server says `semStartFlashNotificationInner()` once for each from the
/// notification manager's alerting path, and that line names no posting
/// package (`pkgName=android`), so one counts as this app's only when a
/// line naming this package ([`names_package`]: the system's, the
/// launcher's and the system UI's lines of the post) stands within
/// [`ATTRIBUTION_MS`] of it, before or after. `Err` holds the flash
/// lines with no such line: another app's alert (or one too far from its
/// post), which a case fails on rather than counts either way. No other
/// signal of an audible alert was found on the A40 (API 30, 2026-12-05):
/// its `dumpsys notification` prints no `lastAudiblyAlerted` stamp, and
/// its `mIsInterruptive` is true for every new post, a silent one too. A
/// phone that never says the line fails the cases' control, by name.
/// An alert of another app within the window of one of this app's own
/// posts is attributed to this app: the attribution is by time.
fn alerts_in(log: &str) -> Result<usize, Vec<String>> {
    const FLASH: &str = "semStartFlashNotificationInner(";
    let ours: Vec<u32> = log
        .lines()
        .filter(|l| !l.contains(FLASH) && names_package(l))
        .filter_map(log_ms)
        .collect();
    let (mut mine, mut other) = (0, Vec::new());
    for line in log.lines().filter(|l| l.contains(FLASH)) {
        let Some(at) = log_ms(line) else { continue };
        if ours.iter().any(|&p| p.abs_diff(at) <= ATTRIBUTION_MS) {
            mine += 1;
        } else {
            other.push(line.to_owned());
        }
    }
    if other.is_empty() {
        Ok(mine)
    } else {
        Err(other)
    }
}

/// A `logcat` line's time of day in ms (`12-05 13:57:52.003 ...`), within
/// one day: the windows measured are seconds long.
fn log_ms(line: &str) -> Option<u32> {
    let time = line.get(6..18)?;
    let (hms, ms) = time.split_once('.')?;
    let mut parts = hms.split(':').map(str::parse::<u32>);
    let (h, m, sec) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    Some(((h * 60 + m) * 60 + sec) * 1000 + ms.parse::<u32>().ok()?)
}

/// The `logcat` lines in which the system refuses `package`'s posts for
/// their rate: `Package enqueue rate is <r>. Shedding <key>. package=<p>`
/// (`NotificationManagerService`). Measured on the A40, 2026-12-05
/// (`E NotificationService: Package enqueue rate is 6.472034. Shedding
/// 0|org.interweave.human|2|<key>|10446. package=org.interweave.human`),
/// the line `a_shed_line_names_the_app_and_the_word` is fed.
fn shed_lines(log: &str, package: &str) -> Vec<String> {
    log.lines()
        .filter(|l| l.contains("Shedding") && l.contains(package))
        .map(str::to_owned)
        .collect()
}

// --- uiautomator ----------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct UiNode {
    text: String,
    /// The resource id's name, after its package's `:id/`.
    id: String,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl UiNode {
    fn center(&self) -> (i32, i32) {
        (
            i32::midpoint(self.left, self.right),
            i32::midpoint(self.top, self.bottom),
        )
    }
}

/// The nodes of a `uiautomator dump` (`<node ... text="..." ...
/// bounds="[l,t][r,b]" .../>`, XML-escaped). Measured on the A40's shade,
/// 2026-12-05: `only_interweaves_own_nodes_are_read_from_the_shade` is fed
/// its nodes' attributes.
fn ui_nodes(xml: &str) -> Vec<UiNode> {
    xml.split("<node ")
        .skip(1)
        .filter_map(|chunk| {
            let tag = chunk.split('>').next()?;
            let text = attribute(tag, " text=\"")?;
            let bounds = attribute(tag, " bounds=\"")?;
            let nums: Vec<i32> = bounds
                .split(|c: char| !c.is_ascii_digit() && c != '-')
                .filter(|p| !p.is_empty())
                .filter_map(|p| p.parse().ok())
                .collect();
            let [left, top, right, bottom] = nums[..] else {
                return None;
            };
            let id = attribute(tag, " resource-id=\"").unwrap_or_default();
            Some(UiNode {
                text: unescape(&text),
                id: id.rsplit('/').next().unwrap_or_default().to_owned(),
                left,
                top,
                right,
                bottom,
            })
        })
        .collect()
}

/// The value of attribute `name` (given with its leading space and
/// `="`) in a node's tag text; the first node attribute is preceded by
/// the split's own space, so one is prepended when it leads.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let tag = format!(" {tag}");
    let rest = tag.split_once(name)?.1;
    Some(rest.split('"').next()?.to_owned())
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The node whose text is exactly `text`, the first in the dump.
fn find_text(nodes: &[UiNode], text: &str) -> Option<UiNode> {
    nodes.iter().find(|n| n.text == text).cloned()
}

// --- the phone's side (copied from identity_add.rs) ----------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Disk {
    added: BTreeSet<String>,
    files: BTreeSet<String>,
}

fn disk() -> Disk {
    disk_of(
        &run_as_cat(OVERLAY),
        &run_as_ls(KEY_DIR),
        &run_as_cat(CONFIG),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn disk_of(overlay: &str, listing: &str, config: &str) -> Result<Disk, String> {
    Ok(Disk {
        added: added_ids(overlay)?,
        files: &key_file_ids(listing) - &configured_ids(config),
    })
}

fn assert_consistent(d: &Disk, when: &str) {
    assert_eq!(
        d.added, d.files,
        "{when}: the overlay's added identities and the key files disagree"
    );
}

fn run_as_cat(path: &str) -> String {
    run_as(&["cat", path])
}

fn run_as_ls(path: &str) -> String {
    run_as(&["ls", path])
}

fn run_as(args: &[&str]) -> String {
    let out = platform::adb()
        .args(["shell", "-T", "run-as", PACKAGE])
        .args(args)
        .output()
        .expect("adb");
    let path = args.last().expect("run-as reads a path");
    missing_or_text(
        out.status.success(),
        &String::from_utf8_lossy(&out.stdout),
        &String::from_utf8_lossy(&out.stderr),
        path,
    )
    .unwrap_or_else(|e| panic!("run-as {args:?}: {e}"))
}

fn missing_or_text(ok: bool, text: &str, err: &str, path: &str) -> Result<String, String> {
    if ok {
        return Ok(text.to_owned());
    }
    if err.contains(&format!("{path}: No such file")) {
        return Ok(String::new());
    }
    Err(format!("failed: {err}{text}"))
}

fn keystore_aliases() -> Vec<(String, bool)> {
    let instrumentation = std::env::var(adb::INSTRUMENTATION_ENV)
        .unwrap_or_else(|_| panic!("{} names the androidTest APK", adb::INSTRUMENTATION_ENV));
    let argv = adb::instrument_argv(
        &instrumentation,
        KEY_INFO,
        &serde_json::Value::Object(serde_json::Map::new()),
    );
    let out = platform::adb().args(&argv).output().expect("adb");
    let read = adb::parse(&String::from_utf8_lossy(&out.stdout));
    assert_eq!(
        read.get(keys::RESULT).and_then(serde_json::Value::as_str),
        Some(keys::PASS),
        "key-info: {read:?}"
    );
    let listed = read
        .get("keys")
        .and_then(serde_json::Value::as_str)
        .and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(t).ok())
        .unwrap_or_else(|| panic!("key-info listed no keys array: {read:?}"));
    listed
        .iter()
        .filter_map(|k| {
            Some((
                k.get("alias")?.as_str()?.to_owned(),
                k.get("refused").is_some(),
            ))
        })
        .collect()
}

fn alias_of(id: &str) -> String {
    format!("interweave.idk1.{PROFILE}.{id}")
}

fn screens() -> Screens {
    Screens::new(&std::env::var("ANDROID_SERIAL").expect("ANDROID_SERIAL names the phone"))
}

/// The focus keys a [`Screens::tab_cycle`] step visited, in order.
fn cycle_of(step: &Step) -> Vec<&str> {
    step.get("cycle")
        .and_then(|v| v.as_str())
        .map(|c| c.split(' ').collect())
        .unwrap_or_default()
}

fn refresh(s: &mut Screens) {
    let at = s.mark();
    let _ = s.lines_after(at, &[], Duration::ZERO);
}

fn count(s: &Screens, needle: &str) -> usize {
    s.app_log().iter().filter(|l| l.contains(needle)).count()
}

fn wait_count(s: &mut Screens, needle: &str, at_least: usize, patience: Duration) {
    let deadline = Instant::now() + patience;
    loop {
        refresh(s);
        if count(s, needle) >= at_least {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{needle:?} said {} times, not {at_least}, within {patience:?}: {:#?}\nthe trace: {:#?}",
            count(s, needle),
            s.app_log(),
            s.trace()
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn until(what: &str, patience: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + patience;
    while !done() {
        assert!(Instant::now() < deadline, "{what}: not within {patience:?}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn until_some<T>(what: &str, patience: Duration, mut found: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + patience;
    loop {
        if let Some(t) = found() {
            return t;
        }
        assert!(Instant::now() < deadline, "{what}: not within {patience:?}");
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn passed(step: &Step, s: &Screens) {
    assert_eq!(
        step.get(keys::RESULT).and_then(|v| v.as_str()),
        Some(keys::PASS),
        "{step:?}\nthe trace: {:#?}\nthe app's other lines: {:#?}",
        s.trace(),
        s.app_log()
    );
}

fn unique_name(stem: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{stem}{}", secs % 1_000_000)
}

// --- the parts that run on the host ------------------------------------

/// The `endpoint` and `outcome` of an audit record of `method` in one
/// logcat line (`<target>: <message> <field>=<value>...`).
fn audit_record(line: &str, method: &str) -> Option<(String, String)> {
    let rest = line.split_once("interweave::audit: ")?.1;
    let rest = rest.strip_prefix(method)?;
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let field = |name: &str| {
        rest.split(' ')
            .find_map(|w| w.strip_prefix(name))
            .map(str::to_owned)
    };
    Some((field("endpoint=")?, field("outcome=")?))
}

fn added_ids(overlay: &str) -> Result<BTreeSet<String>, String> {
    if overlay.trim().is_empty() {
        return Ok(BTreeSet::new());
    }
    let value: serde_json::Value =
        serde_json::from_str(overlay).map_err(|e| format!("the overlay is not JSON: {e}"))?;
    let Some(added) = value.get("added") else {
        return Ok(BTreeSet::new());
    };
    added
        .as_array()
        .ok_or_else(|| "the overlay's `added` is not a list".to_owned())?
        .iter()
        .map(|e| {
            e.get("key")
                .and_then(|k| k.as_str())
                .and_then(|k| k.strip_suffix(".key"))
                .map(str::to_owned)
                .ok_or_else(|| format!("an added entry names no <id>.key: {e}"))
        })
        .collect()
}

fn configured_ids(config: &str) -> BTreeSet<String> {
    config
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            l.strip_prefix("- ").unwrap_or(l).strip_prefix("key:")
        })
        .filter_map(|v| v.trim().trim_matches(['"', '\'']).strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

fn key_file_ids(listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .filter_map(|l| l.trim().strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

/// The overlay's `default` member in its three states.
#[derive(Debug, Clone, PartialEq, Eq)]
enum OverlayDefault {
    /// Absent: the configured default applies.
    Absent,
    /// `null`: no default.
    Null,
    /// An endpoint id.
    Id(String),
}

/// The overlay's `default` member, read in its three states
/// (`endpoint_overlay.rs`). No file is the empty overlay, so absent.
///
/// # Errors
/// The text is not JSON, or `default` is neither null nor a string.
fn overlay_default(overlay: &str) -> Result<OverlayDefault, String> {
    if overlay.trim().is_empty() {
        return Ok(OverlayDefault::Absent);
    }
    let value: serde_json::Value =
        serde_json::from_str(overlay).map_err(|e| format!("the overlay is not JSON: {e}"))?;
    match value.get("default") {
        None => Ok(OverlayDefault::Absent),
        Some(serde_json::Value::Null) => Ok(OverlayDefault::Null),
        Some(serde_json::Value::String(id)) => Ok(OverlayDefault::Id(id.clone())),
        Some(other) => Err(format!("the overlay's `default` is {other}")),
    }
}

/// The overlay's `enabled` entry for `id`: `None` when it holds none
/// (the endpoint as `config.yaml` says), `Some` of the bool otherwise
/// (`endpoint_overlay.rs`). No file is the empty overlay.
///
/// # Errors
/// The text is not JSON, `enabled` is not a map, or the entry not a bool.
fn overlay_enabled(overlay: &str, id: &str) -> Result<Option<bool>, String> {
    if overlay.trim().is_empty() {
        return Ok(None);
    }
    let value: serde_json::Value =
        serde_json::from_str(overlay).map_err(|e| format!("the overlay is not JSON: {e}"))?;
    let Some(enabled) = value.get("enabled") else {
        return Ok(None);
    };
    let enabled = enabled
        .as_object()
        .ok_or_else(|| format!("the overlay's `enabled` is {enabled}"))?;
    enabled
        .get(id)
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| format!("the overlay's `enabled` entry for {id} is {v}"))
        })
        .transpose()
}

#[test]
fn an_audit_record_is_read_by_its_method_and_its_endpoint() {
    let remove = "interweave::audit: admin.endpoints.remove endpoint=abc234 outcome=removed";
    assert_eq!(
        audit_record(remove, "admin.endpoints.remove"),
        Some(("abc234".into(), "removed".into()))
    );
    assert_eq!(audit_record(remove, "admin.endpoints.add"), None);
    assert_eq!(
        audit_record(remove, "admin.endpoints.rem"),
        None,
        "a method that is a prefix of the record's is another"
    );
    assert_eq!(
        audit_record(
            "interweave::audit: admin.endpoints.remove endpoint=x outcome=refused refused=default",
            "admin.endpoints.remove"
        ),
        Some(("x".into(), "refused".into()))
    );
}

#[test]
fn the_overlays_enabled_entry_is_absent_or_a_bool() {
    assert_eq!(overlay_enabled("", "a"), Ok(None), "no file");
    assert_eq!(overlay_enabled(r#"{"enabled":{}}"#, "a"), Ok(None));
    assert_eq!(
        overlay_enabled(r#"{"enabled":{"a":false,"b":true}}"#, "a"),
        Ok(Some(false))
    );
    assert_eq!(
        overlay_enabled(r#"{"enabled":{"a":false,"b":true}}"#, "b"),
        Ok(Some(true))
    );
    assert_eq!(
        overlay_enabled(r#"{"enabled":{"b":false}}"#, "a"),
        Ok(None),
        "another's entry"
    );
    assert!(overlay_enabled(r#"{"enabled":{"a":"no"}}"#, "a").is_err());
    assert!(overlay_enabled(r#"{"enabled":[]}"#, "a").is_err());
    assert!(overlay_enabled("not json", "a").is_err());
}

#[test]
fn the_overlays_default_is_absent_null_or_an_id() {
    assert_eq!(overlay_default(""), Ok(OverlayDefault::Absent), "no file");
    assert_eq!(
        overlay_default(r#"{"enabled":{}}"#),
        Ok(OverlayDefault::Absent)
    );
    assert_eq!(
        overlay_default(r#"{"enabled":{},"default":null}"#),
        Ok(OverlayDefault::Null)
    );
    assert_eq!(
        overlay_default(r#"{"enabled":{},"default":"abc234"}"#),
        Ok(OverlayDefault::Id("abc234".into()))
    );
    assert!(overlay_default(r#"{"default":7}"#).is_err());
    assert!(overlay_default("not json").is_err());
    assert!(default_is_first(&OverlayDefault::Absent, "a"));
    assert!(default_is_first(&OverlayDefault::Id("a".into()), "a"));
    assert!(!default_is_first(&OverlayDefault::Id("b".into()), "a"));
    assert!(!default_is_first(&OverlayDefault::Null, "a"));
}

/// The A40's records (One UI, API 30), as `dumpsys notification
/// --noredact` printed them on 2026-12-05 after two ARRIVEs, the lines
/// read kept and the rest dropped, an identity's key and name replaced by
/// stand-ins.
const CHILD: &str = "0x0000c920: pkg=org.interweave.human user=UserHandle{0} id=2 tag=abc234 importance=3 key=0|org.interweave.human|2|abc234|10446: Notification(channel=messages.locked-public shortcut=null contentView=null vibrate=null sound=null defaults=0x0 flags=0x10 color=0x00000000 groupKey=org.interweave.human.MESSAGES vis=SECRET semFlags=0x0 semPriority=0 semMissedCount=0))\n      extras={\n          android.title=String (New message)\n          android.reduced.images=Boolean (true)\n          android.subText=String (Ada)\n      mIsInterruptive=true\n";

const SUMMARY: &str = "0x036bd49e: pkg=org.interweave.human user=UserHandle{0} id=2 tag=summary importance=3 key=0|org.interweave.human|2|summary|10446: Notification(channel=messages.locked-public shortcut=null contentView=null vibrate=null sound=null defaults=0x0 flags=0x210 color=0x00000000 groupKey=org.interweave.human.MESSAGES vis=PUBLIC semFlags=0x0 semPriority=0 semMissedCount=0))\n      extras={\n          android.title=String (New messages)\n      mIsInterruptive=false\n";

#[test]
fn a_notification_record_is_read_by_tag_visibility_title_and_subtext() {
    let child = parse_notice(CHILD);
    assert_eq!(child.tag, "abc234");
    assert_eq!(child.vis.as_deref(), Some("SECRET"));
    assert_eq!(child.title.as_deref(), Some("New message"));
    assert_eq!(child.subtext.as_deref(), Some("Ada"));
    assert!(child.messages_channel && !child.is_summary());
    let summary = parse_notice(SUMMARY);
    assert!(summary.is_summary());
    assert_eq!(summary.vis.as_deref(), Some("PUBLIC"));
    assert_eq!(summary.title.as_deref(), Some("New messages"));
    assert_eq!(summary.subtext, None, "the summary names no one");
}

/// A dump with another app's record last and an archived line naming this
/// app's id-2 notice after it: the other app's record is not ours, and
/// the archived line is no part of any record.
#[test]
fn another_apps_record_is_no_record_of_ours_whatever_follows_it() {
    let dump = concat!(
        "  Notification List:\n",
        "    NotificationRecord(0x1: pkg=org.interweave.human user=UserHandle{0} id=2 tag=abc importance=3 key=k1: Notification(channel=messages vis=SECRET))\n",
        "      extras={\n",
        "        android.title=String (New message)\n",
        "      }\n",
        "    NotificationRecord(0x2: pkg=other.app user=UserHandle{0} id=7 tag=null importance=3 key=k2: Notification(channel=x vis=PRIVATE))\n",
        "      extras={\n",
        "        android.title=String (Private text)\n",
        "      }\n",
        "  Archived notifications:\n",
        "    StatusBarNotification(pkg=org.interweave.human user=UserHandle{0} id=2 tag=old key=k3: Notification(channel=messages))\n",
    );
    let records = notice_records(dump);
    assert_eq!(records.len(), 1, "{records:#?}");
    assert!(records[0].contains("android.title=String (New message)"));
    assert!(
        !records[0].contains("Private text") && !records[0].contains("other.app"),
        "another app's text is no part of ours: {records:#?}"
    );
    let last = "NotificationRecord(0x2: pkg=other.app user=0 id=7 tag=null key=k2: N())\n  extras={\n  }\nArchived notifications:\n  StatusBarNotification(pkg=org.interweave.human id=2 tag=old)\n";
    assert!(notice_records(&format!("  {last}")).is_empty());
}

/// The dump asks the phone for this app's records alone.
#[test]
fn the_notification_dump_is_filtered_to_this_package() {
    assert_eq!(
        NOTICE_DUMP,
        ["notification", "--noredact", "p", "org.interweave.human"]
    );
}

#[test]
fn a_record_without_those_lines_reads_as_none_of_them() {
    let bare = parse_notice(
        "0x1: pkg=org.interweave.human user=UserHandle{0} id=2 tag=t importance=3 key=k: Notification(channel=reachable vis=PRIVATE)\n",
    );
    assert_eq!((bare.title, bare.subtext), (None, None));
    assert_eq!(bare.vis.as_deref(), Some("PRIVATE"));
    assert!(!bare.messages_channel);
}

/// A window is the log's lines after the last line equal to its mark,
/// and none once the mark has rotated out.
#[test]
fn a_window_is_the_log_after_its_mark_and_none_once_the_mark_rotated_out() {
    let log = "--------- beginning of main\n12-05 10:00:00.000 a\n12-05 10:00:01.000 b\n12-05 10:00:02.000 c\n";
    assert_eq!(
        after_mark(log, "12-05 10:00:01.000 b"),
        Some("12-05 10:00:02.000 c\n")
    );
    assert_eq!(after_mark(log, "12-05 10:00:02.000 c"), Some(""));
    assert_eq!(after_mark(log, "12-05 09:59:59.000 z"), None, "rotated out");
    assert_eq!(after_mark(log, ""), Some(log), "an empty log's mark");
    assert_eq!(
        after_mark("x\ny", "y"),
        Some(""),
        "the mark as the last line, no newline after it"
    );
    assert_eq!(after_mark("xy", "y"), None, "a mark matches a whole line");
    assert_eq!(after_mark("xb\nc\n", "b"), None, "not a line's end");
}

/// The Pixel 9a's events buffer (2026-12-10, measured): a summary that
/// alerted (buzz 1), a child muted with a reason, another package's
/// record skipped; the A40's record of three numbers is not the form read.
#[test]
fn an_alert_record_reads_buzz_beep_blink_and_the_mute_reason() {
    let pixel = "12-10 20:35:35.389  1525  1525 I notification_alert: [0|org.interweave.human|2|12D3KooWJ1Fx6XM7Vm3p3muDUBqTZSXkgiYB7feM2EV3vQgW4hTG|10292,0,0,0,0,1024,1,1]\n12-10 20:35:35.399  1525  1525 I notification_alert: [0|org.interweave.human|2|summary|10292,1,0,0,0,0,1,1]\n12-10 20:35:19.181  1525  1525 I notification_alert: [0|other.app|-496292409|null|10200,1,0,0,0,0,1,1]\n";
    let records = alert_records_in(pixel, PACKAGE).expect("the Pixel's form");
    assert_eq!(records.len(), 2, "another package's record skipped");
    assert_eq!(
        records[0].tag,
        "12D3KooWJ1Fx6XM7Vm3p3muDUBqTZSXkgiYB7feM2EV3vQgW4hTG"
    );
    assert!(!records[0].alerted());
    assert_eq!(records[0].mute_reason, 1024);
    assert_eq!(records[1].tag, SUMMARY_TAG);
    assert!(records[1].buzz && records[1].alerted());
    assert_eq!(records[1].mute_reason, 0);
    let a40 = "12-10 21:22:53.046  4260  4260 I notification_alert: [0|org.interweave.human|2|summary|10446,13,13,0]\n";
    assert_eq!(
        alert_records_in(a40, PACKAGE),
        Err(a40.trim_end().to_owned())
    );
    assert_eq!(alert_records_in("", PACKAGE), Ok(Vec::new()));
    let enqueued = "12-10 21:56:21.958  1525  1525 I notification_enqueue: [10292,28998,org.interweave.human,2,summary,0,Notification(channel=messages.locked-public shortcut=null contentView=null)]\n12-10 21:56:22.000  1525  1525 I notification_enqueue: [10200,1,other.app,5,x,0,Notification(channel=y)]\n";
    assert_eq!(
        enqueued_tags_in(enqueued, PACKAGE),
        vec![SUMMARY_TAG.to_owned()]
    );
}

/// Each post needs its own record: two summary posts (the restart's, as
/// measured on the Pixel 9a) with one summary record leave one post
/// unrecorded, and two records cover both. Mutation: a tag counted as
/// recorded when any record has it -- the first assert fails.
#[test]
fn two_posts_of_one_tag_need_two_alert_records() {
    let record = |tag: &str| AlertRecord {
        tag: tag.to_owned(),
        buzz: false,
        beep: false,
        blink: false,
        mute_reason: 1024,
    };
    let posted = vec![SUMMARY_TAG.to_owned(), SUMMARY_TAG.to_owned()];
    assert_eq!(
        posts_without_records(&posted, &[record(SUMMARY_TAG)]),
        vec![(SUMMARY_TAG.to_owned(), 2, 1)]
    );
    assert_eq!(
        posts_without_records(&posted, &[record(SUMMARY_TAG), record(SUMMARY_TAG)]),
        Vec::new()
    );
    assert_eq!(
        posts_without_records(&posted, &[record("other"), record("other")]),
        vec![(SUMMARY_TAG.to_owned(), 2, 0)],
        "another tag's records are not the summary's"
    );
}

/// The A40's system log around ARRIVEs (2026-12-05, measured): this
/// app's post line 4 ms before the flash line is its alert and counts
/// once, and so are its post lines 14 and 16 ms after one; a flash line
/// near another package's line, or 150 ms from this app's, is
/// unattributed; a longer name starting with the package's is not the
/// package; a line that names the call without being it is no alert.
#[test]
fn an_alert_counts_as_this_apps_only_near_a_line_naming_it() {
    let mine = "12-05 13:57:52.000  5186  5324 I Launcher.NotificationListener: notificationIsValidForUI : org.interweave.human missingTitleAndText : false isGroupHeader : false\n12-05 13:57:52.003  4260  4260 I AccessibilityManager: semStartFlashNotification notitype = null\n12-05 13:57:52.003  4260  4260 D AccessibilityManagerService: semStartFlashNotification\n12-05 13:57:52.004  4260  4260 I AccessibilityManagerService: semStartFlashNotificationInner() type=Default, pkgName=android, token=android.os.Binder@179ab1e\n12-05 13:57:52.004  4260  4260 D AccessibilityManagerService: Can not use light notification\n";
    assert_eq!(alerts_in(mine), Ok(1));
    assert_eq!(alerts_in(&mine.repeat(3)), Ok(3));
    let theirs = "12-05 13:57:52.000  5186  5324 I Launcher.NotificationListener: notificationIsValidForUI : other.app missingTitleAndText : false isGroupHeader : false\n12-05 13:57:52.004  4260  4260 I AccessibilityManagerService: semStartFlashNotificationInner() type=Default, pkgName=android, token=android.os.Binder@179ab1e\n";
    let other = alerts_in(theirs).expect_err("another package's alert is unattributed");
    assert_eq!(other.len(), 1);
    assert!(other[0].contains("semStartFlashNotificationInner("));
    let late = mine.replace(
        "13:57:52.004  4260  4260 I AccessibilityManagerService: semStart",
        "13:57:52.150  4260  4260 I AccessibilityManagerService: semStart",
    );
    assert_eq!(alerts_in(&late).expect_err("150 ms is too far").len(), 1);
    // The A40's run of 17:16 (2026-12-05): the flash line first, the
    // launcher's lines of the post 14 and 16 ms after it.
    let before = "12-05 17:16:41.931  4260  4260 I AccessibilityManagerService: semStartFlashNotificationInner() type=Default, pkgName=android, token=android.os.Binder@179ab1e\n12-05 17:16:41.945  5186  5186 I Launcher.NotificationListener: onNotificationPosted : org.interweave.human number : 0\n12-05 17:16:41.947  5186  5324 I Launcher.NotificationListener: notificationIsValidForUI : org.interweave.human missingTitleAndText : false isGroupHeader : false\n";
    assert_eq!(alerts_in(before), Ok(1), "a post logged after its flash");
    let hooks = "12-05 17:16:41.900  5137  5137 I interweave: debug hooks: listening for org.interweave.human.debug.RESTART and org.interweave.human.debug.ARRIVE\n12-05 17:16:41.931  4260  4260 I AccessibilityManagerService: semStartFlashNotificationInner() type=Default, pkgName=android, token=android.os.Binder@179ab1e\n";
    assert_eq!(
        alerts_in(hooks)
            .expect_err("a longer name is not the package")
            .len(),
        1
    );
    assert_eq!(
        alerts_in("I X: semStartFlashNotificationInner was skipped\n"),
        Ok(0)
    );
    assert_eq!(alerts_in(""), Ok(0));
    assert_eq!(log_ms("12-05 13:57:52.003  4260"), Some(50_272_003));
}

#[test]
fn only_this_apps_notices_of_id_two_are_records() {
    let dump = format!(
        "  Notification List:\n    NotificationRecord({CHILD})\n    NotificationRecord(0x9: pkg=org.interweave.human user=UserHandle{{0}} id=1 tag=null importance=2 key=k: Notification(channel=reachable vis=PRIVATE))\n    NotificationRecord(0x8: pkg=other.app user=UserHandle{{0}} id=2 tag=x importance=3 key=k: Notification(channel=c vis=PRIVATE))\n"
    );
    let records = notice_records(&dump);
    assert_eq!(records.len(), 1, "{records:#?}");
    assert_eq!(parse_notice(&records[0]).tag, "abc234");
    assert!(notice_records("  Notification List:\n").is_empty());
}

#[test]
fn the_shades_nodes_are_read_by_text_and_bounds() {
    let xml = r#"<?xml version='1.0' encoding='UTF-8' standalone='yes' ?><hierarchy rotation="0"><node index="0" text="" resource-id="" class="android.widget.FrameLayout" bounds="[0,0][1080,2400]"><node index="1" text="New message" resource-id="android:id/title" class="android.widget.TextView" bounds="[100,500][600,560]" /><node index="2" text="Tom &amp; Jerry" class="android.widget.TextView" bounds="[100,600][700,660]" /><node index="3" text="New messages: 2" class="android.widget.TextView" bounds="[100,700][700,760]" /></node></hierarchy>"#;
    let nodes = ui_nodes(xml);
    let title = find_text(&nodes, "New message").expect("the title");
    assert_eq!(
        (title.left, title.top, title.right, title.bottom),
        (100, 500, 600, 560)
    );
    assert_eq!(title.center(), (350, 530));
    assert!(find_text(&nodes, "Tom & Jerry").is_some(), "escapes undone");
    assert!(
        find_text(&nodes, "New messages").is_none(),
        "exact text only"
    );
    assert!(find_text(&nodes, "").is_some(), "an empty node is a node");
    assert!(ui_nodes("<hierarchy />").is_empty());
    assert!(ui_nodes(r#"<node text="x" bounds="[1,2]" />"#).is_empty());
}

/// The A40's shade (One UI, API 30), as uiautomator dumped it on
/// 2026-12-05 with another app's notification under InterWeave's: its
/// nodes' resource ids and InterWeave's own texts, another app's text
/// replaced by a stand-in.
#[test]
fn only_interweaves_own_nodes_are_read_from_the_shade() {
    let xml = concat!(
        r#"<node text="" resource-id="com.android.systemui:id/notification_header" bounds="[30,1414][1050,1558]" />"#,
        r#"<node text="InterWeave" resource-id="android:id/app_name_text" bounds="[144,1461][323,1510]" />"#,
        r#"<node text="New message" resource-id="android:id/notification_title" bounds="[90,1534][385,1595]" />"#,
        r#"<node text="New message" resource-id="android:id/notification_title" bounds="[90,1607][385,1668]" />"#,
        r#"<node text="Other app" resource-id="android:id/app_name_text" bounds="[144,1760][331,1809]" />"#,
        r#"<node text="New message" resource-id="android:id/title" bounds="[90,1900][385,1960]" />"#,
    );
    let all = ui_nodes(xml);
    assert_eq!(all.len(), 6);
    assert_eq!(all[2].id, "notification_title");
    let mine = ours(all);
    assert_eq!(
        mine.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(),
        ["InterWeave", "New message", "New message"],
        "the other app's header and its title are not ours"
    );
    assert!(
        ours(ui_nodes(
            r#"<node text="New message" resource-id="android:id/title" bounds="[1,2][3,4]" />"#
        ))
        .is_empty(),
        "nothing before InterWeave's header is ours"
    );
}

/// `dumpsys window`'s focus lines as the A40 prints them, and a dump with
/// none: the last is no answer, never "the app is not focused".
#[test]
fn the_apps_focus_is_read_by_input_focus_and_a_dump_without_it_panics() {
    let app = "  mCurrentFocus=Window{2e297f1 u0 org.interweave.human/org.interweave.human.MainActivity}\n  mFocusedApp=ActivityRecord{1456 u0 org.interweave.human/.MainActivity t2046}\n";
    assert!(window_focused(app));
    let shade = "  mCurrentFocus=Window{2e297f1 u0 NotificationShade}\n  mFocusedApp=null\n";
    assert!(!window_focused(shade));
    assert!(!window_focused(
        "  mCurrentFocus=null\n  mFocusedApp=null\n"
    ));
    assert!(std::panic::catch_unwind(|| window_focused("WINDOW MANAGER POLICY STATE\n")).is_err());
}

#[test]
fn a_shed_line_names_the_app_and_the_word() {
    let log = "12-05 10:00:00.000  1000  1100 E NotificationService: Package enqueue rate is 5.2. Shedding 0|org.interweave.human|2|abc|10321. package=org.interweave.human\n12-05 10:00:01.000  1000  1100 E NotificationService: Package enqueue rate is 9.0. Shedding 0|other.app|2|x|10400. package=other.app\n12-05 10:00:02.000  1000  1100 I NotificationService: enqueue org.interweave.human\n";
    let shed = shed_lines(log, PACKAGE);
    assert_eq!(shed.len(), 1, "{shed:#?}");
    // The A40's own line (2026-12-05), its key replaced by a stand-in.
    let measured = "12-05 14:31:43.897  4260  7328 E NotificationService: Package enqueue rate is 6.472034. Shedding 0|org.interweave.human|2|abc234|10446. package=org.interweave.human\n";
    assert_eq!(shed_lines(measured, PACKAGE).len(), 1);
    assert!(shed_lines(measured, "other.app").is_empty());
    assert!(shed_lines("", PACKAGE).is_empty());
}

#[test]
fn the_first_identitys_key_and_the_overlays_added_ones_are_read_by_id() {
    let config = "endpoints:\n    - key: 12D3KooWfirst.key\n      alias: human\n";
    assert_eq!(
        configured_ids(config),
        ["12D3KooWfirst"].map(String::from).into()
    );
    let d = disk_of(
        r#"{"added":[{"key":"added1.key"}]}"#,
        "12D3KooWfirst.key\nadded1.key\n",
        config,
    )
    .unwrap();
    assert_consistent(&d, "with one added");
    assert_eq!(d.added, ["added1"].map(String::from).into());
    assert_eq!(
        missing_or_text(false, "", "cat: p: No such file or directory", "p"),
        Ok(String::new())
    );
    assert!(missing_or_text(false, "", "run-as: package not debuggable", "p").is_err());
    assert_eq!(alias_of("abc"), "interweave.idk1.human-android.abc");
}
