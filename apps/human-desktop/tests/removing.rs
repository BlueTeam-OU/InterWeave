// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window carries Remove, Make default, Turn off and Turn on,
//! headless (`design/2026-11-04-identities.md` §7 and its acceptance 13,
//! 13a and 14; `design/2026-10-21-contact-cards.md` §5.2 and acceptance
//! 25's Make default runs; ADR-0061 decision 7): the person's presses on
//! an identity's page, by accessible name in the headless view, cross the
//! model side and the real facade thread to the roster, and what it
//! tells lands on the page, the dialog and the list; what the window logs
//! of them is a class, never an id, an alias or a name; and a Remove
//! writes no "session closed" line. A desk also starts with the first
//! identity off and an added one on (`human-client-ui.md` §13).
//!
//! Over the fake network with a real store on disk, a real
//! `endpoint-keys/` under a private directory and the real facade thread;
//! the endpoint list, the remove and the default's change answered by a
//! port scripted beside the fake's own, which has no remove. A remove the
//! script answers by a dropped connection stands for one the daemon
//! dropped before or after applying it: the list read back says which.
//!
//! What this does NOT prove: the daemon's remove and default
//! (`crates/transport/composition`'s; desktop-e2e `removing.rs` drives
//! them against the shipped daemon), a real window, a screen reader.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
//! or generated into a temporary directory).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use interweave_human_app_core::{
    AddFactory, CHANGE_QUEUE_WAIT_MS, Opener, Roster, RosterConfig, Surface,
};
use interweave_human_desktop::app::{App, SlintSurface};
use interweave_human_desktop::facade_thread::{FacadeFault, FacadeThread};
use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{HumanStore, OwnCard, StoreOptions};
use interweave_human_ui_model::{
    AddIntent, IdentityIntent, IdentityKey, IdentityState, RuntimeHost, TrustInput, UiModel,
    UiText, ViewEvent, WindowEvent, placeholder_en,
};
use interweave_human_ui_slint::{CardsPage, View};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAddChange, EndpointAdminView,
    EndpointRemoveChange, EndpointRemoveRefusal, EndpointTrustView, Generation, LocalAdminPort,
    TrustAdminView, TrustChange, TrustDirection, TrustSeed,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_config::TrustBoundary;
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};
use slint::ComponentHandle as _;
use slint::Model as _;

/// The first identity: its id is planted in the log check.
fn human() -> EndpointId {
    endpoint_id("removing-first-human")
}

/// The alias and the card's name of the identity removed: planted.
const ALIAS: &str = "ottavina";
const CARD_NAME: &str = "Brunilde";
const CARD_SURNAME: &str = "Quarantotti";
/// The other added identity's alias.
const OTHER_ALIAS: &str = "carla";

fn node(endpoints: &[EndpointId]) -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer"),
        endpoints: endpoints
            .iter()
            .map(|e| FakeEndpoint::open(e.clone(), false))
            .collect(),
        default_endpoint: endpoints.first().cloned(),
        queue_bound: 16,
    }
}

struct NoLinks;

impl Opener for NoLinks {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

/// How the script answers the next remove.
#[derive(Debug, Clone, Copy)]
enum RemoveAnswer {
    /// Removed: the list lacks the id from then on.
    Removed,
    /// Refused, nothing written.
    Refused(EndpointRemoveRefusal),
    /// The connection dropped before the remove was applied: the list
    /// still names the id.
    DroppedBefore,
    /// The connection dropped after the remove was applied: the list
    /// lacks the id.
    DroppedAfter,
}

/// What the scripted admin answers and what it was asked.
#[derive(Default)]
struct Script {
    /// The next removes' answers; past them, [`RemoveAnswer::Removed`].
    removes: VecDeque<RemoveAnswer>,
    /// Each endpoint a remove was asked for, in order.
    removed: Vec<EndpointId>,
    /// Endpoints the list no longer names: removed, or applied late.
    gone: BTreeSet<EndpointId>,
    /// Every list fails while set.
    lists_fail: bool,
    /// The next default changes' answers; past them, the fake's.
    defaults: VecDeque<Result<(), TransportError>>,
    /// Each default asked, in order.
    defaults_asked: Vec<Option<EndpointId>>,
    /// The next trust connection's opening holds the thread that polls
    /// it this long: a command ahead of an identity act in the facade's
    /// queue that takes the facade thread itself.
    trust_hold: Option<Duration>,
}

/// The fake's admin connections, with the list, the remove and the
/// default's change scripted, and every other call the fake's.
#[derive(Clone)]
struct Admins(FakeNode, Arc<Mutex<Script>>);

impl Admins {
    fn of(node: FakeNode) -> Self {
        Self(node, Arc::new(Mutex::new(Script::default())))
    }

    fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        self.1.lock().expect("the script")
    }
}

struct Port(<FakeNode as AdminBinding>::Admin, Arc<Mutex<Script>>);

impl AdminBinding for Admins {
    type Admin = Port;

    async fn admin(&self, capabilities: BTreeSet<AdminCapability>) -> Result<Port, TransportError> {
        let hold = if capabilities.contains(&AdminCapability::Trust) {
            self.script().trust_hold.take()
        } else {
            None
        };
        if let Some(hold) = hold {
            // A blocking sleep, not an awaited one: the facade polls a
            // trust read and never awaits it, so a connection that is
            // merely slow to answer holds no command behind it any more
            // (app-core's `tests/silent_settings.rs`). What delays the
            // queue here is a call that takes the thread itself.
            std::thread::sleep(hold);
        }
        Ok(Port(self.0.admin(capabilities).await?, Arc::clone(&self.1)))
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.0.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        self.0.status().await
    }
    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        let (fails, gone) = {
            let script = self.1.lock().expect("the script");
            (script.lists_fail, script.gone.clone())
        };
        if fails {
            return Err(TransportError::BackendUnavailable);
        }
        let mut views = self.0.leases().await?;
        views.retain(|v| !gone.contains(&v.endpoint));
        Ok(views)
    }
    fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        self.0.add_endpoint(key, alias, allowed_client_kinds)
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        let mut script = self.1.lock().expect("the script");
        script.removed.push(endpoint.clone());
        let answer = script.removes.pop_front().unwrap_or(RemoveAnswer::Removed);
        let applied = matches!(answer, RemoveAnswer::Removed | RemoveAnswer::DroppedAfter);
        if applied {
            script.gone.insert(endpoint);
        }
        std::future::ready(match answer {
            RemoveAnswer::Removed => Ok(EndpointRemoveChange::Removed {
                revoked_epoch: None,
            }),
            RemoveAnswer::Refused(reason) => Ok(EndpointRemoveChange::Refused {
                reason,
                detail: String::new(),
            }),
            RemoveAnswer::DroppedBefore | RemoveAnswer::DroppedAfter => {
                Err(TransportError::BackendUnavailable)
            }
        })
    }
    async fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> Result<(), TransportError> {
        self.0.set_endpoint_advertise(endpoint, advertise).await
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        self.0.seed_endpoint_trust(endpoint).await
    }
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> Result<EndpointTrustView, TransportError> {
        self.0.endpoint_trust(endpoint, direction).await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.0.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        self.0.set_endpoint_enabled(endpoint, enabled).await
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        let scripted = {
            let mut script = self.1.lock().expect("the script");
            script.defaults_asked.push(endpoint.clone());
            script.defaults.pop_front()
        };
        match scripted {
            Some(answer) => answer,
            None => self.0.set_default_endpoint(endpoint).await,
        }
    }
    async fn trust(&self) -> Result<TrustAdminView, TransportError> {
        self.0.trust().await
    }
    async fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.0.set_trust(peer, allowed).await
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.0.shutdown(grace).await
    }
}

thread_local! {
    /// The view events a test raises as the person would: taken after the
    /// view's own.
    static RAISED: RefCell<Vec<ViewEvent>> = const { RefCell::new(Vec::new()) };
    /// The lines this test's thread wrote: the pump runs on it, and each
    /// `#[test]` has a thread of its own.
    static LINES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(line: &str) {
    LINES.with(|lines| lines.borrow_mut().push(line.to_owned()));
}

fn lines() -> Vec<String> {
    LINES.with(|lines| lines.borrow().clone())
}

/// Whether a line starting with `class` was written: by its start, so a
/// wait does not hang on a line that says more than its class, which the
/// log check names instead.
fn logged(class: &str) -> bool {
    lines().iter().any(|l| l.starts_with(class))
}

/// The real view, and the events a test raises beside its own.
struct Injecting(SlintSurface);

impl Surface for Injecting {
    fn render(&mut self, model: &UiModel) {
        self.0.render(model);
    }
    fn take_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        let mut events = self.0.take_events(model);
        events.extend(RAISED.with(|raised| std::mem::take(&mut *raised.borrow_mut())));
        events
    }
    fn take_window(&mut self) -> Vec<WindowEvent> {
        self.0.take_window()
    }
    fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
        self.0.take_identity_intents()
    }
    fn take_add_intents(&mut self) -> Vec<AddIntent> {
        self.0.take_add_intents()
    }
    fn render_page(&mut self, model: &UiModel) {
        self.0.render_page(model);
    }
    fn take_page_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.0.take_page_events(model)
    }
}

type Window = App<Injecting, NoLinks>;

/// Three identities held -- the first, the one a test removes, another
/// -- the first the default, each added one's key sealed at its key path,
/// the removed one's card written, over the scripted admin; the roster
/// built as the desktop's `ipc.rs` builds it, cleaning included.
struct Desk {
    app: Window,
    admins: Admins,
    data: FakeNode,
    paths: ProfilePaths,
    rows: HumanStore,
    /// The identity a test removes, row 1.
    removed: EndpointId,
    /// The other added identity, row 2.
    other: EndpointId,
    _peer: FakeNode,
    _dir: tempfile::TempDir,
}

/// How a desk starts: whether the first identity is on, and which
/// identity is the default and which the store last had in front.
#[derive(Debug, Clone, Copy)]
struct Start {
    /// The first identity is enabled on the device.
    first_on: bool,
    /// The other added identity is the default, not the first.
    other_default: bool,
    /// The store's last-front row names the first identity.
    first_last_in_front: bool,
}

impl Start {
    /// The first on, the default, no last-front row.
    const PLAIN: Self = Self {
        first_on: true,
        other_default: false,
        first_last_in_front: false,
    };
}

impl Desk {
    fn open(prepare: impl FnOnce(&Admins)) -> Self {
        Self::open_as(prepare, Start::PLAIN)
    }

    fn open_as(prepare: impl FnOnce(&Admins), start: Start) -> Self {
        // A case that opens a second desk reads that desk's lines.
        LINES.with(|lines| lines.borrow_mut().clear());
        let dir = common::private_tempdir();
        let paths = ProfilePaths::resolve_embedded(
            "default",
            TrustBoundary::new(dir.path()).expect("a boundary"),
        )
        .expect("paths");
        let sealed = || {
            identity_key::create(&paths, &FilesystemCustody)
                .expect("a key")
                .endpoint()
                .clone()
        };
        let (removed, other) = (sealed(), sealed());
        let store = HumanStore::open(
            &dir.path().join("human.sqlite3"),
            &human(),
            StoreOptions::default(),
        )
        .expect("store");
        let mut rows = store.handle_speaking_as(human());
        if start.first_last_in_front {
            rows.set_last_front(&human()).expect("the last-front row");
        }
        let mut as_removed = store.handle_speaking_as(removed.clone());
        as_removed
            .set_own_card(
                &OwnCard {
                    endpoint: removed.clone(),
                    name: CARD_NAME.to_owned(),
                    surname: Some(CARD_SURNAME.to_owned()),
                    photo: None,
                    person_saved: true,
                },
                1_000,
            )
            .expect("its card");
        let held = [human(), removed.clone(), other.clone()];
        let default = if start.other_default {
            other.clone()
        } else {
            human()
        };
        let mut config = node(&held);
        config.endpoints[0].enabled = start.first_on;
        config.default_endpoint = Some(default.clone());
        let (a, b) = FakeNetwork::pair(config, node(&[human()]));
        let admins = Admins::of(a.clone());
        prepare(&admins);
        let thread = FacadeThread::spawn(
            roster(
                a.clone(),
                admins.clone(),
                store,
                (&removed, &other, default),
                paths.clone(),
            ),
            || Ok(true),
            Arc::new(|| {}),
            |_| {},
        )
        .expect("the facade thread");
        let mut desk = Self {
            app: window(thread),
            admins,
            data: a,
            paths,
            rows,
            removed,
            other,
            _peer: b,
            _dir: dir,
        };
        let leased = if start.first_on { 3 } else { 2 };
        desk.until("the identities on leased and the list read", |d| {
            d.data.open_sessions() == leased
                && d.held().len() == 3
                && logged("identity: the endpoint list answered")
        });
        desk
    }

    fn window(&self) -> &interweave_human_ui_slint::AppWindow {
        self.app.side().surface().0.0.window()
    }

    /// One turn of the window, with the timers its focus requests wait on.
    fn turn(&mut self) {
        self.app.pump();
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(5));
        slint::platform::update_timers_and_animations();
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let wait = common::Wait::on(what);
        while !done(self) {
            wait.check_showing(|| self.seen());
            self.turn();
            std::thread::sleep(Duration::from_millis(10));
        }
        self.turn();
    }

    /// What a wait that ran out says it saw.
    fn seen(&self) -> String {
        let rows = self.window().get_id_list().rows;
        let states: Vec<String> = (0..rows.row_count())
            .filter_map(|i| rows.row_data(i))
            .map(|r| format!("{}: {:?}", r.name, r.state))
            .collect();
        format!(
            "page {:?}, focus {:?}, snackbar {:?}, rows {states:?}, trust held {:?}, log {:?}",
            self.page(),
            self.focus(),
            self.snack(),
            self.admins.script().trust_hold,
            lines()
        )
    }

    /// The control named `label` pressed by its default action.
    fn press(&mut self, label: &str) {
        let found: Vec<_> =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(self.window(), label)
                .collect();
        assert!(!found.is_empty(), "a control named {label:?}");
        found[0].invoke_accessible_default_action();
        self.turn();
    }

    fn shows(&self, label: &str) -> bool {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(self.window(), label)
            .next()
            .is_some()
    }

    fn focus(&self) -> String {
        self.window().get_focus_id().to_string()
    }

    fn page(&self) -> CardsPage {
        self.window().get_cards_page()
    }

    fn snack(&self) -> String {
        self.window().get_id_snack_text().to_string()
    }

    /// Your identities, then row `row`'s page, behind the front.
    fn open_page(&mut self, row: usize) {
        self.window().invoke_id_your_identities();
        self.until("Your identities", |d| d.page() == CardsPage::Identities);
        self.window()
            .invoke_id_list_chosen(i32::try_from(row).expect("a row"));
        self.until("the identity's page", |d| {
            d.page() == CardsPage::OwnCard && !d.window().get_page_not_in_front().is_empty()
        });
    }

    /// Your identities, then row `row`'s page, whether or not it is in
    /// front.
    fn open_any_page(&mut self, row: usize) {
        if self.page() == CardsPage::OwnCard {
            // An identity's page goes back to Your identities by its own
            // back arrow.
            self.press(text(UiText::BackToIdentities));
        } else {
            self.window().invoke_id_your_identities();
        }
        self.until("Your identities", |d| d.page() == CardsPage::Identities);
        self.window()
            .invoke_id_list_chosen(i32::try_from(row).expect("a row"));
        self.until("the identity's page", |d| d.page() == CardsPage::OwnCard);
    }

    /// The identity in front, by its key.
    fn front(&self) -> Option<String> {
        self.app
            .side()
            .model()
            .identities()
            .front()
            .map(|k| k.as_str().to_owned())
    }

    /// `item` chosen in the open page's overflow.
    fn choose(&mut self, item: UiText) {
        self.press(text(UiText::IdentityOptions));
        self.until("the overflow's menu", |d| d.shows(text(item)));
        self.press(text(item));
    }

    /// The Remove dialog opened on the open page, its count told.
    fn open_remove(&mut self) {
        self.choose(UiText::RemoveIdentity);
        self.until("the dialog, its count read", |d| {
            d.window().get_id_remove().open
                && logged("identity: the remove dialog's count was read")
        });
    }

    /// The dialog's Remove pressed, and the dialog's end awaited.
    fn confirm_remove(&mut self) {
        self.press(text(UiText::IdentityRemoveConfirm));
        self.until("the Remove ended", |d| !d.window().get_id_remove().open);
    }

    fn key_there(&self, identity: &EndpointId) -> bool {
        identity_key::key_path(&self.paths, identity).exists()
    }

    fn has_rows(&self, identity: &EndpointId) -> bool {
        self.rows
            .identities_with_rows()
            .expect("the ids with rows")
            .contains(identity)
    }

    fn held(&self) -> Vec<String> {
        self.app
            .side()
            .model()
            .identities()
            .held()
            .iter()
            .map(|h| h.key.as_str().to_owned())
            .collect()
    }

    fn holds(&self, identity: &EndpointId) -> bool {
        self.held().iter().any(|k| k == identity.as_str())
    }

    fn row_state(&self, row: usize) -> String {
        self.window()
            .get_id_list()
            .rows
            .row_data(row)
            .expect("the row")
            .state
            .to_string()
    }

    fn close(mut self) {
        assert!(self.app.close(Duration::from_secs(10)));
    }
}

/// What the desktop's `ipc.rs` builds -- the add factory and cleaning --
/// over the fake for the sessions and `admin` for the administrative
/// calls: the first identity and the two added ones, named by their
/// aliases until their cards are read.
fn roster(
    data: FakeNode,
    admin: Admins,
    store: HumanStore,
    (removed, other, default): (&EndpointId, &EndpointId, EndpointId),
    paths: ProfilePaths,
) -> impl FnOnce() -> Result<Roster<FakeNode, Admins>, FacadeFault> + Send + 'static {
    let others = vec![removed.clone(), other.clone()];
    let aliases = BTreeMap::from([
        (removed.clone(), ALIAS.to_owned()),
        (other.clone(), OTHER_ALIAS.to_owned()),
    ]);
    move || {
        let mut endpoints = vec![human()];
        endpoints.extend(others.iter().cloned());
        let (d, a) = (data.clone(), admin.clone());
        Ok(Roster::new(
            RosterConfig {
                client_kind: "human-client".to_owned(),
                endpoints,
                channels: vec![],
                max_payload_bytes: 49_152,
                others,
                default: Some(default),
                aliases,
            },
            store,
            move |_| (d.clone(), a.clone()),
            || 1_786_600_000_000,
            0,
        )
        .map_err(FacadeFault::from)?
        .adding(AddFactory {
            bindings: Box::new({
                let admin = admin.clone();
                move |_| (data.clone(), admin.clone())
            }),
            admin: Arc::new(admin),
            paths,
            cipher: Arc::new(FilesystemCustody),
        })
        .cleaning())
    }
}

/// The window over the real view, headless, fed by `thread`, its log the
/// test thread's.
fn window(thread: FacadeThread) -> Window {
    thread_local! {
        static PLATFORM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !PLATFORM.replace(true) {
        i_slint_backend_testing::init_no_event_loop();
    }
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    // Tall enough that the page's scroll clips none of it: the testing
    // tree leaves out what a Flickable clips.
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 1600.0));
    App::new(Injecting(SlintSurface(view)), NoLinks, thread).with_log(record)
}

fn text(t: UiText) -> &'static str {
    placeholder_en::text(t)
}

/// Acceptance 13's run, through the window: Remove on an added identity's
/// page, the dialog's Remove pressed, the device removes it. It leaves
/// the list, Your identities shows with focus on the next row (F11),
/// `ConfirmIdentityRemoved` names it; its key file, its rows and its
/// session are gone, the remove was sent once. Mutations: `App::pump` not
/// handing the identity acts to the facade -- the dialog never opens its
/// count; `FromFacade::Identity` not given to the model side -- the
/// dialog never ends.
#[test]
fn remove_through_the_window_ends_on_the_list_with_the_next_row_focused() {
    let mut desk = Desk::open(|_| {});
    let removed = desk.removed.clone();
    assert!(desk.has_rows(&removed), "the premise: its card is a row");
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("the list, the next row focused", |d| {
        d.page() == CardsPage::Identities && d.focus() == "identities-row:1"
    });
    assert!(!desk.holds(&removed), "{:?}", desk.held());
    assert_eq!(desk.held().len(), 2);
    let snack = desk.snack();
    assert_eq!(
        snack,
        format!("\u{2068}{CARD_NAME} {CARD_SURNAME}\u{2069} removed"),
        "ConfirmIdentityRemoved"
    );
    assert!(!desk.key_there(&removed), "the key file gone");
    assert!(!desk.has_rows(&removed), "its rows gone");
    assert!(desk.key_there(&desk.other), "the other's key kept");
    assert_eq!(desk.admins.script().removed, [removed]);
    desk.until("its session gone", |d| d.data.open_sessions() == 2);
    desk.close();
}

/// Acceptance 13, the refusal: the device refuses the remove (`default`,
/// its default moved by another client): the dialog closes with
/// `IdentityRemoveUnfinishedRows`, focus on the overflow button; the
/// identity stays listed, read `IdentityPartlyRemoved`, its key and rows
/// gone, its session closed. Remove again, the device answering, finishes
/// it. Mutations: the facade thread not sending what the roster tells --
/// the dialog never ends.
#[test]
fn a_refused_remove_ends_partly_removed_with_focus_on_the_overflow_button() {
    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .removes
            .push_back(RemoveAnswer::Refused(EndpointRemoveRefusal::Default));
    });
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("focus on the overflow button", |d| {
        d.focus() == "own-options"
    });
    assert!(
        desk.snack().starts_with("Could not finish removing"),
        "{:?}",
        desk.snack()
    );
    assert!(desk.holds(&removed), "still listed");
    assert!(!desk.key_there(&removed), "the key gone");
    assert!(!desk.has_rows(&removed), "the rows gone");
    desk.until("its session closed", |d| d.data.open_sessions() == 2);
    desk.press(text(UiText::BackToIdentities));
    desk.until("the row reads partly removed", |d| {
        d.page() == CardsPage::Identities && d.row_state(1).contains("only partly removed")
    });

    // Remove again finishes it.
    desk.window().invoke_id_list_chosen(1);
    desk.until("its page", |d| d.page() == CardsPage::OwnCard);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("the list, the next row focused", |d| {
        d.page() == CardsPage::Identities && d.focus() == "identities-row:1"
    });
    assert!(!desk.holds(&removed));
    assert_eq!(desk.admins.script().removed.len(), 2);
    desk.close();
}

/// Acceptance 13, the connection dropped with the remove: dropped AFTER
/// the device applied it, the list read back lacks the id and the Remove
/// is done; dropped BEFORE, the list still names it and it ends not
/// finished, its rows deleted. Mutation: a remove whose answer is lost
/// read as done whatever the list -- the second run ends done.
#[test]
fn the_connection_dropped_after_the_remove_applied_ends_done_and_before_it_not_finished() {
    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .removes
            .push_back(RemoveAnswer::DroppedAfter);
    });
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("the list, the next row focused", |d| {
        d.page() == CardsPage::Identities && d.focus() == "identities-row:1"
    });
    assert!(!desk.holds(&removed));
    assert!(desk.snack().ends_with("removed"), "{:?}", desk.snack());
    desk.close();

    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .removes
            .push_back(RemoveAnswer::DroppedBefore);
    });
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("focus on the overflow button", |d| {
        d.focus() == "own-options"
    });
    assert!(desk.holds(&removed), "still listed");
    assert!(
        desk.snack().starts_with("Could not finish removing"),
        "{:?}",
        desk.snack()
    );
    assert!(!desk.has_rows(&removed));
    desk.close();
}

/// Identities §7, F22's run from the page: a remove the device applies
/// only after its answer was lost ends not finished; at the next list
/// that answers -- the sessions' reconnection, here -- the list lacks the
/// id and its key path is empty, so the identity leaves by the rule with
/// no snackbar of its own, Your identities shown with focus on the next
/// row. Mutation: the desktop's roster built without `cleaning` -- the
/// identity stays.
#[test]
fn a_remove_applied_late_leaves_at_the_next_list_with_no_snackbar() {
    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .removes
            .push_back(RemoveAnswer::DroppedBefore);
    });
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("not finished", |d| d.focus() == "own-options");
    let unfinished = desk.snack();
    assert!(unfinished.starts_with("Could not finish removing"));
    // Applied late, then a reconnection: a list moment.
    desk.admins.script().gone.insert(removed.clone());
    desk.data.restart();
    desk.until("it left, the list on the next row", |d| {
        !d.holds(&removed) && d.page() == CardsPage::Identities && d.focus() == "identities-row:1"
    });
    assert!(
        logged("identity: an identity that cannot come back left"),
        "{:?}",
        lines()
    );
    let snack = desk.snack();
    assert!(
        !snack.ends_with("removed") && !snack.contains("You are now using"),
        "no snackbar of its own: {snack:?}"
    );
    desk.close();
}

/// Acceptance 13a, through the window, and architect-cto's ruling of
/// Q-B1 (b): a command held ahead of the Remove in the facade's queue --
/// a trust read whose connection's opening holds the facade thread
/// `CHANGE_QUEUE_WAIT_MS` and five seconds more -- makes the
/// roster take the Remove up past `CHANGE_QUEUE_WAIT_MS` from the press,
/// so it takes nothing: `IdentityChangeFailed` (Remove's form), the key
/// still at its path, the rows there, the session leased, no remove
/// sent. The press comes after the hold starts, so the hold's excess
/// over the bound is all the time the press may take: one second of it
/// let a loaded run press late enough for the Remove to run (2026-12-03,
/// a full workspace run). About ten seconds of real time. Mutation: the facade thread
/// stamping the act when it takes it up instead of the window's press --
/// the Remove runs and ends done.
#[test]
fn a_remove_taken_up_past_its_bound_ends_failed_with_the_key_at_its_path() {
    let mut desk = Desk::open(|_| {});
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.admins.script().trust_hold = Some(Duration::from_millis(CHANGE_QUEUE_WAIT_MS + 5_000));
    RAISED.with(|raised| {
        raised
            .borrow_mut()
            .push(ViewEvent::Trust(TrustInput::Opened));
    });
    desk.until("the trust read taken up and held", |d| {
        d.admins.script().trust_hold.is_none()
    });
    desk.confirm_remove();
    desk.until("focus on the overflow button", |d| {
        d.focus() == "own-options"
    });
    assert_eq!(
        desk.snack(),
        format!(
            "Could not remove \u{2068}{CARD_NAME} {CARD_SURNAME}\u{2069}. Nothing was changed."
        ),
        "IdentityChangeFailed"
    );
    assert!(
        desk.admins.script().trust_hold.is_none(),
        "the premise: the held command ran"
    );
    assert!(desk.key_there(&removed), "the key at its path");
    assert!(desk.has_rows(&removed), "the rows there");
    assert!(desk.admins.script().removed.is_empty(), "no remove sent");
    assert_eq!(desk.data.open_sessions(), 3, "its session leased");
    assert!(desk.holds(&removed));
    desk.close();
}

/// Cards §5.2, Make default through the window, its three ends: done --
/// the device's default moves, `ConfirmDefaultSet` names it; refused
/// `EndpointDisabled` -- `IdentityChangeFailed` (Make default's form),
/// the default where it was; unknown -- the change's answer lost and the
/// list read back not answering, `IdentityChangeUnknown`. Mutation: the
/// make-default act not handed to the facade -- nothing is asked.
#[test]
fn make_default_through_the_window_done_refused_and_unknown() {
    let mut desk = Desk::open(|_| {});
    let other = desk.other.clone();
    desk.open_page(2);
    desk.choose(UiText::MakeDefault);
    desk.until("the default set", |d| {
        d.snack().ends_with("is now your default identity")
    });
    assert_eq!(desk.admins.script().defaults_asked, [Some(other)]);
    assert!(desk.snack().starts_with(&format!("\u{2068}{OTHER_ALIAS}")));
    desk.close();

    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .defaults
            .push_back(Err(TransportError::EndpointDisabled));
    });
    desk.open_page(2);
    desk.choose(UiText::MakeDefault);
    desk.until("refused", |d| d.snack().starts_with("Could not make"));
    assert!(desk.snack().ends_with("Nothing was changed."));
    desk.close();

    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .defaults
            .push_back(Err(TransportError::Internal));
    });
    desk.open_page(2);
    desk.admins.script().lists_fail = true;
    desk.choose(UiText::MakeDefault);
    desk.until("not known", |d| {
        d.snack().starts_with("Could not tell whether")
    });
    desk.close();
}

/// TM-45's rule for the identity acts (`tests/log_lines.rs`): a Remove
/// carried from the dialog to its end, a Make default and the list's
/// answers -- every line the window writes on the way names a class and
/// none the removed identity's id, its alias, its card's name or
/// surname, nor the first identity's id. Mutation: the identity line
/// carrying `{told:?}` -- the id reaches the log.
#[test]
fn the_remove_logs_classes_and_never_an_id_an_alias_or_a_name() {
    let mut desk = Desk::open(|_| {});
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("removed", |d| !d.holds(&removed));
    desk.open_page(1);
    desk.choose(UiText::MakeDefault);
    desk.until("the default set", |d| {
        d.snack().ends_with("is now your default identity")
    });
    desk.close();
    let lines = lines();
    for class in [
        "identity: the remove dialog's count was read",
        "identity: removed",
        "identity: the endpoint list answered",
        "identity: the default was set",
    ] {
        assert!(lines.iter().any(|l| l == class), "{class:?} in {lines:?}");
    }
    let planted = [
        removed.as_str().to_lowercase(),
        human().as_str().to_lowercase(),
        ALIAS.to_owned(),
        CARD_NAME.to_lowercase(),
        CARD_SURNAME.to_lowercase(),
    ];
    for line in &lines {
        let lower = line.to_lowercase();
        for word in &planted {
            assert!(!lower.contains(word.as_str()), "{line:?} names {word:?}");
        }
    }
}

/// `app.rs`'s claim that the shipped desktop never writes "session
/// closed": a Remove closes its identity's session while the client
/// runs, done or partly removed, and from that close the roster turns
/// that side no more, so its `Closed` is never taken and never logged.
/// Mutation: the roster turning a closed side once more -- the line is
/// written.
#[test]
fn a_remove_writes_no_closed_line() {
    let mut desk = Desk::open(|admins| {
        admins
            .script()
            .removes
            .push_back(RemoveAnswer::Refused(EndpointRemoveRefusal::Default));
    });
    let removed = desk.removed.clone();
    desk.open_page(1);
    desk.open_remove();
    desk.confirm_remove();
    desk.until("partly removed, its session closed", |d| {
        d.focus() == "own-options" && d.data.open_sessions() == 2
    });
    // Turns past it: a closed side that were turned would say so.
    for _ in 0..30 {
        desk.turn();
        std::thread::sleep(Duration::from_millis(20));
    }
    desk.open_remove();
    desk.confirm_remove();
    desk.until("removed", |d| !d.holds(&removed));
    for _ in 0..30 {
        desk.turn();
        std::thread::sleep(Duration::from_millis(20));
    }
    let lines = lines();
    assert!(
        lines.iter().any(|l| l.starts_with("session ready")),
        "the premise: session lines are written: {lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("session closed")),
        "{lines:?}"
    );
    desk.close();
}

/// `IdentityUnavailable`'s English after the name: an identity listed as
/// off, or one whose session holds no lease (cards §5.7.6).
const OFF: &str = "cannot send or receive right now.";

/// Cards §5.2 and acceptance 25, through the window: an added identity
/// made the default, then Turn off on the first identity's page -- offered
/// once another identity is on and the first is not the default -- turns
/// it off on the device, its lease revoked, `ConfirmIdentityOff` shown,
/// focus on the overflow button, its row listed as off; Turn on, in the
/// page's overflow in Turn off's place, leases it again with
/// `ConfirmIdentityOn`. Mutation: the turn act not handed to the facade
/// (`change_act` without `SettingEnabled`) -- nothing is asked and the
/// lease stays.
#[test]
fn turn_off_and_turn_on_through_the_window() {
    let mut desk = Desk::open(|_| {});
    desk.open_page(2);
    desk.choose(UiText::MakeDefault);
    desk.until("the default set", |d| {
        d.snack().ends_with("is now your default identity")
    });
    desk.open_any_page(0);
    desk.choose(UiText::TurnOffIdentity);
    desk.until("turned off", |d| d.snack().ends_with("turned off"));
    desk.until("its lease revoked", |d| d.data.open_sessions() == 2);
    assert_eq!(desk.focus(), "own-options", "focus stays on the button");
    assert_eq!(desk.front().as_deref(), Some(human().as_str()), "no switch");
    desk.press(text(UiText::BackToIdentities));
    desk.until("listed as off", |d| {
        d.page() == CardsPage::Identities && d.row_state(0).ends_with(OFF)
    });
    desk.window().invoke_id_list_chosen(0);
    desk.until("the first's page", |d| d.page() == CardsPage::OwnCard);
    desk.choose(UiText::TurnOnIdentity);
    desk.until("turned on", |d| d.snack().ends_with("turned on"));
    desk.until("leased again", |d| d.data.open_sessions() == 3);
    desk.close();
}

/// human-client-ui.md §13 and ADR-0061 d. 7: a desktop starts with the
/// first identity off and an added one on. The added one, the default,
/// comes in front, leased; the first is held and listed as off, its page
/// offering Turn on, and no refusal is the session's notice. With the
/// store's last front the first, it stays in front, refused its lease,
/// readable, its composer saying it cannot send and no session refusal
/// shown. Mutation: `session_notice` without its `front_is_off` arm --
/// the first's refusal is the notice of the second desk.
#[test]
fn a_desk_starts_with_the_first_identity_off_and_an_added_one_on() {
    let start = Start {
        first_on: false,
        other_default: true,
        first_last_in_front: false,
    };
    let mut desk = Desk::open_as(|_| {}, start);
    let other = desk.other.clone();
    assert_eq!(desk.front().as_deref(), Some(other.as_str()));
    assert_eq!(desk.app.side().model().session_notice(), None);
    desk.window().invoke_id_your_identities();
    desk.until("the first listed as off", |d| {
        d.page() == CardsPage::Identities && d.row_state(0).ends_with(OFF)
    });
    desk.window().invoke_id_list_chosen(0);
    desk.until("the first's page", |d| d.page() == CardsPage::OwnCard);
    desk.press(text(UiText::IdentityOptions));
    desk.until("Turn on offered", |d| {
        d.shows(text(UiText::TurnOnIdentity)) && !d.shows(text(UiText::RemoveIdentity))
    });
    desk.close();

    let mut desk = Desk::open_as(
        |_| {},
        Start {
            first_last_in_front: true,
            ..start
        },
    );
    assert_eq!(desk.front().as_deref(), Some(human().as_str()), "it stays");
    desk.until("its lease refused, no notice", |d| {
        d.app
            .side()
            .model()
            .identities()
            .held()
            .first()
            .is_some_and(|h| h.state == IdentityState::Unavailable)
    });
    assert_eq!(desk.app.side().model().session_notice(), None);
    let composer = desk
        .app
        .side()
        .model()
        .identities()
        .composer(&IdentityKey::new(human().as_str()))
        .expect("held");
    assert!(
        composer.line.is_some_and(|l| l.english().ends_with(OFF)),
        "its composer says it cannot send"
    );
    desk.close();
}
