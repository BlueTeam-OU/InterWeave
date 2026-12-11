// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Move's runs that change a contact or a route while its picker or its
//! confirmation shows (design/2026-11-04-identities.md section 11, F33's
//! three runs, and acceptance 18's), in a real window over a real store,
//! driven over AT-SPI. The change is made by the test build's hook,
//! `INTERWEAVE_TEST_MOVE_RACE` (`apps/human-desktop/src/move_race.rs`),
//! one value per client process, acting through the store's own calls as
//! the dialog reaches the moment of its kind; the client says on its
//! standard error what the hook did, and a run waits for that line before
//! it goes on. A line saying the hook wrote nothing fails the run: it was
//! set up wrong, and is not counted as passed (`until_raced`).
//!
//! Every case is ignored in the suite's run, which starts the shipped
//! binary: they need the hooked client named by [`HOOKED`] and a display
//! (`tools/ci/with_display.sh`).
//!
//! What this does NOT prove: the Pixel's runs (no Android form of the
//! hook), a screen reader's own speech (announcements are read off the
//! bus), the store refusing a Move or its Undo (app-core's
//! `a_refused_move_or_move_undo_writes_nothing`).

use std::path::PathBuf;
use std::time::Duration;

use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};
use interweave_transport_api::TransportIdentity;

use crate::a11y::{Element, Window};
use crate::common::{PATIENCE, human};
use crate::display::{self, ESCAPE, Hand, RETURN};
use crate::harness::{self as app, until_lease, until_seeded};
use crate::moving::{all_routes, menu_of, open_move, row_of, seed};
use crate::world::two_daemons;

/// The variable naming the hooked client: `human-desktop` built with its
/// `test-hooks` feature.
const HOOKED: &str = "INTERWEAVE_HOOKED_DESKTOP";

/// The hook's variable (app-core's `MOVE_RACE_VARIABLE`).
const RACE: &str = "INTERWEAVE_TEST_MOVE_RACE";

pub(crate) fn hooked_binary() -> PathBuf {
    let bin = std::env::var_os(HOOKED).map_or_else(
        || {
            panic!(
                "{HOOKED} is not set: build the hooked client with `cargo build \
                 -p interweave-human-desktop --features test-hooks --target-dir \
                 target/hooked` and name target/hooked/debug/human-desktop"
            )
        },
        PathBuf::from,
    );
    assert!(bin.is_file(), "{HOOKED} names {}, no file", bin.display());
    bin
}

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// Wait for the hook's line for `race`; a line saying it wrote nothing
/// fails the run as set up wrong.
async fn until_raced(race: &str, log: &dyn Fn() -> String) {
    let said = format!("human-desktop: test-hooks: move race {race}: ");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let now = log();
        if let Some(line) = now.lines().find(|l| l.starts_with(&said)) {
            assert!(
                !line.contains(": nothing: "),
                "the run is set up wrong, not passed: {line}"
            );
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the hook never acted\n{now}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let element = window.until(what, &found, log).await;
        if window.focused_now(&element).await == Some(true) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "focus never reached {what}\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What a run does once the dialog has raced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Escape in the picker.
    Cancel,
    /// Enter on the first row, then Move.
    Move,
    /// Move, the confirmation already shown.
    Press,
}

/// Where focus must land, and what the store must hold after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// B's row's Open conversation.
    Open,
    /// B's route's menu button.
    Menu,
    /// Ada's page's title.
    Title,
}

/// One run: Ada holding B's route (and `x`'s when `two`), Cee on her own
/// `PeerId` the one eligible contact; the hooked client started with
/// `race`; Move opened on B's route; at the confirmation when
/// `confirm_first`, else at the picker, the hook's line waited for; then
/// `then`, and focus waited for at `focus`. With Move pressed,
/// `MoveRouteNotMoved` is shown and announced, with no Undo, and the
/// store holds no contact with two routes of one `PeerId`.
async fn run(race: &str, two: bool, confirm_first: bool, then: Then, focus: Focus) {
    let binary = hooked_binary();
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    let (x, y): (TransportIdentity, TransportIdentity) = (
        interweave_test_support::e2e::stranger(),
        interweave_test_support::e2e::stranger(),
    );
    let ada_routes = if two {
        vec![(b.clone(), human()), (x, human())]
    } else {
        vec![(b.clone(), human())]
    };
    let _ = seed(
        &world.a,
        &[("Ada", &ada_routes[..]), ("Cee", &[(y, human())])],
    );

    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start_binary_env(&binary, &world.a, &[], &[(RACE, race)]);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();
    let mut heard = window.announcements().await;

    crate::moving::open_ada(&window, &log).await;
    open_move(&window, &b, &log).await;
    until_focused(&window, "Cee's row", row_of("Cee"), &log).await;
    if confirm_first {
        Hand::new().key(RETURN);
        until_focused(
            &window,
            "the confirmation's Cancel",
            |e: &Element| e.role == "button" && e.name == text(UiText::Cancel),
            &log,
        )
        .await;
    }
    until_raced(race, &log).await;
    // The picker keeps its row whatever the hook did.
    match then {
        Then::Cancel => {
            Hand::new().key(ESCAPE);
        }
        Then::Move | Then::Press => {
            if then == Then::Move {
                Hand::new().key(RETURN);
            }
            let control = window
                .until(
                    "Move",
                    |e: &Element| e.role == "button" && e.name == text(UiText::Move),
                    &log,
                )
                .await;
            window.activate(&control, "click").await;
            let not_moved = text(UiText::MoveRouteNotMoved);
            window
                .until(
                    "MoveRouteNotMoved",
                    move |e: &Element| e.name == not_moved,
                    &log,
                )
                .await;
            heard.until(not_moved, &log).await;
            assert!(
                !window
                    .read()
                    .await
                    .iter()
                    .any(|e| e.role == "button" && e.name == text(UiText::Undo)),
                "no Undo: nothing moved"
            );
        }
    }
    let route = plain(&fill(
        text(UiText::DirectTitle),
        &[
            ("peer", &short_peer(b.as_str())),
            ("route", human().as_str()),
        ],
    ));
    match focus {
        Focus::Open => {
            until_focused(
                &window,
                "B's row's Open conversation",
                move |e: &Element| {
                    e.role == "button"
                        && e.name == text(UiText::OpenConversation)
                        && plain(&e.description) == route
                },
                &log,
            )
            .await;
        }
        Focus::Menu => until_focused(&window, "B's menu button", menu_of(&b), &log).await,
        Focus::Title => {
            until_focused(
                &window,
                "Ada's page title",
                |e: &Element| (e.role == "label" || e.role == "text") && plain(&e.name) == "Ada",
                &log,
            )
            .await;
        }
    }
    let routes = all_routes(&world.a);
    for (contact, peer) in &routes {
        assert_eq!(
            routes
                .iter()
                .filter(|(c, p)| c == contact && p == peer)
                .count(),
            1,
            "one route per PeerId: {routes:?}"
        );
    }
    drop(window);
    let _ = client.terminate();
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
    assert!(
        world.b_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
}

/// F33's first run: the one eligible target deleted as the picker opens,
/// then Escape: Ada's menu would hold nothing now, so focus goes to B's
/// row's Open conversation.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_only_target_deleted_under_the_picker_then_cancel() {
    run(
        "delete-only-target",
        false,
        false,
        Then::Cancel,
        Focus::Open,
    )
    .await;
}

/// Acceptance 18: the deleted contact stays listed; Move to it moves
/// nothing and says `MoveRouteNotMoved`, with no Undo.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_only_target_deleted_under_the_picker_then_move() {
    run("delete-only-target", false, false, Then::Move, Focus::Open).await;
}

/// F33's second run: on a contact with two routes, the chosen contact
/// deleted while the confirmation shows, then Move: `MoveRouteNotMoved`,
/// announced, focus on B's menu button, which keeps Remove.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_chosen_contact_deleted_under_the_confirmation() {
    run("delete-chosen", true, true, Then::Press, Focus::Menu).await;
}

/// F33's third run: the route removed from Ada while the confirmation
/// shows, then Move: `MoveRouteNotMoved`, focus on the page's title.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_route_removed_under_the_confirmation() {
    run("remove-route", true, true, Then::Press, Focus::Title).await;
}

/// Acceptance 18: Ada's other route removed while a confirmation without
/// `MoveRouteLast` shows; Move moves nothing and Ada is not deleted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_other_route_removed_under_the_confirmation() {
    run("remove-other-route", true, true, Then::Press, Focus::Menu).await;
}

/// Acceptance 18: on a contact with one route, the confirmation saying
/// `MoveRouteLast`, another contact's route moved under Ada; Move moves
/// nothing and Ada keeps both routes. Cee is chosen, so the route moved
/// in is the third contact's: none here but Cee -- set up with Dee.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the hooked client (INTERWEAVE_HOOKED_DESKTOP) and a display"]
async fn the_last_route_stops_being_last_under_the_confirmation() {
    run_with_dee().await;
}

/// [`the_last_route_stops_being_last_under_the_confirmation`]: Ada on B,
/// Cee and Dee each on a `PeerId` of their own; Cee chosen; the hook
/// moves Dee's route under Ada.
async fn run_with_dee() {
    let binary = hooked_binary();
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    let (y, z) = (
        interweave_test_support::e2e::stranger(),
        interweave_test_support::e2e::stranger(),
    );
    let ids = seed(
        &world.a,
        &[
            ("Ada", &[(b.clone(), human())]),
            ("Cee", &[(y, human())]),
            ("Dee", &[(z, human())]),
        ],
    );
    let bus = crate::a11y::Bus::connect().await;
    let race = "move-other-route-in";
    let mut client = app::start_binary_env(&binary, &world.a, &[], &[(RACE, race)]);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();
    crate::moving::open_ada(&window, &log).await;
    open_move(&window, &b, &log).await;
    until_focused(&window, "Cee's row", row_of("Cee"), &log).await;
    Hand::new().key(RETURN);
    until_raced(race, &log).await;
    let control = window
        .until(
            "Move",
            |e: &Element| e.role == "button" && e.name == text(UiText::Move),
            &log,
        )
        .await;
    window.activate(&control, "click").await;
    let not_moved = text(UiText::MoveRouteNotMoved);
    window
        .until(
            "MoveRouteNotMoved",
            move |e: &Element| e.name == not_moved,
            &log,
        )
        .await;
    let held = all_routes(&world.a)
        .iter()
        .filter(|(c, _)| *c == ids[0])
        .count();
    assert_eq!(held, 2, "Ada keeps both routes");
    drop(window);
    let _ = client.terminate();
    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
    assert!(
        world.b_daemon.terminate().await.success(),
        "{}",
        world.logs()
    );
}
