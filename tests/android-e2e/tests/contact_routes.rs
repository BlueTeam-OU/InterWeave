// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A contact's route removed and moved on a phone, by keys (identities
//! design section 10, acceptance 18 and 19; plan section 30, the Android
//! halves of Remove from this contact and of Move): the phone's own
//! client and store, its screens stepped through the debug build's trace
//! ([`Screens`]), what the store did read from the app's log classes
//! (android-platform's `view_side`: "a route removed from its contact",
//! "a route's removal undone", "a route moved to another contact", "a
//! route's move undone").
//!
//! The contacts are seeded by the debug build's `SEED_CONTACTS` hook at
//! the next start (`DebugHooks.kt`), as the desktop suite writes them
//! while its window is stopped (desktop-e2e `moving.rs`): the phone's
//! store is under the Keystore, and no peer here sends a card. Each
//! route's `PeerId` is a stranger's, so no trust is read or changed.
//! The case's contacts are named `0000ada<n>` and `0000cee<n>`, which the
//! client's one order (UTS #10: digits before letters) puts before any
//! name a person or another case gives: Ada is the list's `contact:0`,
//! and Cee the first row of Move's picker. Each case ends with
//! `FORGET_CONTACTS` of both names and a start, so the phone keeps none.
//!
//! What this does NOT prove: what the rows, the menu, the picker and the
//! snackbar say (the trace names kinds; ui-slint's and desktop-e2e's
//! `moving.rs` hold the text); which route a row stands for (the trace
//! names handles, never a `PeerId`); the snackbar's trust sentence (no
//! trusted peer); a screen reader's reading (none reads this tree on
//! Android); and the store's rows themselves, which the store's key keeps
//! from the host -- android-platform's `routes.rs` reads them through the
//! real `ViewSide`, hub and store.
//!
//! Every case is `#[ignore]`d: it needs the debug APK, `ANDROID_SERIAL`,
//! a phone whose app holds an identity, and one phone so
//! `--test-threads 1`.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::screen::{Screens, Step};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a start after the `RESTART` hook may take.
const LONG: Duration = Duration::from_secs(90);

const SEEDED: &str = "contacts hook: 2 contacts seeded";
const FORGOTTEN: &str = "contacts hook: 2 contacts forgotten";
const REMOVED: &str = "a route removed from its contact";
const REMOVAL_UNDONE: &str = "a route's removal undone";
const MOVED: &str = "a route moved to another contact";
const MOVE_UNDONE: &str = "a route's move undone";
const MOVE_REFUSED: &str = "a route's move refused, nothing moved";
const REMOVAL_REFUSED: &str = "a route's removal refused, nothing changed";

// --- the cases ----------------------------------------------------------

/// Acceptance 19 on a phone: Ada holding two routes, her first route's
/// menu opened by keys and Remove from this contact pressed: the store
/// removes it (its class), focus goes to the other row's Open
/// conversation (F14), and the page then holds one route; the
/// snackbar's Undo puts it back (its class), focus on a route's Open
/// conversation (F15), and the page holds two again.
///
/// Mutation: the hook's seed of a second route left out -- the page has
/// one route row and the count of route menus fails.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the SEED_CONTACTS, FORGET_CONTACTS and RESTART hooks"]
fn remove_from_this_contact_and_its_undo_on_the_phone() {
    let mut s = screens();
    let names = Names::new();
    passed(&s.launch(PATIENCE), &s);
    let peers = format!(
        "{}={},{};{}={}",
        names.ada,
        stranger(),
        stranger(),
        names.cee,
        stranger()
    );
    seed(&mut s, &peers);

    open_ada(&mut s);
    assert_eq!(route_menus(&mut s), 2, "Ada holds two routes");
    let (removed, undone) = (count(&s, REMOVED), count(&s, REMOVAL_UNDONE));
    let refused = count(&s, REMOVAL_REFUSED);

    passed(&s.press_control("route-menu:", &[], PATIENCE), &s);
    passed(&s.press_control("route-remove:", &[], PATIENCE), &s);
    wait_count(&mut s, REMOVED, removed + 1, PATIENCE);
    until(
        "focus on the other row's Open conversation (F14)",
        PATIENCE,
        || {
            refresh(&mut s);
            s.focus().starts_with("route-open:")
        },
    );
    assert_eq!(route_menus(&mut s), 1, "one route left");

    passed(&s.press_control("undo", &[], PATIENCE), &s);
    wait_count(&mut s, REMOVAL_UNDONE, undone + 1, PATIENCE);
    until(
        "focus on a route's Open conversation (F15)",
        PATIENCE,
        || {
            refresh(&mut s);
            s.focus().starts_with("route-open:")
        },
    );
    assert_eq!(route_menus(&mut s), 2, "the route back");
    assert_eq!(count(&s, REMOVAL_REFUSED), refused, "nothing refused");

    forget(&mut s, &names);
}

/// Acceptance 18 on a phone: Ada's one route's menu, Move to another
/// contact, the picker with first focus on its first row; Cancel ends
/// the Move with focus back on the route's menu and nothing moved
/// (F33's half with nothing changed); then Cee chosen by ENTER, the
/// confirmation that the move takes Ada's last route opening on its
/// Cancel, Move: the store
/// moves it (its class) and focus lands on Cee's page title (F20); the
/// snackbar's Undo writes it back (its class).
///
/// Mutation: the view not opening the moved-to contact's page -- focus
/// never reaches `cards-title`.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the SEED_CONTACTS, FORGET_CONTACTS and RESTART hooks"]
fn move_to_another_contact_and_its_undo_on_the_phone() {
    let mut s = screens();
    let names = Names::new();
    passed(&s.launch(PATIENCE), &s);
    let peers = format!("{}={};{}={}", names.ada, stranger(), names.cee, stranger());
    seed(&mut s, &peers);

    open_ada(&mut s);
    assert_eq!(route_menus(&mut s), 1, "Ada holds one route");
    let (moved, undone) = (count(&s, MOVED), count(&s, MOVE_UNDONE));
    let refused = count(&s, MOVE_REFUSED);

    // Cancel first: nothing moves, focus back on the route's menu.
    open_move(&mut s);
    passed(&s.press_control("move-cancel", &[], PATIENCE), &s);
    until("focus back on the route's menu", PATIENCE, || {
        refresh(&mut s);
        s.focus().starts_with("route-menu:")
    });
    assert_eq!(count(&s, MOVED), moved, "a Cancel moves nothing");

    open_move(&mut s);
    // The confirmation of a last route opens with focus on its Cancel.
    passed(
        &s.press_control("move-row:0", &["focus=move-cancel"], PATIENCE),
        &s,
    );
    passed(&s.press_control("move-confirm", &[], PATIENCE), &s);
    wait_count(&mut s, MOVED, moved + 1, PATIENCE);
    until("focus on Cee's page title (F20)", PATIENCE, || {
        refresh(&mut s);
        s.focus() == "cards-title"
    });
    assert_eq!(route_menus(&mut s), 2, "Cee holds both routes");

    passed(&s.press_control("undo", &[], PATIENCE), &s);
    wait_count(&mut s, MOVE_UNDONE, undone + 1, PATIENCE);
    assert_eq!(count(&s, MOVE_REFUSED), refused, "nothing refused");

    forget(&mut s, &names);
}

// --- the steps ----------------------------------------------------------

/// The case's two contact names, unique to the run.
struct Names {
    ada: String,
    cee: String,
}

impl Names {
    fn new() -> Self {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() % 1_000_000);
        Self {
            ada: format!("0000ada{n}"),
            cee: format!("0000cee{n}"),
        }
    }
}

/// A `PeerId` no node of the case runs.
fn stranger() -> String {
    interweave_test_support::e2e::stranger().as_str().to_owned()
}

/// `contacts` armed by `SEED_CONTACTS`, then a start by `RESTART` that
/// writes them, waited for by the hook's line.
fn seed(s: &mut Screens, contacts: &str) {
    refresh(s);
    let seeded = count(s, SEEDED);
    passed(&s.fire_hook_with("SEED_CONTACTS", "contacts", contacts), s);
    passed(&s.fire_hook("RESTART"), s);
    wait_count(s, SEEDED, seeded + 1, LONG);
}

/// Both of the case's contacts forgotten by `FORGET_CONTACTS` and a
/// start, waited for by the hook's line: what the moves left -- Ada
/// written back by an Undo, or not -- is deleted by name.
fn forget(s: &mut Screens, names: &Names) {
    refresh(s);
    let forgotten = count(s, FORGOTTEN);
    passed(
        &s.fire_hook_with(
            "FORGET_CONTACTS",
            "contacts",
            &format!("{};{}", names.ada, names.cee),
        ),
        s,
    );
    passed(&s.fire_hook("RESTART"), s);
    wait_count(s, FORGOTTEN, forgotten + 1, LONG);
}

/// Contacts opened from Chats' menu, and the list's first row -- Ada, by
/// her name's place in the order -- opened.
fn open_ada(s: &mut Screens) {
    passed(&s.open_contacts(PATIENCE), s);
    passed(&s.press_control("contact:0", &[], PATIENCE), s);
    until("Ada's page", PATIENCE, || {
        refresh(s);
        s.focus() == "close-cards"
    });
}

/// The route menu reached by TAB, opened, and its Move to another
/// contact pressed: the picker, focus on its first row.
fn open_move(s: &mut Screens) {
    passed(&s.press_control("route-menu:", &[], PATIENCE), s);
    passed(
        &s.press_control("route-move:", &["focus=move-row:0"], PATIENCE),
        s,
    );
}

/// How many route menus a TAB cycle of the page reaches: its route rows.
fn route_menus(s: &mut Screens) -> usize {
    let step = s.tab_cycle(40);
    passed(&step, s);
    let cycle = step
        .get("cycle")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let menus: std::collections::BTreeSet<&str> = cycle
        .split(' ')
        .filter(|k| k.starts_with("route-menu:"))
        .collect();
    menus.len()
}

// --- the parts that run on the host ------------------------------------

fn screens() -> Screens {
    Screens::new(&std::env::var("ANDROID_SERIAL").expect("ANDROID_SERIAL names the phone"))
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
        assert!(
            Instant::now() < deadline,
            "{needle:?} said {} times, not {at_least}, within {patience:?}: {:#?}\nthe trace: {:#?}",
            count(s, needle),
            s.app_log(),
            s.trace()
        );
        refresh(s);
        if count(s, needle) >= at_least {
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn until(what: &str, patience: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + patience;
    loop {
        assert!(Instant::now() < deadline, "{what}: not within {patience:?}");
        if done() {
            return;
        }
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
