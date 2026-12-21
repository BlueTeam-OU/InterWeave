// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The human client's headless root (Stage 15; architect-cto's Q1 ruling,
//! relay seq 11163).
//!
//! A root is two sides that speak one protocol:
//! - the [`FacadeSide`] owns the transport facade, and through it the
//!   store. It carries out [`Command`]s and reports [`Update`]s.
//! - the [`ModelSide`] owns the `UiModel` and a view behind [`Surface`].
//!   It applies updates and turns what the person did into commands.
//!
//! On the desktop the two run on different threads: the facade side on
//! its own runtime, because a session whose events go undrained loses its
//! lease; the model side on the toolkit's. Everything that crosses is a
//! plain value. With several identities held (plan §30) the facade half is
//! a [`Roster`], a facade side per identity, and what crosses names its
//! identity: a [`Crossing`] one way, [`Routed`] updates the other. No
//! tokio, no toolkit and no platform code here, so Android reuses it at
//! Stage 17.

#![forbid(unsafe_code)]

mod alias;
pub mod card_photo;
mod cards;
mod facade;
mod facade_trait;
mod listing;
mod model_side;
mod profile;
mod protocol;
mod roster;
#[cfg(feature = "test-hooks")]
pub mod test_hooks;

pub use alias::alias_for;
pub use facade::{CANCELLED_CAP, FacadeSide, READ_COPY_CAP, SETTINGS_ACT_CAP, TOLD_SET_ASIDE_CAP};
pub use facade_trait::Facade;
/// Why the identity's key cannot be used, as a root logs it.
pub use interweave_human_ui_model::KeyProblem;
pub use listing::kind_of as stored_kind;
pub use model_side::{AddCarry, ModelSide, Opener, PROBLEM_CAP, Problem, ReplacedOwed, Surface};
pub use profile::{
    CLIENT_KIND, HeldEntry, HeldList, IdentityRefused, KeySource, held_list, identity_key,
    identity_key_under, leasable_endpoints, resolve_identity,
};
pub use protocol::{
    AddAct, AddTold, CardSaved, ChannelsStart, Command, Crossing, Failure, FormPhoto, IdentityAct,
    IdentityTold, ReplaceState, RouteMove, ShareAgainRow, Start, TrustLine, Update, WindowCommand,
};
pub use roster::{
    AddFactory, Bindings, CHANGE_QUEUE_WAIT_MS, ClosedIdentities, HoldRefused, OWN_PHOTO_WAIT_MS,
    ParkedForm, ReplacePoint, Roster, RosterConfig, RosterError, Routed, SwitchOutcome,
};

// ui-model does not depend on profile-config, so this is the one place
// that can hold the two bounds equal: the model refuses a held list longer
// than IDENTITY_CAP, and a profile holds at most MAX_ENDPOINTS endpoints.
// A change to either fails the build here, not a test that reads one side.
const _: () =
    assert!(interweave_human_ui_model::IDENTITY_CAP == interweave_profile_config::MAX_ENDPOINTS);

// Likewise the stored joins' bound: the model opens the Join page with
// `JoinLimit` at JOIN_CAP, and the store refuses the row past
// CHANNEL_JOIN_CAP (STATE.md, "An identity's joined channels").
const _: () =
    assert!(interweave_human_ui_model::JOIN_CAP == interweave_human_store::CHANNEL_JOIN_CAP);

// Likewise the share-again list's bound: the store writes at most
// SHARE_AGAIN_CAP rows, and the Replace dialog's KeyReplaceListOver says
// so with the model's SHARE_AGAIN_LIMIT (identity-key 5.2).
const _: () = assert!(
    interweave_human_ui_model::SHARE_AGAIN_LIMIT == interweave_human_store::SHARE_AGAIN_CAP as u64
);
