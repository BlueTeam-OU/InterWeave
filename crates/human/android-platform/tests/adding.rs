// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Creating an identity through the embedded host (plan section 30,
//! Stage 22 step 3; ADR-0061 decision 7; `design/2026-11-04-identities.md`
//! section 6.2): the Service's roster holds an identity made while it
//! runs with no restart, and the view hears it before anything of it.
//!
//! Over the real embedded host -- its real administrative port, real
//! `endpoint-keys/` and the real store -- in this process, and the real
//! facade thread; the view is a hub link read directly. What this does
//! NOT prove: a screen (the Activity-level `ViewSide` is host-tested in
//! `view_side.rs`), a device, or the Keystore: every key here is TEST-ONLY,
//! sealed under the filesystem custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{
    Held, ServiceHost, ServiceLaunch, StartRefused, ToView, ViewLink,
};
use interweave_human_app_core::{AddAct, AddTold, Update};
use interweave_human_store::identity_key;
use interweave_human_store::key_custody::{FilesystemCustody, KeyCipher};
use interweave_human_transport_client::AddOutcome;
use interweave_human_ui_model::HeldIdentity;
use interweave_profile_config::{ProfilePaths, TrustBoundary};
use interweave_transport_api::EndpointId;

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);
const GRACE: Duration = Duration::from_secs(1);
/// How long a start with no view attached is given to settle.
const SETTLE: Duration = Duration::from_secs(3);

/// An app data directory as the platform hands it over: private, under a
/// parent that is not.
struct App {
    _root: tempfile::TempDir,
    dir: PathBuf,
}

fn app() -> App {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    App { _root: root, dir }
}

fn paths(app: &App) -> ProfilePaths {
    ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("a boundary"))
        .expect("paths")
}

fn start(app: &App, service: &ServiceHost) -> Result<(), StartRefused> {
    service.start(ServiceLaunch {
        app_data_dir: app.dir.clone(),
        profile: PROFILE.to_owned(),
        identity: interweave_profile_identity::ProfileIdentity::generate(),
        store_cipher: Box::new(FilesystemCustody),
        unlock: None,
    })
}

fn start_offline(app: &App, service: &ServiceHost) -> Result<(), StartRefused> {
    let cipher: Arc<dyn KeyCipher + Send + Sync> = Arc::new(FilesystemCustody);
    service.start_without_network(&app.dir, PROFILE, cipher)
}

/// What a view was sent, in the order it was sent, reduced to what these
/// tests hold.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    Held(Vec<EndpointId>),
    HeldMore(Vec<EndpointId>),
    /// An update for the identity: whether it is `Update::Started`.
    Update(EndpointId, bool),
    /// The held rows' identities.
    Rows(Vec<EndpointId>),
    Add(AddTold),
}

/// A view attached to the hub, and what it has been sent.
struct View {
    link: ViewLink,
    said: Vec<Said>,
    rows: Vec<HeldIdentity>,
    held: Option<Held>,
}

impl View {
    fn attach(service: &ServiceHost) -> Self {
        Self {
            link: service.hub().attach(Arc::new(|| {})),
            said: Vec::new(),
            rows: Vec::new(),
            held: None,
        }
    }

    fn take(&mut self) {
        for message in self.link.take() {
            match message {
                ToView::Held(held) => {
                    self.said.push(Said::Held(held.held.clone()));
                    self.held = Some(held);
                }
                ToView::HeldMore(more) => self.said.push(Said::HeldMore(more)),
                ToView::Update(identity, update) => self.said.push(Said::Update(
                    identity,
                    matches!(*update, Update::Started(_)),
                )),
                ToView::Identities(rows) => {
                    self.said.push(Said::Rows(
                        rows.iter()
                            .map(|r| EndpointId::parse_derived(r.key.as_str()).expect("an id"))
                            .collect(),
                    ));
                    self.rows = rows;
                }
                ToView::Add(told) => self.said.push(Said::Add(told)),
                _ => {}
            }
        }
    }

    /// Wait for `done`, taking what is sent meanwhile.
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + WAIT;
        loop {
            self.take();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{what} within {WAIT:?}: {:?}",
                self.said
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn told(&self, told: &AddTold) -> bool {
        self.said.contains(&Said::Add(told.clone()))
    }

    fn at(&self, said: &Said) -> Option<usize> {
        self.said.iter().position(|s| s == said)
    }

    /// The identity a Create ended Created with.
    fn created(&self) -> Option<EndpointId> {
        self.said.iter().find_map(|s| match s {
            Said::Add(AddTold::Ended {
                outcome: AddOutcome::Created { endpoint, .. },
                ..
            }) => Some(endpoint.clone()),
            _ => None,
        })
    }
}

/// A started network service over a provisioned profile, a view attached
/// and told the first identity, and the add form opened and Create
/// offered.
fn offered(app: &App) -> (ServiceHost, View, EndpointId) {
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    start(app, &service).expect("the service starts");
    let mut view = View::attach(&service);
    view.until("the first identity's rows", |v| {
        v.said.iter().any(|s| matches!(s, Said::Rows(_)))
    });
    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    view.until("Create offered", |v| v.told(&AddTold::Offered));
    (service, view, first)
}

fn create(service: &ServiceHost, name: &str) {
    assert_eq!(
        service.hub().add(AddAct::Create {
            name: name.to_owned(),
            surname: None,
            photo: None,
        }),
        Ok(())
    );
}

/// A Create through the real embedded host makes the identity, seals its
/// key under `endpoint-keys/`, holds it with no restart and leaves the
/// front as it was; the view hears it held before it hears any update
/// for it and before a held list naming it, then its start, then the
/// held list. Mutations (run, each failing it): the network roster built
/// without `.adding(factory)` -- the form is never answered and the wait
/// times out; `HeldMore` told after the identity's start update -- the
/// order assert fails; the loop never taking the identities held -- no
/// `HeldMore` and the wait times out. The turn's own updates published
/// before the held identities are told is held by the facade's unit test
/// (`a_created_identity_is_named_before_any_update_for_it`), since the integration run did not fail on it.
#[test]
fn a_create_through_the_embedded_host_holds_the_identity_before_any_update_for_it() {
    let app = app();
    let (service, mut view, first) = offered(&app);
    create(&service, "Work");
    view.until("the identity held and its rows told", |v| {
        v.created().is_some_and(|made| {
            v.said
                .iter()
                .any(|s| matches!(s, Said::Rows(rows) if rows.contains(&made)))
        })
    });
    let made = view.created().expect("created");
    assert_ne!(made, first);

    let more = view
        .at(&Said::HeldMore(vec![made.clone()]))
        .expect("told it held");
    let first_for_it = view
        .said
        .iter()
        .position(|s| matches!(s, Said::Update(id, _) if *id == made))
        .expect("an update for it");
    let rows_naming_it = view
        .said
        .iter()
        .position(|s| matches!(s, Said::Rows(rows) if rows.contains(&made)))
        .expect("rows naming it");
    assert!(more < first_for_it, "{:?}", view.said);
    assert!(more < rows_naming_it, "{:?}", view.said);
    assert_eq!(
        view.at(&Said::Update(made.clone(), true)),
        Some(first_for_it),
        "its start is its first update: {:?}",
        view.said
    );
    assert!(
        view.told(&AddTold::Held(made.clone())),
        "told held: {:?}",
        view.said
    );

    let rows = view.rows.clone();
    assert_eq!(rows.len(), 2, "two identities held now");
    assert!(rows[0].is_first && rows[0].key.as_str() == first.as_str());
    assert!(!rows[1].is_first && rows[1].key.as_str() == made.as_str());
    assert_eq!(
        view.held.as_ref().map(|h| h.front.clone()),
        Some(first),
        "the front unchanged"
    );
    assert!(
        identity_key::key_path(&paths(&app), &made).exists(),
        "its key file is under endpoint-keys"
    );
    let _ = service.stop(GRACE);
}

/// A view that attaches after the Create is told a held list that
/// includes the new identity, in front of nothing new, and the rows
/// naming it. Mutation: the hub's `held_more` not growing the list it
/// keeps -- the late view's list names the first identity alone.
#[test]
fn a_view_attached_after_a_create_is_told_the_new_identity_held() {
    let app = app();
    let (service, mut view, first) = offered(&app);
    create(&service, "Work");
    view.until("the identity held", |v| {
        v.created().is_some_and(|made| {
            v.said
                .iter()
                .any(|s| matches!(s, Said::Rows(rows) if rows.contains(&made)))
        })
    });
    let made = view.created().expect("created");

    let mut late = View::attach(&service);
    late.until("the late view's rows", |v| {
        v.said.iter().any(|s| matches!(s, Said::Rows(_)))
    });
    assert_eq!(
        late.said.first(),
        Some(&Said::Held(vec![first.clone(), made.clone()])),
        "{:?}",
        late.said
    );
    assert_eq!(
        late.held.as_ref().map(|h| h.front.clone()),
        Some(first),
        "the front is the first"
    );
    assert_eq!(late.rows.len(), 2);
    let _ = service.stop(GRACE);
}

/// A pending-add record naming a key sealed in `endpoint-keys/` and
/// listed by the daemon -- as an earlier run's form whose add ended
/// unknown left them: the service has run once, nothing holds the store,
/// and the record is written under the identity the store opens as.
fn left_by_an_earlier_run(app: &App) -> (EndpointId, EndpointId) {
    use interweave_human_store::{HumanStore, StoreOptions};
    use interweave_profile_config::endpoint_overlay::{Added, EndpointOverlay};
    use interweave_profile_config::{ClientKind, ProfileConfig, endpoint_key};
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let paths = paths(app);
    let service = ServiceHost::new();
    start_offline(app, &service).expect("the posture starts");
    service.stop(GRACE).expect("it ran");
    let key = identity_key::create(&paths, &FilesystemCustody).expect("a key");
    let found = key.endpoint().clone();
    let mut store =
        HumanStore::open_profile(&paths, &FilesystemCustody, &first, StoreOptions::default())
            .expect("the store");
    store.add_pending_add(&found).expect("a record");
    drop(store);
    let config = ProfileConfig::load(&paths).expect("the profile");
    match EndpointOverlay::default().add(
        &config.endpoints,
        Some(&paths),
        &endpoint_key::key_file_name(&found),
        "found",
        vec![ClientKind::parse("human-client").expect("a kind")],
    ) {
        Added::Added { overlay, .. } => overlay
            .write_within(&EndpointOverlay::path_for(&paths), paths.boundary())
            .expect("written"),
        other => panic!("{other:?}"),
    }
    (first, found)
}

/// The key files under `endpoint-keys/` now.
fn key_files(app: &App, first: &EndpointId) -> std::collections::BTreeSet<PathBuf> {
    let path = identity_key::key_path(&paths(app), first);
    let Some(dir) = path.parent() else {
        panic!("a key path has a directory");
    };
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "key"))
                .collect()
        })
        .unwrap_or_default()
}

/// The service stopping and starting under an open add form whose key
/// was made (identities §6.2, "When the network service stops or starts
/// under the form"; acceptance 11f's second run, with the Create held
/// where the key and its record are written and the add not yet sent): the
/// record is the open form's, so the settle at the new start leaves it,
/// no seed is asked again, and a Create after the start makes the one
/// identity of the same key, no second. Over the real embedded host and
/// the real facade thread twice. Mutations (run, each failing it):
/// `FacadeLoop::spawn` not taking the parked form over -- the settle at
/// the new start discards the key and the Create ends with no identity of
/// it; the facade not parking its form at its end -- the same;
/// `Roster::adopt_form` not answering the seed -- the second Create is
/// told no seed and never ends.
#[test]
fn a_stop_and_a_start_leave_the_open_forms_key_and_record_and_its_create_lands_the_same_key() {
    let app = app();
    let (service, mut view, first) = offered(&app);
    let before = key_files(&app, &first);
    service.hub().hold_turns_for_test();
    // A turn under way when the hold was set may still take the Create's
    // steps: wait past two of the facade's polls.
    std::thread::sleep(Duration::from_millis(250));
    create(&service, "Work");
    let deadline = Instant::now() + WAIT;
    while key_files(&app, &first) == before {
        assert!(Instant::now() < deadline, "the key was made");
        std::thread::sleep(Duration::from_millis(20));
    }
    let made: Vec<PathBuf> = key_files(&app, &first)
        .difference(&before)
        .cloned()
        .collect();
    assert_eq!(made.len(), 1, "one key: {made:?}");

    let stopped = service.stop(GRACE).expect("it ran");
    assert!(stopped.session_closed, "the facade closed in time");
    service.hub().release_turns_for_test();
    start(&app, &service).expect("the service starts again");
    view.until("the start's rows", |v| {
        v.said.iter().filter(|s| matches!(s, Said::Rows(_))).count() >= 2
    });
    let seeds_told = view
        .said
        .iter()
        .filter(|s| **s == Said::Add(AddTold::Offered))
        .count();
    // Past the first turn's settle, which is owed at the first turn.
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(
        key_files(&app, &first).difference(&before).count(),
        1,
        "the settle at the start left the open form's key"
    );

    create(&service, "Work");
    view.until("the Create ends", |v| v.created().is_some());
    let made_id = view.created().expect("created");
    assert!(
        identity_key::key_path(&paths(&app), &made_id) == made[0],
        "the same key, not a second"
    );
    assert_eq!(key_files(&app, &first).difference(&before).count(), 1);
    assert_eq!(
        view.said
            .iter()
            .filter(|s| **s == Said::Add(AddTold::Offered))
            .count(),
        seeds_told,
        "no seed asked at the start: {:?}",
        view.said
    );
    let _ = service.stop(GRACE);
}

/// The stop and start of the test above with the old facade past its
/// stop's grace -- a held command outlasts it -- so the new facade starts
/// while the old thread is alive and parks its form later
/// (`human-client-android.md`, a facade past its stop): the start settles
/// nothing and makes no form of its own meanwhile, the key stays, and the
/// form the old facade parks at its end is the new one's, so the Create
/// that follows makes the one identity of the same key, no second.
/// Mutations: `FacadeLoop::spawn` not holding for a facade alive (`take_form`
/// answering `Done`) -- the key is removed by the start's settle, the
/// first assert fails; `Hub::take_form` not waiting for the older
/// facade's end -- the same.
#[test]
fn a_start_over_a_facade_past_its_stop_waits_for_its_form_and_creates_the_same_key() {
    let app = app();
    let (service, mut view, first) = offered(&app);
    let before = key_files(&app, &first);
    service.hub().hold_turns_for_test();
    std::thread::sleep(Duration::from_millis(1_000));
    create(&service, "Work");
    let deadline = Instant::now() + WAIT;
    while key_files(&app, &first) == before {
        assert!(Instant::now() < deadline, "the key was made");
        std::thread::sleep(Duration::from_millis(20));
    }
    let made: Vec<PathBuf> = key_files(&app, &first)
        .difference(&before)
        .cloned()
        .collect();
    assert_eq!(made.len(), 1, "one key: {made:?}");

    let release = service.hub().hold_commands_for_test();
    let parked = service.hub().commands_parked_for_test();
    assert!(
        service
            .hub()
            .command(
                None,
                interweave_human_app_core::Command::MarkRead(
                    interweave_human_ui_model::RowId::from_stored(4_242)
                )
            )
            .is_ok()
    );
    parked.recv_timeout(WAIT).expect("the command parks");
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(!stopped.session_closed, "the command outlasted the grace");
    service.hub().release_turns_for_test();
    start(&app, &service).expect("the service starts again");
    // The view's carried form says it is open at the start.
    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    // Past the first turn's settle, which is held.
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(
        key_files(&app, &first).difference(&before).count(),
        1,
        "the start settled the record of a form the older facade may still park"
    );
    let offered_before = view
        .said
        .iter()
        .filter(|s| **s == Said::Add(AddTold::Offered))
        .count();
    // Held again: the Create's add is not sent before the form is taken.
    service.hub().hold_turns_for_test();
    drop(release);
    view.until("the form taken over and opened", |v| {
        v.said
            .iter()
            .filter(|s| **s == Said::Add(AddTold::Offered))
            .count()
            > offered_before
    });
    service.hub().release_turns_for_test();
    create(&service, "Work");
    view.until("the Create ends", |v| v.created().is_some());
    let made_id = view.created().expect("created");
    assert!(
        identity_key::key_path(&paths(&app), &made_id) == made[0],
        "the same key, not a second"
    );
    assert_eq!(key_files(&app, &first).difference(&before).count(), 1);
    let _ = service.stop(GRACE);
}

/// The start over a facade past its stop, as the test above, with the
/// person leaving the form while the start still waits: the `Left` is
/// deferred and carried out on the form the older facade parks, so its
/// record goes to the settle at the next turn and no form stays open that
/// no view shows. Mutation: `Roster::add` not deferring a `Left` while
/// held -- at the deadline the key is still there and no identity holds it.
#[test]
fn a_form_left_while_the_start_waits_for_the_older_facade_is_settled() {
    let app = app();
    let (service, mut view, first) = offered(&app);
    let before = key_files(&app, &first);
    service.hub().hold_turns_for_test();
    std::thread::sleep(Duration::from_millis(1_000));
    create(&service, "Work");
    let deadline = Instant::now() + WAIT;
    while key_files(&app, &first) == before {
        assert!(Instant::now() < deadline, "the key was made");
        std::thread::sleep(Duration::from_millis(20));
    }

    let release = service.hub().hold_commands_for_test();
    let parked = service.hub().commands_parked_for_test();
    assert!(
        service
            .hub()
            .command(
                None,
                interweave_human_app_core::Command::MarkRead(
                    interweave_human_ui_model::RowId::from_stored(4_242)
                )
            )
            .is_ok()
    );
    parked.recv_timeout(WAIT).expect("the command parks");
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(!stopped.session_closed, "the command outlasted the grace");
    service.hub().release_turns_for_test();
    start(&app, &service).expect("the service starts again");
    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    assert_eq!(service.hub().add(AddAct::Left), Ok(()));
    std::thread::sleep(Duration::from_millis(1_500));
    assert_eq!(
        key_files(&app, &first).difference(&before).count(),
        1,
        "no settle while the older facade may still park"
    );
    drop(release);
    // The settle of the left form's record either takes its key or, when
    // the add the Create had sent reached the daemon before the older
    // session closed (a loaded host decides it), holds the id as an
    // identity and keeps the key, as in the window-gone cases below. Met
    // as 2 of 20 runs failing at a host load of about 30 while the case
    // waited for the key alone. A form still kept open is settled neither
    // way: every settle skips its record.
    let deadline = Instant::now() + WAIT;
    loop {
        view.take();
        let took = key_files(&app, &first).difference(&before).count() == 0;
        let held = view.held.as_ref().is_some_and(|h| h.held.len() > 1)
            || view.said.iter().any(|s| matches!(s, Said::HeldMore(_)));
        if took || held {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the left form's record was never settled: its key stays and no identity holds it"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = service.stop(GRACE);
}

/// Where the view that showed the open form stands when the network
/// service stops and starts under it.
#[derive(Clone, Copy)]
enum ViewIs {
    /// Dropped before the service stops: the window is gone while the
    /// facade still runs.
    GoneWhileRunning,
    /// Dropped after the stop, before the start.
    GoneWhileStopped,
    /// Still held, and another attached after the stop: a window made
    /// again shows no form.
    ReplacedWhileStopped,
    /// Still held, and another attached before the stop: a window made
    /// again while the facade runs shows no form either (#811 review F21).
    ReplacedWhileRunning,
    /// As [`Self::ReplacedWhileRunning`], the new window opening the list
    /// of identities before the stop: an add act, not one of the form
    /// (#811 re-review of F21).
    ReplacedAndListedWhileRunning,
}

/// The service stopping and starting under an open add form whose key
/// was made (as the test above), with the view that showed it gone or
/// replaced: the form is not open in any window, so the hub keeps none
/// for the next facade and the settle at the new start takes the form's
/// record and key, as the leaving of a form does. Over the real embedded
/// host and the real facade thread twice.
fn a_form_whose_window_is_gone_is_settled_at_the_next_start(view_is: ViewIs) {
    let app = app();
    let (service, view, first) = offered(&app);
    let before = key_files(&app, &first);
    service.hub().hold_turns_for_test();
    // A turn under way when the hold was set may still take the Create's
    // steps, and on a loaded host one runs long: past it, and the case
    // says so if the Create landed anyway.
    std::thread::sleep(Duration::from_millis(1_000));
    create(&service, "Work");
    let deadline = Instant::now() + WAIT;
    while key_files(&app, &first) == before {
        assert!(Instant::now() < deadline, "the key was made");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut view = Some(view);
    view.as_mut().expect("held").take();
    assert!(
        view.as_ref().expect("held").created().is_none(),
        "the Create landed before the stop: a turn ran after the hold"
    );
    let mut replacement = None;
    match view_is {
        ViewIs::GoneWhileRunning => drop(view.take()),
        ViewIs::ReplacedWhileRunning => replacement = Some(View::attach(&service)),
        ViewIs::ReplacedAndListedWhileRunning => {
            replacement = Some(View::attach(&service));
            assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
        }
        ViewIs::GoneWhileStopped | ViewIs::ReplacedWhileStopped => {}
    }
    let stopped = service.stop(GRACE).expect("it ran");
    assert!(stopped.session_closed, "the facade closed in time");
    match view_is {
        ViewIs::GoneWhileRunning
        | ViewIs::ReplacedWhileRunning
        | ViewIs::ReplacedAndListedWhileRunning => {}
        ViewIs::GoneWhileStopped => drop(view.take()),
        ViewIs::ReplacedWhileStopped => replacement = Some(View::attach(&service)),
    }
    service.hub().release_turns_for_test();
    start(&app, &service).expect("the service starts again");
    // The first turn's settle takes the key: waited for, not slept past,
    // since a loaded host runs it late. The add the stopped Create had
    // sent may have reached the daemon before the session closed, which a
    // loaded host decides (the act sends the add, its answer waits for a
    // turn): the settle then finds the id listed and holds it as an
    // identity, keeping its key -- the settle has run on the form's record
    // all the same. A probe window attached after the start hears the held
    // list, so the case waits for either end. Met as 4 of 12 runs failing
    // at a host load of 20, the settle's report reading `Identity` for
    // the form's id and the key never removed.
    let mut probe = replacement.take().unwrap_or_else(|| View::attach(&service));
    let deadline = Instant::now() + WAIT;
    loop {
        probe.take();
        let took = key_files(&app, &first).difference(&before).count() == 0;
        let held = probe.held.as_ref().is_some_and(|h| h.held.len() > 1)
            || probe.said.iter().any(|s| matches!(s, Said::HeldMore(_)));
        if took || held {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the settle at the start neither took the key nor made an identity of a form no window shows"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = service.stop(GRACE);
    drop((view, probe));
}

/// Mutations (run, each failing the one it names): `park_form` keeping
/// the form with no live viewer -- this one fails; `ViewLink`'s drop not
/// clearing the slot -- the next fails; `attach` not clearing it -- the
/// last fails.
#[test]
fn a_form_parked_for_a_view_that_is_gone_is_left_to_the_settle() {
    a_form_whose_window_is_gone_is_settled_at_the_next_start(ViewIs::GoneWhileRunning);
}

#[test]
fn a_form_parked_and_its_view_dropped_before_the_start_is_left_to_the_settle() {
    a_form_whose_window_is_gone_is_settled_at_the_next_start(ViewIs::GoneWhileStopped);
}

#[test]
fn a_form_parked_and_another_view_attached_before_the_start_is_left_to_the_settle() {
    a_form_whose_window_is_gone_is_settled_at_the_next_start(ViewIs::ReplacedWhileStopped);
}

/// Mutation (run): `park_form` deciding by any live viewer, not by the one
/// that last acted on the form -- this one fails.
#[test]
fn a_form_parked_after_another_view_attached_while_running_is_left_to_the_settle() {
    a_form_whose_window_is_gone_is_settled_at_the_next_start(ViewIs::ReplacedWhileRunning);
}

/// Mutation (run): `Hub::add` recording the view for the list's opening
/// too -- this one fails.
#[test]
fn a_form_parked_after_another_view_opened_the_list_is_left_to_the_settle() {
    a_form_whose_window_is_gone_is_settled_at_the_next_start(ViewIs::ReplacedAndListedWhileRunning);
}

/// What the store of the profile names as pending adds, read once the
/// service has stopped and nothing holds the store.
fn pending_adds(app: &App, first: &EndpointId) -> Vec<EndpointId> {
    use interweave_human_store::{HumanStore, StoreOptions};
    HumanStore::open_profile(
        &paths(app),
        &FilesystemCustody,
        first,
        StoreOptions::default(),
    )
    .expect("the store")
    .pending_adds()
    .expect("the record")
}

/// A record an earlier run left, whose id the daemon lists with its key
/// file at its key path, is settled at the service's start with no
/// restart: the id is held after the start, named to the view before any
/// update for it, and the record is gone and the key kept. Through the
/// real embedded host and the real facade thread. Mutations (run, each
/// failing it): the roster built without `.adding(factory)` -- nothing is
/// settled; `HeldMore` told after the identity's start update -- the
/// order assert fails.
#[test]
fn a_record_left_by_an_earlier_run_is_settled_at_start_through_the_real_thread() {
    let app = app();
    let (first, found) = left_by_an_earlier_run(&app);
    assert_eq!(
        pending_adds(&app, &first),
        std::slice::from_ref(&found),
        "the control"
    );
    let service = ServiceHost::new();
    let mut view = View::attach(&service);
    start(&app, &service).expect("the service starts");
    view.until("the found identity held and its rows told", |v| {
        v.told(&AddTold::Held(found.clone()))
            && v.said
                .iter()
                .any(|s| matches!(s, Said::Rows(rows) if rows.contains(&found)))
    });
    assert_eq!(
        view.said.first(),
        Some(&Said::Held(vec![first.clone()])),
        "the start named the first alone: a record names no identity yet"
    );
    let more = view
        .at(&Said::HeldMore(vec![found.clone()]))
        .expect("told it held");
    let first_for_it = view
        .said
        .iter()
        .position(|s| matches!(s, Said::Update(id, _) if *id == found))
        .expect("an update for it");
    assert!(more < first_for_it, "{:?}", view.said);
    assert_eq!(
        view.at(&Said::Update(found.clone(), true)),
        Some(first_for_it),
        "its start is its first update: {:?}",
        view.said
    );
    let held = view
        .at(&Said::Add(AddTold::Held(found.clone())))
        .expect("told");
    let rows = view
        .said
        .iter()
        .position(|s| matches!(s, Said::Rows(rows) if rows.contains(&found)))
        .expect("rows");
    assert!(more < held && more < rows, "{:?}", view.said);
    assert_eq!(
        view.held.as_ref().map(|h| h.front.clone()),
        Some(first.clone()),
        "the front unchanged"
    );
    let _ = service.stop(GRACE);
    assert!(
        pending_adds(&app, &first).is_empty(),
        "the record is deleted"
    );
    assert!(
        identity_key::key_path(&paths(&app), &found).exists(),
        "the key is kept"
    );
}

/// A settle at the service's start, told before any view is attached (a
/// restart of the Service with no Activity bound), reaches the view that
/// attaches after it, once: the identity it held is told held, and a
/// second view attached after is told nothing of it. Through the real
/// embedded host and facade thread; the pause lets the first turn's
/// settle finish with no view, so a settle slower than it is told live
/// and this passes without the replay -- the mutations below each failed
/// it at this pause. Mutations (run, each failing it): `Hub::add_told`
/// keeping nothing, or `Hub::attach` not replaying what it kept -- the
/// wait for the told times out; `attach` not clearing what it replayed
/// -- the second view's assert fails.
#[test]
fn a_settle_at_start_told_before_any_view_reaches_the_view_attached_after_it() {
    let app = app();
    let (first, found) = left_by_an_earlier_run(&app);
    let service = ServiceHost::new();
    start(&app, &service).expect("the service starts");
    std::thread::sleep(SETTLE);
    let mut view = View::attach(&service);
    view.until("the settle told to the view attached after it", |v| {
        v.told(&AddTold::Held(found.clone()))
    });
    let mut later = View::attach(&service);
    std::thread::sleep(Duration::from_millis(200));
    later.take();
    assert!(
        !later.said.iter().any(|s| matches!(s, Said::Add(_))),
        "told once: {:?}",
        later.said
    );
    let _ = service.stop(GRACE);
    assert!(
        pending_adds(&app, &first).is_empty(),
        "the record is deleted"
    );
}

/// Over the network-denied posture the offline binding's administrative
/// port answers `BackendUnavailable`, so no add or settle goes any
/// further than its first call: a record an earlier run left is neither
/// settled nor discarded at the start or at the list's opening, the key
/// stays beside it for the next start that has the network and nothing
/// is held or told; the form's seed ask ends unanswered, `NoSeed`, so
/// Create is not offered, and a Create made nothing, wrote no key and
/// holds no identity. Mutation (run, failing it): the offline roster
/// built without `.adding(factory)` -- the form is never answered and the
/// wait for `NoSeed` times out.
#[test]
fn over_the_offline_posture_a_settle_and_a_create_stop_at_their_first_call() {
    let app = app();
    let (first, found) = left_by_an_earlier_run(&app);
    let service = ServiceHost::new();
    let mut view = View::attach(&service);
    start_offline(&app, &service).expect("the posture starts");
    view.until("the first identity's rows", |v| {
        v.said.iter().any(|s| matches!(s, Said::Rows(_)))
    });

    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    view.until("the seed ask ended", |v| v.told(&AddTold::NoSeed));
    assert!(view.told(&AddTold::WaitsSeed), "it waited first");
    assert!(!view.told(&AddTold::Offered), "Create is not offered");
    let told_before = view
        .said
        .iter()
        .filter(|s| matches!(s, Said::Add(_)))
        .count();
    create(&service, "Work");
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("the Create answered", |v| {
        v.said.iter().filter(|s| matches!(s, Said::Add(_))).count() > told_before
    });
    // The list's settle has had its turns by then: the Create's answer
    // went through the same loop after it.
    std::thread::sleep(Duration::from_millis(500));
    view.take();
    let tails: Vec<_> = view
        .said
        .iter()
        .filter_map(|s| match s {
            Said::Add(told) => Some(told.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        tails,
        [AddTold::WaitsSeed, AddTold::NoSeed, AddTold::CreateNoSeed],
        "nothing made, ended or held"
    );
    assert!(
        !view.said.iter().any(|s| matches!(s, Said::HeldMore(_))),
        "{:?}",
        view.said
    );
    assert_eq!(
        view.held.as_ref().map(|h| h.held.clone()),
        Some(vec![first.clone()])
    );
    let _ = service.stop(GRACE);
    assert_eq!(
        pending_adds(&app, &first),
        std::slice::from_ref(&found),
        "the record is kept for the next start"
    );
    assert!(identity_key::key_path(&paths(&app), &found).exists());
    let mut keys = identity_key::sealed(&paths(&app)).expect("the keys");
    keys.sort();
    let mut expected = vec![first, found];
    expected.sort();
    assert_eq!(keys, expected, "the first's and the found, none made");
}
