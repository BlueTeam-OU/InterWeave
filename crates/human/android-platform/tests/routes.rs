// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Remove from this contact and its Undo through Android's own layers
//! (identities design section 10; plan section 30, Stage 22): a contact
//! holding two routes, written by the store's own Accept and Move while no
//! service runs; the Service started over it; a [`ViewSide`] attached to
//! the real hub; the route's removal asked as the route row's menu asks it
//! (`UiModel::delete_route`) and carried to the facade as the activity's
//! pump carries it; the store then holds the other route alone, and the
//! Undo of the snackbar brings the first back with the key it recorded.
//! Each outcome is read from the store's own rows and, as the platform log
//! reads it, from `ViewSide::take_change_classes`
//! (`a_contacts_route_acts_log_by_class_naming_nothing` holds the classes).
//!
//! What this does NOT prove: a screen, a device, or a Move (the window has
//! no picker for it). Every key is TEST-ONLY, sealed under the filesystem
//! custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ViewLink, ViewSide};
use interweave_human_app_core::{ModelSide, Opener, Surface};
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_store::{AcceptedCard, HumanStore, RouteMoved, StoreOptions};
use interweave_human_ui_model::{UiModel, ViewEvent};
use interweave_profile_config::{ProfilePaths, TrustBoundary};
use interweave_transport_api::{EndpointId, TransportIdentity};

mod common;

const PROFILE: &str = "human";
const WAIT: Duration = Duration::from_secs(40);
const GRACE: Duration = Duration::from_secs(1);

const REMOVED: &str = "a route removed from its contact";
const UNDONE: &str = "a route's removal undone";

/// What the person does, queued by the test and taken by the model's turn.
#[derive(Clone, Default)]
struct Person(Rc<RefCell<Vec<ViewEvent>>>);

impl Surface for Person {
    fn render(&mut self, _model: &UiModel) {}

    fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

struct Nowhere;

impl Opener for Nowhere {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

fn peer() -> TransportIdentity {
    interweave_profile_identity::ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

/// The contact's routes in the store, read apart from the app: each
/// `PeerId` and its recorded key, in `PeerId` order.
fn routes_of(paths: &ProfilePaths, contact: &str) -> Vec<(String, Option<Vec<u8>>)> {
    let conn = interweave_human_store::at_rest::open_read_only(paths, &FilesystemCustody)
        .expect("the store opens read-only under its key");
    conn.busy_timeout(Duration::from_secs(5))
        .expect("a timeout");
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

/// A contact with two routes, written while no service runs: Ada and Bea
/// accepted, then Bea's route moved under Ada. Ada's id and both routes.
fn seed_ada(paths: &ProfilePaths, me: &EndpointId) -> (String, [TransportIdentity; 2]) {
    let (a, b) = (peer(), peer());
    let mut store =
        HumanStore::open_profile(paths, &FilesystemCustody, me, StoreOptions::default())
            .expect("the store");
    let mut accept = |peer: &TransportIdentity, name: &str, key: u8| {
        store
            .accept_card(
                &AcceptedCard {
                    peer,
                    endpoint: me,
                    name,
                    surname: None,
                    identity_key: [key; 32],
                    photo: None,
                },
                1,
            )
            .expect("accepted")
            .contact_id
    };
    let ada = accept(&a, "Ada", 1);
    let bea = accept(&b, "Bea", 2);
    match store
        .move_route(&bea, &b, me, &ada, Some(true))
        .expect("asked")
    {
        RouteMoved::Moved(moved) => assert!(moved.source_deleted(), "Bea goes"),
        refused => panic!("the setup's Move: {refused:?}"),
    }
    (ada, [a, b])
}

/// The Activity's side of the pump, as far as this case needs it.
struct Phone {
    side: ViewSide<Person, Nowhere>,
    person: Person,
    link: ViewLink,
    service: ServiceHost,
    classes: Vec<&'static str>,
}

impl Phone {
    /// One turn: what the hub sent, applied; the model's commands, to the
    /// facade as the front's.
    fn turn(&mut self) {
        for message in self.link.take() {
            self.side.apply(message).expect("applied");
        }
        let front = self.side.side().front().cloned();
        for command in self.side.side_mut().turn() {
            if let Err(command) = self.service.hub().command(front.clone(), command) {
                self.side.refused(command);
            }
        }
        self.classes.extend(self.side.take_change_classes());
    }

    /// Turn until `done`, the deadline asserted before each wait.
    fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let deadline = Instant::now() + WAIT;
        loop {
            self.turn();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{what} within {WAIT:?}: {:?}",
                self.classes
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn pressed(&self, event: ViewEvent) {
        self.person.0.borrow_mut().push(event);
    }
}

/// Remove from this contact, then its Undo, over the real embedded host.
/// Mutations (run, each failing it): `act_class` mapping `RouteRemoved`
/// to `None` -- the removal's class never comes; the classes not applied
/// at `ViewSide`'s `ToView::Update` arm -- neither comes.
#[test]
fn a_route_removed_from_its_contact_goes_and_its_undo_brings_it_back() {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir");
    let open = root.path().join("open");
    let dir: PathBuf = open.join("app");
    for (path, mode) in [(&open, 0o777), (&dir, 0o700)] {
        std::fs::create_dir(path).expect("mkdir");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    }
    let me = common::provision_first_identity(&dir, PROFILE);
    let paths =
        ProfilePaths::resolve_embedded(PROFILE, TrustBoundary::new(&dir).expect("a boundary"))
            .expect("paths");
    let (ada, routes) = seed_ada(&paths, &me);
    let both = routes_of(&paths, &ada);
    assert_eq!(both.len(), 2, "two routes seeded: {both:?}");
    assert!(both.iter().all(|(_, key)| key.is_some()), "keys recorded");

    let service = ServiceHost::new();
    service
        .start(ServiceLaunch {
            app_data_dir: dir.clone(),
            profile: PROFILE.to_owned(),
            identity: interweave_profile_identity::ProfileIdentity::generate(),
            store_cipher: Box::new(FilesystemCustody),
            unlock: None,
        })
        .expect("the service starts");
    let person = Person::default();
    let surface = person.clone();
    let link = service.hub().attach(Arc::new(|| {}));
    let mut phone = Phone {
        side: ViewSide::new(move || ModelSide::new(surface.clone(), Nowhere)),
        person,
        link,
        service,
        classes: Vec::new(),
    };

    phone.until("Ada listed with both routes", |p| {
        p.side
            .side()
            .model()
            .contact(&ada)
            .is_some_and(|c| c.routes.len() == 2)
    });
    let [a, b] = routes;
    let intent = phone
        .side
        .side()
        .model()
        .delete_route(&ada, &a, &me)
        .expect("Remove from this contact is offered");
    phone.pressed(ViewEvent::Intent(intent));

    phone.until("the store holds the other route alone", |_| {
        routes_of(&paths, &ada).len() == 1
    });
    let left = routes_of(&paths, &ada);
    assert_eq!(left[0].0, b.as_str(), "the other route stays");
    phone.until("the removal's class", |p| p.classes.contains(&REMOVED));
    let mut id = None;
    phone.until("the snackbar offers Undo", |p| {
        id = p
            .side
            .side()
            .model()
            .snackbar()
            .filter(|s| s.undo)
            .map(|s| s.id);
        id.is_some()
    });

    phone.pressed(ViewEvent::Undo(id.expect("a snackbar")));
    phone.until("the store holds both routes again", |_| {
        routes_of(&paths, &ada).len() == 2
    });
    assert_eq!(routes_of(&paths, &ada), both, "same routes, same keys");
    phone.until("the undo's class", |p| p.classes.contains(&UNDONE));
    // The roster logs its own classes beside these (an endpoint list
    // answered); only the route ones are this case's.
    let of_routes: Vec<_> = phone
        .classes
        .iter()
        .filter(|c| c.starts_with("a route"))
        .collect();
    assert_eq!(of_routes, [&REMOVED, &UNDONE]);
    for class in &phone.classes {
        for word in [ada.as_str(), a.as_str(), b.as_str(), me.as_str()] {
            assert!(!class.contains(word), "{class}");
        }
    }
    let _ = phone.service.stop(GRACE);
}
