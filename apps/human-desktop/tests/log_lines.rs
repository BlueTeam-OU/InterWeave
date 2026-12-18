// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! TM-45 (`tests/SECURITY-MATRIX.md`): the lines `App::pump` writes about
//! a failure are a class and nothing else. They go to the desktop's
//! stderr, which `tests/desktop-e2e/tests/human_app/content_free_logs.rs`
//! reads as the client's log, and a message body, a card's name or
//! surname, or an endpoint must never reach it. Each case plants such words in the store
//! and the node, forces one failure path through the real view on the
//! testing backend, the facade thread and a real store (the app-core test
//! hooks fail its reads), reads the line through the app's log sink
//! ([`App::with_log`]), and holds it to its exact class and every line
//! to none of the planted words.
//!
//! `App::pump` writes eight failure-path lines, and all eight are held
//! here: "the message store could not be read at start", "the
//! transport side has stopped", a command's "<name> failed: <class>" (as
//! a page read and as a mark-read), and -- by the app-core test hooks
//! that fail the start's listing, the unread listing, the own card rows'
//! read and a share's record -- "the message store could not be listed",
//! "unread messages could not be read again", "cards or contacts could not
//! be read" and "a card was accepted and its share could not be recorded
//! yet"; and, by a row of what schema v14 discarded that does not parse,
//! "what the update removed could not be read". The last four carry or
//! may carry the `{why:?}` of a `Failure`, a fieldless class enum
//! (`app-core`'s `protocol.rs`). Four session lines
//! are held too: ready, refused, "reconnecting, attempt N" (the fake
//! runtime restarted under the session) and "storage degraded" (a store
//! opened under a page ceiling below its size). Not reached: "closed",
//! which the shipped desktop never writes -- the facade's `close` makes
//! the session `Closed` in the facade thread's last step, which forwards
//! nothing after it, and `App::close` has taken the facade, so no pump
//! runs after it (`a_closed_session_writes_no_closed_line`); nor does a
//! Remove write it, though it closes its identity's session while the
//! client runs: from that close the roster turns that side no more, so
//! its `Closed` is never taken (`tests/removing.rs`,
//! `a_remove_writes_no_closed_line`, where the identity lines' classes are
//! held too); `session_class`'s unit test in `app.rs` holds its text.
//! The daemon's log is p2p-network-dev's.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use interweave_human_app_core::test_hooks::{Fault, StoreFaults};
use interweave_human_app_core::{Command, FacadeSide, Opener, Surface};
use interweave_human_desktop::app::{App, SlintSurface};
use interweave_human_desktop::facade_thread::{FacadeFault, FacadeThread};
use interweave_human_store::identity_key::{self, FilesystemCustody, IdentityKey};
use interweave_human_store::{HumanStore, RowId, StoreOptions};
use interweave_human_transport_client::{ClientConfig, TransportClient};
use interweave_human_ui_model::{
    ConversationKey, Intent, OwnSaveState, PhotoEdit, RuntimeHost, SessionNotice, UiModel,
    ViewEvent, WindowEvent,
};
use interweave_human_ui_slint::View;
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_config::TrustBoundary;
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportIdentity};
use slint::ComponentHandle as _;

type Desktop = App<Injecting, NoLinks>;

thread_local! {
    /// The view events a test raises as the person would: taken after the
    /// view's own.
    static RAISED: RefCell<Vec<ViewEvent>> = const { RefCell::new(Vec::new()) };
}

/// The real view as the surface, and the events a test raises beside
/// its own: Share is reached through a card editor and a dialog that the
/// log lines do not need drawn.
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
}

/// Words that appear nowhere but in the content they are planted in, so
/// a match in a log line can only be that content.
const BODY: &str = "tm45logbodyquokka";
const NAME: &str = "Tm45Lognameaxolotl";
const SURNAME: &str = "Tm45Logsurnamepangolin";
/// The name the endpoint's test-only key is seeded from; the planted word
/// is the id it derives, [`human`].
const ENDPOINT_SEED: &str = "tm45logendpointcapybara";

const PLANTED: [&str; 3] = [BODY, NAME, SURNAME];

thread_local! {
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

/// The endpoint the lease is on: the id the TEST-ONLY key planted as
/// `ENDPOINT_SEED` derives (ADR-0067), so the key may sign as it.
fn human() -> EndpointId {
    endpoint_id(ENDPOINT_SEED)
}

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer")
}

fn node(enabled: bool) -> FakeConfig {
    let mut endpoint = FakeEndpoint::open(human(), false);
    endpoint.enabled = enabled;
    FakeConfig {
        peer: peer(),
        endpoints: vec![endpoint],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

fn direct(from: &TransportIdentity) -> ConversationKey {
    ConversationKey::Direct {
        peer: from.clone(),
        endpoint: Some(human()),
    }
}

struct NoLinks;

impl Opener for NoLinks {
    fn open(&mut self, _destination: &str) {
        panic!("no link is activated in these tests");
    }

    fn ask_network_access(&mut self) {
        panic!("the desktop root never reports network access withheld");
    }

    fn authenticate(&mut self) {
        panic!("the desktop root never reports authentication needed");
    }
}

/// A store holding `count` unread text rows from `from`, each carrying
/// the planted body word, and a contact on that route with the planted
/// name and surname.
fn planted(from: &TransportIdentity, count: u32) -> HumanStore {
    let mut store = HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store");
    plant(&mut store, from, count);
    store
}

/// `count` unread texts from `from` carrying [`BODY`], and `from`'s
/// contact named [`NAME`] [`SURNAME`], committed to `store`.
fn plant(store: &mut HumanStore, from: &TransportIdentity, count: u32) {
    use interweave_human_store::{AppMessageId, InboundKind, InboundOrigin, NewInbound};
    use interweave_transport_api::MediaType;
    for n in 1..=count {
        let id = format!("{n:032x}");
        store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse(id.clone()).expect("an id"),
                origin: InboundOrigin {
                    peer: from.clone(),
                    endpoint: Some(human()),
                    channel: None,
                },
                media_type: Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("media"),
                ),
                payload: format!(
                    r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"{BODY} {n}"}}"#
                )
                .into_bytes(),
                received_at: u64::from(n),
                kind: InboundKind::Text,
            })
            .expect("committed");
    }
    store
        .accept_card(
            &interweave_human_store::AcceptedCard {
                peer: from,
                endpoint: &human(),
                name: NAME,
                surname: Some(SURNAME),
                identity_key: [7; 32],
                photo: None,
            },
            1,
        )
        .expect("a contact");
}

/// How the desktop is built: whether the facade's `make` fails, and
/// whether the node lets the client lease its endpoint.
struct Build {
    make_fails: Option<FacadeFault>,
    endpoint_enabled: bool,
}

const WORKING: Build = Build {
    make_fails: None,
    endpoint_enabled: true,
};

fn desktop(store: HumanStore, faults: &Arc<StoreFaults>, build: &Build) -> Desktop {
    desktop_with_probe(store, faults, build, Arc::new(AtomicBool::new(false)))
}

/// [`desktop`], the facade thread's daemon probe panicking once `die` is
/// set: the thread then ends the way a crashed one does, with the start
/// done and a conversation shown (`FacadeThread::close` consumes the
/// thread, so the app could not send a command after it).
fn desktop_with_probe(
    store: HumanStore,
    faults: &Arc<StoreFaults>,
    build: &Build,
    die: Arc<AtomicBool>,
) -> Desktop {
    let (a, _b) = FakeNetwork::pair(node(build.endpoint_enabled), node(true));
    desktop_on(a, store, faults, build, die, None)
}

/// [`desktop_with_probe`] on `a`, a node the test holds the other end of,
/// the facade signing with `key` when there is one.
fn desktop_on(
    a: FakeNode,
    store: HumanStore,
    faults: &Arc<StoreFaults>,
    build: &Build,
    die: Arc<AtomicBool>,
    key: Option<IdentityKey>,
) -> Desktop {
    desktop_held(a, store, faults, build, die, key, None)
}

/// [`desktop_on`], the facade holding the own card's Saves from starting
/// their write while the file `hold` names exists.
fn desktop_held(
    a: FakeNode,
    store: HumanStore,
    faults: &Arc<StoreFaults>,
    build: &Build,
    die: Arc<AtomicBool>,
    key: Option<IdentityKey>,
    hold: Option<std::path::PathBuf>,
) -> Desktop {
    let faults = Arc::clone(faults);
    let make_fails = build.make_fails;
    let ended = Arc::clone(&die);
    i_slint_backend_testing::init_no_event_loop();
    let view = View::new(RuntimeHost::Daemon).expect("a window");
    view.window()
        .window()
        .set_size(slint::LogicalSize::new(1000.0, 600.0));
    view.window().show().expect("shown");
    let thread = FacadeThread::spawn(
        move || {
            if let Some(fault) = make_fails {
                return Err(fault);
            }
            let client = TransportClient::new(
                a.clone(),
                a,
                store,
                ClientConfig {
                    client_kind: "human-client".to_owned(),
                    endpoints: vec![human()],
                    channels: vec![],
                    max_payload_bytes: 49_152,
                },
                Box::new(|| 1_786_600_000_000),
                0,
            )
            .expect("facade");
            let mut side = FacadeSide::new(client, || 1_786_600_000_000).with_store_faults(faults);
            if let Some(key) = key {
                side.set_identity_key(key);
            }
            if hold.is_some() {
                side.hold_own_saves_while(hold);
            }
            Ok(side)
        },
        move || {
            assert!(!die.load(Ordering::SeqCst), "the facade thread dies here");
            Ok(true)
        },
        // Holds the flag too, so a test sees the thread gone by its count
        // ([`wait_ended`]).
        Arc::new(move || {
            let _: &Arc<AtomicBool> = &ended;
        }),
        |_| {},
    )
    .expect("the facade thread");
    App::new(Injecting(SlintSurface(view)), NoLinks, thread).with_log(record)
}

fn view(app: &Desktop) -> &View {
    &app.side().surface().0.0
}

/// A few frames of the toolkit's work, each frame's layout forced by a
/// query of the element tree (the list reports what is in view only once
/// laid out), then one turn of the app.
fn turn(app: &mut Desktop) {
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        let _ = i_slint_backend_testing::ElementQuery::from_root(view(app).window()).find_first();
    }
    app.pump();
}

/// Turn until `done`, failing at [`common::WAIT_BOUND`] with the log so far.
fn until(app: &mut Desktop, what: &str, done: impl Fn(&Desktop) -> bool) {
    let wait = common::Wait::on(what);
    while !done(app) {
        wait.check_showing(|| format!("the log so far: {:?}", lines()));
        turn(app);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Turn until a line starting with `class` is written, and return it: the
/// control that the path ran.
fn until_line(app: &mut Desktop, class: &str) -> String {
    until(app, class, |_| lines().iter().any(|l| l.starts_with(class)));
    lines()
        .into_iter()
        .find(|l| l.starts_with(class))
        .expect("the line")
}

/// No line of the log holds any planted word, nor the endpoint's id.
fn assert_content_free() {
    let endpoint = human();
    for line in lines() {
        for word in PLANTED.into_iter().chain([endpoint.as_str()]) {
            assert!(
                !line.to_lowercase().contains(&word.to_lowercase()),
                "planted {word:?} in the log line {line:?}"
            );
        }
    }
}

/// The conversation with `from` selected, once its summary is shown.
fn select(app: &mut Desktop, from: &TransportIdentity) {
    let key = direct(from);
    until(app, "the conversation's summary", |app| {
        app.side()
            .model()
            .conversations()
            .iter()
            .any(|c| c.key == key)
    });
    app.side_mut().surface_mut().0.0.select(key);
}

/// A session leased: the line names the class and the time, and never
/// the endpoint the lease is on (planted as [`human`]). Mutation:
/// `session_class` (`app.rs`) naming the state with `{state:?}`, whose
/// `Ready` carries the endpoint -- the exact-line assertion and the
/// planted-word scan both fail.
#[test]
fn a_ready_session_is_logged_without_its_endpoint() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let mut app = desktop(planted(&from, 1), &faults, &WORKING);
    let line = until_line(&mut app, "session ");
    assert!(
        line.starts_with("session ready at ") && line.ends_with(" ms"),
        "{line:?}"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A session closed by the app writes no "session closed" line: the
/// facade thread's last step forwards nothing after the facade's
/// `close`, and `App::close` has taken the facade, so the turns after it
/// pump nothing. Mutation: `App::close` writing the closed line after the
/// facade's close -- the absence assertion fails.
#[test]
fn a_closed_session_writes_no_closed_line() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let mut app = desktop(planted(&from, 1), &faults, &WORKING);
    let _ = until_line(&mut app, "session ready");
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
    for _ in 0..5 {
        turn(&mut app);
    }
    let closed: Vec<_> = lines()
        .into_iter()
        .filter(|l| l.starts_with("session closed"))
        .collect();
    assert!(closed.is_empty(), "{closed:?}");
}

/// A refused session is logged by the refusal's class. Mutation: the
/// `Refused` arm of `session_class` (`app.rs`) naming `{state:?}`
/// (`Refused { problem: .. }`): the exact-line assertion fails.
#[test]
fn a_refused_session_is_logged_by_its_class() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let build = Build {
        make_fails: None,
        endpoint_enabled: false,
    };
    let mut app = desktop(planted(&from, 1), &faults, &build);
    let line = until_line(&mut app, "session refused");
    assert!(
        line.starts_with("session refused: NotAvailableToThisClient at ") && line.ends_with(" ms"),
        "{line:?}"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A session the runtime lost -- it stopped and started again, every
/// lease gone -- is logged as reconnecting with its attempt, and nothing
/// else. Mutation: the `Reconnecting` arm of `session_class` (`app.rs`)
/// naming `{state:?}` (`Reconnecting { attempt: 1, next_at: .. }`): the
/// exact-line assertion fails.
#[test]
fn a_lost_session_is_logged_as_reconnecting_with_its_attempt() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let (a, _b) = FakeNetwork::pair(node(true), node(true));
    let runtime = a.clone();
    let mut app = desktop_on(
        a,
        planted(&from, 1),
        &faults,
        &WORKING,
        Arc::new(AtomicBool::new(false)),
        None,
    );
    let _ = until_line(&mut app, "session ready");
    runtime.restart();
    let line = until_line(&mut app, "session reconnecting");
    assert!(
        line.starts_with("session reconnecting, attempt 1 at ") && line.ends_with(" ms"),
        "{line:?}"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A store that cannot hold unread content takes the session to storage
/// degraded, logged as that class alone, the store's planted content
/// still readable and none of it in the log. The store is a file holding
/// it, opened again under a page ceiling below its size, so it opens
/// degraded (`StoreOptions::max_pages`). Mutation: the `StorageDegraded`
/// arm of `session_class` (`app.rs`) naming `{state:?}`
/// (`StorageDegraded`): the line no longer starts with the class.
#[test]
fn a_degraded_store_is_logged_as_storage_degraded_alone() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("a store");
    plant(&mut store, &from, 1);
    drop(store);
    let tight = HumanStore::open(&path, &human(), StoreOptions { max_pages: Some(1) })
        .expect("opens degraded");
    let mut app = desktop(tight, &faults, &WORKING);
    let line = until_line(&mut app, "session ");
    assert!(
        line.starts_with("session storage degraded at ") && line.ends_with(" ms"),
        "{line:?}"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// The facade that cannot be built because the store cannot be read at
/// start -- its pending rows, a card's creation time or an identity's
/// joined channels: one class line, and nothing of what the store holds.
/// The thread's `Closed` follows it, and the pump's own stop line with it
/// (`the transport side has stopped`, also a class alone), which this test
/// does not wait on. Mutation: the line (`app.rs`, `FromFacade::FacadeFailed`) saying what
/// the model holds, `{:?}` of its conversations' summaries -- the
/// exact-line assertion fails.
#[test]
fn a_facade_that_cannot_be_built_is_logged_as_that_class_alone() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let build = Build {
        make_fails: Some(FacadeFault::Store),
        endpoint_enabled: true,
    };
    let mut app = desktop(planted(&from, 1), &faults, &build);
    let line = until_line(&mut app, "the message store could not be read");
    assert_eq!(line, "the message store could not be read at start");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// The facade that cannot be built because more identities are held
/// than a client holds is logged as its own class, and not as a store
/// that could not be read (#769 r1 F3). Mutation: `app.rs` logging the
/// store's line for `FacadeFault::OverBound` -- the exact-line assertion
/// fails.
#[test]
fn a_facade_over_the_identity_bound_is_logged_as_that_class_alone() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let build = Build {
        make_fails: Some(FacadeFault::OverBound),
        endpoint_enabled: true,
    };
    let mut app = desktop(planted(&from, 1), &faults, &build);
    let line = until_line(&mut app, "more identities");
    assert_eq!(line, "more identities are held than a client holds");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// Wait, without turning the app, until the facade thread has ended, `die`
/// being the flag its probe and its `notify` hold ([`desktop_on`]). The
/// `notify` closure is the thread's own, dropped as the thread's closure
/// is, after the future that owns the command receiver: once only the test
/// holds the flag, a command can no longer be handed over. The probe runs
/// once a second. The ending is then found by the next pump, together with
/// whatever the person did meanwhile (a pumping wait would find it first).
fn wait_ended(die: &Arc<AtomicBool>) {
    let wait = common::Wait::on("the facade thread to end");
    while Arc::strong_count(die) != 1 {
        wait.check();
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// How many times the log says the transport side has stopped.
fn stop_lines() -> usize {
    lines()
        .iter()
        .filter(|l| *l == "the transport side has stopped")
        .count()
}

/// A command handed to a facade thread that has ended: the line says the
/// transport side has stopped, once however many pumps follow, and not
/// which command. The thread is made to end (its daemon probe panics)
/// after the start, with a conversation shown; opening it then asks for a
/// page, which nobody takes: the read is ended as a command that failed
/// with `ServiceStopped`, as a window read is in no model's in-flight set
/// and only the pump's refusal reaches it. Mutations: the line (`app.rs`,
/// `pump`) naming the command with `{command:?}` -- the exact-line
/// assertion fails; the pump dropping the commands a stop leaves
/// (`refused`) in place of failing them -- the `fetch page failed` line
/// is missing.
#[test]
fn a_command_for_a_stopped_facade_is_logged_as_that_class_alone() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let die = Arc::new(AtomicBool::new(false));
    let mut app = desktop_with_probe(planted(&from, 3), &faults, &WORKING, Arc::clone(&die));
    let key = direct(&from);
    until(&mut app, "the conversation's summary", |app| {
        app.side()
            .model()
            .conversations()
            .iter()
            .any(|c| c.key == key)
    });
    die.store(true, Ordering::SeqCst);
    wait_ended(&die);
    app.side_mut().surface_mut().0.0.select(key);
    let line = until_line(&mut app, "the transport side has stopped");
    assert_eq!(line, "the transport side has stopped");
    assert_eq!(
        until_line(&mut app, "fetch page failed"),
        "fetch page failed: ServiceStopped",
        "the refused read is ended"
    );
    for _ in 0..5 {
        turn(&mut app);
    }
    assert_eq!(stop_lines(), 1, "said once");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// An own card's Save handed to a facade thread that has ended is not left
/// in flight: it ends not saved, so the editor stops reading `CardSaving` and
/// the person can leave it (`app.slint`'s `hold-while-saving` holds every
/// way out while a Save runs). The stop claims nothing of the daemon: the
/// thread died, the daemon may run, and nothing reconnects, so the session
/// notice is not `NoDaemon`. The stop is found through `take`'s `Closed`
/// of its own making (the thread's channel is disconnected when the pump
/// runs, `wait_ended`); the refused send's arm is `app.rs`'s own unit
/// test's (`a_send_the_facade_refused_ends_its_command_failed`).
/// Mutations: `end_what_waits` ending neither its `refused` nor what is in
/// flight -- the state stays `Saving` and the wait for `NotSaved` runs out.
/// Either alone ends this Save, which is both refused and in flight, so
/// each survives alone here; the sweep alone is pinned by
/// `a_save_in_a_facade_that_dies_ends_not_saved_with_no_more_input`, whose
/// Save the facade held and nothing refused. `end_what_waits` calling
/// `ModelSide::stopped` in place of `fail_in_flight` -- the notice reads
/// `NoDaemon`.
#[test]
fn a_save_for_a_stopped_facade_ends_not_saved_and_frees_the_editor() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let die = Arc::new(AtomicBool::new(false));
    let mut app = desktop_with_probe(planted(&from, 3), &faults, &WORKING, Arc::clone(&die));
    until(&mut app, "the conversation's summary", |app| {
        !app.side().model().conversations().is_empty()
    });
    die.store(true, Ordering::SeqCst);
    wait_ended(&die);
    RAISED.with(|raised| {
        raised
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::SetOwnCard {
                name: NAME.to_owned(),
                surname: None,
                photo: PhotoEdit::Keep,
            }));
    });
    until(&mut app, "the Save to end", |app| {
        matches!(app.side().model().own_save(), OwnSaveState::NotSaved(_))
    });
    assert!(
        lines()
            .iter()
            .any(|l| l == "the transport side has stopped"),
        "control: the disconnect was found"
    );
    assert_ne!(
        app.side().model().session_notice(),
        Some(SessionNotice::NoDaemon),
        "a thread that ended says nothing of the daemon"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A Save the facade took and holds when its thread dies without sending
/// `Closed` (the probe panics, unwinding past it) ends not saved on the
/// pump after, with nothing sent to the thread: the channel's disconnect
/// is the stop. The facade holds the Save from starting its write
/// (`FacadeSide::hold_own_saves_while`), so it is in the facade's hands
/// when the thread goes. What this does not tell: that the Save had
/// reached the facade's queue and not the thread's command channel -- both
/// are unanswered. Mutation: `FacadeThread::take` ending silently on a
/// disconnected channel -- the Save stays `Saving` and the wait runs out.
#[test]
fn a_save_in_a_facade_that_dies_ends_not_saved_with_no_more_input() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    let die = Arc::new(AtomicBool::new(false));
    let dir = common::private_tempdir();
    let hold = dir.path().join("hold");
    std::fs::write(&hold, "").expect("held");
    let (a, _b) = FakeNetwork::pair(node(true), node(true));
    let mut app = desktop_held(
        a,
        planted(&from, 3),
        &faults,
        &WORKING,
        Arc::clone(&die),
        None,
        Some(hold),
    );
    until(&mut app, "the conversation's summary", |app| {
        !app.side().model().conversations().is_empty()
    });
    RAISED.with(|raised| {
        raised
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::SetOwnCard {
                name: NAME.to_owned(),
                surname: None,
                photo: PhotoEdit::Keep,
            }));
    });
    until(&mut app, "the Save to be under way", |app| {
        matches!(app.side().model().own_save(), OwnSaveState::Saving)
    });
    die.store(true, Ordering::SeqCst);
    // The person does nothing more: only turns, as a window wakes.
    until(&mut app, "the Save to end", |app| {
        matches!(app.side().model().own_save(), OwnSaveState::NotSaved(_))
    });
    assert_eq!(stop_lines(), 1, "the stop was found, and said once");
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A page read that fails is a command that failed: named by its kind and
/// the failure's class, with no row text and no peer. Mutation: the line
/// (`app.rs`, `Problem::Command`) printing `{command:?}` in place of the
/// command's name -- the exact-line assertion fails.
#[test]
fn a_failed_page_read_is_logged_by_the_command_and_the_class() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    faults.set_pages(Fault::Fail);
    let mut app = desktop(planted(&from, 3), &faults, &WORKING);
    select(&mut app, &from);
    let line = until_line(&mut app, "fetch page failed");
    assert_eq!(line, "fetch page failed: StorageUnavailable");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A read the store refuses for one row is a command that failed: the
/// line names the command and the class, and nothing of the row.
/// Mutation: the line (`app.rs`, `Problem::Command`) printing the row's
/// content -- the exact-line assertion fails.
#[test]
fn a_refused_mark_read_is_logged_by_the_command_and_the_class() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    for row in 1..=3 {
        faults.refuse_row(RowId::from_stored(row));
    }
    let mut app = desktop(planted(&from, 3), &faults, &WORKING);
    view(&app).set_window_focused(true);
    select(&mut app, &from);
    let line = until_line(&mut app, "mark read failed");
    assert_eq!(line, "mark read failed: StorageUnavailable");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// The message store that cannot be listed at the start: one fixed line,
/// and nothing the store holds. Mutation: the line (`app.rs`,
/// `FromFacade::ListingFailed`) saying what the model holds, `{:?}` of
/// its conversations' summaries -- the exact-line assertion fails.
#[test]
fn a_start_that_cannot_list_the_store_is_logged_as_that_class_alone() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    faults.set_start_listing(Fault::Fail);
    let mut app = desktop(planted(&from, 3), &faults, &WORKING);
    let line = until_line(&mut app, "the message store could not be listed");
    assert_eq!(line, "the message store could not be listed");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// The own card rows that cannot be read back: the class of the failure,
/// and no card. Mutation: the line (`app.rs`, `Problem::CardsNotRead`)
/// printing the model's contacts with `{:?}` after the class -- the
/// exact-line assertion fails.
#[test]
fn cards_that_cannot_be_read_are_logged_by_the_class() {
    let from = peer();
    let faults = Arc::new(StoreFaults::default());
    faults.set_cards_read(Fault::Fail);
    let mut app = desktop(planted(&from, 3), &faults, &WORKING);
    let line = until_line(&mut app, "cards or contacts could not be read");
    assert_eq!(
        line,
        "cards or contacts could not be read: StorageUnavailable"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A profile on disk with an identity key for [`human`]: what signs a
/// card.
fn keyed_profile() -> (tempfile::TempDir, IdentityKey) {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let paths = ProfilePaths::resolve_embedded(
        "default",
        TrustBoundary::new(dir.path()).expect("boundary"),
    )
    .expect("paths");
    // The TEST-ONLY key for `ENDPOINT_SEED`, written as `transportctl endpoint
    // init` would mint one, then opened as the client opens it.
    let signing = interweave_test_support::endpoint_keys::signing_key(ENDPOINT_SEED);
    let header = interweave_profile_config::endpoint_key::header_bytes(
        interweave_profile_config::endpoint_key::Custody::FilesystemOnly,
        human().as_str().as_bytes(),
        &signing.verifying_key().to_bytes(),
    )
    .expect("a header");
    let line = interweave_profile_config::endpoint_key::encode_record(&header, &signing.to_bytes());
    interweave_profile_config::create_private_exclusive_within(
        &identity_key::key_path(&paths, &human()),
        line.as_bytes(),
        paths.boundary(),
    )
    .expect("installed");
    let key = identity_key::open(&paths, &human(), &FilesystemCustody)
        .expect("opens")
        .expect("a key");
    (dir, key)
}

/// The other end of the pair as a facade of its own: it leases its
/// endpoint and sends cards, as the person on the other node would.
struct Remote {
    side: FacadeSide<FakeNode, FakeNode>,
    runtime: tokio::runtime::Runtime,
    now: u64,
    _dir: tempfile::TempDir,
}

impl Remote {
    fn new(node: &FakeNode) -> Self {
        let (dir, key) = keyed_profile();
        let client = TransportClient::new(
            node.clone(),
            node.clone(),
            HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human()],
                channels: vec![],
                max_payload_bytes: 49_152,
            },
            Box::new(|| 1_786_600_000_000),
            0,
        )
        .expect("facade");
        let mut side = FacadeSide::new(client, || 1_786_600_000_000);
        side.set_identity_key(key);
        let mut remote = Self {
            side,
            runtime: tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime"),
            now: 0,
            _dir: dir,
        };
        remote.side.start().expect("started");
        remote.turn();
        remote
    }

    fn turn(&mut self) {
        self.now += 1;
        drop(self.runtime.block_on(self.side.turn(self.now)));
    }

    /// Its card shared to `to`.
    fn share_card_to(&mut self, to: &TransportIdentity) {
        self.now += 1;
        let name = Command::SetOwnCard {
            name: NAME.to_owned(),
            surname: Some(SURNAME.to_owned()),
            photo: PhotoEdit::Keep,
        };
        for command in [name, Command::ShareCard(direct(to))] {
            drop(self.runtime.block_on(self.side.execute(command, self.now)));
        }
        self.turn();
    }
}

/// Both ends of a pair: the second a facade of its own, up and leased, and
/// the first a desktop with `faults` and `key`, its session ready. Also
/// the two peers, desktop first.
fn paired(
    faults: &Arc<StoreFaults>,
    key: Option<IdentityKey>,
) -> (Desktop, Remote, TransportIdentity, TransportIdentity) {
    let (a, b) = FakeNetwork::pair(node(true), node(true));
    let (desktop_peer, remote_peer) = (a.peer().clone(), b.peer().clone());
    let remote = Remote::new(&b);
    let mut app = desktop_on(
        a,
        planted(&remote_peer, 1),
        faults,
        &WORKING,
        Arc::new(AtomicBool::new(false)),
        key,
    );
    until_line(&mut app, "session ready");
    (app, remote, desktop_peer, remote_peer)
}

/// A card that arrives while the store cannot be listed again: the line
/// says that unread messages could not be read again, and nothing of the
/// card. Mutation: the line (`app.rs`, `Problem::UnreadNotListed`)
/// printing the update's content with `{:?}` -- the exact-line assertion
/// fails.
#[test]
fn an_unread_listing_that_fails_is_logged_by_the_class() {
    let faults = Arc::new(StoreFaults::default());
    faults.set_unread_listing(Fault::Fail);
    let (mut app, mut remote, desktop_peer, _) = paired(&faults, None);
    remote.share_card_to(&desktop_peer);
    let line = until_line(&mut app, "unread messages could not be read again");
    assert_eq!(
        line,
        "unread messages could not be read again: StorageUnavailable"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A row of what schema v14 discarded that the store cannot read -- its
/// value the planted body, so the line can be seen to hold none of it --
/// is said once, by its class, however many starts read it: the start's
/// and a relist's alike. Mutations: the line (`app.rs`,
/// `Problem::MigratedNotRead`) printing the row or `{:?}` of the store's
/// error -- the exact-line assertion fails; the model side saying it at
/// every start -- the count fails.
#[test]
fn a_migration_row_that_cannot_be_read_is_logged_once_by_the_class() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let mut store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("opens");
    plant(&mut store, &peer(), 1);
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute(
            "INSERT INTO settings (key, value) VALUES ('v14_discarded', ?1)",
            [BODY],
        )
        .expect("a row this build cannot read");
    assert!(store.discarded_at_v14().is_err(), "control: unreadable");
    let faults = Arc::new(StoreFaults::default());
    let mut app = desktop(store, &faults, &WORKING);
    let line = until_line(&mut app, "what the update removed could not be read");
    assert_eq!(line, "what the update removed could not be read: Corrupt");
    // A relist reads the row again: the facade starts once more.
    app.side_mut()
        .apply(interweave_human_app_core::Update::Started(Box::new(
            app_start_again(&path),
        )));
    app.pump();
    let said = lines()
        .iter()
        .filter(|l| l.starts_with("what the update removed"))
        .count();
    assert_eq!(said, 1, "once");
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}

/// A second start of the store at `path`, as a relist reads it.
fn app_start_again(path: &std::path::Path) -> interweave_human_app_core::Start {
    let (a, _b) = FakeNetwork::pair(node(true), node(true));
    let store = HumanStore::open(path, &human(), StoreOptions::default()).expect("opens");
    let client = TransportClient::new(
        a.clone(),
        a,
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: vec![],
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("facade");
    let start = FacadeSide::new(client, || 1_786_600_000_000)
        .start()
        .expect("started");
    assert!(
        start.migrated_unread.is_some(),
        "control: read again, failed"
    );
    start
}

/// An own card the remote end accepts while the store cannot record the
/// share: the line says so by the class alone, and not the card. The
/// card is shared by the desktop's own facade (Share, raised as the view
/// would) and its row reaches Accepted at the leased remote endpoint.
/// Mutation: the line (`app.rs`, `Problem::ShareNotRecorded`) printing
/// `{why:?}` and the model's own card -- the exact-line assertion fails.
#[test]
fn a_share_that_cannot_be_recorded_is_logged_by_the_class() {
    let faults = Arc::new(StoreFaults::default());
    faults.set_share_record(Fault::Fail);
    let (_dir, key) = keyed_profile();
    let (mut app, _remote, _, remote_peer) = paired(&faults, Some(key));
    RAISED.with(|raised| {
        raised.borrow_mut().extend([
            ViewEvent::Intent(Intent::SetOwnCard {
                name: NAME.to_owned(),
                surname: Some(SURNAME.to_owned()),
                photo: PhotoEdit::Keep,
            }),
            ViewEvent::Intent(Intent::ShareCard(direct(&remote_peer))),
        ]);
    });
    let line = until_line(&mut app, "a card was accepted and its share");
    assert_eq!(
        line,
        "a card was accepted and its share could not be recorded yet: StorageUnavailable"
    );
    assert_content_free();
    assert!(app.close(Duration::from_secs(5)), "the facade thread ended");
}
