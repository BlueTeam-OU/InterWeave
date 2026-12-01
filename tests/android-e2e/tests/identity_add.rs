// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Add an identity on a phone (plan section 30 step 3; design/2026-11-04-
//! identities.md sections 6.1, 6.2 and 14, items 1, 2, 7, 10 and 20), for
//! what only the OS proves: the Keystore alias a Create seals, a key file
//! and an overlay entry that survive a process death, a switch driven by
//! keys. The app's own screens are stepped as a person with a keyboard
//! steps them (`src/screen.rs`, the debug build's trace), and the rest is
//! read off the phone beside each step: the app's private files by
//! `run-as`, the Keystore's aliases by the instrumentation's `key-info`,
//! the runtime's audit record of an add and the app's `identity add:`
//! lines in logcat.
//!
//! What the trace cannot say, and so no case here reads: whose name a
//! screen shows. The trace names kinds (pages, focus keys), never a
//! name, and Slint draws no accessibility tree on Android; which
//! identity is in front is therefore not observable from the host.
//! `the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen`
//! says what it proves in its own words.
//!
//! Every case is `#[ignore]`d: it needs the debug APK, the androidTest
//! APK (`INTERWEAVE_ANDROID_INSTRUMENTATION`, for the Keystore's
//! aliases), `ANDROID_SERIAL`, and a phone whose app holds an identity
//! (and, on API 33+, whose notifications prompt was answered). Each
//! Create case adds an identity the cases cannot remove (Remove is not
//! built on Android yet): run them on a phone whose data may keep one
//! more, one phone so `--test-threads 1`. Reading the Keystore starts
//! the instrumentation, which restarts the app's process: each case
//! reads it last.
//!
//! The pure parts (reading the audit line, the overlay, the key
//! directory, the order of a form's Tab stops) run on the host in this
//! file's other tests.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::adb::{self, PACKAGE};
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::{Screens, Step};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a Create may take: the add's wait is 30 s (identities 6.2),
/// and Done follows it by the card's write.
const CREATE: Duration = Duration::from_secs(90);

/// How long the files must agree, unchanged, before a settle at the
/// start is taken as finished.
const STABLE: Duration = Duration::from_secs(8);

/// The embedded profile's name, as the app's paths and aliases carry it.
const PROFILE: &str = "human-android";

/// The endpoint overlay, under the app's data directory as `run-as`
/// opens it: the entries added through the administrative path
/// (`interweave_profile_config::ENDPOINT_OVERLAY_FILE`, in the state
/// directory beside `AVAILABILITY_OVERLAY`).
const OVERLAY: &str = "interweave/state/profiles/human-android/endpoint-overlay.json";

/// The directory of the added identities' key files
/// (`ENDPOINT_KEYS_DIR`, `<EndpointId>.key`).
const KEY_DIR: &str = "interweave/state/profiles/human-android/endpoint-keys";

/// `E2eCase`'s reading of the app's Keystore aliases (`E2eCase.kt`).
const KEY_INFO: &str = "key-info";

/// The kill delay's name, for the case that races a Create.
const KILL_AFTER_MS: &str = "INTERWEAVE_KILL_AFTER_MS";

// --- the cases ---------------------------------------------------------

/// Acceptance 7's Android half, and what a restart keeps (identities
/// 6.2, step 4): from Chats, Your identities (or the card editor's
/// overflow while one identity is held), Add, a name typed, Create
/// waited for until the app says it is offered (the first identity's seed
/// was answered), Create pressed. It proves, on the phone:
///
/// - the runtime's audit record names the new `EndpointId` and answers
///   its `admin.endpoints.add` `added`; the overlay lists that id and no
///   other new one; its key file is in `endpoint-keys/`;
/// - the app says the card was saved and the identity is held from now on;
///   Your identities shows with focus on a row, the new identity's (F6),
///   by its index among the held identities;
/// - after a force-stop and a launch (a process death), the overlay and
///   the key directory are as they were, the start says nothing of an
///   identity's key being unusable, Your identities lists every held
///   identity once with no Try again, and the Keystore holds the added
///   identity's alias `interweave.idk1.<profile>.<id>`, its key readable.
///
/// What this does NOT prove: that the identity in front is unchanged (no
/// trace line says which identity is in front); that the added endpoint's
/// advertise is off and its trusted set empty (observed from the daemon's
/// `admin.endpoints.list`, which a phone has no client for); that the
/// lease of the added identity is held (a row without Try again is the
/// evidence read, which is the app's own judgement of it); the form's
/// look; or a Create with a photo.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL and INTERWEAVE_ANDROID_INSTRUMENTATION naming it; adds an identity"]
fn a_create_on_the_phone_holds_the_identity_across_a_process_death() {
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");
    let held_before = 1 + before.added.len();

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let opened = s.open_add_identity(PATIENCE);
    passed(&opened, &s);
    // The seed answered in this run: Create offered, the app says so on
    // every form it opens.
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    let name = unique_name("phone");
    passed(&s.type_into("add-name", &name), &s);
    passed(&s.press_control("add-create", &[], PATIENCE), &s);
    app_line(&mut s, "identity add: created, card saved", 0, CREATE);
    app_line(
        &mut s,
        "identity add: an identity is held from now on",
        0,
        CREATE,
    );

    // The runtime's own record of the add: the id, and `added`.
    let (id, outcome) = audit(&mut s, "admin.endpoints.add", 0).expect("the add's audit record");
    assert_eq!(outcome, "added", "the add's outcome: {:?}", s.app_log());

    // Done: Your identities, the new row focused (F6): the added
    // identity is the last held, so its row's index is the count held
    // before it.
    until("focus on the new identity's row", || {
        let at = s.mark();
        let _ = s.lines_after(at, &[], Duration::ZERO);
        s.focus().starts_with("identities-row:")
    });
    assert_eq!(
        s.focus(),
        format!("identities-row:{held_before}"),
        "the new row is the one focused, after the {held_before} held"
    );

    let after = disk();
    assert_eq!(
        after.added,
        with(&before.added, &id),
        "the overlay lists the new id and no other new one"
    );
    assert_eq!(
        after.files,
        with(&before.files, &id),
        "the key directory holds the new key and no other new one"
    );

    // A process death: the next launch reads what the Create left.
    passed(&s.launch(PATIENCE), &s);
    let restarted = disk();
    assert_eq!(restarted, after, "a restart changed what the Create left");
    for refusal in [
        "the identity's key is not usable",
        "another identity's key is not usable",
        "the identities held were not taken",
    ] {
        assert!(
            !s.app_log().iter().any(|l| l.contains(refusal)),
            "the start after the death said {refusal:?}: {:#?}",
            s.app_log()
        );
    }
    passed(&s.open_identities_page(PATIENCE), &s);
    let list = s.tab_cycle(40);
    passed(&list, &s);
    let cycle = cycle_of(&list);
    let rows: Vec<&str> = cycle
        .iter()
        .copied()
        .filter(|k| k.starts_with("identities-row:"))
        .collect();
    let want: Vec<String> = (0..=held_before)
        .map(|i| format!("identities-row:{i}"))
        .collect();
    assert_eq!(rows, want, "Your identities lists each identity once");
    assert!(
        !cycle.iter().any(|k| k.starts_with("identities-try-again:")),
        "a held identity whose start failed shows Try again: {cycle:?}"
    );

    // Last: reading the Keystore restarts the app.
    let aliases = keystore_aliases();
    let mine = alias_of(&id);
    let entry = aliases
        .iter()
        .find(|(a, _)| *a == mine)
        .unwrap_or_else(|| panic!("the Keystore holds no {mine:?}: {aliases:?}"));
    assert!(
        !entry.1,
        "the Keystore refused to hand over {mine:?}'s key: {aliases:?}"
    );
    assert_eq!(
        endpoint_aliases(&aliases),
        restarted.added,
        "the Keystore's identity keys are the overlay's added identities"
    );
}

/// Acceptance 2's Android half, as far as the trace reaches (identities
/// 5, N1 to N10): with the first identity and an added one held, the
/// switch on Chats opened and the added identity's row chosen -- focus
/// back on the switch (F3) -- and then Peers, Trust, Your identities and
/// a conversation each opened and left in front of it, then the switch
/// back to the first identity and the same screens again, the app
/// saying nothing of a failed command on the way. It proves the switch
/// is taken over the Activity's own pump on a phone and that every
/// acting screen opens in front of either identity.
///
/// What this does NOT prove, and the acceptance asks: that each screen
/// NAMES the identity in front, in words, and shows nothing of the other
/// one's. The trace carries no name (`trace.rs`: "never a person-facing
/// text ... or a name") and no line says which identity is in front, so
/// the host cannot tell a switch that changed the front from one that
/// did not. A trace line of the front's index (`front=<n>`, a handle as
/// `block:<h>` is) would let this case assert each step's identity; it
/// is the owner's to decide, since no sibling screen traces an identity
/// yet.
#[test]
#[ignore = "a phone with the debug APK, an identity and an added one (run a_create_on_the_phone_holds_the_identity_across_a_process_death first), a conversation on Chats, ANDROID_SERIAL naming it"]
fn the_switch_to_the_added_identity_and_back_is_taken_on_every_acting_screen() {
    let held = disk();
    assert!(
        !held.added.is_empty(),
        "no added identity: run a_create_on_the_phone_holds_the_identity_across_a_process_death first"
    );
    let mut s = screens();
    passed(&s.launch(PATIENCE), &s);
    for (row, who) in [(1, "the added identity"), (0, "the first identity")] {
        passed(&s.switch_to(row, PATIENCE), &s);
        eprintln!("in front: {who} (row {row})");
        passed(&s.open_peers(PATIENCE), &s);
        passed(&s.back_to_conversations(PATIENCE), &s);
        passed(&s.open_trust(PATIENCE), &s);
        passed(&s.back_to_conversations(PATIENCE), &s);
        passed(&s.open_identities_page(PATIENCE), &s);
        passed(&s.back_to_conversations(PATIENCE), &s);
        passed(&s.open_conversation(PATIENCE), &s);
        passed(&s.back_to_conversations(PATIENCE), &s);
    }
    for problem in ["a command failed", "a command found no running"] {
        assert!(
            !s.app_log().iter().any(|l| l.contains(problem)),
            "the app said {problem:?}: {:#?}",
            s.app_log()
        );
    }
}

/// Acceptance 10's Android half (the kill landing in an add, identities
/// 6.2 steps 1 and 2, plan section 30's note of 2026-11-27 on the
/// pending-add record): Create pressed and the process force-stopped
/// `INTERWEAVE_KILL_AFTER_MS` later (default 400) in the same adb call,
/// then a launch. After the next start has settled (the overlay, the key
/// directory and the Keystore's identity aliases agree and stay so for
/// 8 s) the phone holds exactly one identity more than before or none
/// more, and no key file or Keystore alias is left that no overlay entry
/// names. The case prints where the death landed (what the overlay and
/// the key directory held at the moment of death) so a run that landed
/// in neither state of interest says so.
///
/// What this does NOT prove: that the kill landed in flight. No debug
/// hook holds the add's answer, so where it lands is the timing's: run
/// it with several delays (0, 150, 400, 900) and read the printed state.
/// It does not read the pending-add record (in the encrypted store), so
/// "the record is gone" is the settle's work seen only by its effect
/// (orphans removed); nor the daemon's list (`admin.endpoints.list`);
/// nor (n)'s, (o)'s and (s)'s variants.
#[test]
#[ignore = "needs a debug-only hold of admin.endpoints.add's answer, which no seam gives: the add runs over the embedded host's admin binding (android-platform's AddFactory, shared crates' AssertingBinding), so the kill lands by timing, INTERWEAVE_KILL_AFTER_MS; a phone with the debug APK, an identity, the androidTest APK; adds at most an identity"]
fn a_process_killed_while_create_runs_is_settled_at_the_next_start() {
    let after_ms: u64 = std::env::var(KILL_AFTER_MS).ok().map_or(400, |v| {
        v.parse().expect("INTERWEAVE_KILL_AFTER_MS is a number")
    });
    let mut s = screens();
    let before = disk();
    assert_consistent(&before, "before the case");

    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    passed(&s.open_add_identity(PATIENCE), &s);
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);
    passed(&s.type_into("add-name", &unique_name("killed")), &s);
    passed(&s.reach("add-create"), &s);
    // One adb call, so the delay is the phone's and not two round trips.
    platform::shell(&[&format!(
        "input keyevent KEYCODE_ENTER; sleep {}.{:03}; am force-stop {PACKAGE}",
        after_ms / 1000,
        after_ms % 1000
    )]);
    let dead = disk();
    eprintln!(
        "at the death: overlay +{:?}, key files +{:?} (before: {} and {})",
        dead.added.difference(&before.added).collect::<Vec<_>>(),
        dead.files.difference(&before.files).collect::<Vec<_>>(),
        before.added.len(),
        before.files.len()
    );

    passed(&s.launch(PATIENCE), &s);
    // The settle runs at the start: wait until the files agree and stay so.
    let mut agreed_since: Option<Instant> = None;
    let deadline = Instant::now() + PATIENCE + STABLE * 2;
    let settled = loop {
        let now = disk();
        if now.added == now.files {
            let since = *agreed_since.get_or_insert_with(Instant::now);
            if since.elapsed() >= STABLE {
                break now;
            }
        } else {
            agreed_since = None;
        }
        assert!(
            Instant::now() < deadline,
            "not settled: overlay {:?}, key files {:?}, app: {:#?}",
            now.added,
            now.files,
            s.app_log()
        );
        std::thread::sleep(Duration::from_secs(1));
    };
    let new: Vec<_> = settled.added.difference(&before.added).collect();
    assert!(
        new.len() <= 1 && settled.added.is_superset(&before.added),
        "more than one identity added, or one lost: {:?} from {:?}",
        settled.added,
        before.added
    );
    eprintln!(
        "settled: {} added; remove audited: {:?}",
        new.len(),
        audit(&mut s, "admin.endpoints.remove", 0)
    );

    // Last: reading the Keystore restarts the app.
    let aliases = keystore_aliases();
    assert_eq!(
        endpoint_aliases(&aliases),
        settled.added,
        "a Keystore key is left that no identity holds, or one is missing"
    );
}

/// Acceptance 20's Android half, for the add form only (identities 11):
/// the list's Add an identity (or the card editor's overflow and its Add
/// another identity) reached by TAB and ENTER, the form's Tab stops in
/// the reading order -- Name, Family name, `IdentityNewNote`, Create,
/// then the back arrow, the title and the photo buttons the cycle comes
/// round to -- and Back, with nothing typed, closing the form with focus
/// on the control that opened it (F: Back from a form opened from the
/// list is on Add).
///
/// What this does NOT prove: the order read from the back arrow forward
/// (adb has no Shift+Tab before API 31, so the stops before Name are read
/// as the cycle's wrap); the other screens' orders of section 11; a
/// switch access or a physical keyboard's own repeat; Escape (Android's
/// Back is what is sent); and, when the form is opened from the card
/// editor, that focus lands on the overflow button -- the design says "the
/// opener", the card editor's overflow item is gone with the menu, and
/// what the view draws there is read here as `own-options`, which no
/// existing case confirms.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it"]
fn the_add_form_is_reached_and_left_by_keys_in_reading_order() {
    let mut s = screens();
    passed(&s.launch(PATIENCE), &s);
    passed(&s.open_identities_page(PATIENCE), &s);
    let form = s.open_add_identity(PATIENCE);
    passed(&form, &s);
    let opener = form
        .get("opener")
        .and_then(|v| v.as_str())
        .expect("the opener")
        .to_owned();
    app_line(&mut s, "identity add: create offered", 0, PATIENCE);

    let cycle = s.tab_cycle(30);
    passed(&cycle, &s);
    if let Err(why) = form_order(&cycle_of(&cycle)) {
        panic!("{why}; the whole cycle: {:?}", cycle.get("cycle"));
    }

    // Back from the Name field with nothing typed: no discard dialog, the
    // form closed, focus on the opener.
    passed(&s.reach("add-name"), &s);
    passed(
        &s.identity_back(&[&format!("focus={opener}")], PATIENCE),
        &s,
    );
}

// --- the phone's side --------------------------------------------------

/// What the app's private files say of the added identities: the
/// overlay's entries and the key directory's files, by `EndpointId`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Disk {
    added: BTreeSet<String>,
    files: BTreeSet<String>,
}

fn disk() -> Disk {
    Disk {
        added: added_ids(&run_as_cat(OVERLAY)).unwrap_or_else(|e| panic!("{e}")),
        files: key_file_ids(&run_as_ls(KEY_DIR)),
    }
}

/// A phone in a state no case may start from: a key file no entry names
/// (or the reverse) would be taken for the case's own doing.
fn assert_consistent(d: &Disk, when: &str) {
    assert_eq!(
        d.added, d.files,
        "{when}: the overlay's added identities and the key files disagree"
    );
}

/// `path` under the app's data directory, `""` when there is no such
/// file, which a profile with no added identity has not made.
fn run_as_cat(path: &str) -> String {
    run_as(&["cat", path])
}

fn run_as_ls(path: &str) -> String {
    run_as(&["ls", path])
}

fn run_as(args: &[&str]) -> String {
    let out = platform::adb()
        .args(["exec-out", "run-as", PACKAGE])
        .args(args)
        .output()
        .expect("adb");
    let err = String::from_utf8_lossy(&out.stderr);
    let text = String::from_utf8_lossy(&out.stdout);
    if out.status.success() {
        return text.into_owned();
    }
    // `exec-out` carries no status on some adb versions: a missing path
    // says so in the output, on either stream.
    assert!(
        err.contains("No such file") || text.contains("No such file"),
        "run-as {args:?}: {err}{text}"
    );
    String::new()
}

/// The Keystore's `interweave.` aliases as the instrumentation lists
/// them, each with whether the Keystore refused to hand the key over.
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

/// The Keystore alias of an added identity's key
/// (`interweave.idk1.<profile>.<EndpointId>`, `identity_key.rs`).
fn alias_of(id: &str) -> String {
    format!("interweave.idk1.{PROFILE}.{id}")
}

/// The ids among `aliases` that are added identities' keys.
fn endpoint_aliases(aliases: &[(String, bool)]) -> BTreeSet<String> {
    let prefix = format!("interweave.idk1.{PROFILE}.");
    aliases
        .iter()
        .filter_map(|(a, _)| a.strip_prefix(&prefix).map(str::to_owned))
        .collect()
}

// --- reading the app's lines -------------------------------------------

fn screens() -> Screens {
    Screens::new(&std::env::var("ANDROID_SERIAL").expect("ANDROID_SERIAL names the phone"))
}

/// Wait for an app line (not the trace) containing `needle` among those
/// from index `from` on.
fn app_line(s: &mut Screens, needle: &str, from: usize, patience: Duration) {
    let deadline = Instant::now() + patience;
    loop {
        assert!(
            Instant::now() < deadline,
            "{needle:?} not said within {patience:?}: {:#?}\nthe trace: {:#?}",
            s.app_log(),
            s.trace()
        );
        let at = s.mark();
        let _ = s.lines_after(at, &[], Duration::ZERO);
        if s.app_log().iter().skip(from).any(|l| l.contains(needle)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The first audit record of `method` among the app's lines from `from`
/// on, its endpoint and outcome.
fn audit(s: &mut Screens, method: &str, from: usize) -> Option<(String, String)> {
    let at = s.mark();
    let _ = s.lines_after(at, &[], Duration::ZERO);
    s.app_log()
        .iter()
        .skip(from)
        .find_map(|l| audit_record(l, method))
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !done() {
        assert!(Instant::now() < deadline, "{what}: not within {PATIENCE:?}");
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

/// The visited focus keys of a `tab_cycle` step, in order.
fn cycle_of(step: &Step) -> Vec<&str> {
    step.get("cycle")
        .and_then(|v| v.as_str())
        .map(|c| c.split(' ').collect())
        .unwrap_or_default()
}

/// A name no earlier run of a case used: `stem` and the clock's seconds,
/// lowercase letters and digits alone, since `input text` types no
/// capital.
fn unique_name(stem: &str) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{stem}{}", secs % 1_000_000)
}

fn with(set: &BTreeSet<String>, id: &str) -> BTreeSet<String> {
    let mut out = set.clone();
    out.insert(id.to_owned());
    out
}

// --- the parts that run on the host ------------------------------------

/// The `endpoint` and `outcome` of an audit record of `method` in one
/// logcat line, as the app's log writes it
/// (`platform_log.rs`: `<target>: <message> <field>=<value>...`; the
/// runtime's `audit` in `endpoint_set.rs` names the target
/// `interweave::audit`, the message the method).
fn audit_record(line: &str, method: &str) -> Option<(String, String)> {
    let rest = line.split_once("interweave::audit: ")?.1;
    let rest = rest.strip_prefix(method)?;
    // The method must end there: `admin.endpoints.add` is not a prefix
    // match for a longer method's record.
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

/// The `EndpointId`s of the overlay's `added` entries, by their `key`
/// file names; a file with no `added` has none.
///
/// # Errors
/// The text is not JSON, or an entry names no `<id>.key`.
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

/// The ids of the `<id>.key` files a directory listing names.
fn key_file_ids(listing: &str) -> BTreeSet<String> {
    listing
        .lines()
        .filter_map(|l| l.trim().strip_suffix(".key"))
        .map(str::to_owned)
        .collect()
}

/// Whether the focus keys one trip of Tab visited, from the Name field,
/// are the add form's in the reading order of identities 11: Name,
/// Family name, `IdentityNewNote`, the line above Create when one shows
/// (a stop wherever the form shows it, so not asked for), Create, and
/// then, as the wrap comes round to them and each only where drawn, the
/// back arrow, the title, the photo buttons. Stops that are not the
/// form's (the window's, a pane's) are not asked about.
///
/// # Errors
/// What was out of order or missing.
fn form_order(cycle: &[&str]) -> Result<(), String> {
    const HEAD: [&str; 4] = ["add-name", "add-surname", "add-note", "add-create"];
    const TAIL: [&str; 4] = [
        "close-cards",
        "cards-title",
        "add-choose-photo",
        "add-remove-photo",
    ];
    let form: Vec<&str> = cycle
        .iter()
        .copied()
        .filter(|k| *k != "add-line-above")
        .filter(|k| HEAD.contains(k) || TAIL.contains(k))
        .collect();
    if form.len() < HEAD.len() || form[..HEAD.len()] != HEAD {
        return Err(format!(
            "the form's stops from Name are {form:?}, not {HEAD:?} first"
        ));
    }
    let mut at = 0;
    for stop in &form[HEAD.len()..] {
        match TAIL[at..].iter().position(|t| t == stop) {
            Some(p) => at += p + 1,
            None => {
                return Err(format!(
                    "after Create the wrap reaches {:?}, out of the order {TAIL:?}",
                    &form[HEAD.len()..]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn an_audit_record_gives_the_endpoint_and_outcome_of_its_method_only() {
    let add = "interweave::audit: admin.endpoints.add endpoint=abc234 outcome=added refused=";
    assert_eq!(
        audit_record(add, "admin.endpoints.add"),
        Some(("abc234".into(), "added".into()))
    );
    assert_eq!(audit_record(add, "admin.endpoints.remove"), None);
    assert_eq!(
        audit_record(
            "interweave::audit: admin.endpoints.add_more endpoint=x outcome=added",
            "admin.endpoints.add"
        ),
        None,
        "a longer method is another record"
    );
    assert_eq!(
        audit_record("identity add: created", "admin.endpoints.add"),
        None
    );
    // A refused add names its reason and still an id: the outcome says.
    assert_eq!(
        audit_record(
            "interweave::audit: admin.endpoints.add endpoint=abc outcome=refused refused=exists",
            "admin.endpoints.add"
        ),
        Some(("abc".into(), "refused".into()))
    );
}

#[test]
fn the_overlays_added_entries_and_the_key_directory_are_read_by_id() {
    let overlay = r#"{"enabled":{"x":true},"added":[
        {"key":"abc234.key","alias":"a","enabled":true,"advertise":false},
        {"key":"def567.key","enabled":true,"advertise":false}]}"#;
    assert_eq!(
        added_ids(overlay).unwrap(),
        ["abc234", "def567"].map(String::from).into()
    );
    assert_eq!(added_ids("").unwrap(), BTreeSet::new(), "no overlay file");
    assert_eq!(added_ids(r#"{"enabled":{}}"#).unwrap(), BTreeSet::new());
    assert!(added_ids(r#"{"added":[{"key":"abc234"}]}"#).is_err());
    assert!(added_ids("not json").is_err());
    assert_eq!(
        key_file_ids("abc234.key\ndef567.key\nnotes.txt\n"),
        ["abc234", "def567"].map(String::from).into()
    );
}

#[test]
fn only_the_added_identities_keys_are_the_endpoint_aliases() {
    let aliases = [
        ("interweave.iwk1.human-android.background-compatible", false),
        ("interweave.store.human-android", false),
        ("interweave.idk1.human-android.abc234", false),
        ("interweave.idk1.other.def567", false),
    ]
    .map(|(a, r)| (a.to_owned(), r));
    assert_eq!(
        endpoint_aliases(&aliases),
        ["abc234"].map(String::from).into()
    );
    assert_eq!(alias_of("abc234"), "interweave.idk1.human-android.abc234");
}

#[test]
fn the_forms_tab_stops_are_judged_in_the_reading_order() {
    let ok = [
        "add-name",
        "add-surname",
        "add-note",
        "add-create",
        "close-cards",
        "cards-title",
        "add-choose-photo",
    ];
    assert_eq!(form_order(&ok), Ok(()));
    // The line above Create, a window stop and no photo button.
    assert_eq!(
        form_order(&[
            "add-name",
            "add-surname",
            "add-note",
            "add-line-above",
            "add-create",
            "identity-switch",
            "close-cards",
            "cards-title",
        ]),
        Ok(())
    );
    // Create before the note, a missing Create, a wrap out of order.
    assert!(form_order(&["add-name", "add-surname", "add-create", "add-note"]).is_err());
    assert!(form_order(&["add-name", "add-surname", "add-note"]).is_err());
    assert!(
        form_order(&[
            "add-name",
            "add-surname",
            "add-note",
            "add-create",
            "cards-title",
            "close-cards"
        ])
        .is_err()
    );
    // Not started at Name.
    assert!(form_order(&["add-surname", "add-name", "add-note", "add-create"]).is_err());
}
