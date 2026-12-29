// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Changing an identity through the embedded host (plan section 30,
//! Stage 22 step 3; ADR-0061 decision 7, A 2026-11-24 part 3; identities
//! sections 5 and 7): Make default, Remove, Turn off and Turn on reach the
//! Service's roster through the hub, a card saved after a switch renames
//! the identity in front, and the roster that cleans reads the profile's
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
use interweave_human_app_core::{AddAct, AddTold, Command, Crossing, IdentityAct, IdentityTold};
use interweave_human_store::identity_key;
use interweave_human_store::key_custody::FilesystemCustody;
use interweave_human_ui_model::{
    DefaultEnding, HeldIdentity, IdentityState, PhotoEdit, ProfileFacts, RemoveEnding,
};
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
                    self.states = rows.iter().map(|r| (id(r), r.state)).collect();
                    self.names = rows.iter().map(|r| (id(r), r.card_name.clone())).collect();
                }
                ToView::Held(held) | ToView::HeldAt(held, _) => self.front = Some(held.front),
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

    /// Whether turning `id` on or off ended as `ending`.
    fn enabled_ended(&self, id: &EndpointId, on: bool, ending: DefaultEnding) -> bool {
        self.told.iter().any(|t| {
            matches!(t, IdentityTold::EnabledEnded { identity, on: o, ending: e }
                if identity == id && *o == on && *e == ending)
        })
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

/// Turn off and Turn on reach the Service's roster through the hub
/// (ADR-0061 decision 7: the first identity is turned off and never
/// removed; identities section 5): with the added identity the default,
/// the first turned off is told Done, the endpoint list names it off and
/// its row reads Unavailable; turned on it is told Done, listed on and
/// ready. Then, turned off again and the service started again -- the
/// exit gate's "first identity turned off and never removed, listed as
/// off" on Android -- the start is not refused, the first is held, its
/// row Unavailable and the list naming it off. No switch ran, so the
/// first start, which read no row, wrote the first identity, the one it
/// put in front (STATE.md, A 2026-12-18); the test then plants a row
/// naming no identity held, and the start puts the default (the added
/// identity) in front, ready: the roster's "the last held in front, else
/// the default, else the first". Being off moves no front:
/// a start whose recorded front is the first, off, keeps it in front
/// (cards acceptance 25, "leaves it in front if it was"), which
/// android-e2e's `turn_off_on_the_phone_writes_enabled_and_the_first_stays_in_front_across_a_start`
/// proves on a phone. An added identity's Turn off is refused with
/// nothing changed, as the roster's rule says (cards section 11).
/// Mutation (as run): `roster_config` in `service.rs` handing the roster
/// no default -- the start puts the first, off, in front and the wait for
/// the added identity in front times out.
#[test]
fn the_first_turned_off_is_listed_off_and_a_start_with_no_front_recorded_puts_the_default_in_front()
{
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list naming both on", |v| {
        v.on(&made) == Some(true) && v.on(&first) == Some(true)
    });
    let turn = |identity: &EndpointId, on: bool| {
        service.hub().identity_act(IdentityAct::SetEnabled {
            identity: identity.clone(),
            on,
        })
    };

    assert_eq!(turn(&made, false), Ok(()));
    view.until("an added identity's Turn off refused", |v| {
        v.enabled_ended(&made, false, DefaultEnding::Refused)
    });
    assert_eq!(view.on(&made), Some(true), "nothing changed");

    assert_eq!(
        service
            .hub()
            .identity_act(IdentityAct::MakeDefault(made.clone())),
        Ok(())
    );
    view.until("a list that names the added the default", |v| {
        v.default_is(&made)
    });

    assert_eq!(turn(&first, false), Ok(()));
    view.until("the first turned off", |v| {
        v.enabled_ended(&first, false, DefaultEnding::Done)
    });
    view.until("a list naming it off", |v| v.on(&first) == Some(false));
    view.until("its row unavailable", |v| {
        v.state(&first) == Some(IdentityState::Unavailable)
    });
    assert_eq!(view.on(&made), Some(true), "the added stays on");

    assert_eq!(turn(&first, true), Ok(()));
    view.until("the first turned on", |v| {
        v.enabled_ended(&first, true, DefaultEnding::Done)
    });
    view.until("a list naming it on", |v| v.on(&first) == Some(true));
    view.until("its row ready", |v| {
        v.state(&first) == Some(IdentityState::Ready)
    });

    view.told.clear();
    assert_eq!(turn(&first, false), Ok(()));
    view.until("the first turned off again", |v| {
        v.enabled_ended(&first, false, DefaultEnding::Done)
    });
    service.stop(GRACE).expect("it ran");
    {
        let mut store = interweave_human_store::HumanStore::open_profile(
            &paths(&app),
            &FilesystemCustody,
            &first,
            interweave_human_store::StoreOptions::default(),
        )
        .expect("the store");
        assert_eq!(
            store.last_front().expect("read"),
            Some(first.clone()),
            "the start that read no row wrote the one it put in front"
        );
        // A row naming no identity held, so the start below resolves as
        // with none.
        store
            .set_last_front(&interweave_test_support::endpoint_keys::endpoint_id("gone"))
            .expect("a row naming no identity held");
    }
    // What the stopped start told is taken and then forgotten, so every
    // wait below reads the new start's own messages.
    view.take();
    view.told.clear();
    view.rows.clear();
    view.states.clear();
    view.front = None;
    start(&app, &service);
    view.until("the start's rows naming both", |v| v.rows.len() == 2);
    assert!(
        view.rows.contains(&first),
        "the first is held: {:?}",
        view.rows
    );
    view.until("the added identity in front", |v| {
        v.front.as_ref() == Some(&made)
    });
    view.until("the added identity ready", |v| {
        v.state(&made) == Some(IdentityState::Ready)
    });
    view.until("the first unavailable", |v| {
        v.state(&first) == Some(IdentityState::Unavailable)
    });
    assert_eq!(service.hub().add(AddAct::ListOpened), Ok(()));
    view.until("a list naming the first off", |v| {
        v.on(&first) == Some(false)
    });
    let _ = service.stop(GRACE);
}

/// The rename of an identity on Android (plan section 30, step 1's
/// rename bullet): the graphical clients rename an identity by its own
/// card's editor, so the person switches to the added identity and saves
/// its card under a new name. The Save runs as the identity in front --
/// the view sends every command with no identity named -- and the held
/// rows name the added identity by the new name while the first keeps its
/// own; a start again reads the same names from the store. Mutation (as
/// run): the `Crossing::Front` below left out -- the card is the first's,
/// and the wait for the added identity named "Studio" times out.
#[test]
fn a_card_saved_after_the_switch_renames_the_identity_in_front_and_no_other() {
    let app = app();
    let (service, mut view, first, made) = two_identities(&app);
    view.until("both rows named", |v| v.names.len() == 2);
    let first_name = view.name(&first).map(str::to_owned);
    assert_eq!(view.name(&made), Some("Work"), "Create named it");

    // A switch the view started is not told back to it (the view moved
    // its own front); the facade carries it before the Save sent after
    // it, on the one queue of commands.
    assert!(service.hub().cross(Crossing::Front(made.clone())).is_ok());
    assert!(
        service
            .hub()
            .command(
                None,
                Command::SetOwnCard {
                    name: "Studio".to_owned(),
                    surname: None,
                    photo: PhotoEdit::Keep,
                },
            )
            .is_ok()
    );
    view.until("the added identity renamed", |v| {
        v.name(&made) == Some("Studio")
    });
    assert_eq!(
        view.name(&first).map(str::to_owned),
        first_name,
        "the first keeps its name"
    );

    service.stop(GRACE).expect("it ran");
    view.take();
    view.names.clear();
    start(&app, &service);
    view.until("the start's rows naming both", |v| v.names.len() == 2);
    assert_eq!(view.name(&made), Some("Studio"), "kept across a start");
    assert_eq!(
        view.name(&first).map(str::to_owned),
        first_name,
        "the first's name across a start"
    );
    let _ = service.stop(GRACE);
}
