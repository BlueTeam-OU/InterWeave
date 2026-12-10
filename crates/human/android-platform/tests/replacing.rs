// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! "Replace with a new identity" of an added identity on Android (plan
//! section 30, Stage 22; ADR-0067 decision 5; identity-key design
//! sections 5.3 and 5.4), what a replacement the service's end
//! stopped leaves for the next start, and a press refused before step 1
//! (acceptance 44's first run), told with the action it refused.
//!
//! The act enters through the hub (`IdentityAct::ReplaceAsked`, then
//! `Replace`), runs in the roster the Service builds, and is read as the
//! view hears it (`ToView::Identity`, `ToView::Identities`) and from the
//! key files the host's `endpoint-keys/` holds.
//!
//! Over the real embedded host, its real administrative port, the real
//! store, roster and facade thread. What this does NOT prove: a screen
//! (the view offers Replace where the held row reads a key problem and
//! a card name; that is read here from the rows told, not drawn; the
//! refusal's line, its focus and Shift+Tab are ui-slint's
//! `tests/replacing.rs`, at the phone's width), a device or the
//! Keystore: every key here is TEST-ONLY, sealed under the filesystem
//! custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ToView, ViewLink};
use interweave_human_app_core::{AddAct, AddTold, IdentityAct, IdentityTold, ReplaceState, Update};
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_human_store::identity_key;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_ui_model::{HeldIdentity, IdentityState, ProfileFacts};
use interweave_profile_config::{ProfilePaths, TrustBoundary};
use interweave_transport_api::EndpointId;

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);
const GRACE: Duration = Duration::from_secs(1);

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

/// What a view was sent that these tests hold, in the order sent.
struct View {
    link: ViewLink,
    told: Vec<IdentityTold>,
    add_told: Vec<AddTold>,
    /// The identities of the held rows last told.
    rows: Vec<EndpointId>,
    /// Each held row's state, as last told.
    states: Vec<(EndpointId, IdentityState)>,
    /// Each held row's card name, as last told.
    names: Vec<(EndpointId, Option<String>)>,
    /// The identity in front, as the newest held list names it.
    front: Option<EndpointId>,
    /// Each held row's key problem, as last told.
    problems: Vec<(EndpointId, bool)>,
    /// The held rows told as the first identity.
    firsts: Vec<EndpointId>,
    /// Whether a session was told `StorageDegraded`.
    degraded: bool,
}

impl View {
    fn take(&mut self) {
        for message in self.link.take() {
            match message {
                ToView::Identity(told) => self.told.push(told),
                ToView::Add(told) => self.add_told.push(told),
                ToView::Identities(rows) => {
                    let id = |r: &HeldIdentity| {
                        EndpointId::parse_derived(r.key.as_str()).expect("an id")
                    };
                    self.rows = rows.iter().map(id).collect();
                    self.firsts = rows.iter().filter(|r| r.is_first).map(id).collect();
                    self.states = rows.iter().map(|r| (id(r), r.state)).collect();
                    self.names = rows.iter().map(|r| (id(r), r.card_name.clone())).collect();
                    self.problems = rows
                        .iter()
                        .map(|r| (id(r), r.key_problem.is_some()))
                        .collect();
                }
                ToView::Held(held) | ToView::HeldAt(held, _) => self.front = Some(held.front),
                ToView::Update(_, update)
                    if matches!(
                        *update,
                        Update::Client(ClientEvent::Session(SessionState::StorageDegraded))
                    ) =>
                {
                    self.degraded = true;
                }
                _ => {}
            }
        }
    }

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
                self.told
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The newest list the roster told, if any.
    fn profile(&self) -> Option<&ProfileFacts> {
        self.told.iter().rev().find_map(|t| match t {
            IdentityTold::Profile(facts) => Some(facts),
            _ => None,
        })
    }

    fn lists(&self, id: &EndpointId) -> Option<bool> {
        self.profile().map(|facts| {
            facts
                .endpoints
                .iter()
                .any(|e| e.key.as_str() == id.as_str())
        })
    }

    /// The held row's state for `id`, as last told.
    fn state(&self, id: &EndpointId) -> Option<IdentityState> {
        self.states.iter().find(|(e, _)| e == id).map(|(_, s)| *s)
    }

    /// The card name of `id`'s held row, as last told: `None` with no row
    /// or no card.
    fn name(&self, id: &EndpointId) -> Option<&str> {
        self.names
            .iter()
            .find(|(e, _)| e == id)
            .and_then(|(_, n)| n.as_deref())
    }

    /// Whether the held row of `id` reads a key problem, as last told.
    fn problem(&self, id: &EndpointId) -> Option<bool> {
        self.problems.iter().find(|(e, _)| e == id).map(|(_, p)| *p)
    }

    /// The state of the newest `IdentityTold::Replace` of `old`.
    fn replace_state(&self, old: &EndpointId) -> Option<&ReplaceState> {
        self.told.iter().rev().find_map(|t| match t {
            IdentityTold::Replace { identity, state } if identity == old => Some(state),
            _ => None,
        })
    }

    /// The new identity `old`'s `Replaced` told, if told.
    fn replaced(&self, old: &EndpointId) -> Option<EndpointId> {
        self.told.iter().find_map(|t| match t {
            IdentityTold::Replaced { new, old: o } if o == old => Some(new.clone()),
            _ => None,
        })
    }

    /// How many times the action on `id` was told refused: a Replace
    /// (`finishing` false) or a Finish replacing (`finishing` true), the
    /// form `KeyReplaceRefused` is drawn in.
    fn refusals(&self, id: &EndpointId, finishing: bool) -> usize {
        self.told
            .iter()
            .filter(|t| {
                matches!(
                    t,
                    IdentityTold::ReplaceRefused { identity: i, finishing: f }
                        if i == id && *f == finishing
                )
            })
            .count()
    }

    /// Whether the newest list names `id` turned on.
    fn on(&self, id: &EndpointId) -> Option<bool> {
        self.profile().and_then(|facts| {
            facts
                .endpoints
                .iter()
                .find(|e| e.key.as_str() == id.as_str())
                .map(|e| e.on)
        })
    }

    /// Whether any refusal was told, of either action, of any identity.
    fn refused(&self) -> bool {
        self.told
            .iter()
            .any(|t| matches!(t, IdentityTold::ReplaceRefused { .. }))
    }

    /// What the next start is to be told afresh: what the stopped start
    /// told is taken and then forgotten.
    fn forget(&mut self) {
        self.take();
        self.told.clear();
        self.add_told.clear();
        self.rows.clear();
        self.states.clear();
        self.names.clear();
        self.problems.clear();
        self.firsts.clear();
        self.front = None;
        self.degraded = false;
    }

    fn default_is(&self, id: &EndpointId) -> bool {
        self.profile()
            .and_then(|f| f.default.as_ref())
            .is_some_and(|d| d.as_str() == id.as_str())
    }
}

fn start(app: &App, service: &ServiceHost) {
    service
        .start(ServiceLaunch {
            app_data_dir: app.dir.clone(),
            profile: PROFILE.to_owned(),
            identity: interweave_profile_identity::ProfileIdentity::generate(),
            store_cipher: Box::new(FilesystemCustody),
            unlock: None,
        })
        .expect("the service starts");
}

/// A started network service over a provisioned profile with an identity
/// "Work" added through the real Create, and a view that has heard it
/// held.
fn two_identities(app: &App) -> (ServiceHost, View, EndpointId, EndpointId) {
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    start(app, &service);
    let mut view = View {
        link: service.hub().attach(Arc::new(|| {})),
        told: Vec::new(),
        add_told: Vec::new(),
        rows: Vec::new(),
        states: Vec::new(),
        names: Vec::new(),
        front: None,
        problems: Vec::new(),
        firsts: Vec::new(),
        degraded: false,
    };
    view.until("the first identity's rows", |v| !v.rows.is_empty());
    assert_eq!(service.hub().add(AddAct::Opened), Ok(()));
    view.until("Create offered", |v| v.add_told.contains(&AddTold::Offered));
    assert_eq!(
        service.hub().add(AddAct::Create {
            name: "Work".to_owned(),
            surname: None,
            photo: None,
        }),
        Ok(())
    );
    view.until("the identity held", |v| v.rows.len() == 2);
    let made = view.rows[1].clone();
    assert_ne!(made, first);
    (service, view, first, made)
}

/// The key files the profile's `endpoint-keys/` holds, by file name;
/// `probe` is any id, to find the directory `key_path` puts keys in.
fn key_files(app: &App, probe: &EndpointId) -> Vec<String> {
    let path = identity_key::key_path(&paths(app), probe);
    let dir = path.parent().expect("a directory").to_owned();
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("endpoint-keys")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .filter(|n| {
            std::path::Path::new(n)
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("key"))
        })
        .collect();
    names.sort();
    names
}

/// Two identities, stopped, the added one's key file deleted, started
/// again: the added row reads a key problem and a card name, the two
/// conditions on which the view offers Replace
/// (`offers_replace` in ui-model's `identities.rs`).
fn added_with_lost_key(app: &App) -> (ServiceHost, View, EndpointId, EndpointId) {
    let (service, mut view, first, made) = two_identities(app);
    service.stop(GRACE).expect("it ran");
    view.forget();
    std::fs::remove_file(identity_key::key_path(&paths(app), &made)).expect("its key file");
    start(app, &service);
    view.until("both rows with the added one's key problem", |v| {
        v.rows.len() == 2 && v.problem(&made) == Some(true)
    });
    assert_eq!(view.problem(&first), Some(false), "the first's key opens");
    view.until("its card name", |v| v.name(&made) == Some("Work"));
    (service, view, first, made)
}

/// Replace's dialog on `old`: its two counts told, the count it showed.
fn ask(service: &ServiceHost, view: &mut View, old: &EndpointId) -> u64 {
    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::ReplaceAsked(old.clone())),
        Ok(())
    );
    view.until("the dialog's counts", |v| {
        v.told
            .iter()
            .any(|t| matches!(t, IdentityTold::RemoveCount { identity, .. } if identity == old))
            && v.told.iter().any(
                |t| matches!(t, IdentityTold::ReplaceCount { identity, .. } if identity == old),
            )
    });
    view.told
        .iter()
        .find_map(|t| match t {
            IdentityTold::RemoveCount { identity, count } if identity == old => Some(*count),
            _ => None,
        })
        .unwrap_or(0)
}

/// Replace pressed on `old`.
fn press(service: &ServiceHost, old: &EndpointId, told: u64) {
    assert_eq!(
        service.hub().identity_act(IdentityAct::Replace {
            identity: old.clone(),
            told,
        }),
        Ok(())
    );
}

/// "Replace with a new identity" of an added identity crosses the hub
/// and ends held in front: the added identity's key file lost and its
/// start read as a key problem (the card name there, the two conditions
/// the view offers Replace on), the dialog's counts told, Replace told
/// Running and then `Replaced { old, new }`; the held rows are the first
/// and the new identity, the old gone, the new one in front with its key
/// file, a list names the new and not the old, the first untouched
/// (listed, still the default), and no `ReplaceRefused` was told.
/// Not proved: a screen, a device, the Keystore (every key TEST-ONLY).
/// Mutation (as run): `Hub::identity_act` in `hub.rs` answering `Ok(())`
/// for an `IdentityAct::Replace` without sending it -- the wait for
/// Running times out. (`.adding(factory)` dropped from the network roster
/// fails every test here earlier, at Create's offer.)
#[test]
fn an_added_identitys_replace_crosses_the_hub_and_the_new_identity_is_held_in_front() {
    let app = app();
    let (service, mut view, first, made) = added_with_lost_key(&app);
    let told = ask(&service, &mut view, &made);
    let keys_before = key_files(&app, &first);
    assert_eq!(
        keys_before.len(),
        1,
        "only the first's key: {keys_before:?}"
    );

    press(&service, &made, told);
    view.until("Replace running or done", |v| {
        v.replace_state(&made) == Some(&ReplaceState::Running) || v.replaced(&made).is_some()
    });
    view.until("Replaced", |v| v.replaced(&made).is_some());
    let new = view.replaced(&made).expect("told");
    assert!(!view.refused(), "no refusal: {:?}", view.told);
    assert_ne!(new, made);
    assert_ne!(new, first);

    view.until("the held rows without the old", |v| {
        v.rows.len() == 2 && v.rows.contains(&new) && v.rows.contains(&first)
    });
    assert!(
        !view.rows.contains(&made),
        "the old is gone: {:?}",
        view.rows
    );
    view.until("the new identity in front", |v| {
        v.front.as_ref() == Some(&new)
    });
    assert!(identity_key::key_path(&paths(&app), &new).exists());
    assert_eq!(key_files(&app, &first).len(), 2, "one key minted");

    // Lists told while the replacement ran are forgotten: the wait is on
    // the list this open asks for.
    view.take();
    view.told.retain(|t| !matches!(t, IdentityTold::Profile(_)));
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list", |v| v.profile().is_some());
    assert_eq!(view.lists(&new), Some(true), "the new is listed");
    assert_eq!(view.lists(&made), Some(false), "the old is not listed");
    assert_eq!(view.lists(&first), Some(true), "the first is listed");
    assert!(view.default_is(&first), "the first is still the default");
    assert_eq!(view.state(&first), Some(IdentityState::Ready), "and ready");
    let _ = service.stop(GRACE);
}

/// The endpoint keys the newest list names, sorted.
fn listed(view: &View) -> Vec<String> {
    let mut keys: Vec<String> = view
        .profile()
        .expect("a list")
        .endpoints
        .iter()
        .map(|e| e.key.as_str().to_owned())
        .collect();
    keys.sort();
    keys
}

/// A fresh list asked through the hub, the lists told before forgotten.
fn ask_list(service: &ServiceHost, view: &mut View) -> Vec<String> {
    view.take();
    view.told.retain(|t| !matches!(t, IdentityTold::Profile(_)));
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list", |v| v.profile().is_some());
    listed(view)
}

/// Identity-key acceptance 44, run 1, on Android (§5.4 "Refused before
/// step 1"): a cause that is real, not stubbed -- the added identity's key
/// lost (the row offers Replace) and the running start's store refusing
/// every write (`ServiceHost::refuse_writes_now`, the debug build's hook,
/// waited for until a session is told `StorageDegraded`). Replace's
/// dialog then asked and Replace pressed through the hub is told
/// `ReplaceRefused { identity: the added one, finishing: false }`, the
/// form the view draws as `KeyReplaceRefused`'s Replace line; no
/// `Replace { Running }` of it is told, no `Replaced`, no key file is
/// minted, the held rows and a fresh list name exactly the identities
/// they did before. A second press is refused again, the count two, and
/// nothing is told as a Finish replacing's refusal.
/// Not proved here: the line drawn, its focus and Shift+Tab (ui-slint's
/// `tests/replacing.rs` draws both forms at the phone's width), a screen,
/// a device, the Keystore (every key TEST-ONLY); the refusal's other
/// causes (app-core's
/// `replace_is_refused_on_the_first_identity_and_while_a_remove_runs`).
/// Mutations (as run): app-core's `refuse_replace` (`roster/replace.rs`)
/// telling `finishing: !finishing` -- the wait for the Replace form's
/// refusal times out here, as it does in
/// `the_first_identitys_replace_turns_it_off_marks_it_and_a_start_tells_it_replaced_by`;
/// `replace_refused` without its `StorageHealth::Degraded` cause -- the
/// press is told `Running`, then `Failed`, and the wait for the refusal
/// times out (the cause is the one this test sets up, not another).
#[test]
fn a_replace_on_a_store_that_cannot_write_is_refused_before_step_one_and_nothing_changes() {
    let app = app();
    let (service, mut view, first, made) = added_with_lost_key(&app);
    let keys_before = key_files(&app, &first);
    assert_eq!(
        keys_before.len(),
        1,
        "only the first's key: {keys_before:?}"
    );
    let mut rows_before = view.rows.clone();
    rows_before.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    let listed_before = ask_list(&service, &mut view);
    assert_eq!(listed_before.len(), 2, "both listed: {listed_before:?}");

    assert!(service.refuse_writes_now(), "a store is open");
    view.until("storage degraded", |v| v.degraded);

    let told = ask(&service, &mut view, &made);
    press(&service, &made, told);
    view.until("the Replace refused", |v| v.refusals(&made, false) == 1);
    press(&service, &made, told);
    view.until("refused again", |v| v.refusals(&made, false) == 2);

    view.take();
    assert_eq!(
        view.refusals(&made, true),
        0,
        "told as a Replace's: {:?}",
        view.told
    );
    assert!(
        !view.told.iter().any(|t| matches!(
            t,
            IdentityTold::Replace { identity, state: ReplaceState::Running } if *identity == made
        )),
        "never told Running: {:?}",
        view.told
    );
    assert!(view.replaced(&made).is_none(), "nothing replaced");
    assert_eq!(key_files(&app, &first), keys_before, "no key minted");
    let mut rows = view.rows.clone();
    rows.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    assert_eq!(rows, rows_before, "the held rows as before");
    assert_eq!(
        ask_list(&service, &mut view),
        listed_before,
        "the list as before"
    );
    let _ = service.stop(GRACE);
}

/// A replacement stopped by the service's end is told at the next start
/// as not finished, and Finish replacing there ends it with no second
/// key. The turns of the facade held (a stop on a device that lands
/// between two turns), Replace pressed is polled once, at its act: step
/// 1 writes the record and seals the new identity's key and asks the
/// endpoint list, whose answer no turn takes, so no add is sent before
/// the stop (identity-key acceptance 24's "after the key is sealed but
/// before the administrative add"; read from the code, not asserted
/// here). The service stopped, the profile holds two keys (the first's,
/// the new one's) and no `Replaced` was told. The next start's settle
/// of the record sends the add and tells the old identity
/// `Unfinished { new }` with the new identity held beside the first and
/// the old, three rows, no second key minted; the person's Finish
/// replacing then ends `Replaced { old, new }`, the held rows are the
/// first and the new identity, the old gone, still two key files, the
/// old one's none.
/// Observed over 10 runs of the stop (5 of them waiting for the new key
/// file before the stop, 5 not): the same state every time, the key
/// being sealed within the one poll the act gets, so no run stopped
/// before the record.
/// Not proved: a stop at any other point of the five steps (app-core's
/// `ReplacePoint` cuts do that, by process kill), a screen, a device, the
/// Keystore (every key TEST-ONLY). Mutation (as run): the roster's
/// `IdentityAct::FinishReplacing` not carried by the hub
/// (`hub.rs`'s `identity_act` answering Ok without sending it) -- the
/// first test still passes and this one's wait for `Replaced` times out.
#[test]
fn a_replace_stopped_by_the_services_end_is_told_at_the_next_start_and_finished_there() {
    let app = app();
    let (service, mut view, first, made) = added_with_lost_key(&app);
    let told = ask(&service, &mut view, &made);
    service.hub().hold_turns_for_test();
    press(&service, &made, told);
    view.until("Replace running", |v| {
        v.replace_state(&made) == Some(&ReplaceState::Running)
    });
    let deadline = Instant::now() + WAIT;
    while key_files(&app, &first).len() < 2 {
        assert!(Instant::now() < deadline, "the new key file stands");
        std::thread::sleep(Duration::from_millis(2));
    }
    service.stop(GRACE).expect("it ran");
    view.take();
    assert!(view.replaced(&made).is_none(), "not done at the stop");
    assert_eq!(
        key_files(&app, &first).len(),
        2,
        "one key minted at the stop"
    );

    view.forget();
    service.hub().release_turns_for_test();
    start(&app, &service);
    view.until("the start's record told unfinished", |v| {
        matches!(
            v.replace_state(&made),
            Some(ReplaceState::Unfinished { .. })
        )
    });
    let Some(ReplaceState::Unfinished { new, .. }) = view.replace_state(&made).cloned() else {
        unreachable!("waited for");
    };
    view.until("the new identity held beside the first and the old", |v| {
        v.rows.len() == 3 && v.rows.contains(&new)
    });
    assert_eq!(key_files(&app, &first).len(), 2, "the start minted none");
    assert!(identity_key::key_path(&paths(&app), &new).exists());

    assert_eq!(
        service.hub().identity_act(IdentityAct::FinishReplacing {
            identity: made.clone(),
            told: None,
        }),
        Ok(())
    );
    view.until("Replaced", |v| v.replaced(&made).is_some());
    assert_eq!(view.replaced(&made), Some(new.clone()), "the one new key");
    view.until("the held rows without the old", |v| v.rows.len() == 2);
    assert!(view.rows.contains(&first) && view.rows.contains(&new));
    assert!(
        !view.rows.contains(&made),
        "the old is gone: {:?}",
        view.rows
    );
    assert!(!view.refused(), "no refusal: {:?}", view.told);
    assert_eq!(key_files(&app, &first).len(), 2, "no second key minted");
    let _ = service.stop(GRACE);
}

/// The first identity's Replace on Android (ADR-0061 decision 7, ADR-0067
/// decision 5; the roster built `.replacing_first()` in `service.rs`): the
/// first identity held alone, its key file lost (the first row reads a
/// key problem and is told `is_first`), Replace crosses the hub and ends
/// `Replaced { old: first, new }` with no refusal. The first is KEPT, never
/// removed: the held rows are [first, new], the new one in front, a fresh
/// list names the first off and the new one the default, the first's row
/// reads Unavailable, one key was minted. The record's second mark then
/// refuses a second Replace and a Finish replacing of the first, each
/// told `ReplaceRefused` of the first naming its action (`finishing`
/// false for the Replace, true for the Finish replacing: the form
/// `KeyReplaceRefused` is drawn in), and after a stop and a start the first
/// is told `ReplacedBy { new }` with no act, still held and off, the new
/// one still the default and in front.
/// Not proved: a screen, a device, the Keystore (every key TEST-ONLY), the
/// roster's steps 2 to 4 beyond the held rows and the list (app-core's
/// `replacing_the_first_turns_it_off_marks_and_keeps_the_record` has the
/// store's side). Mutation (as run): `.replacing_first()` taken off the
/// network roster in `service.rs` -- the Replace is not taken up and the
/// wait for `Replaced` times out.
#[test]
fn the_first_identitys_replace_turns_it_off_marks_it_and_a_start_tells_it_replaced_by() {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let key = identity_key::key_path(&paths(&app), &first);
    assert!(key.exists(), "the first's key lives at its key path");
    std::fs::remove_file(&key).expect("its key file");
    assert!(key_files(&app, &first).is_empty());

    let service = ServiceHost::new();
    start(&app, &service);
    let mut view = View {
        link: service.hub().attach(Arc::new(|| {})),
        told: Vec::new(),
        add_told: Vec::new(),
        rows: Vec::new(),
        states: Vec::new(),
        names: Vec::new(),
        front: None,
        problems: Vec::new(),
        firsts: Vec::new(),
        degraded: false,
    };
    view.until("the first alone, reading a key problem", |v| {
        v.rows == std::slice::from_ref(&first) && v.problem(&first) == Some(true)
    });
    assert_eq!(
        view.firsts,
        std::slice::from_ref(&first),
        "its row is the first's"
    );

    let told = ask(&service, &mut view, &first);
    press(&service, &first, told);
    view.until("Replaced", |v| v.replaced(&first).is_some());
    let new = view.replaced(&first).expect("told");
    assert_ne!(new, first);
    assert!(!view.refused(), "no refusal: {:?}", view.told);
    assert!(
        view.told.iter().any(|t| matches!(
            t,
            IdentityTold::Replace { identity, state: ReplaceState::Running } if *identity == first
        )),
        "told Running: {:?}",
        view.told
    );

    view.until("the held rows, the first kept", |v| {
        v.rows.len() == 2 && v.rows.contains(&first) && v.rows.contains(&new)
    });
    view.until("the new identity in front", |v| {
        v.front.as_ref() == Some(&new)
    });
    view.until("the first's row unavailable", |v| {
        v.state(&first) == Some(IdentityState::Unavailable)
    });
    view.until("replaced by", |v| {
        v.replace_state(&first) == Some(&ReplaceState::ReplacedBy { new: new.clone() })
    });
    assert_eq!(key_files(&app, &first), [format!("{}.key", new.as_str())]);
    assert!(!view.refused(), "no refusal: {:?}", view.told);

    view.take();
    view.told.retain(|t| !matches!(t, IdentityTold::Profile(_)));
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list", |v| v.profile().is_some());
    assert_eq!(view.on(&first), Some(false), "the first is listed off");
    assert_eq!(view.on(&new), Some(true), "the new is listed on");
    assert!(view.default_is(&new), "the new is the default");

    press(&service, &first, 0);
    view.until("a second Replace refused", |v| {
        v.refusals(&first, false) == 1
    });
    assert_eq!(view.refusals(&first, true), 0, "told as a Replace's");
    assert_eq!(
        service.hub().identity_act(IdentityAct::FinishReplacing {
            identity: first.clone(),
            told: None,
        }),
        Ok(())
    );
    view.until("a Finish replacing refused", |v| {
        v.refusals(&first, true) == 1
    });
    assert_eq!(view.refusals(&first, false), 1, "told as a Finish's");
    assert_eq!(view.rows.len(), 2, "nothing changed");
    assert_eq!(key_files(&app, &first).len(), 1, "no second key");

    service.stop(GRACE).expect("it ran");
    view.forget();
    start(&app, &service);
    view.until("the start's rows", |v| v.rows.len() == 2);
    view.until("told replaced by with no act", |v| {
        v.replace_state(&first) == Some(&ReplaceState::ReplacedBy { new: new.clone() })
    });
    assert!(view.replaced(&first).is_none(), "no result told again");
    assert!(view.rows.contains(&first) && view.rows.contains(&new));
    view.until("the new identity in front", |v| {
        v.front.as_ref() == Some(&new)
    });
    view.until("the first unavailable", |v| {
        v.state(&first) == Some(IdentityState::Unavailable)
    });
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list", |v| v.profile().is_some());
    assert_eq!(view.on(&first), Some(false), "the first is still off");
    assert!(view.default_is(&new), "the new is still the default");
    assert_eq!(key_files(&app, &first).len(), 1, "still one key");
    let _ = service.stop(GRACE);
}
