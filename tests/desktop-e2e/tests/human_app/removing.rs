// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Remove and Make default in the shipped client against the shipped
//! daemon (design/2026-11-04-identities.md §7 and acceptance 13;
//! design/2026-10-21-contact-cards.md §5.2 and acceptance 25's Make
//! default runs; `human-client-ui.md` §13's Remove bullet; ADR-0061
//! decision 7), driven as a screen reader drives them, over AT-SPI: an
//! identity added to the daemon with a key the human store sealed, the
//! window started over it, its page reached from Your identities, and
//! what the daemon, the store and `endpoint-keys/` then hold.
//!
//! What this does NOT prove: a remove the daemon drops or applies late,
//! and a Remove taken up past its queue bound (they need a seam in the
//! shipped daemon or a command held in the window's queue;
//! `apps/human-desktop/tests/removing.rs` holds them headless), Android's
//! Remove, a screen reader's own reading.

use std::time::Duration;

use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_ui_model::{UiText, placeholder_en};
use interweave_local_client_api::{
    AdminCapability, AdminPort as _, EndpointAddChange, EndpointSource, TrustDirection,
};
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window};
use crate::common::{Daemon, Home, example, free_port, human, stranger};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as human_app, App, until_lease_of};
use crate::world::app_conn;

pub(crate) fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// How long a wait on the window or the daemon lasts.
const PATIENCE: Duration = Duration::from_secs(30);

/// The added identity's alias: its name until its card says another.
const ALIAS: &str = "zelinda";

/// A profile with its daemon serving and one identity added to it, as
/// the add form's Create leaves one: its key sealed by the human store at
/// `endpoint-keys/<id>.key` and added under its alias for the human
/// client. The window is not started.
pub(crate) async fn added() -> (Home, Daemon, EndpointId) {
    let home = Home::new("human-desktop");
    home.write_key();
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example("human-desktop.yaml", &stranger(), &listen, None));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    let id = identity_key::create(&home.paths, &FilesystemCustody)
        .expect("a key sealed")
        .endpoint()
        .clone();
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let change = admin
        .add_endpoint(
            interweave_profile_config::endpoint_key::key_file_name(&id),
            ALIAS.to_owned(),
            vec!["human-client".to_owned()],
        )
        .await
        .expect("admin.endpoints.add");
    assert_eq!(change, EndpointAddChange::Added(id.clone()), "added");
    (home, daemon, id)
}

/// The window started over `home`, both identities leased, given the
/// display's focus.
pub(crate) async fn window_up<'b>(
    bus: &'b Bus,
    home: &Home,
    id: &EndpointId,
    app: &App,
    log: &dyn Fn() -> String,
) -> Window<'b> {
    let binding = home.binding();
    until_lease_of(&binding, &human(), true, app).await;
    until_lease_of(&binding, id, true, app).await;
    let pid = app.child.id();
    let window = bus.window_of(pid, || app.log()).await;
    display::focus(pid, log).await;
    window
}

pub(crate) fn named(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.name == name
}

pub(crate) fn button(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && e.name == name
}

pub(crate) async fn press(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let control = window.until(what, found, log).await;
    window.activate(&control, "click").await;
}

/// App options, Your identities, then the row named `row`: that
/// identity's page, or the card editor for the identity in front.
pub(crate) async fn open_row(window: &Window<'_>, row: &'static str, log: &dyn Fn() -> String) {
    press(window, "App options", button(text(UiText::AppOptions)), log).await;
    press(
        window,
        "Your identities",
        named(text(UiText::IdentitiesTitle)),
        log,
    )
    .await;
    press(window, "the row", button(row), log).await;
    // The page's back arrow: an overflow left with no item is not drawn.
    window
        .until("the page", button(text(UiText::BackToIdentities)), log)
        .await;
}

/// The overflow's menu opened, `shown` in it.
pub(crate) async fn open_overflow(window: &Window<'_>, shown: UiText, log: &dyn Fn() -> String) {
    press(
        window,
        "the overflow button",
        button(text(UiText::IdentityOptions)),
        log,
    )
    .await;
    window
        .until("the overflow's menu", named(text(shown)), log)
        .await;
}

/// The daemon's view of `id`, `None` once it lists it no more.
async fn row_of(
    home: &Home,
    id: &EndpointId,
) -> Option<interweave_local_client_api::EndpointAdminView> {
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    admin
        .leases()
        .await
        .expect("admin.endpoints.list")
        .into_iter()
        .find(|r| &r.endpoint == id)
}

/// The endpoint the daemon names its default.
async fn default_of(home: &Home) -> Option<EndpointId> {
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    admin
        .leases()
        .await
        .expect("admin.endpoints.list")
        .into_iter()
        .find(|r| r.default)
        .map(|r| r.endpoint)
}

/// Wait until the daemon's default is `to`.
pub(crate) async fn until_default(home: &Home, to: &EndpointId, log: &dyn Fn() -> String) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while default_of(home).await.as_ref() != Some(to) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the daemon's default never became {}: {:?}\n{}",
            to.as_str(),
            default_of(home).await,
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// The rows the app's store holds under `id`, by table, found by the
/// column as Remove's delete names them: every table with a
/// `local_endpoint_id` column, the own card by its key, and the
/// last-front row naming it.
pub(crate) fn rows_under(home: &Home, id: &EndpointId) -> Vec<(String, i64)> {
    let conn = app_conn(home);
    let tables: Vec<String> = {
        let mut stmt = conn
            .prepare(
                "SELECT m.name FROM sqlite_master m
                  WHERE m.type = 'table'
                    AND EXISTS (SELECT 1 FROM pragma_table_info(m.name) p
                                 WHERE p.name = 'local_endpoint_id')
                  ORDER BY m.name",
            )
            .expect("prepare");
        stmt.query_map([], |r| r.get(0))
            .expect("query")
            .collect::<Result<_, _>>()
            .expect("names")
    };
    assert!(
        tables.iter().any(|t| t == "pending_outbound"),
        "the tables found by their column: {tables:?}"
    );
    let count = |sql: &str| -> i64 {
        conn.query_row(sql, [id.as_str()], |r| r.get(0))
            .expect("a count")
    };
    let mut counts: Vec<(String, i64)> = tables
        .iter()
        .map(|t| {
            (
                t.clone(),
                count(&format!(
                    "SELECT COUNT(*) FROM {t} WHERE local_endpoint_id = ?1"
                )),
            )
        })
        .collect();
    counts.push((
        "own_cards".to_owned(),
        count("SELECT COUNT(*) FROM own_cards WHERE endpoint_id = ?1"),
    ));
    counts.push((
        "settings last_front".to_owned(),
        count("SELECT COUNT(*) FROM settings WHERE value = ?1"),
    ));
    counts
}

pub(crate) fn total(rows: &[(String, i64)]) -> i64 {
    rows.iter().map(|(_, n)| n).sum()
}

/// A message to a peer that is not running, left pending under `id`
/// while the window is stopped, as its composer would have, through a
/// handle speaking as that identity (`world::seed_pending_to` writes the
/// first identity's).
fn seed_pending_under(home: &Home, id: &EndpointId) {
    use interweave_human_store::{HumanStore, NewOutbound, OutboundDestination, StoreOptions};
    use interweave_transport_api::{DirectDestination, MessageId};
    let store = HumanStore::open_profile(
        &home.paths,
        &interweave_human_store::key_custody::FilesystemCustody,
        &human(),
        StoreOptions::default(),
    )
    .expect("the app's store");
    let mut as_added = store.handle_speaking_as(id.clone());
    as_added
        .commit_pending_outbound(&NewOutbound {
            app_message_id: interweave_human_store::AppMessageId::parse(format!("{:032x}", 77))
                .expect("an id"),
            transport_message_id: MessageId::from_bytes(77u128.to_be_bytes()),
            destination: OutboundDestination::Direct(DirectDestination {
                peer: stranger(),
                endpoint: Some(human()),
            }),
            media_type: None,
            payload: b"never to be sent".to_vec(),
            created_at: crate::world::wall_ms(),
        })
        .expect("committed");
}

/// §13's Remove bullet and the stage's exit gate against the shipped
/// daemon: Remove pressed on an added identity's page, the dialog's
/// Remove confirmed. The daemon lists it no more and its trust set is
/// gone with it (`EndpointUnknown` both ways); its key file is gone; the
/// store holds no row under its id in any table, its pending message
/// among them, so it is never sent; no lease names it; the window says
/// `ConfirmIdentityRemoved`, and the first identity is still leased.
/// Mutation: the client never sending the remove (`Removal::poll` read as
/// done at once) -- the daemon still lists it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_takes_the_endpoint_its_trust_set_its_key_and_every_row() {
    let _focus = display::exclusive().await;
    let (home, mut daemon, id) = added().await;
    seed_pending_under(&home, &id);
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let log = || format!("{}\n{}", app.log(), daemon.log());
    let window = window_up(&bus, &home, &id, &app, &log).await;
    assert!(
        total(&rows_under(&home, &id)) > 0,
        "the premise: rows under it: {:?}",
        rows_under(&home, &id)
    );

    open_row(&window, ALIAS, &log).await;
    open_overflow(&window, UiText::RemoveIdentity, &log).await;
    press(
        &window,
        "Remove this identity",
        named(text(UiText::RemoveIdentity)),
        &log,
    )
    .await;
    press(
        &window,
        "the dialog's Remove",
        button(text(UiText::IdentityRemoveConfirm)),
        &log,
    )
    .await;
    let removed = format!("\u{2068}{ALIAS}\u{2069} removed");
    window
        .until(
            "ConfirmIdentityRemoved",
            |e: &Element| e.name == removed,
            &log,
        )
        .await;

    let deadline = tokio::time::Instant::now() + PATIENCE;
    while row_of(&home, &id).await.is_some() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the daemon still lists it\n{}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let binding = home.binding();
    until_lease_of(&binding, &id, false, &app).await;
    let trust = binding.admin_port(&[AdminCapability::Trust]).await;
    for direction in [TrustDirection::Inbound, TrustDirection::Outbound] {
        let set = trust.endpoint_trust(id.clone(), direction).await;
        assert_eq!(
            set.as_ref().err(),
            Some(&interweave_transport_api::TransportError::EndpointUnknown),
            "{direction:?}: {set:?}"
        );
    }
    drop(trust);
    assert!(
        !identity_key::key_path(&home.paths, &id).exists(),
        "the key file gone"
    );
    let rows = rows_under(&home, &id);
    assert_eq!(total(&rows), 0, "no row under its id: {rows:?}");
    let admin = binding.admin_port(&[AdminCapability::Endpoints]).await;
    let views = admin.leases().await.expect("admin.endpoints.list");
    assert!(
        views.iter().all(|v| v.source != EndpointSource::Added),
        "no added endpoint: {views:?}"
    );
    drop(admin);
    until_lease_of(&binding, &human(), true, &app).await;
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// Cards §5.2: Remove is never offered on the first identity, and never
/// on the default -- here made the default by another client while the
/// window runs, which the window learns at the list's opening, a moment
/// it reads the endpoint list at; the default's page says
/// `IdentityRemoveDefault` instead. The first identity's overflow offers
/// Make default, now that it is not the default, and no Remove. Mutation:
/// the desktop's roster built without `cleaning` -- the default the
/// window holds stays the start's, and Remove is offered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_is_offered_on_neither_the_first_nor_the_default() {
    let _focus = display::exclusive().await;
    let (home, mut daemon, id) = added().await;
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let log = || format!("{}\n{}", app.log(), daemon.log());
    let window = window_up(&bus, &home, &id, &app, &log).await;

    // Another client moves the default.
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    admin
        .set_default_endpoint(Some(id.clone()))
        .await
        .expect("admin.endpoints.set_default");
    drop(admin);
    until_default(&home, &id, &log).await;

    open_row(&window, ALIAS, &log).await;
    window
        .until(
            "IdentityRemoveDefault",
            named(text(UiText::IdentityRemoveDefault)),
            &log,
        )
        .await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(named(text(UiText::RemoveIdentity))),
        "no Remove on the default's page\n{}",
        crate::a11y::describe(&tree)
    );

    // The first identity: in front, its row opens the card editor.
    press(
        &window,
        "back",
        button(text(UiText::BackToIdentities)),
        &log,
    )
    .await;
    let first = window
        .until(
            "the first identity's row",
            |e: &Element| {
                e.role == "button"
                    && e.name != ALIAS
                    && e.description.contains(text(UiText::IdentityInFront))
            },
            &log,
        )
        .await;
    window.activate(&first, "click").await;
    open_overflow(&window, UiText::MakeDefault, &log).await;
    let tree = window.read().await;
    assert!(
        !tree.iter().any(named(text(UiText::RemoveIdentity))),
        "no Remove on the first identity\n{}",
        crate::a11y::describe(&tree)
    );

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// Acceptance 25's Make default, its first run, against the shipped
/// daemon: Make default on the added identity's page moves the daemon's
/// default to it and says `ConfirmDefaultSet` with Undo; Undo moves it
/// back to the first identity. Mutation: the Undo asking no change of
/// the default (ui-model's `undo_change` answering `Unchanged`) -- the
/// default stays the added one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn make_default_moves_the_daemons_default_and_undo_moves_it_back() {
    let _focus = display::exclusive().await;
    let (home, mut daemon, id) = added().await;
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let log = || format!("{}\n{}", app.log(), daemon.log());
    let window = window_up(&bus, &home, &id, &app, &log).await;
    assert_eq!(default_of(&home).await, Some(human()), "the premise");

    open_row(&window, ALIAS, &log).await;
    open_overflow(&window, UiText::MakeDefault, &log).await;
    press(
        &window,
        "Make default",
        named(text(UiText::MakeDefault)),
        &log,
    )
    .await;
    let set = format!("\u{2068}{ALIAS}\u{2069} is now your default identity");
    // The Undo comes from the read that shows the snackbar: a read costs
    // seconds on a loaded host and the snackbar is up for 6 s, so the
    // daemon wait below must not come between seeing it and pressing it
    // by way of another read.
    let [_, undo] = &window
        .until_all(
            &[
                ("ConfirmDefaultSet", &|e: &Element| e.name == set),
                ("Undo", &|e: &Element| {
                    e.role == "button" && e.name == text(UiText::Undo)
                }),
            ],
            &log,
        )
        .await[..]
    else {
        unreachable!("one element per predicate")
    };
    until_default(&home, &id, &log).await;

    window.activate(undo, "click").await;
    until_default(&home, &human(), &log).await;

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
