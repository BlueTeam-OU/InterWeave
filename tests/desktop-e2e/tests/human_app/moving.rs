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
//! removed route's conversation title (ui-model's title tests), Android,
//! a screen reader's own reading.
//!
//! Move in the window, from the shipped binary (identities design
//! section 10, acceptance 18, F33's half that changes nothing while a
//! dialog shows, F20): the picker's rows and note, a row chosen by Enter
//! asking nothing, Cancel and Escape ending the Move with focus on the
//! route's menu button, and a Move done landing on the moved-to
//! contact's page with its Undo writing the deleted source back. The
//! runs that change a contact or a route while a dialog shows need the
//! test build's hook and are `moving_races.rs`'s.

use std::time::Duration;

use interweave_human_store::{AcceptedCard, HumanStore, RouteMoved, StoreOptions};
use interweave_human_ui_model::{UiText, fill, placeholder_en, short_peer};
use interweave_local_client_api::TrustDirection;
use interweave_transport_api::{EndpointId, TransportIdentity};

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
pub(crate) async fn open_ada(window: &Window<'_>, log: &dyn Fn() -> String) {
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
    // The Undo is taken from the read that shows the snackbar: a read costs
    // seconds on a loaded host and the snackbar is up for 6 s, so a later
    // read for the Undo may find it gone. The focus and trust checks that
    // follow still run while the snackbar is up.
    let [_, undo] = &window
        .until_all(
            &[
                ("the snackbar's trusted form", &move |e: &Element| {
                    plain(&e.name) == said
                }),
                ("the snackbar's Undo", &|e: &Element| {
                    e.role == "button" && e.name == text(UiText::Undo)
                }),
            ],
            &log,
        )
        .await[..]
    else {
        unreachable!("one element per predicate")
    };
    until_focused(
        &window,
        "the other row's Open conversation (F14)",
        open_of(route_title(&other)),
        &log,
    )
    .await;
    assert_eq!(trust().await, trust_before, "trust is not touched");

    window.activate(undo, "click").await;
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

/// Contacts written in the app's store while the window is stopped, as
/// the store's own Accept and Move write them: each named contact
/// accepted on its first route, every further route accepted as a
/// contact of its own and moved under it. Each contact's id, in order.
pub(crate) fn seed(
    home: &Home,
    people: &[(&str, &[(TransportIdentity, EndpointId)])],
) -> Vec<String> {
    let mut store = HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store");
    let mut accept = |peer: &TransportIdentity, endpoint: &EndpointId, name: &str| {
        store
            .accept_card(
                &AcceptedCard {
                    peer,
                    endpoint,
                    name,
                    surname: None,
                    identity_key: [1; 32],
                    photo: None,
                },
                wall_ms(),
            )
            .expect("accepted")
            .contact_id
    };
    let mut ids = Vec::new();
    let mut moves = Vec::new();
    for (name, routes) in people {
        let id = accept(&routes[0].0, &routes[0].1, name);
        for (peer, endpoint) in &routes[1..] {
            let carrier = accept(peer, endpoint, "carrier");
            moves.push((carrier, peer.clone(), endpoint.clone(), id.clone()));
        }
        ids.push(id);
    }
    for (carrier, peer, endpoint, to) in moves {
        match store
            .move_route(&carrier, &peer, &endpoint, &to, Some(true))
            .expect("asked")
        {
            RouteMoved::Moved(_) => {}
            refused => panic!("the setup's Move: {refused:?}"),
        }
    }
    ids
}

/// Every route row of the app's store: its contact and its `PeerId`, in
/// order.
pub(crate) fn all_routes(home: &Home) -> Vec<(String, String)> {
    let conn = app_conn(home);
    let mut stmt = conn
        .prepare("SELECT contact_id, peer_id FROM contact_routes ORDER BY contact_id, peer_id")
        .expect("a select");
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("rows")
        .map(|r| r.expect("a row"))
        .collect()
}

/// The menu button of `peer`'s route row.
pub(crate) fn menu_of(peer: &TransportIdentity) -> impl Fn(&Element) -> bool + use<> {
    let menu = plain(&fill(
        text(UiText::RouteMenu),
        &[("routetitle", &route_title(peer))],
    ));
    move |e: &Element| e.role == "button" && plain(&e.name) == menu
}

/// Move to another contact chosen in `peer`'s route menu, which is
/// tabbed to as a keyboard person reaches it.
pub(crate) async fn open_move(
    window: &Window<'_>,
    peer: &TransportIdentity,
    log: &dyn Fn() -> String,
) {
    let button = crate::replacing_first::tab_to(window, menu_of(peer), log).await;
    window.activate(&button, "click").await;
    press(
        window,
        "Move to another contact",
        |e: &Element| e.role == "button" && e.name == text(UiText::MoveRoute),
        log,
    )
    .await;
}

/// A picker row or a page's title of the contact `name`.
pub(crate) fn row_of(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && plain(&e.name) == name
}

/// Identities design section 10, acceptance 18 and F33's half with
/// nothing changed under the dialog: on B's route, the picker lists Cee,
/// in place, and leaves Dee out -- Dee holds B's `PeerId` on another
/// route -- saying so under its title; focus opens on Cee's row; Enter
/// on it shows the confirmation, with focus on its Cancel and the store
/// unchanged; Cancel ends the Move with no picker and focus on B's menu
/// button; and Escape in the picker does the same.
/// Mutation: Escape in the picker unhandled (focus stays in the picker).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn moves_picker_lists_and_choosing_or_cancelling_changes_nothing() {
    use crate::display::{ESCAPE, Hand, RETURN};
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    let (x, y) = (
        interweave_test_support::e2e::stranger(),
        interweave_test_support::e2e::stranger(),
    );
    let second = interweave_test_support::endpoint_keys::endpoint_id("second");
    let _ = seed(
        &world.a,
        &[
            ("Ada", &[(b.clone(), human()), (x, human())]),
            ("Cee", &[(y, human())]),
            ("Dee", &[(b.clone(), second)]),
        ],
    );
    let before = all_routes(&world.a);

    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    open_ada(&window, &log).await;
    open_move(&window, &b, &log).await;
    window
        .until(
            "the picker's title",
            |e: &Element| e.name == text(UiText::MoveRoutePickerTitle),
            &log,
        )
        .await;
    window
        .until(
            "MoveRouteNoneSameDevice",
            |e: &Element| e.name == text(UiText::MoveRouteNoneSameDevice),
            &log,
        )
        .await;
    until_focused(&window, "Cee's row, first", row_of("Cee"), &log).await;
    assert!(
        !window
            .read()
            .await
            .iter()
            .any(|e| e.role == "button" && plain(&e.name) == "Dee"),
        "Dee left out"
    );
    Hand::new().key(RETURN);
    let said = plain(&fill(
        text(UiText::MoveRouteConfirm),
        &[
            ("name", "Ada"),
            ("other", "Cee"),
            ("peer", &short_peer(b.as_str())),
        ],
    ));
    window
        .until(
            "the confirmation",
            move |e: &Element| plain(&e.name) == said,
            &log,
        )
        .await;
    until_focused(
        &window,
        "the confirmation's Cancel",
        |e: &Element| e.role == "button" && e.name == text(UiText::Cancel),
        &log,
    )
    .await;
    assert_eq!(all_routes(&world.a), before, "choosing asks nothing");
    press(
        &window,
        "Cancel",
        |e: &Element| e.role == "button" && e.name == text(UiText::Cancel),
        &log,
    )
    .await;
    until_focused(&window, "B's menu button (F33)", menu_of(&b), &log).await;
    assert!(
        !window
            .read()
            .await
            .iter()
            .any(|e| e.name == text(UiText::MoveRoutePickerTitle)),
        "no picker after the confirmation's Cancel"
    );

    open_move(&window, &b, &log).await;
    until_focused(&window, "Cee's row again", row_of("Cee"), &log).await;
    Hand::new().key(ESCAPE);
    until_focused(&window, "B's menu button after Escape", menu_of(&b), &log).await;
    assert_eq!(all_routes(&world.a), before, "nothing moved");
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

/// Contact-cards design section 6.3, identities F20, cards section 9: B's
/// route is all Ada has; Move to Cee says so (`MoveRouteLast`), moves the
/// row and deletes Ada, opens Cee's page with focus on its title and
/// `ConfirmRouteMoved`; its Undo writes Ada back with B's route and its
/// key, focus on B's row's Open conversation on her page.
/// Mutation: the view not opening the moved-to contact's page.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_lands_on_the_target_page_and_its_undo_restores_the_source() {
    use crate::display::{Hand, RETURN};
    let _focus = display::exclusive().await;
    let mut world = two_daemons().await;
    let b = world.b_peer.clone();
    let y = interweave_test_support::e2e::stranger();
    let ids = seed(
        &world.a,
        &[("Ada", &[(b.clone(), human())]), ("Cee", &[(y, human())])],
    );
    let (ada, cee) = (ids[0].clone(), ids[1].clone());
    let before = all_routes(&world.a);
    let keyed = routes_of(&world.a, &ada);

    let bus = crate::a11y::Bus::connect().await;
    let mut client = app::start(&world.a);
    let binding = world.a.binding();
    until_lease(&binding, true, &client).await;
    until_seeded(&binding, &human(), &client).await;
    let pid = client.child.id();
    let window = bus.window_of(pid, || client.log()).await;
    display::focus(pid, &|| client.log()).await;
    let log = || client.log();

    open_ada(&window, &log).await;
    open_move(&window, &b, &log).await;
    until_focused(&window, "Cee's row", row_of("Cee"), &log).await;
    Hand::new().key(RETURN);
    let last = plain(&fill(text(UiText::MoveRouteLast), &[("name", "Ada")]));
    window
        .until(
            "MoveRouteLast",
            move |e: &Element| plain(&e.name) == last,
            &log,
        )
        .await;
    press(
        &window,
        "Move",
        |e: &Element| e.role == "button" && e.name == text(UiText::Move),
        &log,
    )
    .await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while all_routes(&world.a).iter().any(|(c, _)| *c == ada) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "never moved\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        all_routes(&world.a)
            .iter()
            .filter(|(c, _)| *c == cee)
            .count()
            == 2,
        "Cee holds both"
    );
    until_focused(
        &window,
        "Cee's page title (F20)",
        |e: &Element| (e.role == "label" || e.role == "text") && plain(&e.name) == "Cee",
        &log,
    )
    .await;
    let moved = plain(&fill(text(UiText::ConfirmRouteMoved), &[("other", "Cee")]));
    // The Undo comes from the read that shows the snackbar: a read costs
    // seconds on a loaded host and the snackbar is up for 6 s.
    let [_, undo] = &window
        .until_all(
            &[
                ("ConfirmRouteMoved", &move |e: &Element| {
                    plain(&e.name) == moved
                }),
                ("the snackbar's Undo", &|e: &Element| {
                    e.role == "button" && e.name == text(UiText::Undo)
                }),
            ],
            &log,
        )
        .await[..]
    else {
        unreachable!("one element per predicate")
    };
    window.activate(undo, "click").await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while all_routes(&world.a) != before {
        assert!(
            tokio::time::Instant::now() < deadline,
            "never undone: {:?}\n{}",
            all_routes(&world.a),
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(routes_of(&world.a, &ada), keyed, "with its key");
    until_focused(
        &window,
        "B's row's Open conversation on Ada's page",
        open_of(route_title(&b)),
        &log,
    )
    .await;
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
