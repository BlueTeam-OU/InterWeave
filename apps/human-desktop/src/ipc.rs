// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster over the desktop IPC binding: the data socket for each
//! identity's session, the admin socket -- a separate connection, a
//! separate authority (ADR-0040) -- for every administrative act: each
//! identity's assertion, trust, peers and settings acts, the roster's
//! own and the add's, and the standing status connection.
//!
//! The roster holds every identity of the profile (app-core's
//! `held_list`, architect-cto's REPLY 01a216b6): the first, then each
//! entry the endpoint overlay added for this client's kind, each with
//! its own key source. A roster of one answers as `main`'s one facade
//! side did (app-core's `a_roster_of_one_behaves_as_its_facade_side`).
//!
//! The roster can also hold an identity made while it runs -- by an add
//! form's Create, or found by a settle of a pending-add record -- over the
//! same binding, the profile's `endpoint-keys/` and the filesystem
//! custody each held identity's key opens under (`Roster::adding`); and it
//! removes one, changes the default and lets an identity that cannot come
//! back leave, over the same binding (`Roster::change`, `Roster::cleaning`);
//! and it replaces one whose key cannot be used, the first identity
//! included (`Roster::replacing_first`).
//!
//! Every admin connection of all of it shares one budget ([`IpcSides`]).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use interweave_human_app_core::{AddFactory, KeySource, Roster, RosterConfig};
use interweave_human_store::HumanStore;
use interweave_human_store::identity_key::FilesystemCustody;
use interweave_human_transport_client::AdminBudget;
use interweave_ipc_client::{CLOSE_WAIT, IpcBinding, SocketPaths};
use interweave_transport_api::MAX_PAYLOAD_BYTES;

use crate::facade_thread::FacadeFault;
use crate::startup::{CLIENT_KIND, Profile};

/// Unix milliseconds, for what the store and the envelope record.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The bindings every identity, the roster and the add factory are
/// given: the one IPC binding for data, and for admin the one
/// [`AdminBudget`] over it, so every admin connection of this client --
/// each identity's assertion, trust, peers and settings acts, the
/// roster's own, the add's and the standing status connection -- draws
/// on one budget of the profile's [`Profile::admin_budget`]
/// (architect-cto's ruling A for j172;
/// `every_identity_and_the_add_draw_on_one_budget`, and for the roster
/// [`facade_over_sides`] builds,
/// `the_built_roster_and_its_add_hold_the_one_budget`).
pub struct IpcSides {
    data: IpcBinding,
    admin: AdminBudget<IpcBinding>,
}

impl IpcSides {
    /// The sides over `profile`'s sockets, the budget made once, with the
    /// IPC port's own close wait: a connection ended without a completed
    /// close keeps its slot that long, by when the daemon has read its
    /// end and no longer counts it.
    #[must_use]
    pub fn new(profile: &Profile) -> Self {
        let data = IpcBinding::new(
            SocketPaths {
                data: profile.data_socket.clone(),
                admin: profile.admin_socket.clone(),
            },
            CLIENT_KIND,
        );
        let admin = AdminBudget::new(data.clone(), profile.admin_budget, CLOSE_WAIT);
        Self { data, admin }
    }

    /// One identity's bindings.
    #[must_use]
    pub fn identity(&self) -> (IpcBinding, AdminBudget<IpcBinding>) {
        (self.data.clone(), self.admin.clone())
    }

    /// The add factory's administrative binding.
    #[must_use]
    pub fn add_admin(&self) -> Arc<AdminBudget<IpcBinding>> {
        Arc::new(self.admin.clone())
    }
}

/// What builds the roster for `profile` over the IPC binding, on the
/// facade's own thread. Building opens nothing: the first turn opens the
/// sessions, so a daemon that is not running yet is a reconnecting
/// session, not a failure to start. The identity in front at start is the
/// one the store last remembered, else the profile's default, else the
/// first (`Roster::new`).
pub fn facade_over_ipc(
    profile: &Profile,
    store: HumanStore,
) -> impl FnOnce() -> Result<Roster<IpcBinding, AdminBudget<IpcBinding>>, FacadeFault> + Send + 'static
{
    facade_over_sides(IpcSides::new(profile), profile, store)
}

/// [`facade_over_ipc`] over `sides`: every identity, the roster and the
/// add factory take their bindings from `sides` and from nothing else, so
/// a test holding a handle of its budget sees what the roster holds of it.
pub fn facade_over_sides(
    sides: IpcSides,
    profile: &Profile,
    store: HumanStore,
) -> impl FnOnce() -> Result<Roster<IpcBinding, AdminBudget<IpcBinding>>, FacadeFault> + Send + 'static
{
    let sides = Arc::new(sides);
    // Each identity's own key, by app-core's rule: an identity whose key
    // is missing or refused is leased as any other and shares no card
    // (ADR-0067 decisions 3 and 5), and no key is made for it -- until a
    // Remove of it deletes its rows, after which it is leased no more in
    // this run (`Roster::change`).
    let sources: Vec<KeySource> = profile
        .held
        .iter()
        .map(|held| {
            KeySource::new(
                profile.paths.clone(),
                held.endpoint.clone(),
                Box::new(FilesystemCustody),
            )
        })
        .collect();
    let held: Vec<_> = profile.held.iter().map(|h| h.endpoint.clone()).collect();
    let config = RosterConfig {
        client_kind: CLIENT_KIND.to_owned(),
        // Every identity held, so each client's lease target is in it.
        endpoints: held.clone(),
        channels: profile.channels.clone(),
        max_payload_bytes: MAX_PAYLOAD_BYTES,
        others: held.into_iter().skip(1).collect(),
        default: profile.default.clone(),
        aliases: profile
            .held
            .iter()
            .filter_map(|h| Some((h.endpoint.clone(), h.alias.clone()?)))
            .collect(),
    };
    let factory = AddFactory {
        bindings: {
            let sides = Arc::clone(&sides);
            Box::new(move |_| sides.identity())
        },
        admin: sides.add_admin(),
        paths: profile.paths.clone(),
        cipher: Arc::new(FilesystemCustody),
    };
    move || {
        let mut roster = Roster::new(config, store, |_| sides.identity(), wall_ms, 0)
            .map_err(FacadeFault::from)?
            .adding(factory)
            // The desktop handles an identity leaving, so its roster reads the
            // endpoint list at its moments and applies the rule "An identity
            // that cannot come back leaves with nothing of it left" (ADR-0061
            // decision 7); Android's does too (Q-N5; android-platform's `service.rs`).
            .cleaning()
            // The desktop replaces the first identity too, its step 5 a
            // turning off (ADR-0067 decision 5, A 2026-12-03); so does
            // Android's (android-platform's `service.rs`).
            .replacing_first();
        // A file this build refuses is named on stderr by its kind, never
        // its content, and the identity's page says so and offers what it
        // can.
        for source in sources {
            let endpoint = source.endpoint().clone();
            if let Some(facade) = roster.side_mut(&endpoint) {
                facade.set_key_source(source);
                if let Some(problem) = facade.key_problem() {
                    eprintln!("human-desktop: the identity's key is not usable: {problem:?}");
                }
            }
        }
        Ok(roster)
    }
}
