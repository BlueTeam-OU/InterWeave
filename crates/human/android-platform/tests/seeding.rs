// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The first identity's trust seed on Android's embedded host
//! (ADR-0067 decision 6; human-client-ui.md section 13's seed criterion;
//! plan section 30, the note of 2026-11-26 (iii)): a trust act made from
//! the view seeds the first identity's own set from the operator's list,
//! whichever identity the act is made as; an added identity is never
//! seeded; a later run seeds nothing; and no act writes the operator's
//! list.
//!
//! Android's half of the criterion, over the real [`ServiceHost`], the
//! real embedded runtime and its real in-process administrative port, the
//! real facade thread and the real roster over them: no fake network. The
//! acts are the hub's own commands (`Command::SetTrust`), the ones the
//! Trust page sends. Every outcome is read on the RUNTIME's side, from
//! the files it writes -- the endpoint overlay for an identity's own sets,
//! the trust overlay and `config.yaml` for the operator's list -- and not
//! from the client's answer alone. The operator's list is put on disk
//! before a start as an operator's `admin.trust.set` leaves it (the trust
//! overlay); the authored `trust.allowed_peers` is the same list through
//! another file, and the runtime hands `seed_sets` their union.
//!
//! What this does NOT prove: that the seed is asked BEFORE an act made as
//! the FIRST identity. The runtime gives an endpoint with no own set one
//! at its first write, from the same operator's list, so the first
//! identity's own act leaves the same set with the seed skipped; that
//! ordering is held at the facade level
//! (`every_trust_connection_seeds_the_first_identity_before_it_reads_or_writes`,
//! transport-client's `tests/facade.rs`). What the seed is for shows in
//! an act made as ANOTHER identity, which writes no set of the first's:
//! the second test. Nor a screen, a device or the Keystore: every key
//! here is TEST-ONLY, sealed under the filesystem custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ToView, ViewLink};
use interweave_human_app_core::{Command, Crossing, Update};
use interweave_human_ui_model::TrustChange;
use interweave_profile_config::endpoint_overlay::{Added, EndpointOverlay};
use interweave_profile_config::trust_overlay::TrustOverlay;
use interweave_profile_config::{
    ClientKind, ProfileConfig, ProfilePaths, TrustBoundary, endpoint_key,
};
use interweave_transport_api::{EndpointId, TransportIdentity};

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);
const GRACE: Duration = Duration::from_secs(1);

type Peers = BTreeSet<TransportIdentity>;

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

fn start(app: &App, service: &ServiceHost) {
    service
        .start(ServiceLaunch {
            app_data_dir: app.dir.clone(),
            profile: PROFILE.to_owned(),
            identity: interweave_profile_identity::ProfileIdentity::generate(),
            store_cipher: Box::new(interweave_human_store::key_custody::FilesystemCustody),
            unlock: None,
        })
        .expect("the service starts");
}

fn peer() -> TransportIdentity {
    interweave_profile_identity::ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

/// The profile as the runtime keeps it on disk.
struct Files {
    paths: ProfilePaths,
}

impl Files {
    fn new(app: &App) -> Self {
        let paths =
            ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&app.dir).expect("b"))
                .expect("paths");
        Self { paths }
    }

    fn operator_path(&self) -> PathBuf {
        TrustOverlay::path_for(&self.paths)
    }

    /// Put exactly `peers` on the operator's list, before a start.
    fn operator_allows(&self, peers: &[&TransportIdentity]) {
        let mut overlay = TrustOverlay::default();
        for peer in peers {
            overlay = overlay.set(&Peers::new(), peer, true).expect("a change");
        }
        overlay
            .write_within(&self.operator_path(), self.paths.boundary())
            .expect("the operator's list written");
    }

    /// Everything that is the operator's list on disk: its overlay and
    /// the authored document.
    fn operator(&self) -> (Option<Vec<u8>>, Vec<u8>) {
        (
            std::fs::read(self.operator_path()).ok(),
            std::fs::read(self.paths.config_file()).expect("config.yaml"),
        )
    }

    /// The endpoint's own set, as the overlay carries it: `None` while it
    /// carries none for the endpoint. Both members hold the same peers,
    /// which every act writes.
    fn own_set(&self, endpoint: &EndpointId) -> Option<Peers> {
        let config = ProfileConfig::load(&self.paths).expect("the profile loads");
        let (overlay, _) = EndpointOverlay::read_within(
            &EndpointOverlay::path_for(&self.paths),
            &config.endpoints,
            self.paths.boundary(),
        )
        .expect("the endpoint overlay reads");
        overlay.own_sets(endpoint).map(|(inbound, outbound)| {
            assert_eq!(inbound.peers(), outbound.peers(), "the set's two members");
            inbound.peers().clone()
        })
    }
}

/// An overlay adding one human-client identity, `work`, with a key of its
/// own and, as an add leaves it, an empty own set.
fn add_second(files: &Files) -> EndpointId {
    let config = ProfileConfig::load(&files.paths).expect("the profile");
    let minted = endpoint_key::mint_filesystem(&files.paths).expect("minted");
    let Added::Added { overlay, endpoint } = EndpointOverlay::default().add(
        &config.endpoints,
        Some(&files.paths),
        &endpoint_key::key_file_name(&minted),
        "work",
        vec![ClientKind::parse("human-client").expect("a kind")],
    ) else {
        panic!("the add is refused");
    };
    overlay
        .write_within(
            &EndpointOverlay::path_for(&files.paths),
            files.paths.boundary(),
        )
        .expect("written");
    endpoint
}

/// A view attached to the hub and what it was sent.
struct View {
    link: ViewLink,
    held: Vec<ToView>,
}

impl View {
    fn attach(service: &ServiceHost) -> Self {
        Self {
            link: service.hub().attach(Arc::new(|| {})),
            held: Vec::new(),
        }
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&ToView) -> bool) {
        let deadline = Instant::now() + WAIT;
        loop {
            let mut waiting = std::mem::take(&mut self.held);
            waiting.extend(self.link.take());
            if let Some(at) = waiting.iter().position(&mut done) {
                self.held = waiting.split_off(at + 1);
                return;
            }
            assert!(Instant::now() < deadline, "no {what} within {WAIT:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Wait until each identity has started its window.
    fn listed(&mut self, identities: &[&EndpointId]) {
        let mut waiting: Vec<&EndpointId> = identities.to_vec();
        self.until("every identity's listing", |m| {
            if let ToView::Update(who, u) = m
                && matches!(**u, Update::Started(_))
            {
                waiting.retain(|id| *id != who);
            }
            waiting.is_empty()
        });
    }

    /// The act the Trust page sends, as the identity `by` (`None`: the one
    /// in front), waited for until the runtime answered it.
    fn trust(
        &mut self,
        service: &ServiceHost,
        by: Option<&EndpointId>,
        peer: &TransportIdentity,
        allowed: bool,
    ) {
        let change = TrustChange {
            peer: peer.clone(),
            allowed,
        };
        assert!(
            service
                .hub()
                .command(by.cloned(), Command::SetTrust(change.clone()))
                .is_ok()
        );
        self.until("the trust act's answer", |m| {
            matches!(m, ToView::Update(who, u)
                if by.is_none_or(|by| who == by)
                    && matches!(&**u, Update::TrustSet { change: c, answer }
                        if *c == change && answer.is_ok()))
        });
    }
}

/// An act as the first identity, on a profile whose operator's list holds
/// `P` and whose first identity has no own set: after the act the own set
/// holds `P` and the act's peer, a revoke of `P` takes it out of the own
/// set again, and neither reaches the operator's list, which is the same
/// bytes in both its files.
/// Mutations (run, each failing it): the act written as the
/// endpoint-less operator's `set_trust` -- the own set lacks the act's
/// peer; the seed never asked AND the runtime's first write given empty
/// seeds together -- the set holds the act's peer alone (either alone
/// passes: the runtime's first write seeds from the same list, which is
/// why the order is not pinned here); `with_sets` re-seeding a set that
/// exists -- the revoke leaves the operator's peer in.
#[test]
fn a_trust_act_as_the_first_identity_keeps_the_operators_list_in_its_set_and_leaves_that_list_alone()
 {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = Files::new(&app);
    let operator = peer();
    files.operator_allows(&[&operator]);
    let operators_list = files.operator();

    let service = ServiceHost::new();
    start(&app, &service);
    let mut view = View::attach(&service);
    view.listed(&[&first]);
    assert_eq!(
        files.own_set(&first),
        None,
        "a start alone gives no set: the seed rides a trust connection"
    );

    let added = peer();
    view.trust(&service, None, &added, true);
    assert_eq!(
        files.own_set(&first),
        Some([operator.clone(), added.clone()].into()),
        "the operator's list, then the act"
    );
    view.trust(&service, None, &operator, false);
    let _ = service.stop(GRACE);

    assert_eq!(
        files.own_set(&first),
        Some([added].into()),
        "the revoke took the operator's peer from the own set"
    );
    assert_eq!(
        files.operator(),
        operators_list,
        "neither act reached the operator's list"
    );
}

/// With a second identity held and in front, a trust act made as it
/// seeds the FIRST identity -- which has made no act of its own -- from
/// the operator's list, and gives the second identity the act's peer and
/// nothing of the operator's list: an added identity is never seeded, it
/// has its own empty set from its add.
/// Mutations (run, each failing it): the seed never asked; the seed
/// asked for the connection's own endpoint instead of the first's -- in
/// both the first has no own set; the act written as the operator's
/// `set_trust` -- the second lacks its act's peer.
#[test]
fn a_trust_act_as_a_second_identity_seeds_the_first_and_never_the_second() {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = Files::new(&app);
    let second = add_second(&files);
    let operator = peer();
    files.operator_allows(&[&operator]);
    assert_eq!(
        files.own_set(&second),
        Some(Peers::new()),
        "empty from its add"
    );
    assert_eq!(files.own_set(&first), None);
    let operators_list = files.operator();

    let service = ServiceHost::new();
    start(&app, &service);
    let mut view = View::attach(&service);
    view.listed(&[&first, &second]);
    assert_eq!(service.hub().cross(Crossing::Front(second.clone())), Ok(()));

    let added = peer();
    view.trust(&service, None, &added, true);
    let _ = service.stop(GRACE);

    assert_eq!(
        files.own_set(&first),
        Some([operator].into()),
        "the first identity seeded, though it made no act"
    );
    assert_eq!(
        files.own_set(&second),
        Some([added].into()),
        "the second holds its act and nothing of the operator's list"
    );
    assert_eq!(files.operator(), operators_list, "the operator's list");
}

/// A later run seeds nothing: once the first identity's own set exists,
/// the operator's list changed and the Service started again, a further
/// act as the first identity -- and one as a second identity, which asks
/// the seed too -- leaves the first identity's set without the operator's
/// new peer.
/// Mutations (run, each failing it): `with_sets` (profile-config)
/// re-seeding a set that exists -- the operator's new peer enters the
/// first's set.
#[test]
fn a_later_run_seeds_nothing_whatever_identity_acts() {
    let app = app();
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let files = Files::new(&app);
    let second = add_second(&files);
    let before = peer();
    files.operator_allows(&[&before]);

    let service = ServiceHost::new();
    start(&app, &service);
    let mut view = View::attach(&service);
    view.listed(&[&first, &second]);
    let one = peer();
    view.trust(&service, Some(&first), &one, true);
    let _ = service.stop(GRACE);
    assert_eq!(
        files.own_set(&first),
        Some([before.clone(), one.clone()].into())
    );

    let later = peer();
    files.operator_allows(&[&before, &later]);
    let operators_list = files.operator();
    start(&app, &service);
    let mut view = View::attach(&service);
    view.listed(&[&first, &second]);
    let two = peer();
    view.trust(&service, Some(&first), &two, true);
    let three = peer();
    view.trust(&service, Some(&second), &three, true);
    let _ = service.stop(GRACE);

    assert_eq!(
        files.own_set(&first),
        Some([before, one, two].into()),
        "its acts, and not the operator's later peer"
    );
    assert_eq!(files.own_set(&second), Some([three].into()));
    assert_eq!(files.operator(), operators_list, "the operator's list");
}
