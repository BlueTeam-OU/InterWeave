// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The identities one client holds, each with its own facade side (plan
//! §30 step 1; ADR-0061; architect-cto's rulings A1, A2, A5 and A7 of
//! 2026-11-25, `human-client-ui.md` §13 and STATE.md's "one client
//! process, several identities"): one [`FacadeSide`], one
//! [`TransportClient`] and one store handle per held identity, the
//! handles all of one open (`HumanStore::handle_speaking_as`).
//!
//! What the roster decides, and what pins each:
//! - the held order: the first identity, then the others by their own
//!   card's creation, the `EndpointId` breaking a tie
//!   (`the_held_order_is_the_first_then_card_creation_then_id`);
//! - one status reader: the first identity's client reads status and
//!   every other is built `without_status`, and the first's connectivity
//!   is what every identity is told
//!   (`one_status_reader_whatever_the_number_held`);
//! - each identity's session joins that identity's stored joins, read
//!   from its store handle as its client is built, and the first
//!   identity's joins the profile's channels too, no other's
//!   (`each_identity_joins_its_rows_and_the_first_the_configurations_too`);
//!   a join table that cannot be read refuses the start, since joining
//!   nothing would drop a joined channel's posts uncommitted
//!   (`a_join_table_that_cannot_be_read_refuses_the_start`);
//! - the open order: the identity in front, then the default, then the
//!   rest in held order (`sessions_open_front_then_default_then_held_order`);
//! - an identity whose open is answered `Overloaded` retries at the pace
//!   its client reconnects at, the others acting meanwhile, and the
//!   roster closes no identity's session to make room for another's
//!   (`an_overloaded_identity_retries_at_its_pace_and_the_others_act`);
//! - the identity in front at start, from the store's last-front row
//!   (`the_front_at_start_is_the_last_held_else_the_default_else_the_first`);
//!   a start that read no row, or one naming no identity held, writes the
//!   identity it put in front, so Make default before the next start moves
//!   nothing (`a_start_with_no_row_writes_the_front_and_make_default_moves_nothing_at_the_next`),
//!   and one that could not read the row leaves it as it is
//!   (`a_start_that_cannot_read_the_row_leaves_it_as_it_is`);
//! - a change of the identity in front swaps it and writes the last-front
//!   row, and a change to the identity in front or to one not held writes
//!   nothing
//!   (`set_front_swaps_and_writes_the_row_and_an_unchanged_front_writes_nothing`);
//!   a partly removed identity is brought in front without a row
//!   (`a_partly_removed_identity_is_brought_in_front_and_no_row_names_it`);
//! - the end of a Remove of the identity in front writes the row naming
//!   the one that came in front
//!   (`a_remove_of_the_front_writes_what_came_in_front_and_make_default_moves_nothing_at_the_next_start`),
//!   unless it is partly removed
//!   (`a_partly_removed_default_brought_in_front_by_a_remove_has_no_row_naming_it`);
//! - an identity other than the first whose key cannot be opened is
//!   asserted and leased as the first is, and given no key in its place
//!   (`an_added_identity_without_its_key_is_leased_and_given_no_key`),
//!   until a Remove of it deletes its rows (below);
//! - Remove of an added identity runs its order -- the key path, the
//!   platform key, the rows, the session's close, the administrative
//!   remove -- and an act taken up past [`CHANGE_QUEUE_WAIT_MS`] takes
//!   nothing ([`Roster::change`] has what each step is held to and its
//!   test); from the rows' delete its identity is turned no more, its
//!   side handed no command (the migration notice's OK the roster carries
//!   out itself: [`Roster::execute`]) and never leased again in this
//!   run, and told
//!   [`IdentityState::PartlyRemoved`] once a Remove of it ends not
//!   finished
//!   (`a_partly_removed_identity_is_never_leased_again_in_this_run`);
//! - Make default and its Undo change the profile's default on a
//!   connection of their own, one at a time, never on a partly removed
//!   identity, and a route that is no identity only as the newest list
//!   names it ([`Roster::change`]'s `make_default` has their tests);
//! - Turn off and Turn on change an identity's `enabled` the same way,
//!   one change of either kind at a time, a Turn off of the first
//!   identity alone and never of the default or where no other identity
//!   would stay on, and a Turn on re-opens the identity's session
//!   ([`Roster::change`]'s `set_enabled` and `poll_enabled` have their
//!   tests, in `tests/turn_off.rs`);
//! - on a roster a root asks to clean ([`Roster::cleaning`]; the
//!   desktop's, not Android's), the endpoint list read at its moments
//!   sets the default and the profile's facts, and the identity that
//!   cannot come back -- its id unlisted, its key path empty -- leaves
//!   with its rows ([`Roster::cleaning`] has the moments, the rule and
//!   their tests);
//! - every identity's client asks the FIRST identity's trust seed on each
//!   trust connection it opens, the first's alone, one record of whether
//!   one was answered shared by them all ([`Roster::first_seeded`];
//!   `every_identitys_trust_connection_seeds_the_first_alone`);
//! - an identity a pending-add record names is not held, so no session
//!   leases it and no row is written under it
//!   (`an_id_a_pending_add_record_names_is_not_held_and_opens_no_session`);
//!   it becomes one at its record's delete and not before (ADR-0061
//!   decision 7);
//! - an identity made while the roster runs is held at once, with no
//!   restart, through the [`AddFactory`] a root gives it: its client is
//!   built as a held one is, so its unadvertised assertion runs before its
//!   lease, and it is told with the others
//!   (`an_identity_made_while_the_roster_runs_is_asserted_leased_and_told`);
//!   a roster given no factory holds no more, and the bound holds at
//!   runtime too (`a_roster_given_no_factory_holds_no_more`,
//!   `the_bound_holds_at_runtime_too`); one whose hold is refused after
//!   its record's delete is told not held and held at a later poll
//!   (`an_identity_whose_hold_is_refused_is_told_and_held_at_a_later_poll`);
//! - an add form's Create, its leaving and the settle of pending-add
//!   records run here, polled at each turn and never awaited
//!   ([`Roster::add`] has what each is held to and its test);
//! - Replace with a new identity runs its five steps and the settle of
//!   its record, one act at a time, never while a Remove runs (a Turn
//!   running is no cause, `a_replace_is_taken_up_while_a_turn_runs`),
//!   and on the first identity only on a roster that replaces it
//!   ([`Roster::replacing_first`]), whose step 5 turns it off and marks
//!   its record ([`replace`] has the steps, the stops and their tests;
//!   `replace_is_refused_on_the_first_identity_and_while_a_remove_runs`);
//! - what each identity's row says is told at start and when it changes
//!   (`the_held_identities_are_told_at_start_and_on_change_alone`), in
//!   identities §5.2's states
//!   (`each_session_state_is_told_as_its_identity_state`), a Try again's
//!   start kept until an attempt is answered
//!   (`a_try_again_reopens_its_identity_alone_and_is_told_starting`).
//!
//! It is the facade half: a model per identity is the model side's
//! ([`crate::ModelSide`]), which runs a switch's own steps on its thread
//! and sends the roster the new front after the old front's commands
//! ([`crate::ModelSide::switch`]). What the roster holds is what
//! the root hands it, and what it holds later through the root's
//! [`AddFactory`]: the desktop hands it the profile's held list
//! ([`crate::held_list`]), and a roster of one behaves as the facade side
//! `main` composed (`a_roster_of_one_behaves_as_its_facade_side`).
//!
//! Turns and commands run one identity after another, each awaited before
//! the next begins: a trust or address act opens its own short admin
//! connection -- a trust act made as the identity in front, its endpoint
//! named -- so one client at a time asks
//! (`TransportClient::without_status`'s note). Each identity's client is
//! a graphical one (`TransportClient::new`), which asserts its endpoint
//! unadvertised before every lease; that assertion is polled at each of
//! its turns and never awaited, so one the daemon does not answer holds
//! no other identity's turn (transport-client's
//! `an_assertion_that_blocks_takes_no_lease_until_it_answers`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use interweave_human_client_api::{ClientEvent, SessionProblem, SessionState};
use interweave_human_store::identity_key::{self, KeyCipher};
use interweave_human_store::{HumanStore, OwnCard, StorageHealth, StoreError};
use interweave_human_transport_client::{
    AddOutcome, AssertingBinding, ClientConfig, DefaultChange, DefaultEnd, EnabledChange,
    EndpointsRead, FirstSeed, FormAdd, FormParked, Local, NodePeer, Removal, RemoveEnd, SeedAsk,
    SessionBinding, Settle, Settled, Stopped, TransportClient, begin_remove,
};
use interweave_human_ui_model::{
    DefaultEnding, HeldIdentity, IDENTITY_CAP, IdentityKey, IdentityState, ProfileEndpoint,
    ProfileFacts, RemoveEnding,
};
use interweave_local_client_api::{AdminBinding, EndpointAdminView};
use interweave_profile_config::paths::ProfilePaths;
use interweave_transport_api::{ChannelId, EndpointId};

use crate::facade::{FacadeSide, store_failure};
use crate::profile::KeySource;
use crate::protocol::{
    AddAct, AddTold, CardSaved, Command, Failure, IdentityAct, IdentityTold, Start, Update,
};

mod replace;
pub use replace::ReplacePoint;

/// How long an act that changes an identity may wait in the facade's
/// queue, from the person's press to the roster taking it up, in the
/// caller's milliseconds: a Remove taken up at or past it takes nothing
/// (`design/2026-11-04-identities.md` §7, "While Remove runs", Q-B1;
/// `a_deletion_that_waited_past_its_bound_is_dropped`).
pub const CHANGE_QUEUE_WAIT_MS: u64 = 5_000;

/// How long a Save of the own card may wait for its new photo, from the
/// press, in the caller's milliseconds: one whose photo is not ready by
/// then ends [`crate::Failure::PhotoNotReady`] having written nothing
/// (contact-cards design 5.2, "While Save runs"). A hypothesis, as the
/// design states it: well past the preparations measured, which no record
/// times; revisited if a camera photograph's preparation on the Pixel 9a
/// reaches it (`a_save_whose_photo_is_not_ready_in_30_s_ends_and_is_never_written`).
pub const OWN_PHOTO_WAIT_MS: u64 = 30_000;

/// The identities whose rows a Remove deleted while its administrative
/// remove did not finish -- partly removed -- in this process run: each
/// one's session stays closed and is never leased again until its Remove
/// completes, a list that answered does not hold its id, or the client's
/// process ends (ADR-0061 decision 7, A 2026-11-28). Held in memory: no
/// file and no store row holds it, so it ends with the operating system's
/// process.
///
/// A clone shares the one set, so a client that builds more than one
/// roster in one process hands each the same one
/// ([`Roster::new_carrying`]): Android builds a roster at each start of
/// its service, and a stop and a start within one process opens no
/// partly removed identity again (android-platform's
/// `tests/partly_removed_restart.rs`). Its writes are this module's: a
/// roster adds an identity where its Remove's rows delete, and takes it
/// out where the identity leaves the roster (`Roster::unhold`: a Remove
/// done, the clean-up rule's taking), so a set that outlives a roster
/// names no identity that roster let go of
/// (`a_carried_set_names_a_partly_removed_identity_until_its_remove_completes`,
/// `the_clean_up_rules_taking_leaves_no_partly_removed_identity_in_the_carried_set`).
#[derive(Debug, Clone, Default)]
pub struct ClosedIdentities(Arc<Mutex<BTreeSet<EndpointId>>>);

impl ClosedIdentities {
    /// An empty set, as a process starts with.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether `identity` is partly removed in this process run.
    #[must_use]
    pub fn contains(&self, identity: &EndpointId) -> bool {
        self.lock().contains(identity)
    }

    /// The partly removed identities, in id order.
    #[must_use]
    pub fn names(&self) -> Vec<EndpointId> {
        self.lock().iter().cloned().collect()
    }

    fn insert(&self, identity: EndpointId) -> bool {
        self.lock().insert(identity)
    }

    fn remove(&self, identity: &EndpointId) {
        self.lock().remove(identity);
    }

    // A poisoned lock still holds a whole set: each write is one insert
    // or one remove.
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeSet<EndpointId>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What a roster is built from: what `ClientConfig` carries on `main`,
/// with the identities besides the first and the profile's default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterConfig {
    /// The client kind every session declares.
    pub client_kind: String,
    /// The endpoints the client may lease, as `ClientConfig::endpoints`:
    /// every identity's client is given the same list, and each leases
    /// the identity its store handle speaks as.
    pub endpoints: Vec<EndpointId>,
    /// The profile's channels: the first identity's session joins them,
    /// no other's does (ruling A2).
    pub channels: Vec<ChannelId>,
    /// The transport's effective payload limit.
    pub max_payload_bytes: usize,
    /// The identities held besides the first, in any order; the roster
    /// orders them. The first identity, or one given twice, is taken once.
    pub others: Vec<EndpointId>,
    /// The profile's default endpoint, if any: in front when the store
    /// names no identity held, if it is held itself.
    pub default: Option<EndpointId>,
    /// Each held identity's alias, where its entry has one; an identity
    /// absent here has none, and is told with an empty alias, never one
    /// made up (identities §6.1).
    pub aliases: BTreeMap<EndpointId, String>,
}

/// Why a roster was not built.
#[derive(Debug)]
pub enum RosterError {
    /// The store could not be read: the pending rows a client reads at
    /// construction, a card's creation time, or an identity's stored
    /// joins.
    Store(StoreError),
    /// More identities than a client holds ([`IDENTITY_CAP`]).
    OverBound,
}

impl From<StoreError> for RosterError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// What gives a new identity's client its bindings.
pub type Bindings<B, A> = Box<dyn FnMut(&EndpointId) -> (B, A) + Send>;

/// What a roster needs to hold an identity made while it runs, given by
/// the root that composes it ([`Roster::adding`]): what `Roster::new`'s
/// closure gives each identity, the platform's key custody and where the
/// profile keeps its keys.
pub struct AddFactory<B, A> {
    /// A new identity's bindings, as `Roster::new`'s closure gives each
    /// held identity its own.
    pub bindings: Bindings<B, A>,
    /// The administrative binding an add form's and a settle's calls
    /// each open a connection of their own on.
    pub admin: Arc<A>,
    /// The profile whose `endpoint-keys/` holds each identity's key file.
    pub paths: ProfilePaths,
    /// The platform's key custody: the desktop's filesystem, Android's
    /// Keystore. An identity held later opens its key under it.
    pub cipher: Arc<dyn KeyCipher + Send + Sync>,
}

/// Why [`Roster::hold_added`] held nothing.
#[derive(Debug)]
pub enum HoldRefused {
    /// The roster was given no [`AddFactory`]: it holds what it was built
    /// with and no more.
    NoFactory,
    /// The identity is held already.
    Held,
    /// A pending-add record names it: it is no identity yet.
    Pending,
    /// As many identities are held as a client holds ([`IDENTITY_CAP`]).
    OverBound,
    /// The store could not be read: the pending-add record, the pending
    /// rows a new client reads at construction, or the identity's stored
    /// joins.
    Store(StoreError),
}

/// What each identity answered, by identity, in the order they ran.
pub type Routed = Vec<(EndpointId, Vec<Update>)>;

/// What a change of the identity in front did.
#[derive(Debug)]
pub enum SwitchOutcome {
    /// `to` is in front already, or is not held: nothing changed, and the
    /// last-front row was not written.
    Unchanged,
    /// `to` is in front. `remembered` is the write of the last-front row:
    /// a failed write leaves the switch done and the next start in front
    /// of what the row said before. `Ok(())` also when `to` is partly
    /// removed and no row was written for it.
    Switched {
        /// The row's write.
        remembered: Result<(), StoreError>,
    },
}

struct Held<B: SessionBinding, A: AdminBinding> {
    endpoint: EndpointId,
    side: FacadeSide<B, A>,
}

/// The identities a client holds, the first first.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact of the client's run, set and read apart"
)]
pub struct Roster<B: SessionBinding, A: AdminBinding> {
    /// In held order; index 0 is the first identity.
    held: Vec<Held<B, A>>,
    front: EndpointId,
    default: Option<EndpointId>,
    /// A handle of the one open, for the client's own rows: the last
    /// front and the cards' creation.
    store: HumanStore,
    /// Why the last-front row was unreadable at start, kept beside the
    /// fallback it caused ([`Self::front_unread`]).
    front_unread: Option<StoreError>,
    aliases: BTreeMap<EndpointId, String>,
    /// The identities a Try again re-opened, while that re-open runs:
    /// told `Starting { after_try_again: true }` (identities §5.2).
    tried_again: BTreeSet<EndpointId>,
    /// The held identities as last told ([`Self::held_if_changed`]).
    told: Option<Vec<HeldIdentity>>,
    /// Something ran that may change what is told: set by each path that
    /// may change a row, and at build, so the first ask tells.
    stale: bool,
    /// The first identity's seed, a clone given to every held client.
    seed: FirstSeed,
    /// The node's `PeerId` cell, a clone given to every held client.
    node_peer: NodePeer,
    /// What every client is built with, kept for an identity held later.
    client_kind: String,
    /// The endpoints a client may lease: those given, and each identity
    /// held later.
    endpoints: Vec<EndpointId>,
    max_payload_bytes: usize,
    wall: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// What holds an identity made while the roster runs; with none, the
    /// roster holds what it was built with and no more.
    factory: Option<AddFactory<B, A>>,
    /// The identities held since the root last took them
    /// ([`Self::take_held_more`]).
    held_more: Vec<EndpointId>,
    /// The add form, the settle, and what is told of them.
    adding: Adding<A>,
    /// The identities whose rows a Remove deleted, in this process run:
    /// each one's session closed for good, turned no more, its side
    /// handed no command (the migration notice's OK is carried out by
    /// [`Self::execute`] itself) and never leased again, until it leaves
    /// or the process
    /// ends (ADR-0061 decision 7, A 2026-11-28). Nothing stores it: it is
    /// shared with every roster the process builds with the same
    /// [`ClosedIdentities`] ([`Self::new_carrying`]), which is what
    /// carries it past this roster's end.
    closed: ClosedIdentities,
    /// The one Remove whose administrative remove is waited for, by its
    /// identity.
    removal: Option<(EndpointId, Removal<A>)>,
    /// What came of the identity acts, until the root takes it
    /// ([`Self::take_change_told`]).
    change_told: Vec<IdentityTold>,
    /// The root asked for the endpoint list at its moments and the
    /// clean-up rule ([`Self::cleaning`]); false until it does.
    cleaning: bool,
    /// The one list read running, with [`Self::default_ends`] and
    /// [`Self::enabled_ends`] as they were when the read started.
    list: Option<(EndpointsRead, u64, u64)>,
    /// A list moment came and no read started since.
    list_owed: bool,
    /// The endpoints the newest list that answered named: a route among
    /// them that is no identity may be made the default by an Undo.
    listed: Vec<EndpointId>,
    /// The endpoints the newest list that answered named turned off, as a
    /// Turn off or Turn on done since changed them: what a Turn off is
    /// judged against (`no_identity_is_turned_off_where_none_would_stay_on`).
    /// Empty before a list answered, when every identity is taken as on.
    listed_off: BTreeSet<EndpointId>,
    /// The added identities a list that answered un-held while their key
    /// file is kept, with the alias each was held under: a later list
    /// that answers holding the id holds it again ([`Self::listed`];
    /// ADR-0061 decision 7, A 2026-12-24). At most [`IDENTITY_CAP`]
    /// ([`Unlisted::keep`]).
    unlisted: Unlisted,
    /// The identities held since the running list read started: its
    /// answer may predate their add, so its lack of them un-holds none
    /// (`an_identity_held_while_the_list_was_read_is_not_unheld_by_it`).
    /// Entered by [`Self::hold_added`] and left by [`Self::unhold`], so it
    /// names held identities alone.
    held_while_read: BTreeSet<EndpointId>,
    /// The facts last told ([`IdentityTold::Profile`]), which a Turn off
    /// or Turn on done tells again with its endpoint changed.
    facts: Option<ProfileFacts>,
    /// The one Turn off or Turn on whose answer is waited for.
    enabled_change: Option<EnabledChange<A>>,
    /// How many Turn offs and Turn ons have ended in this run, and, for
    /// each identity one of them made, the value it made and the count it
    /// ended at: a list read started before it may have been answered
    /// from the profile before it applied, so that identity's `enabled`
    /// is taken from here and not from the list
    /// (`a_list_read_before_a_turn_ended_keeps_the_turned_value`).
    /// At most one entry an identity held: a Turn is asked of a held one.
    enabled_ends: u64,
    turned: BTreeMap<EndpointId, (bool, u64)>,
    /// A Turn off's end held back until the list read its end owes has
    /// answered and the settle that read starts has been told
    /// ([`replace::HeldEnd`]).
    held_end: Option<replace::HeldEnd>,
    /// The one change of the default whose answer is waited for.
    default_change: Option<DefaultChange<A>>,
    /// How many changes of the default have ended in this run: a list
    /// read started at a lower count may have been answered from the
    /// profile before that change applied, so its default is not taken
    /// ([`Self::listed`]).
    default_ends: u64,
    /// [`Command::ForgetMigrated`] was executed in this process, as
    /// whichever identity was in front, a partly removed one included
    /// ([`Self::execute`]): the person pressed the migration notice's OK, which is a
    /// fact of the session and not of one identity (design
    /// 2026-11-19-stage22-migration-notice.md section 5), so every side
    /// held then and every side held later starts with no counts
    /// (`ok_through_one_identity_leaves_no_counts_in_any_other_start`).
    migrated_acknowledged: bool,
    /// Replace with a new identity: the act running, the settles owed and
    /// each old identity's state as told ([`replace`]).
    replacing: replace::Replacing<A>,
    /// The root asked that the first identity may be replaced
    /// ([`Self::replacing_first`]); false until it does.
    replacing_first: bool,
    /// The profile's `channels.desired` names a channel.
    desired_channels: bool,
}

/// What an open add form leaves for the roster that follows it
/// ([`Roster::park_form`], [`Roster::adopt_form`]): the form's key and
/// record, and the photo preparation under way, whose thread goes on and
/// answers the roster that polls it next. A roster that ended while it
/// still waited for an older facade ([`Roster::hold_form`]) parks no form
/// and the acts it deferred, to be carried out after whatever that older
/// facade parks ([`Roster::release_form`]); a roster the hub stopped
/// serving ([`Roster::stop_serving`]) parks its form as it stands with the
/// acts it deferred since. Never a Create among those acts: see
/// [`CarriedActs`]. Holds no secret.
pub struct ParkedForm {
    form: Option<FormParked>,
    photo: Option<(u64, std::sync::mpsc::Receiver<Option<Vec<u8>>>)>,
    /// The acts the parking roster deferred, in the person's order: empty
    /// from a roster that was neither held nor stopped.
    acts: CarriedActs,
    /// Parked by a roster still held: it has no form state of its own to
    /// leave, so it replaces nothing an older facade parked.
    held: bool,
}

/// The acts on the add form a held roster ([`Roster::hold_form`]) defers,
/// collapsed as they are pushed so that no more than four are ever kept
/// (`a_held_roster_keeps_at_most_four_acts_whatever_the_person_does`):
/// a [`AddAct::Left`] clears everything before it and stays as one, an act
/// on a form the person left being moot; a later [`AddAct::PreparePhoto`]
/// replaces an earlier one and a later [`AddAct::Create`] an earlier one;
/// a second [`AddAct::Opened`] after the last Left adds nothing. Carried
/// out in the order Left, Opened, `PreparePhoto`, Create. The roster
/// carries a Create out itself, at its own release, while its view still
/// shows that Create running; it never hands one to the next facade
/// ([`CarriedActs`]).
#[derive(Default, Clone)]
struct DeferredActs {
    left: bool,
    opened: bool,
    photo: Option<AddAct>,
    create: Option<AddAct>,
}

impl DeferredActs {
    fn push(&mut self, act: AddAct) {
        match act {
            AddAct::Left => {
                *self = Self {
                    left: true,
                    ..Self::default()
                };
            }
            AddAct::Opened => self.opened = true,
            AddAct::PreparePhoto { .. } => self.photo = Some(act),
            AddAct::Create { .. } => self.create = Some(act),
            // Marks a settle owed and nothing else: the hold defers the
            // settle itself.
            AddAct::ListOpened => {}
        }
    }

    /// `later`'s acts, after these ones.
    fn then(mut self, later: Self) -> Self {
        for act in later.into_acts() {
            self.push(act);
        }
        self
    }

    fn into_acts(self) -> Vec<AddAct> {
        let mut acts = Vec::new();
        if self.left {
            acts.push(AddAct::Left);
        }
        if self.opened {
            acts.push(AddAct::Opened);
        }
        acts.extend(self.photo);
        acts.extend(self.create);
        acts
    }

    /// What may cross to the next facade: a Create is dropped
    /// ([`CarriedActs`]).
    fn carried(self) -> CarriedActs {
        CarriedActs {
            left: self.left,
            opened: self.opened,
            photo: self.photo,
        }
    }
}

/// The acts a facade hands the next one in its [`ParkedForm`]: the
/// [`DeferredActs`] with no Create, so that a carried Create cannot be
/// represented. A Create never crosses from one facade to the next as an
/// act, only the form's state does: the view ends every running Create as
/// `Unknown` at each stop and each start, so one replayed by the next
/// facade ends on a form the view no longer shows running, its `Ended`
/// ignored and its Done lost
/// (`a_deferred_create_is_not_carried_to_the_next_facade`). A photo
/// preparation does cross: the view's photo stays `Preparing` and nothing
/// sends it again.
#[derive(Default, Clone)]
struct CarriedActs {
    left: bool,
    opened: bool,
    photo: Option<AddAct>,
}

impl CarriedActs {
    fn into_acts(self) -> Vec<AddAct> {
        let mut acts = Vec::new();
        if self.left {
            acts.push(AddAct::Left);
        }
        if self.opened {
            acts.push(AddAct::Opened);
        }
        acts.extend(self.photo);
        acts
    }

    /// `later`'s acts, after these ones, collapsed as a held roster
    /// collapses its own.
    fn then(self, later: Self) -> Self {
        DeferredActs::from(self).then(later.into()).carried()
    }

    fn has_none(&self) -> bool {
        !self.left && !self.opened && self.photo.is_none()
    }
}

impl From<CarriedActs> for DeferredActs {
    fn from(carried: CarriedActs) -> Self {
        Self {
            left: carried.left,
            opened: carried.opened,
            photo: carried.photo,
            create: None,
        }
    }
}

impl ParkedForm {
    /// Whether it was parked by a roster still held, which leaves no form
    /// state and only the acts it deferred ([`Self::carried_acts`]).
    #[must_use]
    pub const fn is_held(&self) -> bool {
        self.held
    }

    /// The acts the parking roster deferred, to be carried out after the
    /// form an older facade parks, in the person's order. Never a Create.
    #[must_use]
    pub fn carried_acts(&self) -> Vec<AddAct> {
        self.acts.clone().into_acts()
    }

    /// This form with `later`'s acts carried out after its own, collapsed
    /// as a held roster collapses its own (the acts only: `later`'s form
    /// state is not taken).
    #[must_use]
    pub fn then_acts(mut self, later: Self) -> Self {
        self.acts = std::mem::take(&mut self.acts).then(later.acts);
        self
    }

    /// A parked form that carries only the acts a held roster deferred, for a
    /// test of whoever carries a parked form from one facade to the next.
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`).
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn held_for_test(acts: Vec<AddAct>) -> Self {
        let mut deferred = DeferredActs::default();
        for act in acts {
            deferred.push(act);
        }
        Self {
            form: None,
            photo: None,
            acts: deferred.carried(),
            held: true,
        }
    }

    /// The id the form's key derives, once a Create made it.
    #[must_use]
    pub fn endpoint(&self) -> Option<&EndpointId> {
        self.form.as_ref().map(FormParked::endpoint)
    }

    /// Whether a photo is being prepared, by the number of its choice.
    #[must_use]
    pub fn photo_choice(&self) -> Option<u64> {
        self.photo.as_ref().map(|(seq, _)| *seq)
    }

    /// A form with no key whose photo preparation `seq` is under way, and the
    /// sender that answers it, for a test of whoever carries a parked form from
    /// one facade to the next.
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`).
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn photo_only_for_test(seq: u64) -> (Self, std::sync::mpsc::Sender<Option<Vec<u8>>>) {
        let (answer, done) = std::sync::mpsc::channel();
        (
            Self {
                form: None,
                photo: Some((seq, done)),
                acts: CarriedActs::default(),
                held: false,
            },
            answer,
        )
    }
}

/// Whether a start waits for an older facade's form ([`Roster::hold_form`]).
enum FormHold {
    /// No older facade is waited for.
    Free,
    /// Waited for: the acts on the form that came meanwhile, deferred to
    /// [`Roster::release_form`].
    Held(DeferredActs),
    /// The hub no longer serves this facade ([`Roster::stop_serving`]):
    /// its view cannot hear what the form's add comes to, so it takes no
    /// step on the form -- polls no add, settle or photo, starts no
    /// Create -- and defers every act, parking the form as it stands at
    /// its end for the next facade
    /// (`a_roster_the_hub_stopped_serving_takes_no_step_on_the_form`).
    Retired(DeferredActs),
}

impl FormHold {
    const fn is_held(&self) -> bool {
        matches!(self, Self::Held(_))
    }
}

/// The add form open now, the settle running, and what is told of them
/// ([`Roster::add`]).
struct Adding<A> {
    /// One form at a time.
    form: Option<OpenForm<A>>,
    settle: Option<Settle<A>>,
    /// A settle moment came, and no settle started since.
    owed: bool,
    /// The first turn ran: its settle moment is past.
    started: bool,
    /// Whether an older facade of the process may still park its form
    /// ([`Roster::hold_form`]): while held no settle starts and every act
    /// on the form is deferred until [`Roster::release_form`], so a
    /// record that form protects is not settled under it
    /// (`a_start_held_for_an_older_facade_settles_nothing_and_adopts_its_late_form`).
    form_hold: FormHold,
    /// Whether the hub still serves this facade, shared with it
    /// ([`Roster::serve_while`]); none until the facade loop hands it.
    serving: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// The identities a Create made or a settle found whose hold was
    /// refused after their record was deleted, with their alias: held
    /// at a later poll. At most [`IDENTITY_CAP`]: no more can be held.
    unheld: Vec<(EndpointId, Option<String>)>,
    /// The add form's photo being prepared, by its choice's number: one
    /// at a time, a later choice replacing it, so that its thread runs
    /// out and its answer goes nowhere.
    photo: Option<(u64, std::sync::mpsc::Receiver<Option<Vec<u8>>>)>,
    told: Vec<AddTold>,
}

impl<A> Adding<A> {
    const fn new() -> Self {
        Self {
            form: None,
            settle: None,
            owed: false,
            started: false,
            form_hold: FormHold::Free,
            serving: None,
            unheld: Vec::new(),
            photo: None,
            told: Vec::new(),
        }
    }

    /// The photo's answer, once its thread gave one: told, and the
    /// preparation done. A thread that ended with no answer is a photo
    /// that cannot be used.
    fn poll_photo(&mut self) {
        let Some((seq, done)) = &self.photo else {
            return;
        };
        let prepared = match done.try_recv() {
            Ok(prepared) => prepared,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        let seq = *seq;
        self.photo = None;
        let photo = prepared.and_then(|bytes| {
            crate::cards::shown(&bytes).map(|shown| crate::protocol::FormPhoto { bytes, shown })
        });
        self.told.push(AddTold::PhotoPrepared { seq, photo });
    }

    /// Queue `endpoint` for a later hold. Whether it is queued: an id
    /// already queued is, one that finds the queue at [`IDENTITY_CAP`]
    /// is not (`the_unheld_queue_stops_at_the_cap_and_says_so`).
    fn queue_unheld(&mut self, endpoint: EndpointId, alias: Option<String>) -> bool {
        if self.unheld.iter().any(|(e, _)| *e == endpoint) {
            return true;
        }
        if self.unheld.len() < IDENTITY_CAP {
            self.unheld.push((endpoint, alias));
            return true;
        }
        false
    }
}

/// The identities un-held while their key file is kept, each with its
/// alias ([`Roster::listed`]).
#[derive(Default)]
struct Unlisted(BTreeMap<EndpointId, Option<String>>);

impl Unlisted {
    /// Keep `endpoint` for its return. Whether it is kept: one that finds
    /// [`IDENTITY_CAP`] kept already is not, and comes back only as the
    /// next start holds the profile's identities
    /// (`the_unlisted_stop_at_the_cap`).
    fn keep(&mut self, endpoint: EndpointId, alias: Option<String>) -> bool {
        if self.0.len() >= IDENTITY_CAP && !self.0.contains_key(&endpoint) {
            return false;
        }
        self.0.insert(endpoint, alias);
        true
    }

    /// The kept identities `listed` holds, taken out.
    fn listed(
        &mut self,
        listed: &dyn Fn(&EndpointId) -> bool,
    ) -> Vec<(EndpointId, Option<String>)> {
        let back: Vec<EndpointId> = self.0.keys().filter(|e| listed(e)).cloned().collect();
        back.into_iter()
            .filter_map(|e| self.0.remove_entry(&e))
            .collect()
    }

    fn forget(&mut self, endpoint: &EndpointId) {
        self.0.remove(endpoint);
    }
}

/// What [`Roster::hold_again`] came to.
#[derive(Debug, PartialEq, Eq)]
enum HoldOutcome {
    /// Held now, or held already.
    Held,
    /// Refused and queued for a later poll.
    Queued,
    /// Refused and not queued: the queue is at [`IDENTITY_CAP`].
    Dropped,
}

/// An open add form: its add, the card of its running Create, and its
/// seed ask while one runs.
struct OpenForm<A> {
    add: FormAdd<A>,
    card: Option<NewCard>,
    seed: Option<SeedAsk>,
    /// [`AddTold::Offered`] was told since the form last waited for the
    /// seed: a seed answered on another connection is told once
    /// (`a_seed_answered_on_another_connection_offers_create_on_the_open_form`).
    offered: bool,
}

/// The card a Create gives the identity it makes.
struct NewCard {
    name: String,
    surname: Option<String>,
    photo: Option<Vec<u8>>,
}

/// Where an identity after the first stands in the held order
/// (identities §6.1): by its own card's creation time, an identity with
/// no card after those with one, the id alone ordering the rest. One
/// key for [`Roster::new`] and [`Roster::hold_added`], so an identity
/// held later takes the place a start would give it.
fn held_order(created: Option<u64>, endpoint: &EndpointId) -> (bool, Option<u64>, &str) {
    (created.is_none(), created, endpoint.as_str())
}

/// The identities a settle found.
fn identities(settled: Vec<Settled>) -> impl Iterator<Item = (EndpointId, Option<String>)> {
    settled.into_iter().filter_map(|s| match s {
        Settled::Identity { endpoint, alias } => Some((endpoint, alias)),
        Settled::Discarded(_) | Settled::Gone(_) | Settled::Kept { .. } => None,
    })
}

/// What an identity's row says it can do now (identities §5.2;
/// architect-cto's ruling B of 2026-11-26 and ux U4), from its session,
/// whether that session re-opens because the daemon had no room for it,
/// and whether a Try again started the re-open. The key's state is not
/// an input: an identity whose key cannot be used is leased as any
/// other, and its page names the key (`KeyProblem`, identity-key §4.2)
/// (`each_session_state_is_told_as_its_identity_state`). An identity
/// whose rows a Remove deleted is not told from its session here: it is
/// [`IdentityState::PartlyRemoved`], whatever its closed session says
/// ([`Roster::change`]).
pub(crate) const fn identity_state(
    session: &SessionState,
    for_room: bool,
    after_try_again: bool,
) -> IdentityState {
    match session {
        SessionState::Ready { .. } => IdentityState::Ready,
        // No room at the daemon: no words of its own and no Try again,
        // since the client already retries.
        SessionState::Reconnecting { .. } if for_room => IdentityState::Unavailable,
        SessionState::Reconnecting { .. } => IdentityState::Starting { after_try_again },
        SessionState::Refused {
            problem: SessionProblem::NotHidden,
        } => IdentityState::NotHidden,
        SessionState::Refused { .. } | SessionState::StorageDegraded | SessionState::Closed => {
            IdentityState::Unavailable
        }
    }
}

impl<B: SessionBinding, A: AdminBinding> Roster<B, A> {
    /// The roster over `store`, whose identity is the first identity, and
    /// the identities `config` names besides it but those a pending-add
    /// record names: such an id is no identity yet, so it is not held, no
    /// session leases it and nothing is written under it (ADR-0061
    /// decision 7). `bindings` gives each
    /// identity's client its bindings; `wall` is the wall clock in Unix
    /// milliseconds, `now` the caller's monotonic clock. Opens nothing: the
    /// first [`Self::turn`] does, in the open order.
    ///
    /// # Errors
    /// [`RosterError::OverBound`] for more than [`IDENTITY_CAP`]
    /// identities (`more_identities_than_the_bound_are_refused`), or the
    /// store's error.
    pub fn new<W>(
        config: RosterConfig,
        store: HumanStore,
        bindings: impl FnMut(&EndpointId) -> (B, A),
        wall: W,
        now: u64,
    ) -> Result<Self, RosterError>
    where
        A: AssertingBinding,
        W: Fn() -> u64 + Clone + Send + Sync + 'static,
    {
        Self::new_carrying(config, store, bindings, wall, now, ClosedIdentities::new())
    }

    /// [`Self::new`] for a process that builds more than one roster:
    /// `closed` is the process's set of partly removed identities, which
    /// this roster starts from and fills and empties as its own
    /// ([`ClosedIdentities`]). An identity in it is held as partly
    /// removed from the start: never turned, so its session is never
    /// opened or leased, and no last-front row the start writes names it
    /// (`a_start_carrying_a_partly_removed_default_writes_no_row_naming_it`).
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn new_carrying<W>(
        config: RosterConfig,
        store: HumanStore,
        mut bindings: impl FnMut(&EndpointId) -> (B, A),
        wall: W,
        now: u64,
        closed: ClosedIdentities,
    ) -> Result<Self, RosterError>
    where
        A: AssertingBinding,
        W: Fn() -> u64 + Clone + Send + Sync + 'static,
    {
        let first = store.identity().clone();
        let desired_channels = !config.channels.is_empty();
        // Read before anything is built: a record that cannot be read
        // refuses the start rather than holding an id it may name.
        let pending = store.pending_adds()?;
        let mut others: Vec<EndpointId> = Vec::new();
        for endpoint in config.others {
            if endpoint != first && !others.contains(&endpoint) && !pending.contains(&endpoint) {
                others.push(endpoint);
            }
        }
        if others.len() + 1 > IDENTITY_CAP {
            return Err(RosterError::OverBound);
        }
        let own = store.handle_speaking_as(first.clone());
        let mut keyed = Vec::with_capacity(others.len());
        for endpoint in others {
            let created = own.own_card_created_at(&endpoint)?;
            keyed.push((created, endpoint));
        }
        keyed.sort_by(|(a, x), (b, y)| held_order(*a, x).cmp(&held_order(*b, y)));
        let mut held = Vec::with_capacity(keyed.len() + 1);
        // The first identity's, whichever identity a client speaks as
        // (ADR-0067 decision 6): an added identity is given its own set
        // at its add and is never seeded.
        let seed = FirstSeed::new(first.clone());
        // One node, so one PeerId: an added identity whose own open was
        // refused still names it (`a_refused_identity_reads_the_node_peer_from_its_sibling`).
        let node_peer = NodePeer::new();
        let order = std::iter::once((first.clone(), store)).chain(keyed.into_iter().map(
            |(_, endpoint)| {
                let handle = own.handle_speaking_as(endpoint.clone());
                (endpoint, handle)
            },
        ));
        for (endpoint, handle) in order {
            let is_first = endpoint == first;
            // Read before the client is built: a read that fails refuses
            // the start, as the pending-add read does.
            let rows = handle.channel_joins()?;
            // The first identity's alone (ruling A2): the client joins
            // them and the side answers a Join of one as the configuration's.
            let configured = if is_first {
                config.channels.clone()
            } else {
                Vec::new()
            };
            let (binding, admin) = bindings(&endpoint);
            let client = TransportClient::new(
                binding,
                admin,
                handle,
                ClientConfig {
                    client_kind: config.client_kind.clone(),
                    endpoints: config.endpoints.clone(),
                    channels: configured.clone(),
                    max_payload_bytes: config.max_payload_bytes,
                },
                Box::new(wall.clone()),
                now,
            )?;
            let client = client
                .seeding(seed.clone())
                .sharing_node_peer(node_peer.clone())
                .joining(rows.into_iter().map(|row| row.channel));
            let client = if is_first {
                client
            } else {
                client.without_status()
            };
            let side = FacadeSide::new(client, wall.clone()).with_configured_channels(configured);
            held.push(Held { endpoint, side });
        }
        let mut roster = Self {
            held,
            front: first,
            default: config.default,
            store: own,
            front_unread: None,
            aliases: config.aliases,
            tried_again: BTreeSet::new(),
            told: None,
            stale: true,
            seed,
            node_peer,
            client_kind: config.client_kind,
            endpoints: config.endpoints,
            max_payload_bytes: config.max_payload_bytes,
            wall: Arc::new(wall),
            factory: None,
            held_more: Vec::new(),
            adding: Adding::new(),
            closed,
            removal: None,
            change_told: Vec::new(),
            cleaning: false,
            list: None,
            list_owed: false,
            listed: Vec::new(),
            listed_off: BTreeSet::new(),
            unlisted: Unlisted::default(),
            held_while_read: BTreeSet::new(),
            facts: None,
            enabled_change: None,
            enabled_ends: 0,
            turned: BTreeMap::new(),
            held_end: None,
            default_change: None,
            default_ends: 0,
            migrated_acknowledged: false,
            replacing: replace::Replacing::new(),
            replacing_first: false,
            desired_channels,
        };
        // An unreadable row is read as no row, so a start is not refused
        // over it (`the_front_at_start_is_the_last_held_else_the_default_else_the_first`);
        // the error is kept for the root to report
        // ([`Self::front_unread`]).
        let read = match roster.store.last_front() {
            Ok(last) => Some(last),
            Err(e) => {
                roster.front_unread = Some(e);
                None
            }
        };
        roster.front = roster.resolve(read.clone().flatten());
        // A row read that names no identity held -- none, or one not held
        // -- is written now with the identity the start put in front, so a
        // change of the default before the next start moves nothing
        // (STATE.md, one client process, several identities, A 2026-12-18;
        // `a_start_with_no_row_writes_the_front_and_make_default_moves_nothing_at_the_next`).
        // A row that could not be read is left as it is: it was not shown
        // to be wrong, and a later start may read it
        // (`a_start_that_cannot_read_the_row_leaves_it_as_it_is`).
        if let Some(last) = read
            && last.as_ref() != Some(&roster.front)
        {
            roster.remember_front();
        }
        Ok(roster)
    }

    /// The roster, able to hold an identity made while it runs
    /// ([`Self::hold_added`]) with what `factory` supplies.
    #[must_use]
    pub fn adding(mut self, factory: AddFactory<B, A>) -> Self {
        self.factory = Some(factory);
        self
    }

    /// The roster, reading the profile's endpoint list at its moments and
    /// applying the rule "An identity that cannot come back leaves with
    /// nothing of it left" to what each list that answers says (ADR-0061
    /// decision 7, A 2026-11-24; identities §7), with the factory's
    /// administrative binding and key paths. The desktop and Android ask
    /// it (ADR-0061 decision 7, A 2026-11-24 part 3; Q-N5, ruled yes for
    /// Android), and a roster not asked reads no list and deletes nothing
    /// (`a_roster_not_told_to_clean_reads_no_list_and_deletes_nothing`).
    ///
    /// The moments: the first turn; an identity's session becoming ready,
    /// which a reconnection to the daemon is on the desktop and the
    /// embedded session becoming ready is on Android; the list of identities
    /// opening ([`AddAct::ListOpened`]); the Remove dialog opening
    /// ([`IdentityAct::RemoveAsked`]); a Remove or a change of the default
    /// ending. One read runs at a time, polled at each turn and never
    /// awaited (`the_list_read_holds_no_identitys_turn`); a moment while
    /// it runs reads again after it.
    ///
    /// What a list that answered does: its default is the roster's from
    /// then on, unless a change of the default ended while it was read
    /// (`a_list_read_before_a_change_ended_keeps_the_changed_default`),
    /// the profile's facts are told
    /// ([`IdentityTold::Profile`];
    /// `a_list_that_names_another_default_moves_the_rosters`), and the
    /// rows of every id it lacks whose key path holds no key file are
    /// deleted -- never the first identity's, never an id a pending-add
    /// record names, never the new id of a replaces record, and an old
    /// id a replaces record names only once the list holds that record's
    /// new id, its rows' delete taking the record (j190; [`replace`]'s
    /// tests) -- a held one of them un-held and told
    /// [`IdentityTold::Left`]
    /// (`rows_of_an_id_the_list_lacks_with_an_empty_key_path_are_deleted_and_it_is_unheld`,
    /// `the_rule_takes_no_pending_add_record_and_never_the_first_identity`).
    /// A held added identity it lacks whose key file is kept keeps its
    /// rows and is un-held all the same, told [`IdentityTold::Left`]: its
    /// session goes, so nothing of it is shown, counted, notified or sent,
    /// and a later list that answers holding its id holds it again with
    /// those rows, telling nothing but the held list (ADR-0061 decision
    /// 7, A 2026-12-24;
    /// `an_identity_whose_key_file_is_there_keeps_its_rows_and_is_not_held`,
    /// `a_list_that_holds_the_id_again_holds_it_again_and_tells_nothing`).
    /// Never the first identity, either id a replaces record names while
    /// it names them, nor one held since the read started; an id a
    /// pending-add record names is never held
    /// (`the_first_identity_is_never_unheld`,
    /// `an_id_a_pending_add_record_names_is_not_held_and_opens_no_session`,
    /// `neither_identity_a_replaces_record_names_is_unheld_while_it_names_them`,
    /// `an_identity_held_while_the_list_was_read_is_not_unheld_by_it`).
    /// A list that failed does nothing
    /// (`nothing_is_deleted_on_a_list_that_failed`,
    /// `a_list_that_failed_unholds_nothing`).
    #[must_use]
    pub const fn cleaning(mut self) -> Self {
        self.cleaning = true;
        self.list_owed = true;
        self
    }

    /// The roster, able to replace the first identity (ADR-0067 decision
    /// 5; identity-key §5.3): its step 5 turns the first identity off and
    /// never removes it, and the record naming it carries the second mark
    /// ([`replace`]; `replacing_the_first_turns_it_off_marks_and_keeps_the_record`).
    /// The desktop asks it; Android does not, and on a
    /// roster not asked a Replace or Finish replacing of the first
    /// identity is refused with nothing touched
    /// (`replace_is_refused_on_the_first_identity_and_while_a_remove_runs`).
    /// Where the profile's `channels.desired` names a channel, the model
    /// side is told so ([`IdentityTold::DesiredChannels`]), for the first
    /// identity's dialog
    /// (`a_roster_replacing_the_first_tells_the_desired_channels`).
    #[must_use]
    pub fn replacing_first(mut self) -> Self {
        self.replacing_first = true;
        if self.desired_channels {
            self.change_told.push(IdentityTold::DesiredChannels);
        }
        self
    }

    /// A moment the endpoint list is read at, on a roster that cleans.
    const fn list_moment(&mut self) {
        if self.cleaning {
            self.list_owed = true;
        }
    }

    /// The list read, as far as it goes without waiting; one owed starts
    /// when none runs.
    fn poll_list(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        if self.list.is_none() && self.list_owed {
            self.list_owed = false;
            self.held_while_read.clear();
            self.list = Some((
                EndpointsRead::new(&factory.admin, now),
                self.default_ends,
                self.enabled_ends,
            ));
        }
        let Some((read, started_at, enabled_at)) = self.list.as_mut() else {
            return;
        };
        let Some(answer) = read.poll(now) else {
            return;
        };
        let stale_default = *started_at != self.default_ends;
        let enabled_at = *enabled_at;
        self.list = None;
        // Answered or failed, a read started after a held Turn off's end
        // lets that end go once the settle it owes is told.
        self.end_list_answered(enabled_at);
        // A list that failed says nothing of the endpoints.
        let Ok(mut views) = answer else {
            return;
        };
        // A Turn off or Turn on done after the read started may not be in
        // its answer: the value it made stands until a later list.
        for view in &mut views {
            if let Some((on, _)) = self
                .turned
                .get(&view.endpoint)
                .filter(|(_, at)| *at > enabled_at)
            {
                view.enabled = *on;
            }
        }
        self.listed(&views, stale_default, now);
    }

    /// What a list that answered does: the default, the facts, the rule.
    ///
    /// `stale_default` when a change of the default -- a Make default or
    /// its Undo -- ended after the read started: the daemon may have
    /// answered before the change applied, so the list's default is not
    /// taken and the facts tell the roster's own, the read back that the
    /// change's end owes deciding
    /// (`a_list_read_before_a_change_ended_keeps_the_changed_default`),
    /// unless the roster's own names an endpoint the answer lacks.
    /// The rest of the answer is taken as from any read: a change of the
    /// default changes no endpoint's presence, nor whether it is enabled,
    /// so the held list, the endpoints and the rule read the same.
    ///
    /// A held identity the last list named off and this one names on is
    /// re-opened: its session was refused while it was off, and nothing
    /// else would lease it -- a Turn on whose end is not known, or one
    /// made by another client (`a_turn_on_whose_end_is_unknown_reopens_once_the_list_names_it_on`).
    /// So is a held identity this one names on whose session an
    /// `EndpointUnknown` answer refused, once for this list (ADR-0061
    /// decision 5, A 2026-12-26; below).
    fn listed(&mut self, views: &[EndpointAdminView], stale_default: bool, now: u64)
    where
        A: AssertingBinding,
    {
        // A stale read's default is still taken where the roster's own
        // names an endpoint the read lacks: the change ended on an
        // identity this read un-holds (ADR-0061 A 2026-12-24), and facts
        // naming a default absent from their own endpoints would be told
        // (`a_make_default_end_and_its_identitys_unhold_in_one_turn_tell_the_listed_default`).
        // Not one held since the read started, whose add the answer may
        // predate, as the un-hold below spares it.
        let own_absent = self.default.as_ref().is_some_and(|d| {
            !views.iter().any(|v| &v.endpoint == d) && !self.held_while_read.contains(d)
        });
        if !stale_default || own_absent {
            self.default = views.iter().find(|v| v.default).map(|v| v.endpoint.clone());
        }
        self.listed = views.iter().map(|v| v.endpoint.clone()).collect();
        let was_off = std::mem::replace(
            &mut self.listed_off,
            views
                .iter()
                .filter(|v| !v.enabled)
                .map(|v| v.endpoint.clone())
                .collect(),
        );
        for identity in was_off {
            let on_now = views.iter().any(|v| v.endpoint == identity && v.enabled);
            if let (true, Some(i)) = (on_now, self.index(&identity)) {
                self.held[i].side.reopen(now);
            }
        }
        self.stale = true;
        let facts = ProfileFacts {
            endpoints: views
                .iter()
                .map(|v| ProfileEndpoint {
                    key: IdentityKey::new(v.endpoint.as_str()),
                    on: v.enabled,
                })
                .collect(),
            default: self.default.as_ref().map(|e| IdentityKey::new(e.as_str())),
        };
        self.facts = Some(facts.clone());
        self.change_told.push(IdentityTold::Profile(facts));
        self.list_holds(&|id: &EndpointId| views.iter().any(|v| &v.endpoint == id));
        // An identity this run un-held whose id the list holds again is
        // held again with the rows it kept, as one a settle found is, and
        // nothing is told of its return but the held list
        // (A 2026-12-24; `a_list_that_holds_the_id_again_holds_it_again_and_tells_nothing`).
        for (endpoint, alias) in self
            .unlisted
            .listed(&|id: &EndpointId| views.iter().any(|v| &v.endpoint == id))
        {
            self.hold_again(endpoint, alias);
        }
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        // A list read while a record cannot be read is taken for what it
        // says above -- the endpoints, the default, which are enabled --
        // and for nothing a record could forbid: below, it deletes no
        // rows, un-holds no identity and acquires none, since a record
        // that cannot be read may name the id; the next list read with
        // both does each (ADR-0061 decision 7, A 2026-12-26;
        // `a_list_read_while_a_record_cannot_be_read_acquires_nothing_until_one_with_both_read`).
        let Ok(pending) = self.store.pending_adds() else {
            return;
        };
        // A replaces record may name a new key (decision 7, A 2026-12-02 (ii)).
        let Ok(records) = self.store.replaces() else {
            return;
        };
        // An identity left without a lease by an `EndpointUnknown` answer,
        // to its assertion or its lease, is acquired again by each list
        // that answered and names its id enabled, the assertion first as
        // at every acquisition: no entry held the id when the daemon
        // answered, and this list says one does now (ADR-0061 decision 5,
        // A 2026-12-26). Once for this list, and nothing on a timer: an
        // acquisition answered `EndpointUnknown` again waits for the next
        // list, the answer itself starting none
        // (`a_list_naming_the_id_enabled_acquires_an_identity_endpoint_unknown_left_again`,
        // `a_second_endpoint_unknown_asserts_nothing_more_until_another_list`).
        // Named disabled it is read as turned off, from the facts above;
        // a list that lacks the id is the un-hold's below. Not the old
        // identity of a replaces record, shown from its rows until the
        // record ends (`a_list_reacquires_no_old_identity_a_replaces_record_names`).
        // Nor any identity while either record cannot be read: the reads
        // above return first (decision 7, A 2026-12-26). Nor one a
        // replacement running names. For its old identity that condition
        // is the record's, which the act's first step writes before any
        // list can answer; for its new one it has no test of its own.
        let on = |id: &EndpointId| views.iter().any(|v| &v.endpoint == id && v.enabled);
        for held in &mut self.held {
            if on(&held.endpoint)
                && held.side.client().refused_endpoint_unknown()
                && !records.iter().any(|r| r.old == held.endpoint)
                && !self.replacing.names(&held.endpoint)
            {
                held.side.reopen(now);
            }
        }
        let mut ids: Vec<EndpointId> = self.store.identities_with_rows().unwrap_or_default();
        for held in &self.held {
            if !ids.contains(&held.endpoint) {
                ids.push(held.endpoint.clone());
            }
        }
        let first = self.first().clone();
        let key_file = |id: &EndpointId| {
            std::fs::symlink_metadata(identity_key::key_path(&factory.paths, id))
                .is_ok_and(|m| m.file_type().is_file())
        };
        let listed = |id: &EndpointId| views.iter().any(|v| &v.endpoint == id);
        // An old identity a record names whose new one the list lacks too:
        // the record is the one thing naming the new key, so the old
        // identity's rows and the record wait while the record is settled
        // (j190; `the_rule_waits_on_an_old_identity_while_the_list_lacks_its_new_one`).
        // Where the list holds the new one, its key file or not, the rule
        // runs on the old one, whose rows' delete takes the record
        // (`the_rule_takes_an_old_identity_and_its_record_once_the_list_holds_the_new_one`,
        // `a_new_identity_listed_with_its_key_missing_holds_no_rule_back`).
        let waits = |id: &EndpointId| records.iter().any(|r| &r.old == id && !listed(&r.new));
        let mut owed = Vec::new();
        let gone: Vec<EndpointId> = ids
            .into_iter()
            .filter(|id| {
                id != &first
                    && !listed(id)
                    && !pending.contains(id)
                    && !key_file(id)
                    // A record's new identity is the replacement's, never
                    // the rule's while the record names it
                    // (`the_rule_takes_no_new_identity_a_record_names`).
                    && !records.iter().any(|r| &r.new == id)
                    && !self.replacing.names(id)
            })
            .filter(|id| {
                if waits(id) {
                    owed.push(id.clone());
                    return false;
                }
                true
            })
            .collect();
        // Kept rows are not a held identity (ADR-0061 decision 1 and 7, A
        // 2026-12-24): an added identity the list lacks whose key file is
        // kept is un-held with its rows left. Never the first identity
        // (`the_first_identity_is_never_unheld`); an id a pending-add
        // record names is never held to begin with
        // (`an_id_a_pending_add_record_names_is_not_held_and_opens_no_session`);
        // never either identity a replaces record names while it names
        // it, the old one shown from its rows until the record ends
        // (`neither_identity_a_replaces_record_names_is_unheld_while_it_names_them`);
        // never one held since this read started, whose add the answer
        // may predate (`an_identity_held_while_the_list_was_read_is_not_unheld_by_it`).
        // An identity a replacement running names is left to that act, as
        // the deletion above leaves it; that condition has no test of its
        // own, a running act's identities being named by its record too.
        let unheld: Vec<EndpointId> = self
            .held
            .iter()
            .map(|h| &h.endpoint)
            .filter(|id| {
                *id != &first
                    && !listed(id)
                    && key_file(id)
                    && !records.iter().any(|r| &r.new == *id || &r.old == *id)
                    && !self.replacing.names(id)
                    && !self.held_while_read.contains(*id)
            })
            .cloned()
            .collect();
        // The first identity is listed and never the rule's, so `waits`
        // never meets it: a record naming it whose new identity the list
        // lacks is owed its settle here, marked or not (A 2026-12-04;
        // `a_marked_record_whose_new_identity_is_gone_is_discarded_and_offered`),
        // unless the act running is its own, whose new identity is
        // added by its own step 1, or a settle of it ended with the record
        // kept and no list since has held its new identity: then a Replace
        // pressed and the next open settle it, and no list sends its add
        // again until that lack ends
        // (`a_kept_settle_of_the_first_is_not_owed_again_by_a_list_this_run`,
        // `a_kept_record_is_owed_again_once_its_lack_ended`); the lack ended
        // above (`list_holds`), before any store read.
        if records
            .iter()
            .any(|r| r.old == first && !listed(&r.new) && !self.replacing.kept(&first, &r.new))
            && !self.replacing.names(&first)
        {
            owed.push(first.clone());
        }
        for old in owed {
            self.replacing.owe(old);
        }
        for id in unheld {
            let alias = self.aliases.get(&id).cloned();
            self.unlisted.keep(id.clone(), alias);
            self.unhold(&id);
            self.change_told.push(IdentityTold::Left(id));
        }
        for id in gone {
            // A delete that fails takes nothing: the next list tries again.
            if self.store.remove_identity_rows(&id).is_err() {
                continue;
            }
            // Its rows are gone: nothing is left to come back with.
            self.unlisted.forget(&id);
            if !self.holds(&id) {
                continue;
            }
            // A Remove running for it is over: the view's own handles the
            // leaving and ends as done (identities §7).
            if self.removal.as_ref().is_some_and(|(e, _)| e == &id) {
                self.removal = None;
            }
            self.unhold(&id);
            self.change_told.push(IdentityTold::Left(id));
        }
        self.records_gone();
    }

    /// Hold `endpoint`, made while the roster runs -- by an add form's
    /// Create, or found by a settle -- at once and with no restart, named
    /// by `alias` until its card is read. Its client is built as a held
    /// identity's is ([`TransportClient::new`], `without_status`, the
    /// first's seed, the node's `PeerId` cell, its stored joins and no
    /// channel of the configuration), so its
    /// unadvertised assertion runs before its lease; its key is opened
    /// under the factory's custody, and one that cannot be is leased as
    /// any other with no key, until a Remove of it deletes its rows
    /// ([`Self::change`]). It takes its place in the held order
    /// (identities §6.1; [`held_order`]): after the first identity,
    /// among the others by its own card's creation time, so one held
    /// again after a list un-held it is listed where it was, not last.
    /// The root takes it with [`Self::take_held_more`]. The identity in
    /// front does not change.
    ///
    /// # Errors
    /// [`HoldRefused`]: no factory, held already, named by a pending-add
    /// record, the bound reached, or the store unread -- its stored joins
    /// among the reads. Nothing is held.
    pub fn hold_added(
        &mut self,
        endpoint: EndpointId,
        alias: Option<String>,
    ) -> Result<(), HoldRefused>
    where
        A: AssertingBinding,
    {
        if self.holds(&endpoint) {
            return Err(HoldRefused::Held);
        }
        if self
            .store
            .pending_adds()
            .map_err(HoldRefused::Store)?
            .contains(&endpoint)
        {
            return Err(HoldRefused::Pending);
        }
        if self.held.len() + 1 > IDENTITY_CAP {
            return Err(HoldRefused::OverBound);
        }
        // Read before anything is built or held: a read that fails
        // refuses the hold with nothing changed.
        let own = self.store.handle_speaking_as(self.first().clone());
        let created = own
            .own_card_created_at(&endpoint)
            .map_err(HoldRefused::Store)?;
        let mut place = self.held.len();
        for (at, held) in self.held.iter().enumerate().skip(1) {
            let theirs = own
                .own_card_created_at(&held.endpoint)
                .map_err(HoldRefused::Store)?;
            if held_order(theirs, &held.endpoint) > held_order(created, &endpoint) {
                place = at;
                break;
            }
        }
        let Some(factory) = self.factory.as_mut() else {
            return Err(HoldRefused::NoFactory);
        };
        let mut endpoints = self.endpoints.clone();
        if !endpoints.contains(&endpoint) {
            endpoints.push(endpoint.clone());
        }
        // An identity found by a settle may hold stored joins already: its
        // session joins them, as a held one's does.
        let handle = self.store.handle_speaking_as(endpoint.clone());
        let rows = handle.channel_joins().map_err(HoldRefused::Store)?;
        let (binding, admin) = (factory.bindings)(&endpoint);
        let wall = Arc::clone(&self.wall);
        let client = TransportClient::new(
            binding,
            admin,
            handle,
            ClientConfig {
                client_kind: self.client_kind.clone(),
                endpoints: endpoints.clone(),
                channels: Vec::new(),
                max_payload_bytes: self.max_payload_bytes,
            },
            Box::new(move || wall()),
            0,
        )
        .map_err(HoldRefused::Store)?
        .seeding(self.seed.clone())
        .sharing_node_peer(self.node_peer.clone())
        .joining(rows.into_iter().map(|row| row.channel))
        .without_status();
        let wall = Arc::clone(&self.wall);
        let mut side = FacadeSide::new(client, move || wall());
        side.set_key_source(KeySource::new(
            factory.paths.clone(),
            endpoint.clone(),
            Box::new(Arc::clone(&factory.cipher)),
        ));
        if self.migrated_acknowledged {
            side.acknowledge_migrated();
        }
        self.endpoints = endpoints;
        if let Some(alias) = alias {
            self.aliases.insert(endpoint.clone(), alias);
        }
        self.held.insert(
            place,
            Held {
                endpoint: endpoint.clone(),
                side,
            },
        );
        self.held_while_read.insert(endpoint.clone());
        self.held_more.push(endpoint);
        self.stale = true;
        Ok(())
    }

    /// Every held identity's windowed start ([`FacadeSide::start`]), in
    /// the order held: what a view that lists again is told. Each start
    /// tells its page the identity's own view, so the rows are read again
    /// with it (`the_row_follows_a_start_after_a_stopped_remove`).
    pub fn start(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        let held: Vec<EndpointId> = self.held().cloned().collect();
        let starts = held
            .into_iter()
            .filter_map(|identity| {
                let start = self.side_mut(&identity)?.start();
                Some((identity, start))
            })
            .collect();
        self.stale = true;
        starts
    }

    /// The identities held since this was last asked
    /// ([`Self::hold_added`]), in the order held, each with its windowed
    /// start ([`FacadeSide::start`]): what the root names to its model
    /// side ([`crate::ModelSide::hold_more`]) and applies there.
    pub fn take_held_more(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
        let added = std::mem::take(&mut self.held_more);
        added
            .into_iter()
            .filter_map(|endpoint| {
                let start = self.side_mut(&endpoint)?.start();
                Some((endpoint, start))
            })
            .collect()
    }

    /// Why the last-front row could not be read at start, when it could
    /// not: the start went on without it (the default if held, else the
    /// first), wrote no row over it, and the root says so once.
    #[must_use]
    pub const fn front_unread(&self) -> Option<&StoreError> {
        self.front_unread.as_ref()
    }

    /// The identity in front at start: `last` when it is held, else the
    /// default when it is held, else the first.
    fn resolve(&self, last: Option<EndpointId>) -> EndpointId {
        last.filter(|e| self.holds(e))
            .or_else(|| self.default.clone().filter(|e| self.holds(e)))
            .unwrap_or_else(|| self.first().clone())
    }

    fn holds(&self, endpoint: &EndpointId) -> bool {
        self.held.iter().any(|h| &h.endpoint == endpoint)
    }

    fn index(&self, endpoint: &EndpointId) -> Option<usize> {
        self.held.iter().position(|h| &h.endpoint == endpoint)
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): every
    /// identity's side does what a real `ClientEvent::UnreadInStore` does
    /// ([`FacadeSide::relist_as_unread_in_store`]), each one's updates
    /// routed to it, in the order turns run; an identity whose session a
    /// Remove closed is skipped, as its turns are (`Self::order`). What
    /// changes the counts marks the held list to be read again, as a
    /// turn's updates do (`the_relist_hook_lists_every_held_identity_again`).
    #[cfg(feature = "test-hooks")]
    pub fn relist_as_unread_in_store(&mut self) -> Routed {
        let mut routed = Vec::with_capacity(self.held.len());
        for i in self.order() {
            let updates = self.held[i].side.relist_as_unread_in_store();
            self.stale |= !updates.is_empty();
            routed.push((self.held[i].endpoint.clone(), updates));
        }
        routed
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`):
    /// Move's race for `identity`'s side, at `moment`
    /// ([`FacadeSide::race_move`]), its updates routed to `identity`.
    #[cfg(feature = "test-hooks")]
    pub fn race_move(
        &mut self,
        identity: &EndpointId,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Option<(Routed, String)> {
        let i = self.index(identity)?;
        let (updates, line) = self.held[i].side.race_move(moment)?;
        Some((vec![(identity.clone(), updates)], line))
    }

    /// The first identity.
    #[must_use]
    pub fn first(&self) -> &EndpointId {
        &self.held[0].endpoint
    }

    /// Whether the first identity's trust seed was answered -- `seeded`
    /// or `present` -- on any client's trust connection in this process
    /// run: the first identity's set exists. Kept in memory only; a
    /// failed seed leaves it false.
    #[must_use]
    pub fn first_seeded(&self) -> bool {
        self.seed.answered()
    }

    /// The identity in front.
    #[must_use]
    pub const fn front(&self) -> &EndpointId {
        &self.front
    }

    /// The identities held, in held order.
    pub fn held(&self) -> impl ExactSizeIterator<Item = &EndpointId> {
        self.held.iter().map(|h| &h.endpoint)
    }

    /// The identities in the order their sessions open and their turns
    /// run: the identity in front, then the default, then the rest in
    /// held order. An identity whose rows a Remove deleted is in none: its
    /// session is closed for good.
    #[must_use]
    pub fn open_order(&self) -> Vec<EndpointId> {
        self.order()
            .into_iter()
            .map(|i| self.held[i].endpoint.clone())
            .collect()
    }

    fn order(&self) -> Vec<usize> {
        let mut order = Vec::with_capacity(self.held.len());
        let lead = [Some(&self.front), self.default.as_ref()];
        for endpoint in lead.into_iter().flatten() {
            if let Some(i) = self.index(endpoint)
                && !order.contains(&i)
            {
                order.push(i);
            }
        }
        for i in 0..self.held.len() {
            if !order.contains(&i) {
                order.push(i);
            }
        }
        // Never turned again: its side's turn would hand the view the
        // closed session's own event and write what its side still owes
        // under the id, where nothing of it reaches the view or the store
        // (`a_partly_removed_identity_is_never_leased_again_in_this_run`).
        // What keeps it unleased is its client's: a closed client never
        // leaves `Closed` (transport-client's
        // `a_degrade_returns_to_refused_and_never_leaves_closed`).
        order.retain(|&i| !self.closed.contains(&self.held[i].endpoint));
        order
    }

    /// An identity's facade side.
    #[must_use]
    pub fn side(&self, endpoint: &EndpointId) -> Option<&FacadeSide<B, A>> {
        self.index(endpoint).map(|i| &self.held[i].side)
    }

    /// An identity's facade side, to start it or give it its key.
    pub fn side_mut(&mut self, endpoint: &EndpointId) -> Option<&mut FacadeSide<B, A>> {
        self.index(endpoint).map(|i| &mut self.held[i].side)
    }

    /// One turn of every identity, in the open order. The connectivity
    /// every identity is told is the first identity's: the others read no
    /// status. Then an add form's Create, its seed ask and the settle go
    /// as far as they go without waiting ([`Self::add`]); the first turn
    /// is a settle moment. No identity's turn waits for the daemon either
    /// -- its status read, assertion and open are polled, each to its own
    /// bound (`TransportClient::tick`), and so are its settings acts held
    /// ([`FacadeSide::execute`]), whose answers and `Done`s a turn routes
    /// to the identity that asked them
    /// (`through_the_roster_a_held_act_is_told_to_its_own_identity`) -- so
    /// a daemon that stops answering tells an add its `Unknown` at the
    /// first turn past `ADD_WAIT_MS`
    /// (`a_status_read_never_answered_holds_no_add_past_its_bound`).
    pub async fn turn(&mut self, now: u64) -> Routed
    where
        A: AssertingBinding,
    {
        if !self.adding.started {
            self.adding.started = true;
            self.adding.owed = true;
        }
        let mut routed = Vec::with_capacity(self.held.len());
        for i in self.order() {
            let updates = self.held[i].side.turn(now).await;
            self.stale |= !updates.is_empty();
            // A session ready again is a reconnection: a list moment.
            if updates.iter().any(|u| {
                matches!(
                    u,
                    Update::Client(ClientEvent::Session(SessionState::Ready { .. }))
                )
            }) {
                self.list_moment();
            }
            routed.push((i, updates));
        }
        self.poll_adding(now);
        let mut routed = self.route(routed);
        // After the routing, which names identities by their index: a
        // replacement's step 5, a Remove done here, or the rule, takes its
        // identity out of the held list.
        self.poll_replace(now).await;
        routed.extend(std::mem::take(&mut self.replacing.updates));
        self.poll_removal(now);
        self.poll_default(now);
        self.poll_enabled(now);
        self.poll_list(now);
        self.release_end(now).await;
        routed
    }

    /// Carry out what the person did with the add form or the list of
    /// identities (`design/2026-11-04-identities.md` §6.2; ADR-0061
    /// decision 7; architect-cto's rulings of 2026-11-27), then go as far
    /// as it goes without waiting; what came of it is
    /// [`Self::take_add_told`]'s. A roster given no [`AddFactory`] does
    /// nothing and tells nothing, so no Create is ever offered.
    ///
    /// - [`AddAct::Opened`] opens one form, its key not made yet. Create
    ///   is offered once a first-identity seed answered in this run
    ///   ([`Self::first_seeded`]); until then the form asks for the seed
    ///   on a connection of its own, waiting at most `ADD_WAIT_MS`, and
    ///   the answer is the run's
    ///   (`add_is_offered_only_once_the_first_seed_answered`); a seed
    ///   answered on another connection while the form waits is told
    ///   `Offered` once at the next poll
    ///   (`a_seed_answered_on_another_connection_offers_create_on_the_open_form`).
    ///   While [`Self::hold_form`] holds the start it is deferred with
    ///   every other act on the form and carried out at
    ///   [`Self::release_form`]
    ///   (`a_start_held_for_an_older_facade_settles_nothing_and_adopts_its_late_form`).
    ///   A deferred Create is told nothing until then, so the view sees
    ///   it running; one still deferred when this roster ends is dropped,
    ///   not parked, for the view ends it `Unknown` at the stop
    ///   (`a_deferred_create_is_not_carried_to_the_next_facade`).
    /// - [`AddAct::Create`] runs the form's add with the card held to a
    ///   card's bounds, never while Create is not offered. An identity it
    ///   makes is given its card -- one that cannot be written still ends
    ///   Created, marked not saved -- and held at once, the front
    ///   unchanged
    ///   (`a_create_that_lands_deletes_the_record_holds_the_identity_and_writes_its_card`,
    ///   `a_card_that_cannot_be_written_still_ends_created_with_the_card_not_saved`).
    ///   Nothing is written under its id while a record names it
    ///   (`while_a_record_names_the_id_nothing_is_written_under_it`), and
    ///   the add is polled, never awaited, so it holds no identity's turn
    ///   (`a_create_never_holds_another_identitys_turn`). A Create that
    ///   ends Created closes the form, Done being a way of leaving it: a
    ///   settle moment, and the next [`AddAct::Opened`] opens a new form
    ///   with a key of its own
    ///   (`done_closes_the_form_and_the_next_opens_a_new_one`). A Create
    ///   that does not start -- no form open, or one running -- is told
    ///   [`AddTold::NotStarted`].
    /// - [`AddAct::Left`] leaves the form and [`AddAct::ListOpened`] is
    ///   the list's opening: each a settle moment, as the first turn is
    ///   and a record written at the bound is (that one inside the form's
    ///   add) (`the_settle_runs_at_the_first_turn_at_the_lists_opening_and_at_the_bound`).
    ///   A settle covers every record but the open form's, so a form's
    ///   leaving settles its own
    ///   (`a_forms_closing_settles_its_own_record_with_one_identity_held`),
    ///   and an identity it finds is held at once
    ///   (`an_identity_the_start_settle_finds_is_held_without_a_restart`).
    /// - [`AddAct::PreparePhoto`] re-encodes the form's photo on a thread
    ///   of its own, polled at each turn, and tells it by its number; it
    ///   writes nothing and reaches no held identity
    ///   (`a_forms_photo_is_prepared_and_touches_no_identitys_card`,
    ///   `a_photo_that_cannot_be_used_is_told_so`). The form keeps the
    ///   bytes, and its Create carries them.
    pub fn add(&mut self, act: AddAct, now: u64)
    where
        A: AssertingBinding,
    {
        if self.factory.is_none() {
            return;
        }
        // A facade the hub stopped serving takes no step on the form, a
        // list opening included: it defers what the person did, for the
        // next facade, and polls nothing.
        if self.stopped() {
            if let FormHold::Retired(deferred) = &mut self.adding.form_hold
                && !matches!(act, AddAct::ListOpened)
            {
                deferred.push(act);
            }
            return;
        }
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        // Every act on the form waits for the form an older facade may
        // still park: carried out in the person's order at the release,
        // after its adoption. ListOpened only owes a settle, which the
        // hold defers on its own.
        if let FormHold::Held(deferred) = &mut self.adding.form_hold
            && !matches!(act, AddAct::ListOpened)
        {
            deferred.push(act);
            return;
        }
        match act {
            AddAct::Opened => {
                let form = self.adding.form.get_or_insert_with(|| OpenForm {
                    add: FormAdd::new(
                        Arc::clone(&factory.admin),
                        vec![self.client_kind.clone()],
                        crate::alias::alias_for,
                    ),
                    card: None,
                    seed: None,
                    offered: false,
                });
                if self.seed.answered() {
                    form.offered = true;
                    self.adding.told.push(AddTold::Offered);
                } else {
                    form.offered = false;
                    form.seed
                        .get_or_insert_with(|| SeedAsk::new(&factory.admin, &self.seed, now));
                    self.adding.told.push(AddTold::WaitsSeed);
                }
            }
            AddAct::Create {
                name,
                surname,
                photo,
            } => {
                let Some(form) = self.adding.form.as_mut() else {
                    self.adding.told.push(AddTold::NotStarted);
                    return;
                };
                if !self.seed.answered() {
                    self.adding.told.push(if form.seed.is_some() {
                        AddTold::CreateWaitsSeed
                    } else {
                        AddTold::CreateNoSeed
                    });
                    return;
                }
                let draft = interweave_human_chat_protocol::CardDraft {
                    name: &name,
                    surname: surname.as_deref(),
                    photo: photo.as_deref().map(|p| ("image/jpeg", p)),
                };
                if interweave_human_chat_protocol::check_draft(draft).is_err() {
                    self.adding.told.push(AddTold::OutOfBounds);
                    return;
                }
                if form.add.create(&name, &[]) {
                    form.card = Some(NewCard {
                        name,
                        surname,
                        photo,
                    });
                } else {
                    self.adding.told.push(AddTold::NotStarted);
                }
            }
            AddAct::Left => {
                let Some(form) = self.adding.form.take() else {
                    return;
                };
                let mut local = Local {
                    store: &mut self.store,
                    paths: &factory.paths,
                    cipher: &*factory.cipher,
                };
                // Whatever leaving did, the settle that follows decides
                // what it kept.
                let _ = form.add.leave(&mut local);
                self.adding.owed = true;
            }
            AddAct::ListOpened => {
                self.adding.owed = true;
                self.list_moment();
            }
            AddAct::PreparePhoto { chosen, seq } => {
                // Off the turn, as the own card's photo is: a large file
                // takes its decode's time, and no identity's turn waits
                // for it. Nothing here touches a held identity's card or
                // photo (`a_forms_photo_is_prepared_and_touches_no_identitys_card`).
                let (answer, done) = std::sync::mpsc::channel();
                let spawned = std::thread::Builder::new()
                    .name("form-photo".to_owned())
                    .spawn(move || {
                        let prepared = crate::card_photo::prepare_photo(&chosen).ok();
                        let _ = answer.send(prepared.map(|p| p.bytes));
                    });
                if spawned.is_ok() {
                    self.adding.photo = Some((seq, done));
                } else {
                    // No thread: as a file that could not be prepared.
                    self.adding.photo = None;
                    self.adding
                        .told
                        .push(AddTold::PhotoPrepared { seq, photo: None });
                }
            }
        }
        self.poll_adding(now);
        self.poll_list(now);
    }

    /// The open add form's state, to give a roster made again when the
    /// network service stops and starts under the form
    /// ([`Self::adopt_form`]): its key, its record and what its adds came
    /// to, and the photo being prepared. `None` when nothing of the form
    /// outlives this roster -- no form open, or one with no key and no
    /// photo, which the next [`AddAct::Opened`] makes again
    /// (`a_parked_form_is_adopted_and_its_record_skipped_by_the_start_settle`).
    ///
    /// A roster still held ([`Self::hold_form`]) holds no form: it parks
    /// the acts it deferred alone, flagged ([`ParkedForm::is_held`]),
    /// whatever they are, even none, so that the hub never takes its
    /// park for the end of a form an older facade left
    /// (`a_held_roster_parks_its_deferred_acts_and_no_form`). A Create
    /// among them is dropped, never parked
    /// (`a_deferred_create_is_not_carried_to_the_next_facade`).
    ///
    /// A roster the hub stopped serving ([`Self::stop_serving`]) parks
    /// the form as it stands, an add in flight counted unknown, and the
    /// acts it deferred since, no Create among them
    /// (`a_roster_the_hub_stopped_serving_takes_no_step_on_the_form`).
    pub fn park_form(&mut self) -> Option<ParkedForm>
    where
        A: AssertingBinding,
    {
        let _ = self.stopped();
        let carried = match &mut self.adding.form_hold {
            FormHold::Held(deferred) => {
                return Some(ParkedForm {
                    form: None,
                    photo: None,
                    acts: std::mem::take(deferred).carried(),
                    held: true,
                });
            }
            FormHold::Retired(deferred) => std::mem::take(deferred).carried(),
            FormHold::Free => CarriedActs::default(),
        };
        let (form, photo) = match self.adding.form.take() {
            Some(open) => (open.add.park(), self.adding.photo.take()),
            None => (None, None),
        };
        if form.is_none() && photo.is_none() {
            // Acts alone, as a held roster leaves them: no form of this
            // roster's replaces what an older facade parked.
            return (!carried.has_none()).then_some(ParkedForm {
                form: None,
                photo: None,
                acts: carried,
                held: true,
            });
        }
        Some(ParkedForm {
            form,
            photo,
            acts: carried,
            held: false,
        })
    }

    /// Hand the roster whether the hub still serves its facade, which the
    /// hub clears when it retires the facade
    /// ([`Self::stop_serving`]): read at the top of every poll of the add
    /// form, so that a turn already under way when the hub retires the
    /// facade takes no further step on the form.
    pub fn serve_while(&mut self, serving: Arc<std::sync::atomic::AtomicBool>) {
        self.adding.serving = Some(serving);
    }

    /// The hub no longer serves this facade, whether or not its thread
    /// has ended: every outcome the add form comes to from now on is told
    /// to a view that cannot hear it (the hub refuses it), and an `Ended`
    /// consumed there is lost to the next facade. So the roster takes no
    /// step on the form -- no add, settle or photo polled, no Create
    /// started -- defers every act on it as a held roster does, and parks
    /// the form as it stands at its end ([`Self::park_form`]), the next
    /// facade sending the same key
    /// (`a_roster_the_hub_stopped_serving_takes_no_step_on_the_form`). A
    /// roster still held already defers every act and parks no form, so
    /// it stays held.
    pub fn stop_serving(&mut self) {
        if matches!(self.adding.form_hold, FormHold::Free) {
            self.adding.form_hold = FormHold::Retired(DeferredActs::default());
        }
    }

    /// Whether the roster is stopped: told so ([`Self::stop_serving`]) or
    /// by the hub's flag ([`Self::serve_while`]), entering the state if the
    /// flag says so.
    ///
    /// A limit stated, not closed: the flag is read here and the hub
    /// refuses a told at its own lock later, with no await between, so a
    /// retire landing between the two still has one step's tolds refused
    /// and lost. Closing it would hand every refused told back to the
    /// facade to park; that is not built, and the step it covers is one
    /// poll's.
    fn stopped(&mut self) -> bool {
        if self
            .adding
            .serving
            .as_ref()
            .is_some_and(|s| !s.load(std::sync::atomic::Ordering::SeqCst))
        {
            self.stop_serving();
        }
        matches!(self.adding.form_hold, FormHold::Retired(_))
    }

    /// Take over the form a roster before this one parked: its record is
    /// the open form's, so the settle at this roster's start skips it, and
    /// the form's Create sends the same key once more. A form that made
    /// its key holds a seed answered before it, so it asks none. A key
    /// that cannot be read back leaves no keyed form, and its record to
    /// the settle (`a_parked_form_whose_key_is_gone_is_not_adopted`); the
    /// photo preparation under way goes on all the same, for it belongs to
    /// the form the view shows and not to the key
    /// (`a_parked_photo_goes_on_whatever_became_of_the_key`).
    ///
    pub fn adopt_form(&mut self, parked: ParkedForm)
    where
        A: AssertingBinding,
    {
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        // The acts a held roster left carry no form: adopting them would
        // make one the view did not open
        // (`a_release_of_acts_alone_adopts_no_form`).
        if parked.form.is_none() && parked.photo.is_none() {
            return;
        }
        let keyed = parked.form.is_some();
        let add = match parked.form {
            Some(form) => FormAdd::resumed(
                Arc::clone(&factory.admin),
                vec![self.client_kind.clone()],
                crate::alias::alias_for,
                form,
                &factory.paths,
                &*factory.cipher,
            ),
            None => Some(FormAdd::new(
                Arc::clone(&factory.admin),
                vec![self.client_kind.clone()],
                crate::alias::alias_for,
            )),
        };
        // Before the key's fate is looked at: the photo is the form's, not
        // the key's. A choice made on this roster since is the newer one.
        if self.adding.photo.is_none() {
            self.adding.photo = parked.photo;
        }
        let Some(add) = add else {
            return;
        };
        if keyed {
            self.seed.answer();
        }
        self.adding.form = Some(OpenForm {
            add,
            card: None,
            seed: None,
            offered: keyed,
        });
    }

    /// An older facade of the process is alive and may still park its open
    /// form (the service stopped it past its grace and started this
    /// one): until [`Self::release_form`] no settle starts, since it would
    /// settle the record that form protects, and every [`AddAct`] on the
    /// form -- opened, left, create, photo -- is deferred, since each
    /// would meet no form, or make one with a key of its own beside the
    /// one the older facade parks. Called before the first turn.
    pub fn hold_form(&mut self) {
        self.adding.form_hold = FormHold::Held(DeferredActs::default());
    }

    /// Every older facade ended: `parked` is what the last of them left
    /// ([`Self::adopt_form`]), or nothing. The settle held starts at the
    /// next turn. Then the acts deferred are carried out, in the person's
    /// order: first those a facade between left in `parked`
    /// ([`ParkedForm::carried_acts`], a Create never among them), then
    /// this roster's own, a Create included -- its view still shows that
    /// Create running -- collapsed together
    /// (`a_left_during_the_hold_leaves_the_form_the_release_adopts`).
    pub fn release_form(&mut self, parked: Option<ParkedForm>, now: u64)
    where
        A: AssertingBinding,
    {
        // Taken out of a held roster alone, so a Free or Retired one is
        // left as it is.
        let FormHold::Held(own) = &mut self.adding.form_hold else {
            return;
        };
        let own = std::mem::take(own);
        self.adding.form_hold = FormHold::Free;
        let mut deferred = DeferredActs::default();
        if let Some(mut parked) = parked {
            deferred = std::mem::take(&mut parked.acts).into();
            self.adopt_form(parked);
        }
        for act in deferred.then(own).into_acts() {
            self.add(act, now);
        }
    }

    /// What came of the add form's acts and of the settles since this
    /// was last asked, in order.
    pub fn take_add_told(&mut self) -> Vec<AddTold> {
        std::mem::take(&mut self.adding.told)
    }

    /// The seed ask, the running Create and the settle, as far as each
    /// goes without waiting; a settle owed starts when none runs.
    fn poll_adding(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        if self.factory.is_none() || self.stopped() {
            return;
        }
        self.adding.poll_photo();
        for (endpoint, alias) in std::mem::take(&mut self.adding.unheld) {
            self.hold_again(endpoint, alias);
        }
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        let mut found: Vec<(EndpointId, Option<String>)> = Vec::new();
        let mut ended: Option<(AddOutcome, Option<NewCard>)> = None;
        let mut local = Local {
            store: &mut self.store,
            paths: &factory.paths,
            cipher: &*factory.cipher,
        };
        if let Some(form) = self.adding.form.as_mut() {
            if let Some(ask) = form.seed.as_mut()
                && let Some(answered) = ask.poll(now)
            {
                form.seed = None;
                // A seed answered elsewhere while this ask ran unanswered
                // is answered all the same: the run's record is shared.
                if answered || self.seed.answered() {
                    form.offered = true;
                    self.adding.told.push(AddTold::Offered);
                } else {
                    self.adding.told.push(AddTold::NoSeed);
                }
            }
            // The form told NoSeed waits for nothing of its own, and a
            // trust act of any identity may answer the seed meanwhile on
            // its own connection (identities §6.2, F25): Create is offered
            // at the next poll, once.
            if form.seed.is_none() && !form.offered && self.seed.answered() {
                form.offered = true;
                self.adding.told.push(AddTold::Offered);
            }
            if let Some(end) = form.add.poll(now, &mut local) {
                found.extend(identities(end.settled));
                ended = Some((end.outcome, form.card.take()));
            }
        }
        if self.adding.settle.is_none() && self.adding.owed && !self.adding.form_hold.is_held() {
            self.adding.owed = false;
            let open: Vec<EndpointId> = self
                .adding
                .form
                .as_ref()
                .and_then(|f| f.add.endpoint().cloned())
                .into_iter()
                .collect();
            // A record that cannot be read starts no settle: nothing is
            // touched, and the next moment reads it again.
            if let Ok(settle) = Settle::of(&factory.admin, &local, &open) {
                self.adding.settle = Some(settle);
            }
        }
        if let Some(settle) = self.adding.settle.as_mut()
            && let Some(settled) = settle.poll(now, &mut local)
        {
            self.adding.settle = None;
            found.extend(identities(settled));
        }
        if let Some((outcome, card)) = ended {
            self.ended(outcome, card);
        }
        for (endpoint, alias) in found {
            self.hold_told(endpoint, alias);
        }
    }

    /// A Create ended: one that made its identity writes its card, then
    /// holds it.
    fn ended(&mut self, outcome: AddOutcome, card: Option<NewCard>)
    where
        A: AssertingBinding,
    {
        let AddOutcome::Created { endpoint, alias } = &outcome else {
            self.adding.told.push(AddTold::Ended {
                outcome,
                card: None,
            });
            return;
        };
        let (endpoint, alias) = (endpoint.clone(), alias.clone());
        // Done is a way of leaving the form (identities §6.2, contact
        // cards §5.2): it closes, which is a settle moment, and the next
        // opening makes a new form and a new key. A done form kept open
        // would start no Create again, and tell nothing of one.
        self.adding.form = None;
        self.adding.owed = true;
        // The record is deleted before `Created` is given, so this is the
        // first row written under the id.
        let saved = card.is_some_and(|card| {
            self.store
                .set_own_card(
                    &OwnCard {
                        endpoint: endpoint.clone(),
                        name: card.name,
                        surname: card.surname,
                        photo: card.photo,
                        // The add form's Create: the name the person typed.
                        person_saved: true,
                    },
                    (self.wall)(),
                )
                .is_ok()
        });
        self.adding.told.push(AddTold::Ended {
            outcome,
            card: Some(if saved {
                CardSaved::Saved
            } else {
                CardSaved::NotSaved
            }),
        });
        self.hold_told(endpoint, alias);
    }

    /// Hold an identity a Create made or a settle found, and tell it.
    /// Its record is deleted already, so a refusal -- the store unread,
    /// the bound -- is told [`AddTold::NotHeld`] and the hold is tried
    /// again at each later poll until it is held
    /// (`an_identity_whose_hold_is_refused_is_told_and_held_at_a_later_poll`);
    /// one the full queue cannot take is told
    /// [`AddTold::NotHeldUntilRestart`] and never tried again.
    fn hold_told(&mut self, endpoint: EndpointId, alias: Option<String>)
    where
        A: AssertingBinding,
    {
        match self.hold_again(endpoint.clone(), alias) {
            HoldOutcome::Held => {}
            HoldOutcome::Queued => self.adding.told.push(AddTold::NotHeld(endpoint)),
            HoldOutcome::Dropped => self
                .adding
                .told
                .push(AddTold::NotHeldUntilRestart(endpoint)),
        }
    }

    /// Try to hold `endpoint` and tell it held; refused, queue it for the
    /// next poll. What it returns: `Held` when it was held or already is,
    /// `Queued` when refused and queued, `Dropped` when refused and the
    /// queue is full, so no later poll will try it.
    fn hold_again(&mut self, endpoint: EndpointId, alias: Option<String>) -> HoldOutcome
    where
        A: AssertingBinding,
    {
        match self.hold_added(endpoint.clone(), alias.clone()) {
            Ok(()) => {
                self.adding.told.push(AddTold::Held(endpoint));
                HoldOutcome::Held
            }
            Err(HoldRefused::Held) => HoldOutcome::Held,
            Err(_) => {
                if self.adding.queue_unheld(endpoint, alias) {
                    HoldOutcome::Queued
                } else {
                    HoldOutcome::Dropped
                }
            }
        }
    }

    /// Carry out `command` as `identity`. `None` when it is not held. A
    /// settings command the daemon does not answer at once is told
    /// nothing here, and its answer and `Done` come to `identity` from a
    /// later [`Self::turn`] ([`FacadeSide::execute`]).
    ///
    /// An identity whose rows a Remove deleted is handed no command: each
    /// is refused here, before its facade side, which would write under
    /// its id -- a send commits its pending row first, a Save writes a
    /// card row, a contact change writes the contact -- where the client
    /// admits nothing to its store for that identity (ADR-0061 decision
    /// 7; `from_the_deletion_no_save_writes_under_the_id`,
    /// `from_the_deletion_no_send_writes_under_the_id`,
    /// `from_the_deletion_no_contact_change_writes_under_the_id`). Its
    /// Try again is refused alike, so nothing leases it again.
    ///
    /// The one exception is the migration notice's OK,
    /// [`Command::ForgetMigrated`]: a partly removed identity can be in
    /// front ([`Self::set_front`]), and OK is the person's whatever is in
    /// front (design 2026-11-19-stage22-migration-notice.md section 5).
    /// Every held side is told it acknowledged, and the row it deletes
    /// is the client's, not an identity's, so the delete writes nothing
    /// for the closed identity: it is carried out on the roster's own
    /// store handle and answered `Done` or `Failed` as its side would
    /// answer it
    /// (`ok_through_a_partly_removed_identity_in_front_deletes_the_row_and_acknowledges_every_side`).
    pub async fn execute(
        &mut self,
        identity: &EndpointId,
        command: Command,
        now: u64,
    ) -> Option<Routed> {
        self.execute_asked(identity, command, now, now).await
    }

    /// [`Self::execute`] for a command pressed at `asked_at` and taken up
    /// at `now`, on the caller's clock; the identity's facade bounds the
    /// own card's Save from the press (`FacadeSide::execute_asked`).
    pub async fn execute_asked(
        &mut self,
        identity: &EndpointId,
        command: Command,
        asked_at: u64,
        now: u64,
    ) -> Option<Routed> {
        let i = self.index(identity)?;
        if matches!(command, Command::ForgetMigrated) {
            // Before the delete, which the store may refuse, and before
            // the closed check below: OK is the person's whatever the
            // delete does and whatever is in front (design section 5;
            // `ok_through_one_identity_leaves_no_counts_in_any_other_start`,
            // `ok_through_a_partly_removed_identity_in_front_deletes_the_row_and_acknowledges_every_side`).
            self.migrated_acknowledged = true;
            for held in &mut self.held {
                held.side.acknowledge_migrated();
            }
        }
        if self.closed.contains(identity) {
            let answer = if matches!(command, Command::ForgetMigrated) {
                // The `v14_discarded` row is the client's (as the
                // last-front row is), so deleting it admits nothing to
                // the store for the closed identity (ADR-0061 decision
                // 7): carried out here, its side being handed nothing.
                match self.store.forget_discarded_at_v14() {
                    Ok(()) => Update::Done(command),
                    Err(e) => Update::Failed {
                        command,
                        why: store_failure(&e),
                    },
                }
            } else {
                // "The store cannot record it now" is what the person is
                // shown of it: nothing of that identity is recorded until
                // it leaves or the process ends.
                Update::Failed {
                    command,
                    why: Failure::StorageUnavailable,
                }
            };
            return Some(vec![(identity.clone(), vec![answer])]);
        }
        let reopen = matches!(command, Command::Reopen);
        let updates = self.held[i]
            .side
            .execute_asked(command, asked_at, now)
            .await;
        if reopen
            && matches!(
                self.held[i].side.client().session_state(),
                SessionState::Reconnecting { .. }
            )
        {
            self.tried_again.insert(identity.clone());
        }
        self.stale = true;
        Some(self.route(vec![(i, updates)]))
    }

    /// Carry out what the person did that changes an identity, which
    /// the person asked at `asked_at` on the caller's clock, `now` being
    /// when the roster takes it up; what came of it is
    /// [`Self::take_change_told`]'s. A roster given no [`AddFactory`]
    /// changes no identity: the key's custody and the administrative
    /// binding are the factory's.
    ///
    /// [`IdentityAct::Remove`] runs Remove's order (ADR-0061 decision 7;
    /// identities §7), each step's failure ending it where it stopped:
    /// - taken up at or past [`CHANGE_QUEUE_WAIT_MS`] from the press, it
    ///   takes nothing and ends `Refused`, the key still at its path
    ///   (Q-B1; `a_deletion_that_waited_past_its_bound_is_dropped`);
    /// - refused with nothing touched, `Refused`: an identity not held,
    ///   the first, the default, a store that cannot write, or a Remove
    ///   already running
    ///   (`remove_is_refused_on_the_first_the_default_and_a_degraded_store_with_nothing_touched`);
    /// - the key path's unlink or removal failed: `Refused`, nothing
    ///   changed, the key still held; the key file unlinked and its
    ///   directory not synced, or the platform key not retired:
    ///   `Unfinished`, the key removed, the rows there and the session
    ///   untouched
    ///   (`a_key_directory_that_cannot_be_synced_ends_unfinished`,
    ///   `a_remove_stopped_at_the_platform_key_leaves_the_identity_receiving`);
    /// - the rows' delete refused -- a statement, or the write lock held
    ///   past the store's busy timeout -- `Unfinished`: every row kept and
    ///   the session untouched, so the identity receives with no break
    ///   (`a_failed_delete_leaves_the_session_leased_and_the_identity_receiving`);
    /// - on either of those stops the identity's side holds its key no
    ///   more: it is opened again and found missing, as a start without
    ///   the file finds it, its own view told so at its next turn, and no
    ///   card signed from then on ([`FacadeSide::key_removed`];
    ///   `a_remove_stopped_after_its_key_step_holds_no_key`); a partly
    ///   removed identity is turned no more, so its view is not told;
    /// - on the delete's success, in this same act and with no turn of
    ///   that identity between, its session closed by the close that
    ///   commits none of what it hands back
    ///   ([`FacadeSide::close_for_remove`], awaited: at most the IPC
    ///   client's close wait, and an open on its way first;
    ///   `the_session_closes_after_the_rows_are_gone_and_the_remove_is_sent_after_it`,
    ///   `what_the_close_hands_back_is_committed_nowhere_and_told_to_no_view`);
    ///   from then on it is turned no more and its side handed no command
    ///   ([`Self::execute`] has the one command it answers itself);
    /// - then the administrative remove, polled at each turn and never
    ///   awaited (`the_calls_of_a_remove_hold_no_other_identitys_turn`):
    ///   done un-holds the identity, the default -- else the first --
    ///   coming in front when it was in front, and the last-front row
    ///   written naming it (the delete took the one naming the identity
    ///   removed; [`Self::unhold`]); not finished leaves it
    ///   held and told [`IdentityState::PartlyRemoved`]
    ///   (`a_remove_done_unholds_it_and_brings_the_default_in_front_when_it_was_in_front`).
    ///
    /// While a Remove runs its identity is told as it was before it was
    /// pressed, and partly removed only at its end
    /// (`while_a_remove_runs_its_row_is_told_as_before_and_partly_removed_only_at_its_end`).
    /// A Remove again of a partly removed identity runs the same order:
    /// its key path holds nothing and its rows are gone, so it completes
    /// once the device removes the endpoint
    /// (`a_remove_again_on_a_partly_removed_identity_completes`).
    ///
    /// [`IdentityAct::RemoveAsked`] tells the count of that identity's
    /// messages that may already have arrived, its own alone, and none
    /// for an identity whose rows are gone
    /// (`the_count_the_dialog_asks_is_that_identitys_alone`).
    ///
    /// A Remove pressed while a replacement runs is refused with nothing
    /// touched. The replacement's acts -- its dialog's counts, Replace,
    /// Finish replacing and the share-again list -- are [`replace`]'s.
    ///
    /// [`IdentityAct::LeaveAsked`] and [`IdentityAct::LeaveChannel`] are
    /// the identity's side's ([`FacadeSide::change_alone`]); a Leave taken
    /// up at or past [`CHANGE_QUEUE_WAIT_MS`] from the press deletes
    /// nothing and ends `Failed`
    /// (`a_leave_taken_up_past_its_bound_deletes_nothing_and_ends_failed`).
    pub async fn change(&mut self, act: IdentityAct, asked_at: u64, now: u64)
    where
        A: AssertingBinding,
    {
        // An act may change what is told, as a command may.
        self.stale = true;
        match act {
            IdentityAct::RemoveAsked(identity) => {
                // The dialog's opening is a list moment: the default the
                // Remove is judged against is the newest list's.
                self.list_moment();
                if let Some(side) = self.side(&identity) {
                    let count = if self.closed.contains(&identity) {
                        0
                    } else {
                        u64::try_from(side.client().may_have_reached_count()).unwrap_or(u64::MAX)
                    };
                    self.change_told
                        .push(IdentityTold::RemoveCount { identity, count });
                }
            }
            IdentityAct::Remove(identity) => {
                if let Some(ending) = self.remove(&identity, asked_at, now, false).await {
                    self.list_moment();
                    self.change_told
                        .push(IdentityTold::RemoveEnded { identity, ending });
                }
                self.poll_removal(now);
            }
            IdentityAct::MakeDefault(to) => {
                if let Some(ending) = self.make_default(&to, now) {
                    self.change_told
                        .push(IdentityTold::DefaultEnded { to, ending });
                }
                self.poll_default(now);
            }
            IdentityAct::SetEnabled { identity, on } => {
                if let Some(ending) = self.set_enabled(&identity, on, now) {
                    self.change_told.push(IdentityTold::EnabledEnded {
                        identity,
                        on,
                        ending,
                    });
                }
                self.poll_enabled(now);
            }
            act @ (IdentityAct::ReplaceAsked(_)
            | IdentityAct::Replace { .. }
            | IdentityAct::FinishReplacing { .. }
            | IdentityAct::ShareAgainAsked(_)
            | IdentityAct::ShareAgainDone(_)) => {
                self.replace_act(act, now).await;
                self.poll_removal(now);
            }
            act @ (IdentityAct::LeaveAsked { .. } | IdentityAct::LeaveChannel { .. }) => {
                self.leave_act(act, asked_at, now);
            }
        }
        self.poll_list(now);
        self.release_end(now).await;
    }

    /// A Leave's counts or its Leave, carried out by the identity's side
    /// ([`FacadeSide::change_alone`]: the bound from the press, the one
    /// transaction, the cancels, then the session's leave). For an
    /// identity not held, or one whose rows a Remove deleted, nothing is
    /// counted and nothing deleted: told `None` and `Failed`, so no dialog
    /// waits on an answer that is not coming.
    fn leave_act(&mut self, act: IdentityAct, asked_at: u64, now: u64) {
        let identity = match &act {
            IdentityAct::LeaveAsked { identity, .. }
            | IdentityAct::LeaveChannel { identity, .. } => identity.clone(),
            _ => return,
        };
        let open = !self.closed.contains(&identity);
        if let Some(side) = self.side_mut(&identity).filter(|_| open) {
            side.change_alone(act, asked_at, now);
            let told = side.take_change_told();
            self.change_told.extend(told);
            return;
        }
        self.change_told.push(match act {
            IdentityAct::LeaveAsked { identity, channel } => IdentityTold::LeaveCount {
                identity,
                channel,
                counts: None,
            },
            IdentityAct::LeaveChannel {
                identity, channel, ..
            } => IdentityTold::LeaveEnded {
                identity,
                channel,
                ending: interweave_human_ui_model::LeaveEnding::Failed,
            },
            _ => return,
        });
    }

    /// Start making `to` the default (cards §5.2, Make default and its
    /// Undo; Q-B3): how it ended when it ended before anything was sent.
    /// Refused with nothing asked of the device: an endpoint that is
    /// neither a held identity nor a route the newest list named, a
    /// partly removed identity -- its page offers Remove alone -- and a
    /// change asked while one runs, a Turn off or Turn on included, and a
    /// replacement's own step 4 or step 5's turning off
    /// (`a_turn_or_make_default_is_refused_while_the_first_is_turned_off`)
    /// (`make_default_is_refused_on_an_identity_not_held_or_partly_removed`,
    /// `a_second_change_while_one_runs_is_refused`,
    /// `one_change_at_a_time_across_make_default_and_turn`). The change
    /// goes on a connection of its own, polled at each turn and never
    /// awaited (`the_change_holds_no_identitys_turn`).
    fn make_default(&mut self, to: &EndpointId, now: u64) -> Option<DefaultEnding>
    where
        A: AssertingBinding,
    {
        let held = self.holds(to);
        let known = if held {
            !self.closed.contains(to)
        } else {
            self.listed.contains(to)
        };
        if !known
            || self.default_change.is_some()
            || self.enabled_change.is_some()
            || self.replacing.changing()
        {
            return Some(DefaultEnding::Refused);
        }
        let Some(factory) = self.factory.as_ref() else {
            return Some(DefaultEnding::Refused);
        };
        self.default_change = Some(DefaultChange::new(
            Arc::clone(&factory.admin),
            to.clone(),
            now,
        ));
        None
    }

    /// The change of the default, as far as it goes without waiting: set,
    /// it is the roster's default
    /// (`make_default_moves_the_default_and_its_undo_moves_it_back`);
    /// refused or not known, the default stays what the roster held
    /// until a list says otherwise (`a_refused_make_default_changes_nothing`).
    /// Either way its end is a list moment.
    ///
    /// A set endpoint the roster neither holds nor finds in the newest
    /// list is not taken: an added identity a list un-held while its
    /// change ran (its key file kept, ADR-0061 A 2026-12-24) would be a
    /// default the roster does not hold -- no held row the default, and a
    /// Remove of the listed default let past the default's guard -- so
    /// the read back the end owes decides. The end is told `Done` all the
    /// same, as the device answered it
    /// (`a_make_default_of_an_identity_unheld_while_it_ran_leaves_the_default_to_the_read_back`,
    /// `a_remove_of_the_listed_default_is_refused_after_such_a_change`).
    /// A route the newest list names, an Undo's target that is no
    /// identity (Q-B3), is held by nothing and still taken
    /// (`a_route_the_list_names_is_taken_as_the_default_when_set`). The
    /// same end polled in the same turn as the read that un-holds the
    /// identity finds it still held: that read's answer decides
    /// ([`Self::listed`]).
    fn poll_default(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        let Some(change) = self.default_change.as_mut() else {
            return;
        };
        let Some(end) = change.poll(now) else {
            return;
        };
        let to = change.endpoint().clone();
        self.default_change = None;
        self.default_ends += 1;
        self.stale = true;
        self.list_moment();
        let ending = match end {
            DefaultEnd::Set => {
                if self.holds(&to) || self.listed.contains(&to) {
                    self.default = Some(to.clone());
                }
                DefaultEnding::Done
            }
            DefaultEnd::Refused => DefaultEnding::Refused,
            DefaultEnd::Unknown => DefaultEnding::Unknown,
        };
        self.change_told
            .push(IdentityTold::DefaultEnded { to, ending });
    }

    /// Whether `endpoint`, a held identity, is on by the newest list
    /// (every identity before a list answered) and not partly removed.
    fn identity_on(&self, endpoint: &EndpointId) -> bool {
        !self.closed.contains(endpoint) && !self.listed_off.contains(endpoint)
    }

    /// Start turning `identity` on (`on` true) or off (cards §5.2, Turn
    /// off this identity, Turn on, the Undo of a Turn off): how it ended
    /// when it ended before anything was sent. Refused with nothing asked
    /// of the device -- the last guard, below the pages that offer it:
    /// an identity not held or partly removed; a Turn off of any but the
    /// first identity, which is turned off and never removed (ADR-0061
    /// d. 7; `remove_is_refused_on_the_first_the_default_and_a_degraded_store_with_nothing_touched`;
    /// an added identity's Turn off is not designed, cards §11); a
    /// Turn off of the default, or where no other identity held would
    /// stay on, so that none leaves a default that is off or no identity
    /// on (`no_identity_is_turned_off_where_none_would_stay_on`); and a
    /// change asked while one runs, a change of the default included
    /// (`one_change_at_a_time_across_make_default_and_turn`), and a
    /// replacement's own step 4 or step 5's turning off
    /// (`a_turn_or_make_default_is_refused_while_the_first_is_turned_off`).
    /// A replacement adds two more: no turn of an identity the running
    /// replacement names, and no Turn on of the first identity while a
    /// record names it with its second mark unset, or while the record
    /// cannot be read (identity-key §5.3; ADR-0067 decision 5, A
    /// 2026-12-03; `no_turn_on_of_the_first_while_its_record_is_unmarked`):
    /// finishing would turn it off again. The change
    /// goes on a connection of its own, polled at each turn and never
    /// awaited, as the default's does
    /// (`a_list_read_before_a_turn_ended_keeps_the_turned_value`, whose
    /// act returns while the change's answer is held).
    fn set_enabled(&mut self, identity: &EndpointId, on: bool, now: u64) -> Option<DefaultEnding>
    where
        A: AssertingBinding,
    {
        let held = self.holds(identity) && !self.closed.contains(identity);
        let allowed = on
            || (identity == self.first()
                && self.default.as_ref() != Some(identity)
                && self
                    .held
                    .iter()
                    .any(|h| &h.endpoint != identity && self.identity_on(&h.endpoint)));
        let unfinished_first = on
            && identity == self.first()
            && self.store.replaces().map_or(true, |records| {
                records.iter().any(|r| &r.old == identity && !r.turned_off)
            });
        if !held
            || !allowed
            || unfinished_first
            || self.replacing.names(identity)
            || self.replacing.changing()
            || self.default_change.is_some()
            || self.enabled_change.is_some()
        {
            return Some(DefaultEnding::Refused);
        }
        let Some(factory) = self.factory.as_ref() else {
            return Some(DefaultEnding::Refused);
        };
        self.enabled_change = Some(EnabledChange::new(
            Arc::clone(&factory.admin),
            identity.clone(),
            on,
            now,
        ));
        None
    }

    /// The Turn off or Turn on, as far as it goes without waiting. Made,
    /// the facts last told are told again with the identity's `on`
    /// changed, before its end, so the page that shows the end shows it
    /// made (`a_turn_off_is_told_off_before_its_end_and_a_turn_on_reopens_its_session`);
    /// a Turn on made re-opens the identity's session, refused while it
    /// was off, so its messages waiting to be sent are tried and it
    /// receives again (cards §5.2;
    /// `a_turn_off_is_told_off_before_its_end_and_a_turn_on_reopens_its_session`).
    /// Refused or not known, nothing is told but its end. Either way its
    /// end is a list moment.
    fn poll_enabled(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        let Some(change) = self.enabled_change.as_mut() else {
            return;
        };
        let Some(end) = change.poll(now) else {
            return;
        };
        let identity = change.endpoint().clone();
        let on = change.on();
        self.enabled_change = None;
        let ending = self.enabled_ended(&identity, on, end, now);
        self.end_or_hold(IdentityTold::EnabledEnded {
            identity,
            on,
            ending,
        });
    }

    /// What a Turn off or Turn on that ended does, whoever asked it: the
    /// person, or a replacement's step 5 turning the first identity off,
    /// which applies as Turn off does and tells no `EnabledEnded` of its
    /// own ([`replace`]). Made, the facts last told are told again with
    /// the identity's `on` changed, and a Turn on re-opens its session;
    /// either way its end is a list moment.
    fn enabled_ended(
        &mut self,
        identity: &EndpointId,
        on: bool,
        end: DefaultEnd,
        now: u64,
    ) -> DefaultEnding {
        self.enabled_ends += 1;
        self.stale = true;
        self.list_moment();
        match end {
            DefaultEnd::Set => {
                self.enabled_made(identity, on, now);
                DefaultEnding::Done
            }
            DefaultEnd::Refused => DefaultEnding::Refused,
            DefaultEnd::Unknown => DefaultEnding::Unknown,
        }
    }

    /// A turn made: `identity`'s value kept against older lists, its
    /// session re-opened when on, and the facts told again with it.
    fn enabled_made(&mut self, identity: &EndpointId, on: bool, now: u64) {
        self.turned
            .insert(identity.clone(), (on, self.enabled_ends));
        if on {
            self.listed_off.remove(identity);
            if let Some(i) = self.index(identity) {
                self.held[i].side.reopen(now);
            }
        } else {
            self.listed_off.insert(identity.clone());
        }
        let key = IdentityKey::new(identity.as_str());
        let mut facts = self.facts.clone().unwrap_or_else(|| ProfileFacts {
            endpoints: self
                .held
                .iter()
                .map(|h| ProfileEndpoint {
                    key: IdentityKey::new(h.endpoint.as_str()),
                    on: !self.listed_off.contains(&h.endpoint),
                })
                .collect(),
            default: self.default.as_ref().map(|e| IdentityKey::new(e.as_str())),
        });
        for endpoint in &mut facts.endpoints {
            if endpoint.key == key {
                endpoint.on = on;
            }
        }
        self.facts = Some(facts.clone());
        self.change_told.push(IdentityTold::Profile(facts));
    }

    /// Remove's local steps, up to the remove sent: how it ended when it
    /// ended before that. `replacing` is a replacement's step 5, whose run
    /// is out of [`Self::replacing`] while it calls this; a Remove the
    /// person pressed while a replacement runs is refused
    /// (`replace_is_refused_on_the_first_identity_and_while_a_remove_runs`).
    async fn remove(
        &mut self,
        identity: &EndpointId,
        asked_at: u64,
        now: u64,
        replacing: bool,
    ) -> Option<RemoveEnding>
    where
        A: AssertingBinding,
    {
        if now.saturating_sub(asked_at) >= CHANGE_QUEUE_WAIT_MS {
            return Some(RemoveEnding::Refused);
        }
        let Some(i) = self.index(identity) else {
            return Some(RemoveEnding::Refused);
        };
        if i == 0
            || self.default.as_ref() == Some(identity)
            || self.store.health() == StorageHealth::Degraded
            || self.removal.is_some()
            || self.replacing.running()
        {
            return Some(RemoveEnding::Refused);
        }
        let Some(factory) = self.factory.as_ref() else {
            return Some(RemoveEnding::Refused);
        };
        // `closed` is set exactly when an earlier Remove's rows delete
        // succeeded, so a stop in one of Remove's own steps (the key path,
        // the platform key, the rows) on such an identity leaves it partly
        // removed: its rows are gone, and `Unfinished` ("the identity is
        // still here") or `Refused` ("nothing changed") would be false
        // (identities §7: each Remove again ends as the first did)
        // (`a_remove_again_stopped_before_the_send_stays_partly_removed`,
        // `a_remove_again_whose_key_step_is_refused_stays_partly_removed`,
        // `a_remove_again_whose_delete_is_refused_stays_partly_removed`).
        // The guards above take no step and stay `Refused`: the act itself
        // was not taken up.
        let stopped = |ending| {
            if self.closed.contains(identity) {
                RemoveEnding::UnfinishedRows
            } else {
                ending
            }
        };
        let keys = match begin_remove(
            Arc::clone(&factory.admin),
            identity.clone(),
            &factory.paths,
            &*factory.cipher,
        ) {
            Ok(keys) => keys,
            // The file is still at its path: the key stays held
            // (`a_remove_whose_key_step_is_refused_keeps_the_key_held`).
            Err(Stopped::KeyPath) => return Some(stopped(RemoveEnding::Refused)),
            // The key file is gone, its removal not synced: told as a
            // Remove stopped after the key, never as nothing changed
            // (`a_key_directory_that_cannot_be_synced_ends_unfinished`).
            // The side lets go of the key it held, as from here on of
            // every stop: the file is gone, so the identity is one whose
            // key is missing (`a_remove_stopped_after_its_key_step_holds_no_key`).
            Err(Stopped::KeyPathUnsynced | Stopped::PlatformKey) => {
                self.held[i].side.key_removed();
                return Some(stopped(RemoveEnding::Unfinished));
            }
        };
        if replacing {
            replace::reached(ReplacePoint::OldKeyTaken);
        }
        // A busy store -- the write lock held past its busy timeout --
        // is a refusal of the delete too: every row kept, the session
        // untouched, and the store's own health as that error left it.
        let Ok(deleted) = keys.delete_rows(&mut self.store) else {
            self.held[i].side.key_removed();
            return Some(stopped(RemoveEnding::Unfinished));
        };
        if replacing {
            replace::reached(ReplacePoint::OldRowsDeleted);
        }
        // Closed once: a Remove again finds the session closed already.
        if self.closed.insert(identity.clone()) {
            self.held[i].side.close_for_remove().await;
        }
        self.removal = Some((identity.clone(), deleted.send(now)));
        None
    }

    /// The administrative remove, as far as it goes without waiting.
    fn poll_removal(&mut self, now: u64)
    where
        A: AssertingBinding,
    {
        let Some((_, removal)) = self.removal.as_mut() else {
            return;
        };
        let Some(end) = removal.poll(now) else {
            return;
        };
        let Some((identity, _)) = self.removal.take() else {
            return;
        };
        self.stale = true;
        self.list_moment();
        if self.replace_removal_ended(&identity, end) {
            return;
        }
        // A Remove of a replacement's new identity takes its record
        // (`design/2026-10-24-identity-key.md` §5.3): the old one stands
        // as before.
        self.records_gone();
        let ending = match end {
            RemoveEnd::Done => {
                self.unhold(&identity);
                RemoveEnding::Done
            }
            RemoveEnd::NotFinished => RemoveEnding::UnfinishedRows,
        };
        self.change_told
            .push(IdentityTold::RemoveEnded { identity, ending });
    }

    /// Take `identity` out of everything the roster holds of it: the
    /// held list, its alias, the endpoints a client may lease, the queue
    /// of identities waiting to be held. When it was in front, the
    /// default comes in front, else the first, and the last-front row is
    /// written naming it ([`Self::remember_front`]; STATE.md, A
    /// 2026-12-18, which reversed Q-N6's "no row"): the Remove's delete
    /// took the row naming the identity leaving, and with none the next
    /// start would resolve the default again, which a Make default
    /// between could have moved
    /// (`a_remove_of_the_front_writes_what_came_in_front_and_make_default_moves_nothing_at_the_next_start`).
    /// The write is here and not at one caller's: every caller -- a
    /// Remove's end, the clean-up of identities the list no longer names,
    /// a replacement's Remove, after which the new identity's row is
    /// written over this one -- takes the identity in front away, and the
    /// row follows the identity in front whatever took it.
    fn unhold(&mut self, identity: &EndpointId) {
        let Some(i) = self.index(identity) else {
            return;
        };
        self.held.remove(i);
        self.aliases.remove(identity);
        self.endpoints.retain(|e| e != identity);
        self.tried_again.remove(identity);
        self.closed.remove(identity);
        self.held_more.retain(|e| e != identity);
        self.held_while_read.remove(identity);
        self.adding.unheld.retain(|(e, _)| e != identity);
        self.replacing.forget(identity);
        if &self.front == identity {
            self.front = self.resolve(None);
            self.remember_front();
        }
        self.stale = true;
    }

    /// Write the last-front row naming the identity in front, unless it
    /// is partly removed (in `closed`): its rows were deleted by its
    /// Remove, and a row naming it would be one that Remove's end or the
    /// clean-up rule has to delete again, as [`Self::set_front`] says
    /// (`a_partly_removed_default_brought_in_front_by_a_remove_has_no_row_naming_it`);
    /// the start's write is this one too, and the set is the roster's
    /// before it runs, so a start over a carried set writes no row naming
    /// a partly removed identity either
    /// (`a_start_carrying_a_partly_removed_default_writes_no_row_naming_it`).
    /// A write that fails refuses nothing: the identity stays in front,
    /// and the next start resolves as any start does (STATE.md, A
    /// 2026-12-18).
    fn remember_front(&mut self) {
        if !self.closed.contains(&self.front) {
            let front = self.front.clone();
            let _ = self.store.set_last_front(&front);
        }
    }

    /// What came of the identity acts since this was last asked, in
    /// order. The root tells the view the held list
    /// ([`Self::held_if_changed`]) before these, so a Remove done is told
    /// after the list without its identity.
    pub fn take_change_told(&mut self) -> Vec<IdentityTold> {
        std::mem::take(&mut self.change_told)
    }

    /// Each identity's updates, the first's connectivity given to every
    /// identity held and any other's dropped. An identity that is not the
    /// first is built `without_status` and says `Unknown` once, at
    /// construction, which is not the client's connectivity.
    fn route(&self, ran: Vec<(usize, Vec<Update>)>) -> Routed {
        let is_connectivity =
            |u: &Update| matches!(u, Update::Client(ClientEvent::Connectivity(_)));
        let told: Vec<Update> = ran
            .iter()
            .filter(|(i, _)| *i == 0)
            .flat_map(|(_, updates)| updates.iter().filter(|u| is_connectivity(u)).cloned())
            .collect();
        let mut routed: Routed = Vec::with_capacity(self.held.len());
        for (i, mut updates) in ran {
            if i != 0 {
                updates.retain(|u| !is_connectivity(u));
            }
            routed.push((self.held[i].endpoint.clone(), updates));
        }
        if !told.is_empty() {
            for held in self
                .held
                .iter()
                .skip(1)
                .filter(|h| !self.closed.contains(&h.endpoint))
            {
                match routed.iter_mut().find(|(e, _)| e == &held.endpoint) {
                    Some((_, updates)) => updates.extend(told.iter().cloned()),
                    None => routed.push((held.endpoint.clone(), told.clone())),
                }
            }
        }
        routed
    }

    /// Bring `to` in front and write the last-front row: the facade's
    /// half of a switch. A partly removed identity (one in `closed`) is
    /// brought in front all the same but no row names it: its rows were
    /// deleted by its Remove, and a row written now would be one the
    /// Remove's end or the clean-up rule has to delete again, so the store
    /// admits no write for it; the switch answers `remembered: Ok(())`,
    /// since nothing was asked of the store and nothing failed
    /// (`a_partly_removed_identity_is_brought_in_front_and_no_row_names_it`).
    /// The model side's half runs before it, on its own
    /// thread, and sends the old front's commands ahead of this
    /// ([`crate::ModelSide::switch`]); each command names the identity it
    /// runs as, whatever is in front when it arrives
    /// (`crossings_run_as_the_identity_they_name_whatever_is_in_front`;
    /// `set_front_swaps_and_writes_the_row_and_an_unchanged_front_writes_nothing`).
    pub fn set_front(&mut self, to: &EndpointId) -> SwitchOutcome {
        if !self.holds(to) || to == &self.front {
            return SwitchOutcome::Unchanged;
        }
        self.front = to.clone();
        let remembered = if self.closed.contains(to) {
            Ok(())
        } else {
            self.store.set_last_front(to)
        };
        SwitchOutcome::Switched { remembered }
    }

    /// The held identities as the view is told them
    /// ([`interweave_human_ui_model::Identities::held_changed`]), in held
    /// order, when they may have changed since last told and did: `None`
    /// otherwise. Read again only after something marked them stale, so an
    /// idle client reads and tells nothing
    /// (`the_held_identities_are_told_at_start_and_on_change_alone`).
    pub fn held_if_changed(&mut self) -> Option<Vec<HeldIdentity>> {
        if !std::mem::take(&mut self.stale) {
            return None;
        }
        let now = self.held_identities();
        if self.told.as_ref() == Some(&now) {
            return None;
        }
        self.told = Some(now.clone());
        Some(now)
    }

    /// Each held identity as its row reads it: its card's name and unread
    /// count from the store (a read that fails keeps what was last told),
    /// its alias, its state ([`identity_state`]), whether it is the first
    /// or the default, whether a message of it was not sent, and why its
    /// own key cannot be used ([`FacadeSide::row_key_problem`]).
    fn held_identities(&mut self) -> Vec<HeldIdentity> {
        let mut out = Vec::with_capacity(self.held.len());
        for (i, held) in self.held.iter().enumerate() {
            let endpoint = &held.endpoint;
            let client = held.side.client();
            let session = client.session_state();
            if !matches!(session, SessionState::Reconnecting { .. }) {
                self.tried_again.remove(endpoint);
            }
            let key = IdentityKey::new(endpoint.as_str());
            let before = self
                .told
                .as_ref()
                .and_then(|told| told.iter().find(|h| h.key == key));
            let closed = self.closed.contains(endpoint);
            // Its Remove still runs: told as it was before, so a Remove
            // that then finishes never shows it partly removed
            // (identities §7).
            if closed
                && self.removal.as_ref().map(|(e, _)| e) == Some(endpoint)
                && let Some(before) = before
            {
                out.push(before.clone());
                continue;
            }
            // What the row shows (the text rule) and whether the person
            // saved the card (the mark), read apart: a label saved as the
            // name shows the alias and still brings Replace.
            let (card_name, card_saved) = match self.store.own_card(endpoint) {
                Ok(card) => (
                    card.as_ref().and_then(crate::cards::chosen_card_name),
                    card.as_ref().is_some_and(|c| c.person_saved),
                ),
                Err(_) => (
                    before.and_then(|h| h.card_name.clone()),
                    before.is_some_and(|h| h.card_saved),
                ),
            };
            let unread = match self
                .store
                .handle_speaking_as(endpoint.clone())
                .unread_counts()
            {
                Ok(counts) => {
                    u32::try_from(counts.iter().map(|c| c.unread).sum::<u64>()).unwrap_or(u32::MAX)
                }
                Err(_) => before.map_or(0, |h| h.unread),
            };
            out.push(HeldIdentity {
                key,
                card_name,
                card_saved,
                alias: self.aliases.get(endpoint).cloned().unwrap_or_default(),
                state: if closed {
                    IdentityState::PartlyRemoved
                } else {
                    identity_state(
                        session,
                        client.retrying_for_room(),
                        self.tried_again.contains(endpoint),
                    )
                },
                is_first: i == 0,
                is_default: self.default.as_ref() == Some(endpoint),
                unread,
                // What its closed side last reported is of rows gone.
                not_sent: !closed && held.side.not_sent(),
                // A partly removed identity's key file is gone: its page
                // reads `KeyMissing` (identities section 7), whatever
                // key its closed side still holds.
                key_problem: if closed {
                    Some(interweave_human_ui_model::KeyProblem::Missing)
                } else {
                    held.side.row_key_problem()
                },
            });
        }
        out
    }

    /// Close every identity's session: their leases are released. An
    /// identity whose rows a Remove deleted was closed then, and is not
    /// closed again.
    pub async fn close(&mut self) {
        // A Turn off's end still held is told now: no list read answers
        // after the close
        // (`a_held_turn_off_end_is_told_at_the_reads_bound_or_the_close`).
        if let Some(held) = self.held_end.take() {
            self.change_told.push(held.told);
        }
        for held in &mut self.held {
            if !self.closed.contains(&held.endpoint) {
                held.side.close().await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> EndpointId {
        EndpointId::from_ed25519_public(&[n; 32])
    }

    /// The queue of unheld identities takes at most [`IDENTITY_CAP`], says
    /// when it did not, and counts an id it already holds as queued.
    /// Mutations: `<` to `<=` -- one over the cap is queued and the
    /// length assert fails; the full queue answering queued -- the last
    /// assert fails; a repeat pushed again -- the length assert fails.
    #[test]
    fn the_unheld_queue_stops_at_the_cap_and_says_so() {
        let mut adding = Adding::<()>::new();
        for n in 0..IDENTITY_CAP {
            let n = u8::try_from(n).expect("a small cap");
            assert!(adding.queue_unheld(id(n), None), "room for {n}");
        }
        assert_eq!(adding.unheld.len(), IDENTITY_CAP);
        assert!(adding.queue_unheld(id(0), None), "a repeat is queued");
        assert_eq!(adding.unheld.len(), IDENTITY_CAP, "a repeat adds none");
        let over = u8::try_from(IDENTITY_CAP).expect("a small cap");
        assert!(!adding.queue_unheld(id(over), None), "no room");
        assert_eq!(adding.unheld.len(), IDENTITY_CAP, "nothing past the cap");
    }

    /// The identities kept for their return stop at [`IDENTITY_CAP`]: one
    /// past it is not kept, one kept already is kept again with no entry
    /// more, and a list holding an id takes it out. Mutations: `>=` to
    /// `>` -- one past the cap is kept; the repeat refused -- its assert
    /// fails; `listed` leaving the entry -- the length assert fails.
    #[test]
    fn the_unlisted_stop_at_the_cap() {
        let mut unlisted = Unlisted::default();
        for n in 0..IDENTITY_CAP {
            let n = u8::try_from(n).expect("a small cap");
            assert!(unlisted.keep(id(n), None), "room for {n}");
        }
        assert!(unlisted.keep(id(0), Some("again".to_owned())), "a repeat");
        assert_eq!(unlisted.0.len(), IDENTITY_CAP);
        let over = u8::try_from(IDENTITY_CAP).expect("a small cap");
        assert!(!unlisted.keep(id(over), None), "no room");
        assert_eq!(unlisted.0.len(), IDENTITY_CAP, "nothing past the cap");
        let back = unlisted.listed(&|e: &EndpointId| e == &id(0));
        assert_eq!(back, [(id(0), Some("again".to_owned()))]);
        assert_eq!(unlisted.0.len(), IDENTITY_CAP - 1, "taken out");
    }

    /// Each session state is told as identities §5.2 names it: Ready
    /// ready; re-opening, Starting, after a Try again or not; re-opening
    /// because the daemon had no room, unavailable with no Try again;
    /// refused `NotHidden`, could not start; any other refusal, a store
    /// that cannot keep messages and a closed session, unavailable.
    /// Mutations: each arm moved to its neighbour's state --
    /// the row for it fails.
    #[test]
    fn each_session_state_is_told_as_its_identity_state() {
        let ready = SessionState::Ready { endpoint: None };
        let reconnecting = SessionState::Reconnecting {
            attempt: 1,
            next_at: 9,
        };
        let refused = |problem| SessionState::Refused { problem };
        let starting = |after_try_again| IdentityState::Starting { after_try_again };
        let cases = [
            (&ready, false, false, IdentityState::Ready),
            (&reconnecting, false, false, starting(false)),
            (&reconnecting, false, true, starting(true)),
            (&reconnecting, true, false, IdentityState::Unavailable),
            (&reconnecting, true, true, IdentityState::Unavailable),
            (
                &refused(SessionProblem::NotHidden),
                false,
                false,
                IdentityState::NotHidden,
            ),
            (
                &refused(SessionProblem::EndpointInUse),
                false,
                false,
                IdentityState::Unavailable,
            ),
            (
                &refused(SessionProblem::NotAvailableToThisClient),
                false,
                false,
                IdentityState::Unavailable,
            ),
            (
                &SessionState::StorageDegraded,
                false,
                false,
                IdentityState::Unavailable,
            ),
            (
                &SessionState::Closed,
                false,
                false,
                IdentityState::Unavailable,
            ),
        ];
        for (session, room, again, told) in cases {
            assert_eq!(
                identity_state(session, room, again),
                told,
                "{session:?} room {room} again {again}"
            );
        }
    }
}
