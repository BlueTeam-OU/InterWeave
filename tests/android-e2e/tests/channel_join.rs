// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Joining and leaving a channel on a phone by keys, with no peer
//! (design/2026-12-03-channel-join-leave.md section 11, the Android half
//! of acceptance 1, 2, 3, 9 and 12 that needs no second device and no
//! change of the daemon's limits).
//!
//! What the phone can show is what the debug build's `ui-trace` says:
//! the `page=` and `focus=` lines. The Join page is not a `page=` of its
//! own (the trace names the page under it, `conversations`), so every
//! step here is read from a focus line the design's table (section 10)
//! fixes: F1 the field (`join-field`) when the page opens, F2 the field
//! again when a refusal shows, F4 the composer (`composer`) when a Join
//! is done, F6 Cancel (`leave-cancel`) when the Leave dialog opens, F7
//! Join again (`channel-line-button`) when Leave is done. A refusal's
//! reason line is a Tab stop (`join-refusal`), so that it stands on the
//! page is read by Tab reaching it. What a Chats row says is read by
//! the rows Tab visits (`conversation:<handle>`), counted before and
//! after.
//!
//! What the phone does NOT let a case read, for all of them: the
//! snackbars' words (`ConfirmJoined`, `AlreadyJoined...`) and every
//! label (the trace carries focus keys, not text, and Slint's Android
//! backend has no accessibility tree to read them from), so that the
//! conversation reads `ChannelNoPostsYet` and a row's second line says
//! it are not proved; the human store, which is SQLCipher-encrypted, so
//! "the session holds the join" and "the store holds the join" are read
//! only as the Chats row that a stored join lists after a process death;
//! and that a refused Join "sends nothing" (no audit record names a
//! channel call), which is read as the page staying and no conversation
//! opening.
//!
//! Typing: `adb shell input text` types key events, and the app's Slint
//! 1.18.1 backend dropped Shift (apps/human-android/README.md; 1.19.1's
//! reading of it is not measured on a phone), so no capital and no `#`
//! reached the field, and no non-ASCII character can
//! be typed at all. The ids here are therefore lowercase, the `#` of
//! acceptance 2 is not typed (the app's trim of a leading `#` is the
//! host tests' of ui-model), `Test One` is typed as `test one`, and the
//! 65 "e acute" of acceptance 3 are left out. A space is typed as `%s`,
//! which `input text` reads as one (`screen.rs`'s `typable`, measured
//! on the A40 and the Pixel, 2026-11-08/09).
//!
//! The helpers (the phone's files by `run-as`, the unique name, the
//! audit line) are COPIED from `identity_change.rs` rather than shared:
//! that file is a test target, not a library. Each case that needs an
//! added identity Creates it and Removes it before it ends, so the phone
//! is left as found; a case that fails midway leaves it (the next run
//! sees it in its `before`). The phone holds the first identity and no
//! other, and no peer. Every case is `#[ignore]`d: the debug APK,
//! `ANDROID_SERIAL`, a phone whose app holds one identity and whose
//! notifications prompt was answered, and `--test-threads 1`.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::adb::PACKAGE;
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::{Screens, Step};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a Create, a Remove or a Join may take.
const LONG: Duration = Duration::from_secs(90);

/// How long a thing that must not happen is watched for.
const QUIET: Duration = Duration::from_secs(3);

/// The most Tabs a walk of Chats takes to come back to where it began.
const WALK: usize = 80;

const OVERLAY: &str = "interweave/state/profiles/human-android/endpoint-overlay.json";
const KEY_DIR: &str = "interweave/state/profiles/human-android/endpoint-keys";
const CONFIG: &str = "interweave/config/profiles/human-android/config.yaml";

// --- the cases: the menu ------------------------------------------------

/// Acceptance 1: Chats' options menu opens on Join a channel (focus
/// `app-join`, which `Screens::press_control` waits for after pressing
/// `app-options`), with the first identity held alone and with an added
/// one too. It proves:
///
/// - the menu's first focus is `app-join` under one identity and under
///   two, each from a started app.
///
/// What this does NOT prove: that the item reads "Join a channel" (the
/// trace names focus keys, not words), nor that it is the first item
/// drawn: focus opens on the first item (`Screens::open_menu`'s own
/// premise), which is what is read.
#[test]
#[ignore = "a phone with the debug APK and one identity, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn chats_menu_opens_on_join_a_channel_with_one_identity_and_with_two() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    assert!(
        before.added.is_empty(),
        "the case starts from a phone holding one identity: {before:?}"
    );

    passed(&s.launch(PATIENCE), &s);
    open_menu(&mut s);
    assert_eq!(s.focus(), "app-join", "one identity held");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "menu", &held_ids());
    passed(&s.launch(PATIENCE), &s);
    open_menu(&mut s);
    assert_eq!(s.focus(), "app-join", "two identities held");

    // The menu is left open; a launch closes it before the Remove's steps.
    passed(&s.launch(PATIENCE), &s);
    remove_added(&mut s, 1, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
}

// --- the cases: Join ----------------------------------------------------

/// Acceptance 2, without a peer. A and B (created) held, B switched in
/// front, Join of a unique id typed with a space at each end:
///
/// - the Join page opens on its field (F1), the Join is pressed, focus
///   goes to the conversation's composer (F4) and the trace says
///   `page=conversation`;
/// - back to Chats, B's rows are one more than before, and A's, with A
///   in front, are as many as before;
/// - after a process death (`Screens::launch` force-stops), B's Chats
///   still has the row, and A's does not.
///
/// What this does NOT prove: `ConfirmJoined`'s text, the empty
/// conversation's `ChannelNoPostsYet`, the typed `#` (not typable, see
/// the module's doc), nor that the session or the store holds the join:
/// the store is encrypted, so the row that a stored join lists after a
/// restart stands for it. A row that something else lists would pass the
/// same; the case's unique id and the counts before make that unlikely
/// and not impossible.
#[test]
#[ignore = "a phone with the debug APK and one identity, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn a_join_under_the_second_identity_is_its_row_and_its_alone_across_a_restart() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "join", &held_ids());
    passed(&s.launch(PATIENCE), &s);

    let a0 = rows_under(&mut s, 0);
    let b0 = rows_under(&mut s, base);
    join(&mut s, &padded(&unique_channel()));
    close_conversation(&mut s);
    let b1 = chat_rows(&mut s);
    assert_eq!(
        b1.len(),
        b0.len() + 1,
        "B's Chats gained the channel's row: {b0:?} then {b1:?}"
    );
    assert_eq!(
        rows_under(&mut s, 0).len(),
        a0.len(),
        "A's Chats gained none"
    );

    // A process death: the app reads what it stored.
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(
        rows_under(&mut s, base).len(),
        b1.len(),
        "B's row stands after the restart"
    );
    assert_eq!(
        rows_under(&mut s, 0).len(),
        a0.len(),
        "A has none after the restart"
    );

    remove_added(&mut s, base, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Acceptance 3: each grammar refusal of section 5.1 shows its reason
/// and writes nothing. Each text is typed from a fresh start (the Join
/// page's field may keep what was typed), Join pressed:
///
/// - `test one` (the space, `ChannelIdSpace`), `.x` (`ChannelIdFirst`)
///   and 129 `a` (`ChannelIdTooLong`) each put focus back on the field
///   (F2), the reason line is a Tab stop (`join-refusal`) that Tab
///   reaches, no `page=` line follows within a quiet period (the
///   conversation did not open) and focus does not go to the composer;
/// - after all three the Chats rows are as many as before.
///
/// What this does NOT prove: which reason shows (the trace has no
/// words), the position and the count in it, that nothing was sent (no
/// audit record names a channel call), that `Test One` with capitals is
/// refused as `test one` is, and the 65 "e acute" case, which `input
/// text` cannot type.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; changes nothing on the phone"]
fn each_grammar_refusal_leaves_the_page_and_the_chats_rows_as_they_were() {
    let mut s = screens();
    passed(&s.launch(PATIENCE), &s);
    let rows = chat_rows(&mut s);
    for text in ["test one".to_owned(), ".x".to_owned(), "a".repeat(129)] {
        passed(&s.launch(PATIENCE), &s);
        open_join(&mut s);
        type_into_field(&mut s, &text);
        let from = s.mark();
        passed(
            &s.press_control("join-action", &["focus=join-field"], PATIENCE),
            &s,
        );
        passed(&s.reach("join-refusal"), &s);
        passed(&s.none_after(from, "page=", QUIET), &s);
        assert!(
            !s.trace()[from..]
                .iter()
                .any(|l| l.ends_with("focus=composer")),
            "{text:?}: focus went to a composer: {:#?}",
            s.trace()
        );
    }
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(chat_rows(&mut s).len(), rows.len(), "a refusal wrote a row");
}

// --- the cases: Leave and Remove ---------------------------------------

/// Acceptance 9, the simplest pass: Leave under B on a channel with no
/// posts. After a Join, from the conversation:
///
/// - the overflow (`more-options`) offers Leave channel
///   (`leave-channel`, the item exists only where a stored join stands),
///   the dialog opens with focus on Cancel (F6, `leave-cancel`);
/// - Leave (`leave-confirm`) ends with focus on Join again
///   (`channel-line-button`, F7);
/// - the conversation closed (`back-to-list`), B's Chats rows are as
///   many as before the Join, and are so after a process death.
///
/// What this does NOT prove: the dialog's counts and lines
/// (`LeaveKeepsUnread` and the rest), `ChannelLeftLineAs`, that the
/// session left the channel and that a later post is stored nowhere:
/// there are no posts without a peer, and no words in the trace.
#[test]
#[ignore = "a phone with the debug APK and one identity, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn leave_under_the_second_identity_takes_the_empty_channels_row_away() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "leave", &held_ids());
    passed(&s.launch(PATIENCE), &s);

    let b0 = rows_under(&mut s, base);
    join(&mut s, &unique_channel());

    passed(&s.press_control("more-options", &[], PATIENCE), &s);
    passed(
        &s.press_control("leave-channel", &["focus=leave-cancel"], PATIENCE),
        &s,
    );
    assert_eq!(
        s.focus(),
        "leave-cancel",
        "the dialog's first focus is Cancel"
    );
    passed(
        &s.press_control("leave-confirm", &["focus=channel-line-button"], LONG),
        &s,
    );
    close_conversation(&mut s);
    assert_eq!(
        chat_rows(&mut s).len(),
        b0.len(),
        "the left channel's row is gone once the conversation is closed"
    );
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(
        rows_under(&mut s, base).len(),
        b0.len(),
        "and stays gone after a restart"
    );

    remove_added(&mut s, base, &id);
    assert_eq!(disk(), before, "the phone is as it was found");
}

/// Acceptance 12: Remove of B, which joined a channel, leaves the phone
/// as found. B joins a unique id, A is put in front, B is Removed from
/// its page as `identity_change.rs` does:
///
/// - the overlay and the key files are as before the Create, and so
///   after a process death;
/// - A's Chats rows are as many as before.
///
/// What this does NOT prove: that no stored join of B's remains (the
/// store is encrypted and the phone has no other read of it), and that
/// the Remove dialog names "the channels it joined" (no words in the
/// trace).
#[test]
#[ignore = "a phone with the debug APK and one identity, ANDROID_SERIAL naming it; Creates an identity and Removes it"]
fn removing_the_identity_that_joined_a_channel_leaves_the_phone_as_found() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let base = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let id = create_identity(&mut s, "gone", &held_ids());
    passed(&s.launch(PATIENCE), &s);
    let a0 = rows_under(&mut s, 0);
    let _ = rows_under(&mut s, base);
    join(&mut s, &unique_channel());

    remove_added(&mut s, base, &id);
    assert_eq!(disk(), before, "the Remove left the phone as it was found");
    passed(&s.launch(PATIENCE), &s);
    assert_eq!(disk(), before, "a restart brought something back");
    assert_eq!(
        rows_under(&mut s, 0).len(),
        a0.len(),
        "A's Chats is as it was"
    );
}

// --- steps shared by the cases -----------------------------------------

/// Chats' options menu opened: focus on its first item, `app-join`.
fn open_menu(s: &mut Screens) {
    passed(
        &s.press_control("app-options", &["focus=app-join"], PATIENCE),
        s,
    );
}

/// From Chats, the Join page open with focus on its field (F1).
fn open_join(s: &mut Screens) {
    open_menu(s);
    passed(
        &s.press_control("app-join", &["focus=join-field"], PATIENCE),
        s,
    );
}

/// `text` typed into the focused Join field, by `adb shell input text`
/// itself: `Screens::type_into` refuses the `%s` that stands for a
/// space.
fn type_into_field(s: &mut Screens, text: &str) {
    passed(&s.reach("join-field"), s);
    let out = platform::adb()
        .args(["shell", "input", "text", &input_text_of(text)])
        .output()
        .expect("adb");
    assert!(
        out.status.success(),
        "input text {text:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The argument `input text` takes for `text`: a space is `%s`, and
/// nothing else the device shell or the key events would mangle is
/// accepted.
///
/// # Panics
/// A character that is not a lowercase letter, a digit, `.`, `-` or a
/// space.
fn input_text_of(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            ' ' => "%s".to_owned(),
            c if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-') => {
                c.to_string()
            }
            c => panic!("{c:?} cannot be typed by input text with the app's Slint backend"),
        })
        .collect()
}

/// A Join of `text` typed into a fresh Join page and pressed, waiting
/// for the conversation to open (F4: focus on its composer, and the
/// trace's `page=conversation`).
fn join(s: &mut Screens, text: &str) {
    open_join(s);
    type_into_field(s, text);
    let from = s.mark();
    passed(
        &s.press_control("join-action", &["focus=composer"], LONG),
        s,
    );
    passed(&s.lines_after(from, &["page=conversation"], PATIENCE), s);
}

/// The open conversation closed by its back arrow, Chats shown again.
fn close_conversation(s: &mut Screens) {
    passed(
        &s.press_control("back-to-list", &["page=conversations"], PATIENCE),
        s,
    );
}

/// A channel id no other run used: lowercase letters and digits only.
fn unique_channel() -> String {
    unique_name("chan")
}

/// `id` with a space at each end, as a person pastes it.
fn padded(id: &str) -> String {
    format!(" {id} ")
}

/// The conversation rows Chats has, as the focus keys Tab visits on a
/// full walk (`conversation:<handle>`), in order. Chats must be the page
/// shown. The walk starts on Chats' heading: a cycle ends only when focus
/// comes back to where it started, which a start with no focus (`none`,
/// after a launch) or on a closed page's key (`back-to-list`) never does
/// (A40, 2026-12-06).
fn chat_rows(s: &mut Screens) -> Vec<String> {
    passed(&s.reach("conversations-heading"), s);
    let walked = s.tab_cycle(WALK);
    passed(&walked, s);
    cycle_of(&walked)
        .into_iter()
        .filter(|k| k.starts_with("conversation:"))
        .map(str::to_owned)
        .collect()
}

/// The rows of Chats with the identity at held place `row` in front.
fn rows_under(s: &mut Screens, row: usize) -> Vec<String> {
    if s.identity_in_front() != Some(row) {
        passed(&s.switch_to(row, PATIENCE), s);
    }
    chat_rows(s)
}

/// The identity at held place `row` Removed: the first identity put in
/// front (a Remove of the one in front is another case), Your
/// identities opened and the identity Removed from its page.
fn remove_added(s: &mut Screens, row: usize, id: &str) {
    if s.identity_in_front() != Some(0) {
        passed(&s.launch(PATIENCE), s);
        passed(&s.switch_to(0, PATIENCE), s);
    }
    passed(&s.open_identities_page(PATIENCE), s);
    open_row(s, row);
    remove_on_page(s, id);
}

/// A Create from Your identities, the way `identity_change.rs` steps it:
/// the form opened, a unique name typed, Create pressed and waited for,
/// the new id read off the runtime's audit record (the one in no set of
/// `known`). Returns the id.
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

/// From Your identities, the identity at held place `row` opened.
fn open_row(s: &mut Screens, row: usize) {
    passed(
        &s.press_control(&format!("identities-row:{row}"), &[], PATIENCE),
        s,
    );
}

/// On an identity's page: `own-options`, `own-remove`, the dialog (first
/// focus Cancel, asserted), Tab to Remove and Enter; waits for focus
/// where the Remove lands and the runtime's audit of the remove for `id`
/// answered `removed`.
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
    // Where the Remove lands depends on what is left (identities F11).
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

/// Every identity held: the configured and the added.
fn held_ids() -> BTreeSet<String> {
    let mut all = configured_ids(&run_as_cat(CONFIG));
    all.extend(disk().added);
    all
}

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

/// Provenance: the form is `identity_change.rs`'s own host test's, which
/// is the runtime's audit line as `endpoint_add_audit.rs` writes it.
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
}

/// Provenance: the config's `key:` lines as `identity_change.rs`'s host
/// test has them; the listing is `ls` of the key directory, one name a
/// line.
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
}

/// Provenance: `%s` as a space is `input text`'s own rule, measured on
/// the A40 and the Pixel on 2026-11-08/09 (`screen.rs`'s `typable`);
/// the characters left are the ones its tests type.
#[test]
fn a_space_is_typed_as_percent_s_and_nothing_else_changes() {
    assert_eq!(input_text_of(" chan.1-x "), "%schan.1-x%s");
    assert_eq!(input_text_of("test one"), "test%sone");
    assert_eq!(input_text_of(&"a".repeat(129)).len(), 129);
    assert_eq!(padded("x"), " x ");
}

#[test]
#[should_panic(expected = "cannot be typed")]
fn a_capital_is_not_typable() {
    let _ = input_text_of("Test");
}

#[test]
#[should_panic(expected = "cannot be typed")]
fn a_non_ascii_character_is_not_typable() {
    let _ = input_text_of("\u{e9}");
}
