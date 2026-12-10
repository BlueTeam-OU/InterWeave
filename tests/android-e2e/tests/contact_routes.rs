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
//! and Cee the first row of Move's picker. Each case begins and ends
//! with `FORGET_CONTACTS` of every name so begun (`0000ada*;0000cee*`)
//! and a start: what a failed run left -- its Ada would be the list's
//! first row -- is gone before the seed, and the phone keeps none after.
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

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_android_e2e_cases::keys;
use interweave_android_e2e_tests::platform;
use interweave_android_e2e_tests::screen::{Screens, Step};

/// How long a screen's answer may take over the phone's own runtime.
const PATIENCE: Duration = Duration::from_secs(30);

/// How long a start after the `RESTART` hook may take.
const LONG: Duration = Duration::from_secs(90);

const SEEDED: &str = "contacts hook: 2 contacts seeded";
const FORGOTTEN: &str = " contacts forgotten";
/// What `FORGET_CONTACTS` names: every contact a run of a case seeds.
const CASE_CONTACTS: &str = "0000ada*;0000cee*";
const REMOVED: &str = "a route removed from its contact";
const REMOVAL_UNDONE: &str = "a route's removal undone";
const MOVED: &str = "a route moved to another contact";
const MOVE_UNDONE: &str = "a route's move undone";
const MOVE_REFUSED: &str = "a route's move refused, nothing moved";
const REMOVAL_REFUSED: &str = "a route's removal refused, nothing changed";

// --- the cases ----------------------------------------------------------

/// Acceptance 19 on a phone: Ada holding two routes, her first route's
/// menu opened by keys and Remove from this contact pressed: the store
/// removes it (its class) and focus goes to the other row's Open
/// conversation (F14); the snackbar's Undo, pressed at once, puts it
/// back (its class), focus on the restored row's Open conversation
/// (F15) -- a handle new to the page, since a route drawn again after it
/// was gone gets a new one (ui-slint `tests/cards.rs`'s
/// `remove_from_this_contact_moves_focus_to_the_next_rows_open_conversation`)
/// -- and the page holds two routes again. A second Remove, left to
/// stand, leaves the page one route.
///
/// Undo is pressed before any count, and [`TimeToAct`] holds the
/// snackbar 2 minutes: its time up is the platform's, 6 s at the least
/// (ui-slint `SNACKBAR_MIN_MS`), which the harness's TABs outlast.
///
/// Mutation: the hook's seed of a second route left out -- the page has
/// one route row and the count of route menus fails.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the SEED_CONTACTS, FORGET_CONTACTS and RESTART hooks"]
fn remove_from_this_contact_and_its_undo_on_the_phone() {
    let _time = TimeToAct::longest();
    let mut s = screens();
    let names = Names::new();
    passed(&s.launch(PATIENCE), &s);
    forget(&mut s);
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
    let before = route_handles(&mut s);
    assert_eq!(before.len(), 2, "Ada holds two routes");
    let (removed, undone) = (count(&s, REMOVED), count(&s, REMOVAL_UNDONE));
    let refused = count(&s, REMOVAL_REFUSED);

    let gone = menu_reached(&mut s);
    let other = before
        .iter()
        .find(|h| **h != gone)
        .expect("a second route")
        .clone();
    passed(&s.press_control("route-menu:", &[], PATIENCE), &s);
    passed(&s.press_control("route-remove:", &[], PATIENCE), &s);
    wait_count(&mut s, REMOVED, removed + 1, PATIENCE);
    let f14 = format!("route-open:{other}");
    until(
        "focus on the other row's Open conversation (F14)",
        PATIENCE,
        || {
            refresh(&mut s);
            s.focus() == f14
        },
    );

    passed(&s.press_control("undo", &[], PATIENCE), &s);
    wait_count(&mut s, REMOVAL_UNDONE, undone + 1, PATIENCE);
    until(
        "focus on the restored row's Open conversation (F15)",
        PATIENCE,
        || {
            refresh(&mut s);
            s.focus()
                .strip_prefix("route-open:")
                .is_some_and(|h| !before.contains(h))
        },
    );
    assert_eq!(route_menus(&mut s), 2, "the route back");

    // Removed again and left: the page holds one route.
    passed(&s.press_control("route-menu:", &[], PATIENCE), &s);
    passed(&s.press_control("route-remove:", &[], PATIENCE), &s);
    wait_count(&mut s, REMOVED, removed + 2, PATIENCE);
    assert_eq!(route_menus(&mut s), 1, "one route left");
    assert_eq!(count(&s, REMOVAL_REFUSED), refused, "nothing refused");

    assert_eq!(
        forget(&mut s),
        "contacts hook: 2 contacts forgotten",
        "the case's two contacts, and no more"
    );
}

/// Acceptance 18 on a phone: Ada's one route's menu, Move to another
/// contact, the picker with first focus on its first row; Cancel ends
/// the Move with focus back on the route's menu and nothing moved
/// (F33's half with nothing changed); then Cee chosen by ENTER, the
/// confirmation that the move takes Ada's last route opening on its
/// Cancel, Move: the store moves it (its class) and focus lands on Cee's
/// page title (F20), the page holding the moved route; the snackbar's
/// Undo, pressed after that one TAB cycle and inside the 2 minutes
/// [`TimeToAct`] holds it, writes it back (its class) and opens Ada's
/// page, focus on her route's Open conversation by the
/// handle it had before the Move -- a handle stays with its route
/// across pages while the route is drawn. A second Move, left to stand,
/// gives Cee's page both routes and deletes Ada with her last route: the
/// end's forget finds Cee alone.
///
/// Mutation: the view not opening the moved-to contact's page -- focus
/// never reaches `cards-title`, or reaches the list's, which holds no
/// route.
#[test]
#[ignore = "a phone with the debug APK and an identity, ANDROID_SERIAL naming it; the SEED_CONTACTS, FORGET_CONTACTS and RESTART hooks"]
fn move_to_another_contact_and_its_undo_on_the_phone() {
    let _time = TimeToAct::longest();
    let mut s = screens();
    let names = Names::new();
    passed(&s.launch(PATIENCE), &s);
    forget(&mut s);
    let peers = format!("{}={};{}={}", names.ada, stranger(), names.cee, stranger());
    seed(&mut s, &peers);

    open_ada(&mut s);
    assert_eq!(route_menus(&mut s), 1, "Ada holds one route");
    let ada_route = menu_reached(&mut s);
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
    // The list's title has the same key: the page is Cee's if it holds
    // the moved route. The snackbar's 2 minutes outlast this cycle.
    assert!(
        route_handles(&mut s).contains(&ada_route),
        "Cee's page, holding the moved route"
    );

    // Undo after that one cycle of Cee's short page, inside the 2
    // minutes [`TimeToAct`] holds the snackbar -- a count at the 6 s
    // default would outlast it (the Remove case's note); it opens Ada's
    // page again, focus on her route.
    passed(&s.press_control("undo", &[], PATIENCE), &s);
    wait_count(&mut s, MOVE_UNDONE, undone + 1, PATIENCE);
    let back = format!("route-open:{ada_route}");
    until(
        "Ada's page again, focus on her route's Open conversation",
        PATIENCE,
        || {
            refresh(&mut s);
            s.focus() == back
        },
    );
    assert_eq!(route_menus(&mut s), 1, "Ada holds her route again");

    // Moved again and left: Cee's page holds both routes.
    open_move(&mut s);
    passed(
        &s.press_control("move-row:0", &["focus=move-cancel"], PATIENCE),
        &s,
    );
    passed(&s.press_control("move-confirm", &[], PATIENCE), &s);
    wait_count(&mut s, MOVED, moved + 2, PATIENCE);
    until("focus on Cee's page title again", PATIENCE, || {
        refresh(&mut s);
        s.focus() == "cards-title"
    });
    let on_cee = route_handles(&mut s);
    assert!(
        on_cee.contains(&ada_route),
        "Cee's page, holding the moved route"
    );
    assert_eq!(on_cee.len(), 2, "Cee holds both routes");
    assert_eq!(count(&s, MOVE_REFUSED), refused, "nothing refused");

    assert_eq!(
        forget(&mut s),
        "contacts hook: 1 contacts forgotten",
        "Cee alone: Ada went with her last route, the source deleted"
    );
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

/// Every case contact forgotten by `FORGET_CONTACTS` of
/// [`CASE_CONTACTS`] and a start, waited for by the hook's line, which
/// is returned: what the moves left -- Ada written back by an Undo, or
/// not -- and what a failed run left are deleted by their names' start.
fn forget(s: &mut Screens) -> String {
    refresh(s);
    let forgotten = count(s, FORGOTTEN);
    passed(
        &s.fire_hook_with("FORGET_CONTACTS", "contacts", CASE_CONTACTS),
        s,
    );
    passed(&s.fire_hook("RESTART"), s);
    wait_count(s, FORGOTTEN, forgotten + 1, LONG);
    s.app_log()
        .iter()
        .rev()
        .find(|l| l.contains(FORGOTTEN))
        .and_then(|l| {
            l.find("contacts hook: ")
                .map(|at| l[at..].trim_end().to_owned())
        })
        .unwrap_or_default()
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

/// The handles of the route menus a TAB cycle of the page reaches: its
/// route rows.
fn route_handles(s: &mut Screens) -> BTreeSet<String> {
    let step = s.tab_cycle(40);
    passed(&step, s);
    step.get("cycle")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .split(' ')
        .filter_map(|k| k.strip_prefix("route-menu:"))
        .map(str::to_owned)
        .collect()
}

/// How many route rows the page holds.
fn route_menus(s: &mut Screens) -> usize {
    route_handles(s).len()
}

/// The first route menu TAB reaches, focus left on it: its handle.
fn menu_reached(s: &mut Screens) -> String {
    passed(&s.reach("route-menu:"), s);
    s.focus()
        .strip_prefix("route-menu:")
        .expect("focus on a route menu")
        .to_owned()
}

/// Android's "Time to take action", the setting behind the snackbar's
/// time up (ui-slint `snackbar_ms`, read live by `MainActivity`).
const TIME_TO_ACT: &str = "accessibility_interactive_ui_timeout_ms";

/// "Time to take action" at its longest, 2 minutes, while the guard
/// lives, and the phone's own value put back when it drops, a failing
/// case included: at about 2 s a TAB the harness reaches Undo after
/// the 6 s a phone left at its default gives, which a person's keys do
/// not need -- this is the setting a person who needs longer sets.
struct TimeToAct {
    found: String,
}

impl TimeToAct {
    fn longest() -> Self {
        let found = platform::shell(&["settings", "get", "secure", TIME_TO_ACT])
            .trim()
            .to_owned();
        platform::shell(&["settings", "put", "secure", TIME_TO_ACT, "120000"]);
        Self { found }
    }
}

impl Drop for TimeToAct {
    fn drop(&mut self) {
        // `settings get` prints `null` for no value: deleted, not put.
        let back: Vec<&str> = if self.found.is_empty() || self.found == "null" {
            vec!["shell", "settings", "delete", "secure", TIME_TO_ACT]
        } else {
            vec![
                "shell",
                "settings",
                "put",
                "secure",
                TIME_TO_ACT,
                &self.found,
            ]
        };
        // No panic here: a drop during a failing case's unwind aborts. A
        // put-back that fails says so, with the value to set by hand.
        match platform::adb().args(&back).output() {
            Ok(out) if out.status.success() => {}
            Ok(out) => eprintln!(
                "{TIME_TO_ACT} not put back to {:?}: adb ended {}: {}",
                self.found,
                out.status,
                String::from_utf8_lossy(&out.stderr).trim_end()
            ),
            Err(e) => eprintln!("{TIME_TO_ACT} not put back to {:?}: {e}", self.found),
        }
    }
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
