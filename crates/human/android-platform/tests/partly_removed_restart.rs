// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! ADR-0061 decision 7 (A 2026-11-28): a partly removed identity -- its
//! rows deleted by a Remove whose administrative remove did not finish --
//! stays closed "until Remove completes, a list that answered does not
//! hold its id, or the client's process ends", and "no reconnection and
//! no daemon restart opens the session again, nor, on Android, a stop and
//! a start of the service within one process".
//!
//! This runs exactly that on the real embedded host: an added identity's
//! Remove made to end not finished after its rows' transaction (the
//! administrative remove's overlay write refused by making the state
//! directory read-only for the remove alone), then a stop and a start of
//! the Service within this one test process, with the network and
//! without it. It reads the identity's held row as the view is told it
//! and its live lease from the embedded host's own administrative port.
//! What carries the set past the stop is the host's `ClosedIdentities`,
//! handed to every start's roster (app-core's `Roster::new_carrying`).
//!
//! What this does NOT prove: a device or the Keystore (the custody here
//! is the filesystem's); a Remove cut by a stop between its rows' delete
//! and its administrative remove (no hook reaches that moment); whether
//! the store admits rows for an identity opened again.
//!
//! Every key here is TEST-ONLY, sealed under the filesystem custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ToView, ViewLink};
use interweave_human_app_core::{AddAct, AddTold, IdentityAct, IdentityTold};
use interweave_human_store::identity_key;
use interweave_human_store::key_custody::{FilesystemCustody, KeyCipher};
use interweave_human_ui_model::{HeldIdentity, IdentityState, RemoveEnding};
use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
use interweave_profile_config::{ProfilePaths, TrustBoundary};
use interweave_transport_api::EndpointId;

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);
const GRACE: Duration = Duration::from_secs(1);
/// How long after the restart the identity is watched for a lease.
const WATCH: Duration = Duration::from_secs(10);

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

struct View {
    link: ViewLink,
    told: Vec<IdentityTold>,
    add_told: Vec<AddTold>,
    rows: Vec<HeldIdentity>,
    front: Option<EndpointId>,
}

impl View {
    fn take(&mut self) {
        for message in self.link.take() {
            match message {
                ToView::Identity(told) => self.told.push(told),
                ToView::Add(told) => self.add_told.push(told),
                ToView::Identities(rows) => self.rows = rows,
                ToView::Held(held) | ToView::HeldAt(held, _) => self.front = Some(held.front),
                _ => {}
            }
        }
    }

    fn forget(&mut self) {
        self.take();
        self.told.clear();
        self.add_told.clear();
        self.rows.clear();
        self.front = None;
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
                "{what} within {WAIT:?}: told {:?} rows {:?}",
                self.told,
                self.rows
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn ids(&self) -> Vec<EndpointId> {
        self.rows.iter().map(id).collect()
    }

    fn row(&self, of: &EndpointId) -> Option<&HeldIdentity> {
        self.rows.iter().find(|r| &id(r) == of)
    }

    fn state(&self, of: &EndpointId) -> Option<IdentityState> {
        self.row(of).map(|r| r.state)
    }

    fn remove_ended(&self, of: &EndpointId) -> Option<RemoveEnding> {
        self.told.iter().find_map(|t| match t {
            IdentityTold::RemoveEnded { identity, ending } if identity == of => Some(*ending),
            _ => None,
        })
    }
}

fn id(r: &HeldIdentity) -> EndpointId {
    EndpointId::parse_derived(r.key.as_str()).expect("an id")
}

fn start_offline(app: &App, service: &ServiceHost) {
    let cipher: Arc<dyn KeyCipher + Send + Sync> = Arc::new(FilesystemCustody);
    service
        .start_without_network(&app.dir, PROFILE, cipher)
        .expect("the service starts without the network");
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

/// Each configured endpoint's live lease, as the embedded host's own
/// administrative port lists it: `Some(true)` leased, `Some(false)` listed
/// and not leased, `None` not listed (or no runtime / no answer).
fn leases(service: &ServiceHost) -> Option<Vec<(EndpointId, bool)>> {
    let binding = service.runtime_binding()?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime for the read");
    rt.block_on(async {
        let port = binding
            .admin(BTreeSet::from([AdminCapability::Endpoints]))
            .await
            .ok()?;
        let list = port.leases().await.ok()?;
        Some(
            list.into_iter()
                .map(|v| (v.endpoint, v.lease.is_some()))
                .collect(),
        )
    })
}

fn leased(service: &ServiceHost, of: &EndpointId) -> Option<bool> {
    leases(service)?
        .into_iter()
        .find(|(e, _)| e == of)
        .map(|(_, l)| l)
}

fn wait_leased(service: &ServiceHost, of: &EndpointId, what: &str) {
    let deadline = Instant::now() + WAIT;
    while leased(service, of) != Some(true) {
        assert!(
            Instant::now() < deadline,
            "{what} within {WAIT:?}: {:?}",
            leases(service)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The first identity and an added "Work", both held and both leased.
fn two_identities(app: &App) -> (ServiceHost, View, EndpointId, EndpointId) {
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    start(app, &service);
    let mut view = View {
        link: service.hub().attach(Arc::new(|| {})),
        told: Vec::new(),
        add_told: Vec::new(),
        rows: Vec::new(),
        front: None,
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
    let made = id(&view.rows[1]);
    assert_ne!(made, first);
    (service, view, first, made)
}

/// Remove `made` with the administrative remove's overlay write refused
/// (the state directory read-only for the remove alone; the store under
/// `human/` and the key path under `endpoint-keys/` stay writable): the
/// rows' transaction runs, the remove fails, and the Remove ends
/// `UnfinishedRows`. Asserts the in-run state: told `PartlyRemoved`, no
/// lease, the key file gone.
fn remove_not_finished(app: &App, service: &ServiceHost, view: &mut View, made: &EndpointId) {
    let state_dir = paths(app).state_dir().to_path_buf();
    let permissions = std::fs::metadata(&state_dir)
        .expect("state dir")
        .permissions();
    std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(0o500))
        .expect("state dir read-only");
    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::RemoveAsked(made.clone())),
        Ok(())
    );
    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::Remove(made.clone())),
        Ok(())
    );
    view.until("the Remove ended", |v| v.remove_ended(made).is_some());
    std::fs::set_permissions(&state_dir, permissions).expect("state dir restored");
    eprintln!("MEASURED remove ended: {:?}", view.remove_ended(made));
    assert_eq!(
        view.remove_ended(made),
        Some(RemoveEnding::UnfinishedRows),
        "the premise: a Remove not finished after its rows: {:?}",
        view.told
    );
    view.until("told partly removed", |v| {
        v.state(made) == Some(IdentityState::PartlyRemoved)
    });
    assert!(
        !identity_key::key_path(&paths(app), made).exists(),
        "the premise: its key file is gone"
    );
    // The control in the run: closed, the lease is let go.
    let deadline = Instant::now() + WAIT;
    while leased(service, made) != Some(false) {
        assert!(
            Instant::now() < deadline,
            "the partly removed identity unleased within {WAIT:?}: {:?}",
            leases(service)
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!(
        "MEASURED before the stop: row {:?}, leases {:?}, front {:?}",
        view.row(made),
        leases(service),
        view.front
    );
}

/// CONTROL: the measurement is live. Before the Remove the added identity
/// is leased and told something other than partly removed; after a Remove
/// not finished it is told `PartlyRemoved` and is listed with no lease,
/// within the same run.
#[test]
fn control_a_partly_removed_identity_is_closed_and_unleased_within_the_run() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    wait_leased(&service, &first, "the first leased");
    wait_leased(&service, &made, "the added identity leased");
    view.take();
    eprintln!(
        "MEASURED control before the Remove: row {:?}, leases {:?}",
        view.row(&made),
        leases(&service)
    );
    assert_ne!(view.state(&made), Some(IdentityState::PartlyRemoved));
    remove_not_finished(&app, &service, &mut view, &made);
    let _ = service.stop(GRACE);
}

/// What `made` was seen as for [`WATCH`]: whether it was ever leased
/// (never, without a runtime) and each state the view was told of it, in
/// order, a repeat not counted.
fn watch(
    service: &ServiceHost,
    view: &mut View,
    made: &EndpointId,
) -> (bool, Vec<Option<IdentityState>>) {
    let deadline = Instant::now() + WATCH;
    let mut ever_leased = false;
    let mut states = Vec::new();
    while Instant::now() < deadline {
        view.take();
        if leased(service, made) == Some(true) {
            ever_leased = true;
        }
        let s = view.state(made);
        if states.last() != Some(&s) {
            states.push(s);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    view.take();
    (ever_leased, states)
}

/// After a stop with the network, a start with it: the held rows told,
/// the first identity leased again.
fn restart(app: &App, service: &ServiceHost, view: &mut View, first: &EndpointId) {
    service.stop(GRACE).expect("it ran");
    view.forget();
    start(app, service);
    view.until("the held rows after the start", |v| {
        v.ids().contains(first) && v.state(first).is_some()
    });
    wait_leased(service, first, "the first leased after the start");
}

/// ADR-0061 decision 7: a stop and a start of the Service within one
/// process does not open the partly removed identity's session again --
/// it holds no lease, and it is still told `PartlyRemoved`. Mutation: the
/// network start's roster built with `Roster::new` (an empty set, as
/// before the fix) -- it is leased again and told `Ready`.
#[test]
fn a_stop_and_a_start_within_one_process_keeps_a_partly_removed_identity_closed() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    wait_leased(&service, &made, "the added identity leased");
    remove_not_finished(&app, &service, &mut view, &made);

    restart(&app, &service, &mut view, &first);
    let (ever_leased, states) = watch(&service, &mut view, &made);
    let row = view.row(&made).cloned();
    let lease_now = leased(&service, &made);
    let _ = service.stop(GRACE);
    assert!(
        !ever_leased,
        "decision 7: no lease after a stop and a start in one process; \
         leased within {WATCH:?}; states seen {states:?}; row {row:?}"
    );
    assert_eq!(
        row.as_ref().map(|r| r.state),
        Some(IdentityState::PartlyRemoved),
        "decision 7: still partly removed after a stop and a start in one process; \
         states seen {states:?}; lease now {lease_now:?}; row {row:?}"
    );
}

/// The same over a start without the network (the network-denied
/// posture, which builds its own roster): the identity is told
/// `PartlyRemoved` throughout, and a start with the network after it
/// leases it no more. Mutation: the offline start's roster built with
/// `Roster::new` -- it is told another state there.
#[test]
fn a_start_without_the_network_keeps_a_partly_removed_identity_closed() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    wait_leased(&service, &made, "the added identity leased");
    remove_not_finished(&app, &service, &mut view, &made);

    service.stop(GRACE).expect("it ran");
    view.forget();
    start_offline(&app, &service);
    assert!(
        service.is_network_denied(),
        "the premise: the offline posture"
    );
    view.until("the held rows without the network", |v| {
        v.ids().contains(&first) && v.ids().contains(&made)
    });
    let (_, states) = watch(&service, &mut view, &made);
    assert!(
        states
            .iter()
            .all(|s| *s == Some(IdentityState::PartlyRemoved)),
        "decision 7: partly removed throughout a start without the network; \
         states seen {states:?}; row {:?}",
        view.row(&made)
    );

    restart(&app, &service, &mut view, &first);
    let (ever_leased, states) = watch(&service, &mut view, &made);
    let _ = service.stop(GRACE);
    assert!(
        !ever_leased,
        "decision 7: no lease at the start with the network after one without; \
         states seen {states:?}"
    );
}

/// A Remove again after the restart, the state directory writable, ends
/// done on an identity whose session the restart never opened: it leaves
/// the held rows, and its key path holds nothing.
#[test]
fn a_remove_again_after_the_restart_completes() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    wait_leased(&service, &made, "the added identity leased");
    remove_not_finished(&app, &service, &mut view, &made);

    restart(&app, &service, &mut view, &first);
    view.until("told partly removed after the start", |v| {
        v.state(&made) == Some(IdentityState::PartlyRemoved)
    });
    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::Remove(made.clone())),
        Ok(())
    );
    view.until("the Remove again ended", |v| {
        v.remove_ended(&made).is_some()
    });
    assert_eq!(
        view.remove_ended(&made),
        Some(RemoveEnding::Done),
        "{:?}",
        view.told
    );
    view.until("it left the held rows", |v| {
        !v.rows.is_empty() && !v.ids().contains(&made)
    });
    let _ = service.stop(GRACE);
}
