// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Changing an identity through the embedded host (plan section 30,
//! Stage 22 step 3; ADR-0061 decision 7, A 2026-11-24 part 3; identities
//! sections 5 and 7): Make default and Remove reach the Service's roster
//! through the hub, and the roster that cleans reads the profile's
//! endpoint list from the embedded host's administrative port at its
//! moments and tells the view the list as it is.
//!
//! The question this answers for the roster's rule "an identity that
//! cannot come back leaves with nothing of it left": does the embedded
//! host's endpoint list answer what the overlay holds -- the added
//! identity named after an Add, not named after a Remove, the default
//! the one a Make default made. Every outcome is read as the view hears
//! it (`ToView::Identity`, `ToView::Identities`) and, for the Remove,
//! from the key file the host's files hold.
//!
//! Over the real embedded host, its real administrative port,
//! `endpoint-keys/`, the real store, the real roster and facade thread.
//! What this does NOT prove: a screen (`ViewSide` is host-tested in
//! `view_side.rs`), a device or the Keystore: every key here is
//! TEST-ONLY, sealed under the filesystem custody.

#![allow(clippy::expect_used, clippy::panic)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use interweave_human_android_platform::{ServiceHost, ServiceLaunch, ToView, ViewLink};
use interweave_human_app_core::{AddAct, AddTold, IdentityAct, IdentityTold};
use interweave_human_store::identity_key;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_ui_model::{DefaultEnding, ProfileFacts, RemoveEnding};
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
}

impl View {
    fn take(&mut self) {
        for message in self.link.take() {
            match message {
                ToView::Identity(told) => self.told.push(told),
                ToView::Add(told) => self.add_told.push(told),
                ToView::Identities(rows) => {
                    self.rows = rows
                        .iter()
                        .map(|r| EndpointId::parse_derived(r.key.as_str()).expect("an id"))
                        .collect();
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

    fn default_is(&self, id: &EndpointId) -> bool {
        self.profile()
            .and_then(|f| f.default.as_ref())
            .is_some_and(|d| d.as_str() == id.as_str())
    }
}

/// A started network service over a provisioned profile with an identity
/// "Work" added through the real Create, and a view that has heard it
/// held.
fn two_identities(app: &App) -> (ServiceHost, View, EndpointId, EndpointId) {
    let first = common::provision_first_identity(&app.dir, PROFILE);
    let service = ServiceHost::new();
    service
        .start(ServiceLaunch {
            app_data_dir: app.dir.clone(),
            profile: PROFILE.to_owned(),
            identity: interweave_profile_identity::ProfileIdentity::generate(),
            store_cipher: Box::new(FilesystemCustody),
            unlock: None,
        })
        .expect("the service starts");
    let mut view = View {
        link: service.hub().attach(Arc::new(|| {})),
        told: Vec::new(),
        add_told: Vec::new(),
        rows: Vec::new(),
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

/// The embedded host's endpoint list answers the overlay's view at the
/// roster's cleaning moments: after an Add the list names the added
/// identity (the list of identities opening is a moment), after a Make
/// default it names the new default, and after a Remove it no longer
/// names the identity, the key file gone and the view told Done and the
/// held rows without it. Mutation (as run): `.cleaning()` left off the
/// network roster in `service.rs` -- no `Profile` is ever told and the
/// first wait times out.
#[test]
fn the_endpoint_list_names_an_added_identity_and_no_longer_a_removed_one() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);

    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list naming both", |v| {
        v.lists(&made) == Some(true) && v.lists(&first) == Some(true)
    });
    assert!(view.default_is(&first), "the first is the default");

    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::MakeDefault(made.clone())),
        Ok(())
    );
    view.until("the default made", |v| {
        v.told.iter().any(|t| {
            matches!(t, IdentityTold::DefaultEnded { to, ending }
                if *to == made && *ending == DefaultEnding::Done)
        })
    });
    view.until("a list that names it the default", |v| v.default_is(&made));

    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::MakeDefault(first.clone())),
        Ok(())
    );
    view.until("the default back", |v| v.default_is(&first));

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
    view.until("the Remove ended", |v| {
        v.told
            .iter()
            .any(|t| matches!(t, IdentityTold::RemoveEnded { identity, .. } if *identity == made))
    });
    assert!(
        view.told.iter().any(|t| matches!(
            t,
            IdentityTold::RemoveEnded { identity, ending: RemoveEnding::Done } if *identity == made
        )),
        "Done: {:?}",
        view.told
    );
    view.until("a list without it", |v| v.lists(&made) == Some(false));
    assert_eq!(view.lists(&first), Some(true));
    assert_eq!(view.rows, [first], "the held rows without it");
    assert!(
        !identity_key::key_path(&paths(&app), &made).exists(),
        "its key file is gone"
    );
    let _ = service.stop(GRACE);
}
