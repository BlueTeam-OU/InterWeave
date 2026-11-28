// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Add an identity in the shipped client against the shipped daemon
//! (design/2026-11-04-identities.md §6.2; plan §30 PR 3 commit 15),
//! driven as a screen reader drives it, over AT-SPI, with the Name typed
//! on the test display's keyboard: the form reached from Your card's
//! overflow with one identity held, Create, and what the daemon, the
//! store and `endpoint-keys/` then hold. The first case is the first
//! that drives the daemon's add with a key the human store sealed.
//!
//! What this does NOT prove: Android's Create, a photo on the form, the
//! list's Add with two or more held (`ui-slint`'s and `human-desktop`'s
//! tests hold those halves), a screen reader's own reading.

use std::os::unix::fs::PermissionsExt as _;
use std::time::Duration;

use interweave_human_store::identity_key;
use interweave_human_ui_model::{UiText, placeholder_en};
use interweave_local_client_api::{AdminCapability, AdminPort as _, TrustDirection};
use interweave_transport_api::EndpointId;

use crate::a11y::{Bus, Element, Window};
use crate::common::{Daemon, Home, example, free_port, human, stranger};
use crate::display;
use crate::harness::AdminOpen as _;
use crate::harness::{self as human_app, identity_set, trust_admin, until_lease_of};
use crate::world::app_conn;

fn text(key: UiText) -> &'static str {
    placeholder_en::text(key)
}

/// A profile with its daemon serving and the client leased on the first
/// identity, its window on the bus and given the display's focus.
async fn started() -> (Home, Daemon) {
    let home = Home::new("human-desktop");
    home.write_key();
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example("human-desktop.yaml", &stranger(), &listen, None));
    let mut daemon = home.start(&[]);
    daemon.serving(&home).await;
    (home, daemon)
}

fn button(name: &'static str) -> impl Fn(&Element) -> bool {
    move |e: &Element| e.role == "button" && e.name == name
}

/// Your card, its overflow, Add another identity: the form, its Name
/// focused (F5), and the name typed on the keyboard.
async fn open_form(window: &Window<'_>, pid: u32, name: &str, log: &dyn Fn() -> String) {
    // The window holds the display's focus before anything is opened, as
    // a person's window does, so focus inside it is reported and the keys
    // typed reach it: the window gaining the focus later moves the focus
    // inside it (seen here as F5 lost when the display's focus came after
    // the form opened).
    display::focus(pid, log).await;
    until_focused(window, "the window focused", |e| e.role == "frame", log).await;
    for label in [
        text(UiText::AppOptions),
        text(UiText::OwnCardTitle),
        text(UiText::IdentityOptions),
        text(UiText::AddAnotherIdentity),
    ] {
        let control = window.until(label, button(label), log).await;
        window.activate(&control, "click").await;
    }
    let is_name = |e: &Element| e.name == text(UiText::CardName);
    until_focused(window, "F5: the Name field focused", is_name, log).await;
    let hand = display::Hand::new();
    for c in name.chars() {
        hand.key(u32::from(c));
    }
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let field = window.until("the Name field", is_name, log).await;
        if window.text_of(&field).await == name {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the name typed: {:?}\n{}",
            window.text_of(&field).await,
            log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// How long a wait on the window lasts.
const PATIENCE: Duration = Duration::from_secs(30);

/// Wait until the element `found` accepts holds the focus, reading the
/// tree again each time: an element read earlier can be gone from the
/// live tree by the next ask.
async fn until_focused(
    window: &Window<'_>,
    what: &str,
    found: impl Fn(&Element) -> bool,
    log: &dyn Fn() -> String,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let tree = window.read().await;
        if let Some(element) = tree.iter().find(|e| found(e))
            && window.focused_now(element).await == Some(true)
        {
            return;
        }
        if tokio::time::Instant::now() >= deadline {
            let mut holding = Vec::new();
            for e in &tree {
                if window.focused_now(e).await == Some(true) {
                    holding.push(format!("{} {:?}", e.role, e.name));
                }
            }
            panic!(
                "{what}, never; focused: {holding:?}\n{}\n{}",
                crate::a11y::describe(&tree),
                log()
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Create offered: its seed answered, read as Create.
async fn create(window: &Window<'_>, log: &dyn Fn() -> String) {
    let create = window
        .until("Create offered", button(text(UiText::CreateIdentity)), log)
        .await;
    window.activate(&create, "click").await;
}

/// The one endpoint the daemon lists as added.
async fn added_row(home: &Home) -> interweave_local_client_api::EndpointAdminView {
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let rows = admin.leases().await.expect("admin.endpoints.list");
    // The example profile authors an agent's endpoint beside the human
    // one: only an added entry is the form's.
    let mut added: Vec<_> = rows
        .into_iter()
        .filter(|r| r.source == interweave_local_client_api::EndpointSource::Added)
        .collect();
    assert_eq!(added.len(), 1, "one endpoint added: {added:?}");
    added.remove(0)
}

fn pending_records(home: &Home) -> usize {
    crate::world::rows(home, "pending_adds")
}

/// The name on `id`'s own card in the store, read-only. The name and not
/// the row: an identity's session gives it a card named by its id when it
/// starts with none (seen here with the form's write skipped), so a row
/// alone says nothing of the form's card.
fn card_name(home: &Home, id: &EndpointId) -> Option<String> {
    use rusqlite::OptionalExtension as _;
    app_conn(home)
        .query_row(
            "SELECT name FROM own_cards WHERE endpoint_id = ?1",
            [id.as_str()],
            |r| r.get(0),
        )
        .optional()
        .expect("the card reads")
}

/// Acceptance 7 against the shipped daemon: the form reached from Your
/// card's overflow; after Done the daemon lists one added endpoint,
/// unadvertised and leased, its own trust set empty both ways; the store
/// holds its card and no pending-add record; its key file is at
/// `endpoint-keys/<id>.key`, mode 0600; the first identity is still
/// leased, and the new row has focus (F6). Mutations: the card's write
/// skipped; the hold skipped -- no lease.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_makes_one_unadvertised_identity_with_an_empty_trust_set_and_its_card() {
    let _focus = display::exclusive().await;
    let (home, mut daemon) = started().await;
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let binding = home.binding();
    until_lease_of(&binding, &human(), true, &app).await;
    let pid = app.child.id();
    let window = bus.window_of(pid, || app.log()).await;
    let log = || format!("{}\n{}", app.log(), daemon.log());

    open_form(&window, pid, "zelinda", &log).await;
    create(&window, &log).await;
    until_focused(
        &window,
        "F6: the new row in Your identities focused",
        |e| e.role == "button" && e.name == "zelinda",
        &log,
    )
    .await;

    let added = added_row(&home).await;
    let id = added.endpoint.clone();
    assert!(!added.advertise, "unadvertised: {added:?}");
    assert_eq!(added.alias.as_deref(), Some("zelinda"));
    until_lease_of(&binding, &id, true, &app).await;
    until_lease_of(&binding, &human(), true, &app).await;
    let trust = trust_admin(&binding).await;
    for direction in [TrustDirection::Inbound, TrustDirection::Outbound] {
        let set = identity_set(&trust, &id, direction).await;
        assert!(set.allowed.is_empty(), "{direction:?}: {set:?}");
    }
    drop(trust);
    assert_eq!(
        card_name(&home, &id).as_deref(),
        Some("zelinda"),
        "its card"
    );
    assert_eq!(pending_records(&home), 0, "no record");
    let key = identity_key::key_path(&home.paths, &id);
    assert_eq!(
        key.file_name().and_then(|n| n.to_str()),
        Some(format!("{}.key", id.as_str()).as_str())
    );
    let mode = std::fs::metadata(&key)
        .expect("the key file")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "{}", key.display());

    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}

/// The daemon continued, whatever the case comes to: a stopped daemon
/// left behind would hold its profile and never end. Dropped before the
/// daemon's own handle, which kills it.
struct Continued(u32);

impl Drop for Continued {
    fn drop(&mut self) {
        let _ = std::process::Command::new("kill")
            .args(["-CONT", &self.0.to_string()])
            .status();
    }
}

/// How long Create waits on a daemon stopped before it, and a margin.
/// Each connection the Create opens -- the list before the add, then the
/// add's own -- ends at ipc-client's hello wait, twice `HELLO_TIMEOUT`,
/// so the add is never sent; the margin covers the turns between.
fn refused_within() -> Duration {
    interweave_ipc_protocol::HELLO_TIMEOUT * 2 * 2 + Duration::from_secs(10)
}

/// The daemon stopped before Create, its socket still open: no
/// connection the Create opens is answered, so the add is never sent
/// and nothing is created (`identity_add.rs`,
/// `an_add_whose_connection_did_not_open_was_not_sent`).
/// `IdentityAddFailed` takes the focus within the hello waits, not the
/// add's own wait; the form keeps its key and record while it is open,
/// for its Create again; its leaving, still stopped, deletes both, and
/// with the daemon continued a list answers with no added endpoint and
/// the first identity still leased. What a daemon stopped after the add
/// was received does -- `IdentityAddUnknown`, the key and record kept --
/// is proved headless (`apps/human-desktop/tests/adding.rs`) and carried
/// for the real daemon: it needs a daemon seam that stops between an
/// add's receipt and its answer. Mutation: a `NotSent` add read as one
/// that ended unknown -- `IdentityAddFailed` never shown, and the key
/// and record kept at the leaving.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_with_the_daemon_stopped_is_refused_and_leaves_no_key_record_or_endpoint() {
    let _focus = display::exclusive().await;
    let (home, mut daemon) = started().await;
    let bus = Bus::connect().await;
    let mut app = human_app::start(&home);
    let binding = home.binding();
    until_lease_of(&binding, &human(), true, &app).await;
    let pid = app.child.id();
    let window = bus.window_of(pid, || app.log()).await;
    let log = || format!("{}\n{}", app.log(), daemon.log());

    open_form(&window, pid, "zelinda", &log).await;
    window
        .until("Create offered", button(text(UiText::CreateIdentity)), &log)
        .await;
    let continued = Continued(daemon.child.id());
    human_app::stop(daemon.child.id());
    create(&window, &log).await;
    let asked = tokio::time::Instant::now();
    let is_failed = |e: &Element| e.name == text(UiText::IdentityAddFailed);
    let deadline = asked + refused_within();
    loop {
        let tree = window.read().await;
        if tree.iter().any(is_failed) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "IdentityAddFailed not shown within {:?}: {}\n{}",
            refused_within(),
            crate::a11y::describe(&tree),
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    until_focused(&window, "IdentityAddFailed focused", is_failed, &log).await;
    let sealed = identity_key::sealed(&home.paths).expect("the keys");
    assert_eq!(sealed.len(), 1, "the open form keeps its key");
    assert_eq!(pending_records(&home), 1, "and its record");

    let back = window
        .until("the back arrow", button(text(UiText::BackToCard)), &log)
        .await;
    window.activate(&back, "click").await;
    let discard = window
        .until(
            "Close without saving",
            button(text(UiText::DiscardChanges)),
            &log,
        )
        .await;
    window.activate(&discard, "click").await;
    window
        .until(
            "the card editor",
            button(text(UiText::IdentityOptions)),
            &log,
        )
        .await;
    // Still stopped: the leaving deletes both, needing no daemon.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while identity_key::key_path(&home.paths, &sealed[0]).exists() || pending_records(&home) != 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the leaving deletes the key and the record: {}",
            log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert!(
        identity_key::sealed(&home.paths)
            .expect("the keys")
            .is_empty(),
        "no key of any new id"
    );

    drop(continued);
    let admin = home
        .binding()
        .admin_port(&[AdminCapability::Endpoints])
        .await;
    let rows = admin.leases().await.expect("admin.endpoints.list");
    assert!(
        rows.iter()
            .all(|r| r.source != interweave_local_client_api::EndpointSource::Added),
        "nothing added: {rows:?}"
    );
    drop(admin);
    until_lease_of(&binding, &human(), true, &app).await;
    assert!(app.running(), "{}", app.report());
    assert!(app.terminate().success(), "{}", app.log());
    assert!(daemon.terminate().await.success(), "{}", daemon.log());
}
