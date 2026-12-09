// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Remove from this contact in the shipped client against the shipped
//! daemon (design/2026-11-04-identities.md §10, acceptance 19; plan §30
//! step 2), driven as a screen reader drives it, over AT-SPI: a contact
//! holding two routes -- written while the window is stopped by the
//! store's own Accept and Move -- reached from App options and Contacts,
//! one route removed through its menu, and what the store and the
//! daemon then hold.
//!
//! What this does NOT prove: the snackbar's four plain runs (the trust
//! list held back, its read failed, a revoke or a trust held unfinished:
//! they need seams in the window, and ui-model's
//! `removes_snackbar_says_still_trusted_only_on_a_read_list_holding_the_peer_with_no_change_unfinished`
//! holds the rule), a Remove or an Undo the store refuses (app-core's
//! `a_refused_route_undo_or_remove_writes_nothing`), the Undo withdrawn
//! on its three events (app-core's
//! `a_removed_routes_undo_is_withdrawn_on_each_of_its_three_events`), the
//! removed route's conversation title (ui-model's title tests), Move in
//! the window, which is not built yet, Android, a screen reader's own
//! reading.

use std::time::Duration;

use interweave_human_store::{AcceptedCard, HumanStore, RouteMoved, StoreOptions};
use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};
use interweave_local_client_api::TrustDirection;
use interweave_transport_api::TransportIdentity;

use crate::a11y::{Element, Window};
use crate::common::{Home, PATIENCE, human};
use crate::display;
use crate::harness::{self as app, identity_set, trust_admin, until_lease, until_seeded};
use crate::world::{app_conn, two_daemons, wall_ms};

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// A second peer of the contact's: a `PeerId` no daemon of the case runs,
/// sorting before B's when `first`, else after it. B's key is made anew
/// each run, so a fixed `PeerId` would put the two rows in either order
/// by chance; the page lists a contact's routes in `PeerId` order, and
/// focus after a Remove and its Undo is checked with the removed row
/// standing first and last.
fn other_than(b: &TransportIdentity, first: bool) -> TransportIdentity {
    loop {
        let other = interweave_test_support::e2e::stranger();
        if (other.as_str() < b.as_str()) == first {
            return other;
        }
    }
}

/// `s` without the first-strong isolates a view puts around a name.
fn plain(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

/// A route row's own text: the short `PeerId` and the route.
fn route_title(peer: &TransportIdentity) -> String {
    fill(
        text(UiText::DirectTitle),
        &[
            ("peer", &short_peer(peer.as_str())),
            ("route", human().as_str()),
        ],
    )
}

/// Ada, holding B's route (key `[1; 32]`) and one of `other` (key
/// `[2; 32]`), written in the app's store while the window is stopped:
/// Ada and Bea accepted, then Bea's route moved under Ada, which deletes
/// Bea. Ada's id.
fn seed_ada(home: &Home, b: &TransportIdentity, other: &TransportIdentity) -> String {
    let mut store = HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store");
    let mut accept = |peer: &TransportIdentity, name: &str, key: u8| {
        store
            .accept_card(
                &AcceptedCard {
                    peer,
                    endpoint: &human(),
                    name,
                    surname: None,
                    identity_key: [key; 32],
                    photo: None,
                },
                wall_ms(),
            )
            .expect("accepted")
            .contact_id
    };
    let ada = accept(b, "Ada", 1);
    let bea = accept(other, "Bea", 2);
    match store
        .move_route(&bea, other, &human(), &ada, Some(true))
        .expect("asked")
    {
        RouteMoved::Moved(moved) => assert!(moved.source_deleted(), "Bea goes"),
        refused => panic!("the setup's Move: {refused:?}"),
    }
    ada
}

/// Ada's routes in the app's store, read-only: each `PeerId` and its
/// recorded key, in `PeerId` order.
fn routes_of(home: &Home, contact: &str) -> Vec<(String, Option<Vec<u8>>)> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare(
            "SELECT peer_id, identity_key FROM contact_routes
              WHERE contact_id = ?1 ORDER BY peer_id",
        )
        .expect("a select");
    stmt.query_map([contact], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("rows")
        .map(|r| r.expect("a row"))
        .collect()
}

/// Wait until Ada's routes are `want`.
async fn until_routes(
    home: &Home,
    contact: &str,
    want: &[(String, Option<Vec<u8>>)],
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while routes_of(home, contact) != want {
        assert!(
            tokio::time::Instant::now() < deadline,
            "Ada's routes never became {want:?}: {:?}\n{}",
            routes_of(home, contact),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Wait until the element `found` accepts holds the keyboard focus.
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

/// A route row's Open conversation, by the row's text it describes.
fn open_of(title: String) -> impl Fn(&Element) -> bool {
    move |e: &Element| {
        e.role == "button"
            && e.name == text(UiText::OpenConversation)
            && plain(&e.description) == plain(&title)
    }
}

async fn press(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let control = window.until(what, found, log).await;
    window.activate(&control, "click").await;
}

/// Ada's page, from App options and Contacts.
async fn open_ada(window: &Window<'_>, log: &dyn Fn() -> String) {
    press(
        window,
        "App options",
        |e: &Element| e.role == "button" && e.name == text(UiText::AppOptions),
        log,
    )
    .await;
    press(
        window,
        "Contacts",
        |e: &Element| e.name == text(UiText::ContactsTitle) && !e.actions.is_empty(),
        log,
    )
    .await;
    press(
        window,
        "Ada's row",
        |e: &Element| e.role == "button" && plain(&e.name) == "Ada",
        log,
    )
    .await;
}

/// B's route removed from Ada through its row's menu.
async fn remove_b(window: &Window<'_>, b: &TransportIdentity, log: &dyn Fn() -> String) {
    let menu = plain(&fill(
        text(UiText::RouteMenu),
        &[("routetitle", &route_title(b))],
    ));
    // Tabbed to: standing last, B's row is below the page's scrolled view,
    // and the tree leaves out what is clipped until focus scrolls it in.
    let button = crate::replacing_first::tab_to(
        window,
        move |e: &Element| e.role == "button" && plain(&e.name) == menu,
        log,
    )
    .await;
    window.activate(&button, "click").await;
    press(
        window,
        "Remove from this contact",
        |e: &Element| e.role == "button" && e.name == text(UiText::RemoveRoute),
        log,
    )
    .await;
}

/// Acceptance 19 in the window: Remove from this contact takes B's route
/// and its key from Ada and leaves her other route; the snackbar says
/// the identity still trusts B, its list read and holding B; focus goes
/// to the other row's Open conversation (F14); trust is not touched;
/// Undo puts route and key back, focus on that route's Open conversation
/// (F15); and a kill inside the window leaves the route removed. Here
/// B's row stands first, so the other row's place changes as B's goes.
/// Mutation: the window's Remove sent as a delete of the whole contact.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_from_this_contact_and_its_undo() {
    remove_and_undo(false).await;
}

/// As above, B's row standing last.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_from_this_contact_and_its_undo_the_removed_row_last() {
    remove_and_undo(true).await;
}

/// The case above, the other route's row standing first when
/// `other_first`.
async fn remove_and_undo(other_first: bool) {
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    let other = other_than(&b, other_first);
    let ada = seed_ada(&world.a, &b, &other);
    let both = routes_of(&world.a, &ada);
    let mut seeded = vec![
        (b.as_str().to_owned(), Some(vec![1; 32])),
        (other.as_str().to_owned(), Some(vec![2; 32])),
    ];
    seeded.sort();
    assert_eq!(both, seeded, "the setup");
    let other_only = vec![(other.as_str().to_owned(), Some(vec![2; 32]))];

    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let trust = || async {
        let admin = trust_admin(&world.a.binding()).await;
        (
            identity_set(&admin, &human(), TrustDirection::Inbound).await,
            identity_set(&admin, &human(), TrustDirection::Outbound).await,
        )
    };
    let trust_before = trust().await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    open_ada(&window, &log).await;
    // The page's trust read answered: B's row says Trusted.
    window
        .until(
            "a route row's trust word",
            |e: &Element| e.name == text(UiText::ContactRouteTrusted),
            &log,
        )
        .await;
    remove_b(&window, &b, &log).await;
    until_routes(&world.a, &ada, &other_only, &log).await;
    let said = plain(&fill(
        text(UiText::ConfirmRouteRemovedTrusted),
        &[("contact", "Ada"), ("peer", &short_peer(b.as_str()))],
    ));
    window
        .until(
            "the snackbar's trusted form",
            move |e: &Element| plain(&e.name) == said,
            &log,
        )
        .await;
    until_focused(
        &window,
        "the other row's Open conversation (F14)",
        open_of(route_title(&other)),
        &log,
    )
    .await;
    assert_eq!(trust().await, trust_before, "trust is not touched");

    press(
        &window,
        "the snackbar's Undo",
        |e: &Element| e.role == "button" && e.name == text(UiText::Undo),
        &log,
    )
    .await;
    until_routes(&world.a, &ada, &both, &log).await;
    until_focused(
        &window,
        "B's row's Open conversation (F15)",
        open_of(route_title(&b)),
        &log,
    )
    .await;

    // Removed again, then killed inside the snackbar's window.
    remove_b(&window, &b, &log).await;
    until_routes(&world.a, &ada, &other_only, &log).await;
    drop(window);
    let _ = client.kill();
    assert_eq!(
        routes_of(&world.a, &ada),
        other_only,
        "the route stays removed"
    );
    assert_eq!(trust().await, trust_before, "trust is not touched");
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
