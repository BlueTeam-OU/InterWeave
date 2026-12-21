// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Where the facade's output meets the Activity, which comes and goes
//! while the Service holds the session (human-client-android.md, "Service
//! ownership and local session": an Activity destroyed or rotated does
//! not release the lease).
//!
//! At most one view is attached. A view that attaches is sent whether
//! the network service runs, then -- once the facade runs -- the store's
//! listing before any update, so it never applies an update to rows it
//! has not listed. With no view attached, updates are not kept: the store
//! holds every row a view will list when it attaches, and what a person
//! must hear while no view is open is a notice, not an update.
//!
//! "Listing" here names that first update, whatever it carries: since
//! the windowed start it is `Update::Started` -- the summaries, not the
//! rows, which the open conversation pages in -- and the hub neither
//! reads nor shapes it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use interweave_human_app_core::{
    AddAct, AddTold, Command, Crossing, IdentityAct, IdentityTold, ParkedForm, ReplacedOwed, Update,
};
use interweave_human_ui_model::{HeldIdentity, StartBusy, UnlockFacts};
use interweave_transport_api::EndpointId;

use crate::notice::Notices;
use crate::notice_plan::NoticePlan;

/// How many messages wait for the view at most. A view that falls that
/// far behind is detached rather than waited for: the facade then keeps
/// draining, so notices keep coming, and the view lists the store again
/// when it re-attaches ([`ViewLink::lost`]). Bounded memory, as the
/// desktop's window queue is (AGENTS.md section 6).
pub const TO_VIEW: usize = 256;

/// The identities a facade holds, as a view is told them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// In held order: the roster's list as it is now, replaced whenever
    /// the roster's changes ([`Hub::held_now`]), never an accumulation of
    /// every identity once held (`a_front_the_roster_moved_is_what_the_notices_read`).
    pub held: Vec<EndpointId>,
    /// In front now: the identity in front at the start, then the one a
    /// facade took a switch to ([`Hub::cross`]), or the roster moved the
    /// front to itself ([`Hub::held_now`]: a Remove done of the front, a
    /// leaving, a Replace), so a view attached later is told the one the
    /// roster and the store show
    /// (`an_accepted_switch_is_what_a_later_attach_is_told`,
    /// `a_front_the_roster_moved_is_what_the_notices_read`).
    pub front: EndpointId,
}

/// What the view's side sends the facade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToFacade {
    /// Carry out `command` as `identity`; `None` as the identity in
    /// front, which a view sends while it has not been told the identities
    /// held ([`ToView::Held`]): no switch can come before that, so the
    /// identity in front is then the one its model shows.
    Command {
        /// The identity it is for, when the view knows it.
        identity: Option<EndpointId>,
        /// What to carry out.
        command: Command,
        /// When the hub took it from the view: the press's moment, stamped
        /// here and never when the facade takes it up, as
        /// [`Self::Identity`]'s is, for the own card's Save, which the
        /// facade bounds from the press (`CHANGE_QUEUE_WAIT_MS`).
        asked: std::time::Instant,
    },
    /// Bring this identity in front: sent after every command of the
    /// identity it replaces, which therefore runs first
    /// (`interweave_human_app_core::ModelSide::switch`).
    Front(EndpointId),
    /// What the person did with the add form or the list of identities,
    /// carried out in the order it was sent among the commands and
    /// switches (`Facade::add`).
    Add(AddAct),
    /// What the person did that changes an identity ([`IdentityAct`]),
    /// and when
    /// the hub took it from the view, which is the press's moment: the
    /// roster judges how long the act waited in this queue from it
    /// (`Roster::change`), so it is stamped here and never when the
    /// facade takes it up.
    Identity {
        /// The act.
        act: IdentityAct,
        /// When the hub took it.
        asked: std::time::Instant,
    },
    /// DEBUG BUILDS ONLY: where `identity`'s Move dialog stands, told once
    /// per dialog and stage after the commands of the view's turn, so the
    /// race armed from adb acts on what the dialog shows
    /// (`crate::race_hook`; the desktop's `ToFacade::MoveRace`).
    #[cfg(feature = "dev-stand-ins")]
    MoveRace {
        /// The identity whose dialog it is.
        identity: EndpointId,
        /// Where the dialog stands.
        moment: Box<interweave_human_app_core::test_hooks::MoveMoment>,
    },
}

#[cfg(test)]
impl ToFacade {
    /// A command with its stamp set to `at`, so a test that compares what
    /// crossed need not know the moment the hub took it; any other message
    /// as it is.
    pub(crate) fn stamped_as(self, at: std::time::Instant) -> Self {
        match self {
            Self::Command {
                identity, command, ..
            } => Self::Command {
                identity,
                command,
                asked: at,
            },
            other => other,
        }
    }
}

/// What a view is sent.
#[derive(Debug)]
pub enum ToView {
    /// The identities the facade that starts holds, and the one in front:
    /// sent just before that start's [`ToView::Start`], at a start and at
    /// an attach while one runs, so every update that follows names an
    /// identity the view was told of
    /// (`a_view_attached_late_hears_the_held_identities_before_any_update`).
    /// In the queue rather than beside it, as the desktop has it: here a
    /// facade comes and goes with the service, and a take may hold one
    /// start's messages after another's, each start's naming in its order.
    Held(Held),
    /// What the roster holds now, told because it changed while the view
    /// ran ([`Hub::held_now`], [`Hub::front_carried`]), with the hub's
    /// count of accepted switches when it was told. The list is applied
    /// always; the front only if the view has made no switch of its own
    /// after that count: a message queued before the person's switch was
    /// accepted names a front older than the one on the screen
    /// (`view_side`'s `a_held_older_than_the_last_switch_keeps_the_front`).
    HeldAt(Held, u64),
    /// Identities held since the last [`ToView::Held`], made while the
    /// client runs ([`AddAct::Create`], or a settle): sent before any
    /// update for them, so the model side gives each a model of its own
    /// ([`crate::ViewSide`], `ModelSide::hold_more`) before the first
    /// update routed to it (`a_created_identity_is_named_before_any_update_for_it`).
    /// The hub keeps them in what a view attached later is told
    /// ([`Self::Held`]; `a_view_attached_after_a_create_is_told_the_new_identity_held`).
    HeldMore(Vec<EndpointId>),
    /// What came of the add form's acts and of the settles
    /// ([`AddTold`]), in the order the facade told it.
    Add(AddTold),
    /// What came of the identity acts ([`IdentityTold`]), in the order the facade told it, after the held list of
    /// the same turn ([`ToView::Identities`]).
    Identity(IdentityTold),
    /// The held identities as their rows read now -- name, alias, state,
    /// unread -- told by the facade at its start and after a turn that
    /// changed them (app-core's `Facade::held_identities`), and to a view
    /// that attaches while it runs, the last told (the hub keeps it as it
    /// keeps [`Self::Held`]; `a_view_attached_late_is_told_the_identities_last_told`).
    Identities(Vec<HeldIdentity>),
    /// The hub's count of the start whose [`ToView::Running`]`(true)`
    /// follows: sent just before it, at a start and at an attach while one
    /// runs, so a view that attaches again -- or a window made again --
    /// tells the start it saw before from a later one (add-a-peer §5.1: a
    /// window made again while the service runs is not a launch).
    Start(u64),
    /// Whether the network service runs: the Android counterpart of the
    /// desktop's "a daemon serves this profile". A view seeing `false`
    /// shows that, and holds no rows until a listing arrives.
    Running(bool),
    /// Whether the platform gives this app network access: `false` in
    /// the network-denied posture, where the store is shown and nothing
    /// is sent. Sent at an attach and at every change; it outlives a
    /// change of [`ToView::Running`].
    NetworkAccess(bool),
    /// Whether nothing can run until the person authenticates: a profile
    /// whose key needs them, outside the window of their last
    /// authentication. Sent at an attach and at every change; it outlives
    /// a change of [`ToView::Running`], as access does.
    AuthenticationNeeded(bool),
    /// An update for the model side, for the identity it names, the first
    /// after an attach or a start being `Update::Started`.
    Update(EndpointId, Box<Update>),
    /// The store could not be listed for this view: what it holds stays
    /// unshown until the view attaches again. A class, never content.
    ListingFailed,
    /// A start's answer as the message store saw it (ADR-0060 decision
    /// 6), with the hub's count of answers so far: sent at every answer,
    /// and at an attach once a start has answered. The count is the
    /// hub's, so a view attached again still tells an answer that came
    /// after a discard from one before it (#377 review r3, risk 1).
    Store(StoreAnswer, StoreGeneration),
    /// The unlock note's facts as the last start left them, the count of
    /// that start, and whether its P-up line was seen (unlock note
    /// sections 3 and 4): sent at an attach once said, and at every
    /// change.
    Unlock(UnlockSaid),
    /// `IdStartBusy` as a session notice, as the process holds it: shown
    /// from a start refused with the profile in use until any other
    /// answer, and whether a start for it runs (identity note §6, A start
    /// refused with the profile in use after the bound). Sent at an
    /// attach and at every change, so a reattach -- a foreground-only
    /// return -- shows it, and the return's start with it.
    StartBusy(Option<StartBusy>),
    /// `Refused` as a session notice, as the process holds it: shown from
    /// a start that compared with C4's `PeerId` and was refused -- another
    /// `PeerId`, or a refusal that says nothing of the record -- until
    /// any other answer, and whether a start for it runs (identity note
    /// §6, An answer after the bound). Kept and sent as
    /// [`Self::StartBusy`] is.
    StartRefused(Option<StartBusy>),
    /// The person pressed the migration notice's OK earlier in this
    /// process: sent at an attach once pressed, and once when it is, so a
    /// model made again shows no notice from a later start, though the
    /// facade may not have carried OK's command out yet, or the store
    /// refused its delete (design 2026-11-19-stage22-migration-notice.md
    /// section 5).
    MigratedAcknowledged,
    /// The Shares the facade that runs has taken and not yet answered,
    /// each with the identity it runs as: at most one per identity, since
    /// a model sends one Share of its identity at a time. Sent after every
    /// listing, so a window made again while a Share runs knows it, and
    /// the model of its identity runs it unshown until a sheet over its
    /// conversation shows it (contact-cards design 5.3, "One Share at a
    /// time in an identity": that state "must outlive a window made
    /// again"; `a_view_attached_while_a_share_runs_is_told_it_after_its_listing`).
    /// A Share answered before the listing is not in it, and one answered
    /// after reaches the listed view as its update.
    SharesRunning(Vec<(EndpointId, Command)>),
    /// A replacement's switch that waited in the window last attached,
    /// as that window last told it ([`Hub::replaced_waits`]): sent after
    /// every listing while one waits, so a window made again carries it
    /// out at once, as the contact-cards design's §5.3 says of a window
    /// made again while the switch waits; the switch is never lost with
    /// the window, since nothing stores `KeyReplaced`
    /// (`a_switch_told_waiting_reaches_the_next_view_after_its_listing`).
    ReplacedWaits(ReplacedOwed),
}

/// The unlock note's facts with the start they are from and whether its
/// P-up line was seen, kept by the hub for the process's life and never
/// stored: an Activity recreated in the same start still counts it seen
/// (section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlockSaid {
    /// The facts; `None` while no start has learnt the policy.
    pub facts: Option<UnlockFacts>,
    /// The count of the start they are from.
    pub start: u64,
    /// Whether that start's P-up line was seen.
    pub seen: bool,
}

/// What a start's answer says of the message store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreAnswer {
    /// The store opened.
    Opened,
    /// The store refused: the screen the view shows in place of the chats.
    Refused(StoreRefusal),
    /// The start was refused for a reason no store screen shows -- the
    /// identity, the runtime, the profile, the endpoint -- so nothing says
    /// the store opened (#377 review r3, pre-existing).
    OtherRefusal,
    /// The runtime refused the start with the profile in use
    /// (`EmbeddedRefused::LockHeld`): a refusal no store screen shows,
    /// told apart from [`Self::OtherRefusal`] because nothing retries it
    /// while the person stays, so the window says so and offers Try again
    /// (`IdStartBusy`, design/2026-10-19-android-identity.md §6 and §11d
    /// Q12).
    ProfileBusy,
    /// The start was refused until the person authenticates
    /// (`UserNotAuthenticated`): the store was not reached, and the next
    /// start the person's Unlock runs may open it. A discard's notice
    /// waits for that start (design/2026-11-05-unlock-policy-pending.md
    /// §11).
    Locked,
}

/// How many start answers the hub has said: an answer said later counts
/// higher. A discard reads it under the start lock, so an answer counted
/// past the discard's is a start's that came after it (#377 review r3,
/// risk 2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct StoreGeneration(u64);

impl StoreGeneration {
    /// The count, for a decision that compares two.
    #[must_use]
    pub const fn count(self) -> u64 {
        self.0
    }
}

struct Viewer {
    send: SyncSender<ToView>,
    woken: Arc<AtomicBool>,
    /// False once the view's [`ViewLink`] is dropped: the window is gone,
    /// which the hub otherwise learns only from a send that fails.
    alive: Arc<AtomicBool>,
    notify: Arc<dyn Fn() + Send + Sync>,
    /// The listing went out to this viewer: updates may follow.
    listed: bool,
    /// The hub's relist count its last listing answered: a listing owed
    /// while it trails the count, updates still flowing meanwhile.
    listed_at: u64,
}

impl Viewer {
    /// Send `message`; false when the view is gone or too far behind,
    /// either way to be detached.
    fn send(&self, message: ToView) -> bool {
        match self.send.try_send(message) {
            Ok(()) => {
                // Sent before the flag is read, and a take clears the flag
                // before it reads: a message is in that take or asks a
                // wake of its own.
                if !self.woken.swap(true, Ordering::SeqCst) {
                    (self.notify)();
                }
                true
            }
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => false,
        }
    }
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the process holds for a view, said apart"
)]
struct Slot {
    viewer: Option<Viewer>,
    running: bool,
    /// The count of the start that runs, while one does.
    start: u64,
    /// The identities the facade that runs holds, while one does.
    held: Option<Held>,
    /// The held identities the facade that runs last told, while one
    /// runs and once it has told them, replaced whole. Its length is the
    /// roster's, which app-core's `Roster::new` bounds by the identity cap
    /// (`more_identities_than_the_bound_are_refused`).
    identities: Option<Vec<HeldIdentity>>,
    /// Whether the platform gives this app network access, as the
    /// Service last said; access is assumed until it says otherwise.
    network: bool,
    /// Whether the person must authenticate before anything runs, as the
    /// Activity last said.
    authentication: bool,
    /// The last start's answer, if one answered, and the answers so far.
    store: Option<StoreAnswer>,
    generation: StoreGeneration,
    /// The unlock facts, once said.
    unlock: Option<UnlockSaid>,
    /// `IdStartBusy`'s notice, as [`ToView::StartBusy`] says it.
    busy: Option<StartBusy>,
    /// `Refused`'s, as [`ToView::StartRefused`] says it.
    refused: Option<StartBusy>,
    /// The migration notice's OK was pressed in this process
    /// ([`ToView::MigratedAcknowledged`]); never unset.
    migrated_acknowledged: bool,
    /// What the facade that runs told of an add while no view took it,
    /// oldest first, handed to the view that attaches next
    /// ([`Hub::attach`]) and cleared there. A settle at a service's start
    /// is told before any Activity is bound, and was lost with no
    /// viewer. At most [`ADD_TOLD_CAP`]; past it the oldest goes
    /// (`add_told_kept_with_no_viewer_is_handed_to_the_next_view_once`).
    adds: Vec<AddTold>,
    /// The same for what the facade told of an identity act while no view
    /// took it, kept and cleared as `adds` is, at most
    /// [`IDENTITY_TOLD_CAP`]
    /// (`identity_told_kept_with_no_viewer_is_handed_to_the_next_view_once`).
    identity_tolds: Vec<IdentityTold>,
    /// How many views have attached in this process: the attached one's
    /// number, while one is.
    attaches: u64,
    /// The number of the view that last sent an act of the add form
    /// (any but [`AddAct::ListOpened`], which a window with no form sends
    /// too): the window the roster's open form is shown in, if it is
    /// still the attached one.
    /// A form parked while another view is attached is shown nowhere
    /// ([`Hub::park_form`]).
    form_view: u64,
    /// Switches accepted ([`Hub::cross`]) and not yet carried by the
    /// facade that runs ([`Hub::front_carried`]). Whenever the slot lock
    /// is released: while it is not 0 the front written here is the
    /// target of the last switch accepted; at 0 it is the roster's.
    /// Counted again from 0 at every start and stop, so a facade's late
    /// carry changes nothing of the next one's.
    switches_pending: usize,
    /// How many switches this process has accepted: grows with each one,
    /// never reset. A [`ToView::HeldAt`] carries it, and the view side
    /// applies that message's front only if no switch of its own came
    /// after it.
    switch_seq: u64,
    /// The Shares the facade that runs took and has not answered, each
    /// with its identity ([`ToView::SharesRunning`]): one entry per
    /// identity, a later Share of an identity replacing its entry, and no
    /// more entries than [`interweave_human_ui_model::IDENTITY_CAP`], the
    /// oldest going past it (`the_shares_running_are_one_per_identity_and_go_with_their_answer`).
    /// Cleared at every start and stop: a facade's queue is its own.
    shares: Vec<(EndpointId, Command)>,
    /// The replacement's switch that waits, as the view last told it
    /// ([`Hub::replaced_waits`]): kept across a stop and a start, as the
    /// window that told it keeps it, until a view says it was carried out
    /// or dropped.
    replaced: Option<ReplacedOwed>,
}

/// How many add tolds the hub keeps for a view not attached yet.
const ADD_TOLD_CAP: usize = 32;

/// How many identity tolds the hub keeps for a view not attached yet.
const IDENTITY_TOLD_CAP: usize = 32;

/// `identity`'s Share `command` was answered, or never taken: it is no
/// longer among the Shares running. Any other command, or a Share of
/// another conversation, changes nothing.
fn share_answered(slot: &mut Slot, identity: &EndpointId, command: &Command) {
    let (Command::ShareCard(key) | Command::ShareCardWithoutPhoto(key)) = command else {
        return;
    };
    slot.shares.retain(|(e, running)| {
        !(e == identity
            && matches!(
                running,
                Command::ShareCard(k) | Command::ShareCardWithoutPhoto(k) if k == key
            ))
    });
}

impl Default for Slot {
    fn default() -> Self {
        Self {
            viewer: None,
            running: false,
            start: 0,
            held: None,
            identities: None,
            network: true,
            authentication: false,
            store: None,
            generation: StoreGeneration::default(),
            unlock: None,
            busy: None,
            refused: None,
            migrated_acknowledged: false,
            adds: Vec::new(),
            identity_tolds: Vec::new(),
            attaches: 0,
            form_view: 0,
            switches_pending: 0,
            switch_seq: 0,
            shares: Vec::new(),
            replaced: None,
        }
    }
}

/// Why the message store refused the last start (ADR-0060 decision 6):
/// the screen the view shows in place of the chats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreRefusal {
    /// Recovery mode: the key missing or not opening the store, a damaged
    /// file, a newer build's, a failed migration.
    Recovery,
    /// The platform invalidated the store key: Discard and recreate is
    /// offered directly.
    KeyLost,
}

/// What the facades left of the add form, in two parts that arrive in
/// either order. Bounded: one form and one collapsed list of acts.
#[derive(Default)]
struct FormSlot {
    /// What the newest facade that released parked, with its generation:
    /// a park from an older generation never replaces it
    /// (`an_older_facades_park_does_not_replace_a_newer_ones`). `None`
    /// inside is a release that left no form.
    form: Option<(u64, Option<ParkedForm>)>,
    /// The acts facades that ended while still held deferred, collapsed
    /// together in generation order as far as the arrival order tells it
    /// (a middle generation arriving last goes first), with the newest
    /// generation among them. A held facade has no form of its own, so
    /// it replaces no form
    /// (`a_held_facades_park_keeps_the_older_facades_form_in_either_order`).
    acts: Option<(u64, ParkedForm)>,
}

impl FormSlot {
    /// What the next facade adopts: the form, then the acts after it.
    fn take(&mut self) -> Option<ParkedForm> {
        let form = self.form.take().and_then(|(_, form)| form);
        let acts = self.acts.take().map(|(_, acts)| acts);
        match (form, acts) {
            (Some(form), Some(acts)) => Some(form.then_acts(acts)),
            (form, acts) => form.or(acts),
        }
    }
}

type ParkedSlot = Arc<Mutex<FormSlot>>;

/// What a facade finds of the form the facades before it left open
/// ([`Hub::take_form`]).
pub(crate) enum FormWait {
    /// Nothing is taken: an older facade is alive and may still park, or
    /// the asking facade is one the hub no longer serves, and the slot is
    /// left for the next facade.
    Waiting,
    /// No older facade is alive: the form the last of them left, if any.
    Done(Option<Box<ParkedForm>>),
}

/// The running facade's generation and where its commands go, and how
/// many facade threads of the process are alive, a retired one included.
#[derive(Default)]
struct Commands {
    generation: Option<u64>,
    sender: Option<tokio::sync::mpsc::UnboundedSender<ToFacade>>,
    alive: usize,
    /// How many relists a retired facade's late end has owed the view:
    /// a listing read before the latest is listed again (#495 review F2).
    relists: u64,
    /// Whether the generation in `generation` is served, shared with that
    /// facade's roster ([`Hub::serving_flag`]): cleared under this lock
    /// whenever the generation stops being current, so a roster in the
    /// middle of a turn learns it before its next step on the add form
    /// (`a_retired_generations_flag_is_cleared_and_a_new_ones_is_not`).
    serving: Arc<AtomicBool>,
}

impl Commands {
    /// Whether `generation` is the facade the hub serves now: what every
    /// operation of a facade on the hub is decided by, under this lock.
    fn current(&self, generation: u64) -> bool {
        self.generation == Some(generation)
    }
}

/// The process's one meeting point between the facade and the view.
pub struct Hub {
    slot: Mutex<Slot>,
    /// The running facade's generation and, while it takes commands, where
    /// they go: withdrawn before it closes, so a command is never accepted
    /// by a facade that will not carry it out (owner's finding P2-2); and
    /// retired at its stop, so a facade left running past the stop's grace
    /// publishes nothing (`human-client-android.md`, a facade past its
    /// stop).
    commands: Mutex<Commands>,
    generations: std::sync::atomic::AtomicU64,
    /// The add form the facade that last ended left open, for the one that
    /// starts next to take over: the network service stopping and
    /// starting under the form does not end it (identities §6.2, "When
    /// the network service stops or starts under the form"). The view
    /// that showed the form holds it as well: a window that is gone
    /// ([`ViewLink`] dropped) or replaced by another ([`Self::attach`]),
    /// while a facade runs or none does, takes the form's place with it,
    /// so the record the form protects from a settle goes to the next
    /// start's settle
    /// (`a_form_parked_for_a_view_that_is_gone_is_left_to_the_settle`,
    /// `a_form_parked_after_another_view_attached_while_running_is_left_to_the_settle`).
    /// A facade past its stop parks late, so the facade that starts next
    /// reads it once every older facade has ended ([`Self::take_form`]).
    /// Shared with each [`ViewLink`], which clears it as it is dropped.
    form_parked: ParkedSlot,
    focused: AtomicBool,
    notices: Notices,
    /// Held by a test: every command waits on it before it is carried out.
    #[cfg(feature = "test-hooks")]
    held: Mutex<Option<Receiver<()>>>,
    /// Told once per command that parks on [`Self::held`], before it
    /// waits: a test orders its next step after the park, not by a sleep.
    #[cfg(feature = "test-hooks")]
    parked: Mutex<Option<mpsc::Sender<()>>>,
    /// Held by a test: a facade of this hub takes no turn, so what its
    /// session's queue holds stays there until its close.
    #[cfg(feature = "test-hooks")]
    turns_held: AtomicBool,
    /// The debug build's hold of the next start's address and trust reads
    /// ([`Self::hold_next_start_reads`]).
    #[cfg(feature = "dev-stand-ins")]
    reads_hold: Mutex<ReadsHold>,
}

/// The next start's two reads, held: each answer reaches the view no
/// sooner than `hold` after its read was asked, once (add-a-peer §8
/// item 12's hook). DEBUG BUILDS ONLY.
#[cfg(feature = "dev-stand-ins")]
#[derive(Debug, Default)]
struct ReadsHold {
    hold: Option<std::time::Duration>,
    /// When the address read and the trust read were asked, while armed.
    addresses: Option<std::time::Instant>,
    trust: Option<std::time::Instant>,
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

impl Hub {
    /// No view, no facade.
    #[must_use]
    pub fn new() -> Self {
        Self {
            slot: Mutex::new(Slot::default()),
            commands: Mutex::new(Commands::default()),
            generations: std::sync::atomic::AtomicU64::new(0),
            form_parked: Arc::new(Mutex::new(FormSlot::default())),
            focused: AtomicBool::new(false),
            notices: Notices::default(),
            #[cfg(feature = "test-hooks")]
            held: Mutex::new(None),
            #[cfg(feature = "test-hooks")]
            parked: Mutex::new(None),
            #[cfg(feature = "test-hooks")]
            turns_held: AtomicBool::new(false),
            #[cfg(feature = "dev-stand-ins")]
            reads_hold: Mutex::new(ReadsHold::default()),
        }
    }

    /// Hold the next start's address read and trust read: each answer
    /// reaches the view `hold` after its read was asked, once each -- the
    /// debug build's adb hook for add-a-peer §8 item 12, whose timings
    /// a real phone answers in under a second. The facade's thread waits
    /// out the hold, as the store's hooks wait (`test_hooks`), so nothing
    /// else it carries out runs meanwhile. DEBUG BUILDS ONLY.
    #[cfg(feature = "dev-stand-ins")]
    pub fn hold_next_start_reads(&self, hold: std::time::Duration) {
        *self
            .reads_hold
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = ReadsHold {
            hold: Some(hold),
            ..ReadsHold::default()
        };
    }

    /// Count an arrival for `identity` as a received message's update
    /// counts it ([`Self::update`]), with no message and no store row:
    /// the debug build's adb hook (`ARRIVE`) for the notice cases of
    /// identities acceptance 16 and 17 on a phone whose profile trusts no
    /// peer, so the relay and the platform's posting are the real ones
    /// while nothing crossed a network. An identity the hub does not hold
    /// counts nothing ([`ArrivalHook::NotHeld`]): a well-formed key of no
    /// identity would use up a count slot and could raise the summary's
    /// alert for the others. DEBUG BUILDS ONLY.
    #[cfg(feature = "dev-stand-ins")]
    pub fn arrival_hook(&self, identity: &EndpointId) -> ArrivalHook {
        let held = self
            .slot()
            .held
            .as_ref()
            .is_some_and(|held| held.held.contains(identity));
        if !held {
            ArrivalHook::NotHeld
        } else if self.count_arrival(identity) {
            ArrivalHook::Counted
        } else {
            ArrivalHook::ReadInWindow
        }
    }

    /// A received message for `identity` is read in the window only while
    /// it has focus AND shows this identity; an arrival for another
    /// identity, with no window focused or with no front known, is a
    /// notice (`an_arrival_with_no_front_known_is_counted`). Whether it
    /// was counted.
    fn count_arrival(&self, identity: &EndpointId) -> bool {
        let read_here = self.focused() && self.front().is_some_and(|f| f == *identity);
        if !read_here {
            self.notices.received(identity.as_str());
        }
        !read_here
    }

    /// A read the hold counts from: asked now.
    #[cfg(feature = "dev-stand-ins")]
    fn read_asked(&self, command: &Command) {
        let mut reads = self
            .reads_hold
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if reads.hold.is_none() {
            return;
        }
        let at = match command {
            Command::ReadAddresses => &mut reads.addresses,
            Command::ReadTrust => &mut reads.trust,
            _ => return,
        };
        at.get_or_insert_with(std::time::Instant::now);
    }

    /// How long `update` waits before it reaches the view: what is left
    /// of the hold since its read was asked, taken once; nothing for any
    /// other update.
    #[cfg(feature = "dev-stand-ins")]
    fn read_held(&self, update: &Update) -> std::time::Duration {
        let mut reads = self
            .reads_hold
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(hold) = reads.hold else {
            return std::time::Duration::ZERO;
        };
        let asked = match update {
            Update::AddressesRead(_) => reads.addresses.take(),
            Update::TrustRead(_) => reads.trust.take(),
            _ => None,
        };
        let Some(asked) = asked else {
            return std::time::Duration::ZERO;
        };
        // Once each: the hold ends when both answers have been reads.
        if reads.addresses.is_none() && reads.trust.is_none() {
            *reads = ReadsHold::default();
        }
        hold.saturating_sub(asked.elapsed())
    }

    fn commands(&self) -> MutexGuard<'_, Commands> {
        self.commands.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What facade `generation` left of its open add form, replacing what
    /// an older generation left. Kept for the view that last acted on it,
    /// still attached: with none, one whose window is gone, or one
    /// attached after it, no form is open to be taken over and the record
    /// is left to the next start's settle
    /// (`a_form_parked_for_a_view_that_is_gone_is_left_to_the_settle`).
    /// A facade past its stop parks late, a newer one perhaps running: the
    /// newer one reads the slot once every older facade has ended
    /// ([`Self::take_form`]), and a park of an older generation does not
    /// replace a newer one's
    /// (`an_older_facades_park_does_not_replace_a_newer_ones`). A facade
    /// that ended while still held parks only the acts it deferred
    /// ([`ParkedForm::is_held`]): they join those already parked, and
    /// neither its generation nor its arrival replaces the form an older
    /// facade parks, before or after it
    /// (`a_held_facades_park_keeps_the_older_facades_form_in_either_order`). The
    /// commands lock is taken first, then the slot, then the parked form,
    /// here and in [`Self::attach`] and [`Self::take_form`].
    pub(crate) fn park_form(&self, generation: u64, form: Option<ParkedForm>) {
        let _commands = self.commands();
        let slot = self.slot();
        let mut parked = self
            .form_parked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let held = form.as_ref().is_some_and(ParkedForm::is_held);
        if !held
            && parked
                .form
                .as_ref()
                .is_some_and(|(newer, _)| *newer > generation)
        {
            return;
        }
        // The window that acted on the form, still attached and not gone:
        // one attached since, while the facade ran, shows no form either
        // (`a_form_parked_after_another_view_attached_while_running_is_left_to_the_settle`).
        let shown = slot.form_view == slot.attaches
            && slot
                .viewer
                .as_ref()
                .is_some_and(|v| v.alive.load(Ordering::SeqCst));
        if !shown {
            *parked = FormSlot::default();
            return;
        }
        match form {
            // Acts alone: it holds no form, so what an older facade left
            // stays, and these go with it, in generation order.
            Some(acts) if held => {
                parked.acts = Some(match parked.acts.take() {
                    None => (generation, acts),
                    Some((newest, kept)) if newest > generation => (newest, acts.then_acts(kept)),
                    Some((_, kept)) => (generation, kept.then_acts(acts)),
                });
            }
            released => parked.form = Some((generation, released)),
        }
    }

    /// The form the facades before this one left open, once none of them
    /// is alive: while one is, [`FormWait::Waiting`], since one that has
    /// not ended may still park (`a_start_over_an_older_facade_waits_for_its_park`).
    /// `generation` is the asking facade's own, once it has started and
    /// counts as alive itself; `None` before. A facade the hub no longer
    /// serves is answered [`FormWait::Waiting`] too and takes nothing,
    /// under the same lock a retire takes, so the form stays for the next
    /// facade (`a_retired_facade_takes_no_parked_form`).
    pub(crate) fn take_form(&self, generation: Option<u64>) -> FormWait {
        let commands = self.commands();
        if generation.is_some_and(|generation| !commands.current(generation)) {
            return FormWait::Waiting;
        }
        let own = usize::from(generation.is_some());
        if commands.alive > own {
            return FormWait::Waiting;
        }
        let form = self
            .form_parked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        drop(commands);
        FormWait::Done(form.map(Box::new))
    }

    fn slot(&self) -> MutexGuard<'_, Slot> {
        // A panic while the slot was held left nothing half-written that
        // a reader could misread: each field is replaced whole.
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Attach a view, replacing any attached before (whose link reports
    /// [`ViewLink::lost`]). `notify` is called, from whichever thread has
    /// something for the view, when a message waits and no wake is
    /// outstanding: the view schedules a turn with it.
    pub fn attach(&self, notify: Arc<dyn Fn() + Send + Sync>) -> ViewLink {
        let (send, from) = mpsc::sync_channel(TO_VIEW);
        let woken = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicBool::new(true));
        let viewer = Viewer {
            send,
            woken: Arc::clone(&woken),
            alive: Arc::clone(&alive),
            notify,
            listed: false,
            listed_at: 0,
        };
        let mut slot = self.slot();
        // A new viewer starts from what runs now; the listing follows from
        // the facade's next turn.
        if slot.running {
            if let Some(held) = slot.held.clone() {
                viewer.send(ToView::Held(held));
            }
            viewer.send(ToView::Start(slot.start));
        }
        viewer.send(ToView::Running(slot.running));
        // After the running state, as a start tells them: the model that
        // state makes is the one told. Kept only while a facade runs
        // (`a_view_attached_late_is_told_the_identities_last_told`).
        if let Some(identities) = slot.identities.clone() {
            viewer.send(ToView::Identities(identities));
        }
        // After the held list and rows the view applies them to, in the
        // order told.
        for told in std::mem::take(&mut slot.adds) {
            viewer.send(ToView::Add(told));
        }
        for told in std::mem::take(&mut slot.identity_tolds) {
            viewer.send(ToView::Identity(told));
        }
        viewer.send(ToView::NetworkAccess(slot.network));
        viewer.send(ToView::AuthenticationNeeded(slot.authentication));
        if let Some(answer) = slot.store {
            viewer.send(ToView::Store(answer, slot.generation));
        }
        if let Some(unlock) = slot.unlock {
            viewer.send(ToView::Unlock(unlock));
        }
        if slot.busy.is_some() {
            viewer.send(ToView::StartBusy(slot.busy));
        }
        if slot.refused.is_some() {
            viewer.send(ToView::StartRefused(slot.refused));
        }
        // After the running state, whose message makes the model told.
        if slot.migrated_acknowledged {
            viewer.send(ToView::MigratedAcknowledged);
        }
        slot.viewer = Some(viewer);
        slot.attaches += 1;
        // A form parked is the view before this one's: this window shows
        // none, so its record is no open form's.
        *self
            .form_parked
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = FormSlot::default();
        ViewLink {
            from,
            woken,
            alive,
            parked: Arc::clone(&self.form_parked),
            lost: false,
        }
    }

    /// The view's window gained or lost the person's focus: while it has
    /// it, an arrival of the identity in front is read there and asks no
    /// notice, and what waited of that identity is read now; the other
    /// identities' notices stay until they are in front and read
    /// (`focus_withdraws_the_front_identitys_notice_alone`). With no
    /// identity known in front (no facade runs, as in a restart's gap),
    /// focus withdraws nothing: an unknown front is not every identity's
    /// (`focus_with_no_front_known_withdraws_no_notice`).
    pub fn set_focused(&self, focused: bool) {
        // Under the slot, as every write of the front is: a front written
        // meanwhile sees the focus, or this sees the front.
        let slot = self.slot();
        self.focused.store(focused, Ordering::SeqCst);
        if focused && let Some(held) = slot.held.as_ref() {
            self.notices.clear_identity(held.front.as_str());
        }
    }

    /// Write what the roster holds, the one place the hub's copy of the
    /// held list and front is written. Whenever an identity is in front of
    /// a focused window its notice clears (identities §9), however the
    /// front came there: a switch, a roster's own move, a start under
    /// focus (`a_start_under_focus_withdraws_the_new_fronts_notice`). The
    /// notice counts follow the list: an identity not held keeps none
    /// (`a_replaced_identitys_count_goes_with_the_held_list`).
    fn set_held(&self, slot: &mut Slot, held: Option<Held>) {
        if let Some(held) = &held {
            self.notices
                .retain_held(held.held.iter().map(EndpointId::as_str));
            if self.focused() {
                self.notices.clear_identity(held.front.as_str());
            }
        }
        slot.held = held;
    }

    /// The identity in front, once a facade holds identities.
    fn front(&self) -> Option<EndpointId> {
        self.slot().held.as_ref().map(|held| held.front.clone())
    }

    /// Wait at most `timeout` for the notices to change, and answer what
    /// the platform posts for them: the identities' notifications, their
    /// summary and the lock screen's one form ([`NoticePlan`]); an empty
    /// plan withdraws every notice. `None` when nothing changed.
    #[must_use]
    pub fn wait_notice_plan(&self, timeout: std::time::Duration) -> Option<NoticePlan> {
        let (counts, arrived) = self.notices.wait_change_arrival(timeout)?;
        Some(self.plan_of(&counts, arrived))
    }

    fn plan_of(&self, counts: &crate::notice::Counts, arrived: bool) -> NoticePlan {
        let slot = self.slot();
        let mut plan = NoticePlan::of(slot.identities.as_deref(), counts);
        // Posted again with no new message, a plan must not alert.
        plan.alert = arrived && !plan.items.is_empty();
        plan
    }

    /// The platform's notice loop starts: the number its calls carry. An
    /// older loop is superseded: a take it makes after this is refused.
    pub fn begin_notice_relay(&self) -> u64 {
        self.notices.begin_relay()
    }

    /// Whether `relay` is still the platform's current notice loop.
    #[must_use]
    pub fn notice_relay_current(&self, relay: u64) -> bool {
        self.notices.relay_current(relay)
    }

    /// What the platform posts for the notices as they are now, changed
    /// since it last asked or not: a loop's first answer, so what an
    /// earlier process left in the shade is reconciled at once and not at
    /// the next arrival. An empty plan withdraws every notice; a plan
    /// never alerts (`the_plan_now_is_answered_unchanged_and_never_alerts`).
    #[must_use]
    pub fn notice_plan_now(&self) -> NoticePlan {
        self.plan_of(&self.notices.counts_now(), false)
    }

    /// Wait at most `timeout` until the notices have a change for notice
    /// loop `relay`, taking none ([`Notices::wait_pending`]): the loop
    /// then takes it with [`Self::wait_notice_plan_for`] under the lock
    /// that decides which loop is current.
    #[must_use]
    pub fn await_notice_change(&self, relay: u64, timeout: std::time::Duration) -> bool {
        self.notices.wait_pending(relay, timeout)
    }

    /// As [`Self::wait_notice_plan`] for notice loop `relay`: `None` too
    /// when it is not the current loop at the take, whose change is then
    /// left for the current one.
    #[must_use]
    pub fn wait_notice_plan_for(
        &self,
        relay: u64,
        timeout: std::time::Duration,
    ) -> Option<NoticePlan> {
        let (counts, arrived) = self.notices.wait_relay(relay, timeout)?;
        Some(self.plan_of(&counts, arrived))
    }

    /// Whether a view's window has the person's focus now.
    #[must_use]
    pub fn focused(&self) -> bool {
        self.focused.load(Ordering::SeqCst)
    }

    /// The notices waiting for the platform.
    #[must_use]
    pub const fn notices(&self) -> &Notices {
        &self.notices
    }

    /// Carry out `command` on the facade, or hand it back while no facade
    /// takes commands -- none runs, or the one that runs is closing -- for
    /// the view to fail it explicitly (owner's finding P2-2). A command
    /// accepted here is carried out: the facade withdraws before it
    /// closes and runs every command it accepted first. Its answer reaches
    /// the view unless the command outlasted the stop's grace: the facade
    /// is retired then, the view starts again from the store, and the
    /// result is shown by the next facade's listing ([`Self::ended`]).
    ///
    /// `identity` is the one the command runs as, `None` as the one in
    /// front ([`ToFacade::Command`]).
    ///
    /// # Errors
    /// The command, when no facade takes it.
    pub fn command(&self, identity: Option<EndpointId>, command: Command) -> Result<(), Command> {
        #[cfg(feature = "dev-stand-ins")]
        self.read_asked(&command);
        if matches!(command, Command::ForgetMigrated) {
            // As the view raises it, before the facade takes it or not: a
            // view attached while the command still waits behind the
            // facade's relist, or after a delete the store refused, is
            // told (`a_model_made_again_after_ok_shows_no_notice`,
            // `a_view_attached_before_ok_is_carried_out_shows_no_notice`).
            self.migrated_acknowledged();
        }
        // A Share taken is recorded under the commands lock it was sent
        // under: its answer (`update`) and a stop or a start
        // (`say_running`, from `retire`, `ended` and `started`) take that
        // lock first, so the answer always finds the record it clears and
        // a stop never leaves one behind. The order is commands, then the
        // slot, as everywhere.
        let commands = self.commands();
        let share = matches!(
            command,
            Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_)
        )
        .then(|| (identity.clone(), command.clone()));
        let message = ToFacade::Command {
            identity,
            command,
            asked: std::time::Instant::now(),
        };
        let sent = match commands.sender.as_ref() {
            Some(sender) => sender.send(message).map_err(|e| e.0),
            None => Err(message),
        };
        match sent {
            Ok(()) => {
                if let Some((identity, share)) = share {
                    self.share_sent(identity.as_ref(), share);
                }
                drop(commands);
                Ok(())
            }
            Err(ToFacade::Command { command, .. }) => Err(command),
            Err(_) => unreachable!("handed back as it was sent"),
        }
    }

    /// The view says what replacement's switch waits in it now: `Some`
    /// from the moment it waits, `None` once it was carried out or
    /// dropped. Kept for a window made again, which is told it after its
    /// listing ([`ToView::ReplacedWaits`]); a view tells nothing until a
    /// listing reached it, so a new window never clears what the window
    /// before it told (android-platform's `ViewSide::take_replaced_report`).
    pub fn replaced_waits(&self, owed: Option<ReplacedOwed>) {
        self.slot().replaced = owed;
    }

    /// `share`, a Share a facade took as `identity` -- `None` naming the
    /// identity in front -- recorded among the Shares running
    /// ([`ToView::SharesRunning`]), replacing that identity's earlier
    /// entry; with no identity known it is not recorded.
    fn share_sent(&self, identity: Option<&EndpointId>, share: Command) {
        let mut slot = self.slot();
        let Some(identity) = identity
            .cloned()
            .or_else(|| slot.held.as_ref().map(|held| held.front.clone()))
        else {
            return;
        };
        slot.shares.retain(|(e, _)| *e != identity);
        if slot.shares.len() >= interweave_human_ui_model::IDENTITY_CAP {
            slot.shares.remove(0);
        }
        slot.shares.push((identity, share));
    }

    /// DEBUG BUILDS ONLY: tell the facade where `identity`'s Move dialog
    /// stands ([`ToFacade::MoveRace`]), in the order sent among the
    /// commands. False when no facade takes it.
    #[cfg(feature = "dev-stand-ins")]
    #[must_use]
    pub fn race_move(
        &self,
        identity: EndpointId,
        moment: interweave_human_app_core::test_hooks::MoveMoment,
    ) -> bool {
        self.to_facade(ToFacade::MoveRace {
            identity,
            moment: Box::new(moment),
        })
        .is_ok()
    }

    /// Hand an add act to the facade that takes commands, in the order
    /// sent among them.
    ///
    /// # Errors
    /// The act, when no facade takes it.
    pub fn add(&self, act: AddAct) -> Result<(), AddAct> {
        if !matches!(act, AddAct::ListOpened) {
            // The attached view sent an act of the form: the form is shown
            // in its window. The list opening is not one
            // (`a_form_parked_after_another_view_opened_the_list_is_left_to_the_settle`).
            let mut slot = self.slot();
            slot.form_view = slot.attaches;
        }
        match self.to_facade(ToFacade::Add(act)) {
            Ok(()) => Ok(()),
            Err(ToFacade::Add(act)) => Err(act),
            Err(_) => unreachable!("handed back as it was sent"),
        }
    }

    /// Hand an identity act ([`IdentityAct`]) to the facade that takes commands, in the order sent among
    /// the commands, switches and add acts, stamped with the moment it is
    /// taken (the press's, [`ToFacade::Identity`]).
    ///
    /// Handed back, never kept, when no facade takes it: an act is for
    /// the facade serving when it was sent, as a Create is
    /// (`an_identity_act_with_no_facade_is_handed_back_and_not_carried_into_a_later_one`).
    ///
    /// # Errors
    /// The act, when no facade takes it.
    pub fn identity_act(&self, act: IdentityAct) -> Result<(), IdentityAct> {
        match self.to_facade(ToFacade::Identity {
            act,
            asked: std::time::Instant::now(),
        }) {
            Ok(()) => Ok(()),
            Err(ToFacade::Identity { act, .. }) => Err(act),
            Err(_) => unreachable!("handed back as it was sent"),
        }
    }

    /// Hand over what the model side sends across: a command as the
    /// identity it names, as [`Self::command`] does, or the switch.
    ///
    /// # Errors
    /// The crossing, when no facade takes it. Taken, the hub's count of
    /// switches accepted so far, this one included when it is a switch:
    /// the view side keeps it as the order of its own last switch
    /// ([`ToView::HeldAt`]).
    pub fn cross(&self, crossing: Crossing) -> Result<u64, Crossing> {
        match crossing {
            Crossing::Command { identity, command } => self
                .command(Some(identity.clone()), command)
                .map(|()| self.slot().switch_seq)
                .map_err(|command| Crossing::Command { identity, command }),
            Crossing::Front(to) => self.cross_front(to),
        }
    }

    /// The switch to `to`, sent to the facade that takes commands; once it
    /// is taken, the hub's front is `to` until the facade has carried it
    /// ([`Self::front_carried`]) and the count of switches pending and of
    /// switches accepted both grow, in the one hold of the slot that
    /// writes the front. A switch handed back counts for nothing. The
    /// commands lock is held across both, as `ended` and `started` hold
    /// it around the slot, so a stop or a start cannot fall between the
    /// send and the record.
    fn cross_front(&self, to: EndpointId) -> Result<u64, Crossing> {
        let commands = self.commands();
        let Some(sender) = commands.sender.as_ref() else {
            return Err(Crossing::Front(to));
        };
        if let Err(back) = sender.send(ToFacade::Front(to.clone())) {
            return match back.0 {
                ToFacade::Front(to) => Err(Crossing::Front(to)),
                _ => unreachable!("handed back as it was sent"),
            };
        }
        let mut slot = self.slot();
        slot.switches_pending += 1;
        slot.switch_seq += 1;
        let seq = slot.switch_seq;
        if let Some(mut held) = slot.held.clone() {
            held.front.clone_from(&to);
            self.set_held(&mut slot, Some(held));
        }
        drop(slot);
        drop(commands);
        Ok(seq)
    }

    /// Facade `generation` carried a switch, whatever came of it and
    /// whether or not it was served, and `now` is what its roster holds:
    /// one switch fewer is pending, and when none is, the hub's front is
    /// the roster's again. A roster that moved its front itself while the
    /// switch waited (a Remove done of the front, a leaving) is told here,
    /// where the hub can tell it from the switch it carried; a switch the
    /// roster turned down is taken back (`Unchanged`) the same way
    /// (`a_roster_front_move_while_a_switch_is_parked_is_told_once_it_is_carried`).
    /// Refused unless it is the hub's current facade, so a retired one's
    /// late carry changes nothing
    /// (`a_retired_facades_late_carry_changes_nothing`).
    pub(crate) fn front_carried(&self, generation: u64, now: Held) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        slot.switches_pending = slot.switches_pending.saturating_sub(1);
        if slot.switches_pending == 0 {
            self.apply_roster(&mut slot, now);
        }
    }

    /// Replace the hub's held list and front with `now` and tell the
    /// attached view, if that is a change.
    fn apply_roster(&self, slot: &mut Slot, now: Held) {
        if slot.held.as_ref() == Some(&now) {
            return;
        }
        self.set_held(slot, Some(now.clone()));
        let seq = slot.switch_seq;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::HeldAt(now, seq))
        {
            slot.viewer = None;
        }
    }

    /// Send `message` to the facade that takes commands, or hand it back.
    fn to_facade(&self, message: ToFacade) -> Result<(), ToFacade> {
        let commands = self.commands.lock().unwrap_or_else(PoisonError::into_inner);
        match commands.sender.as_ref() {
            Some(sender) => sender.send(message).map_err(|e| e.0),
            None => Err(message),
        }
    }

    /// Hold every command a facade of this hub carries out, from the next
    /// one, until the returned sender is dropped: a command that outlasts
    /// a stop's grace, as one that never returns would on a device. TEST
    /// BUILDS ONLY.
    #[cfg(feature = "test-hooks")]
    pub fn hold_commands_for_test(&self) -> mpsc::Sender<()> {
        let (release, held) = mpsc::channel();
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = Some(held);
        release
    }

    /// Told each time a command parks on [`Self::hold_commands_for_test`]'s
    /// hold, before it waits: a test that needs the facade inside a held
    /// command waits on this rather than sleeping. TEST BUILDS ONLY.
    #[cfg(feature = "test-hooks")]
    pub fn commands_parked_for_test(&self) -> Receiver<()> {
        let (tell, parked) = mpsc::channel();
        *self.parked.lock().unwrap_or_else(PoisonError::into_inner) = Some(tell);
        parked
    }

    /// Stop every facade of this hub taking a turn, from its next one, for
    /// good: what reaches its session's queue stays there until the close
    /// reads it -- a message admitted the moment before a stop, which on a
    /// device lands between two turns. Commands are still carried out.
    /// TEST BUILDS ONLY.
    #[cfg(feature = "test-hooks")]
    pub fn hold_turns_for_test(&self) {
        self.turns_held.store(true, Ordering::SeqCst);
    }

    /// Let the facades of this hub take their turns again
    /// ([`Self::hold_turns_for_test`]). TEST BUILDS ONLY.
    #[cfg(feature = "test-hooks")]
    pub fn release_turns_for_test(&self) {
        self.turns_held.store(false, Ordering::SeqCst);
    }

    // --- the facade's side -------------------------------------------------

    /// Whether facade `generation` is the one the hub serves: false from
    /// its stop on, while a facade kept past the stop's grace still runs.
    pub(crate) fn serves(&self, generation: u64) -> bool {
        self.commands().current(generation)
    }

    /// Whether a test holds the facade's turns
    /// ([`Self::hold_turns_for_test`]); false in a build without the hooks.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            clippy::unused_self,
            reason = "the test-hooks build reads the held turns"
        )
    )]
    pub(crate) fn turns_held(&self) -> bool {
        #[cfg(feature = "test-hooks")]
        return self.turns_held.load(Ordering::SeqCst);
        #[cfg(not(feature = "test-hooks"))]
        false
    }

    /// Before a facade carries out a command: waits while a test holds
    /// commands ([`Self::hold_commands_for_test`]); nothing otherwise.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            clippy::unused_self,
            reason = "the test-hooks build reads the held commands"
        )
    )]
    pub(crate) fn before_command(&self) {
        #[cfg(feature = "test-hooks")]
        if let Some(held) = self
            .held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            if let Some(tell) = self
                .parked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref()
            {
                let _ = tell.send(());
            }
            // Every send or the sender's drop lets it go.
            let _ = held.recv();
        }
    }

    /// A facade holding `held` started, taking commands at `sender`: its
    /// generation, which alone may withdraw, retire or end it, and which
    /// every operation it performs on the hub carries. Its thread counts
    /// as alive until [`Self::ended`].
    pub(crate) fn started(
        &self,
        sender: tokio::sync::mpsc::UnboundedSender<ToFacade>,
        held: Held,
    ) -> u64 {
        let generation = self
            .generations
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1);
        let mut commands = self.commands();
        // A facade replaced without a retire is no longer served either.
        commands.serving.store(false, Ordering::SeqCst);
        *commands = Commands {
            generation: Some(generation),
            sender: Some(sender),
            alive: commands.alive + 1,
            relists: commands.relists,
            serving: Arc::new(AtomicBool::new(true)),
        };
        // Said under the commands lock, as `retire` and `ended` say
        // theirs: an old facade's stop cannot then say "not running" after
        // this start (#483 F2). The order is commands, then the slot, everywhere.
        self.say_running(Some((generation, held)));
        drop(commands);
        generation
    }

    /// Facade `generation` is closing: it takes no more commands. A later
    /// generation is left as it is.
    pub(crate) fn withdraw(&self, generation: u64) {
        let mut commands = self.commands();
        if commands.current(generation) {
            commands.sender = None;
        }
    }

    /// The service stopped facade `generation`, whether or not its thread
    /// has ended: from now on it is not the hub's, it takes no command, and
    /// everything it publishes is refused; the view is told nothing runs.
    /// A later generation is left as it is.
    pub(crate) fn retire(&self, generation: u64) {
        let mut commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        commands.generation = None;
        commands.sender = None;
        commands.serving.store(false, Ordering::SeqCst);
        // Under the lock that decided it (see `started`).
        self.say_running(None);
        drop(commands);
    }

    /// Whether facade `generation` is served, as a flag the hub clears
    /// when the generation stops being current ([`Self::retire`],
    /// [`Self::ended`], a later [`Self::started`]). A generation that is
    /// not current already gets a flag that is cleared.
    pub(crate) fn serving_flag(&self, generation: u64) -> Arc<AtomicBool> {
        let commands = self.commands();
        if commands.current(generation) {
            Arc::clone(&commands.serving)
        } else {
            Arc::new(AtomicBool::new(false))
        }
    }

    /// Facade `generation`'s thread ended. Still the hub's, it is retired
    /// as a stop would. Retired, and a newer facade runs: the newer one
    /// owes its view a listing from the store, so what the old one wrote
    /// after its stop is shown. Owed, not unlisted: the view stays listed
    /// and the newer facade's own updates go on reaching it, an answer to
    /// a command it is carrying out among them (#495 review F1). Each
    /// thread ends once, so its count as alive goes with it.
    pub(crate) fn ended(&self, generation: u64) {
        let mut commands = self.commands();
        commands.alive = commands.alive.saturating_sub(1);
        if commands.current(generation) {
            commands.generation = None;
            commands.sender = None;
            commands.serving.store(false, Ordering::SeqCst);
            self.say_running(None);
        } else if commands.generation.is_some() {
            // Generations only grow and a start makes its own current,
            // so a current one that is not this is newer.
            commands.relists += 1;
        }
        drop(commands);
    }

    /// Whether a facade thread of the process is alive, a retired one
    /// still finishing its commands included: a store discard waits for
    /// none, since it would delete files under an open connection.
    #[must_use]
    pub(crate) fn facade_alive(&self) -> bool {
        self.commands().alive > 0
    }

    /// Say whether a facade runs: `Some` with its generation, which is
    /// the start's count a view is told, and the identities it holds; or
    /// `None`.
    fn say_running(&self, start: Option<(u64, Held)>) {
        let mut slot = self.slot();
        slot.running = start.is_some();
        // A switch accepted of the facade before is carried, or lost with
        // it, never by the next.
        slot.switches_pending = 0;
        if let Some((start, held)) = &start {
            slot.start = *start;
            self.set_held(&mut slot, Some(held.clone()));
        } else {
            self.set_held(&mut slot, None);
        }
        // A facade that starts tells its own; one that stopped holds none.
        slot.identities = None;
        // Likewise: a retired facade's tolds are not the next one's, nor
        // are the Shares it took, whose answers a stop loses.
        slot.adds.clear();
        slot.identity_tolds.clear();
        slot.shares.clear();
        if let Some(viewer) = slot.viewer.as_mut() {
            // Listed again from the new facade's first turn: rows the
            // last one showed may have changed while none ran.
            viewer.listed = false;
            let running = start.is_some();
            let said = start.is_none_or(|(start, held)| {
                viewer.send(ToView::Held(held)) && viewer.send(ToView::Start(start))
            }) && viewer.send(ToView::Running(running));
            if !said {
                slot.viewer = None;
            }
        }
    }

    /// Facade `generation` tells the held identities as their rows read
    /// now: kept for a view that attaches later and said to the one
    /// attached; refused, nothing kept, unless it is the hub's current
    /// facade.
    pub(crate) fn identities(&self, generation: u64, identities: Vec<HeldIdentity>) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        slot.identities = Some(identities.clone());
        // A notice posted names identities: a changed name is posted again.
        self.notices.refresh();
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::Identities(identities))
        {
            slot.viewer = None;
        }
    }

    /// Facade `generation`'s roster now holds `now`, which differs from
    /// what it last told: the hub's copy is replaced by it, not grown, and
    /// the attached view is told [`ToView::HeldAt`], which replaces the
    /// view side's list and, unless the person switched since, its front.
    /// Without it the front a Remove done, a leaving or a Replace moved
    /// stays the one the notices read and the one a later view is named
    /// with. While a switch waits to be carried the hub keeps the front it
    /// took ([`Self::front_carried`] reconciles it). Refused unless it is
    /// the hub's current facade.
    pub(crate) fn held_now(&self, generation: u64, now: Held) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        let mut now = now;
        // While a switch waits to be carried, the hub's front is its
        // target (`Self::cross_front`): only the list is the roster's,
        // unless the target left it. The front is reconciled when the
        // switch is carried ([`Self::front_carried`]).
        if slot.switches_pending > 0
            && let Some(held) = slot.held.as_ref()
            && now.held.contains(&held.front)
        {
            now.front.clone_from(&held.front);
        }
        self.apply_roster(&mut slot, now);
    }

    /// Facade `generation` held `more` while it runs: the held list a
    /// view attached later is told gains them, and the attached view is
    /// told [`ToView::HeldMore`], listed or not -- one not listed hears
    /// them before the listing that follows. A view attached after it is
    /// told them in the list it is attached with
    /// (`a_view_attached_after_a_create_is_told_the_new_identity_held`).
    /// The list grows and the message goes out in one hold of the slot
    /// lock, which `attach` takes too, so a view attaching meanwhile
    /// cannot be told them twice; no test interleaves an attach inside
    /// that hold.
    /// Refused unless it is the hub's current facade.
    pub(crate) fn held_more(&self, generation: u64, more: Vec<EndpointId>) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        if let Some(mut held) = slot.held.clone() {
            for identity in &more {
                if !held.held.contains(identity) {
                    held.held.push(identity.clone());
                }
            }
            self.set_held(&mut slot, Some(held));
        }
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::HeldMore(more))
        {
            slot.viewer = None;
        }
    }

    /// Facade `generation` tells what came of an add act or a settle: to
    /// the attached view, listed or not, or kept for the next to attach
    /// when none takes it; refused unless it is the hub's current facade.
    pub(crate) fn add_told(&self, generation: u64, told: AddTold) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        // Kept when no view takes it: one attached whose link is gone
        // refuses the send, and the told is then the next view's.
        let kept = told.clone();
        if slot
            .viewer
            .as_ref()
            .is_some_and(|v| v.send(ToView::Add(told)))
        {
            return;
        }
        slot.viewer = None;
        if slot.adds.len() == ADD_TOLD_CAP {
            slot.adds.remove(0);
        }
        slot.adds.push(kept);
    }

    /// Facade `generation` tells what came of an identity act: to the
    /// attached view, or kept for the next to attach when none takes it;
    /// refused unless it is the hub's current facade.
    pub(crate) fn identity_told(&self, generation: u64, told: IdentityTold) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        // An identity's notice is cleared when it leaves the list
        // (identities §9): one that left, or whose Remove is done. A
        // Remove that ends `UnfinishedRows` keeps the identity held, so
        // its notice stays. An identity a Replace dropped leaves with the
        // held list the roster tells next, which `set_held` reconciles the
        // counts with, not with a variant of this match.
        match &told {
            IdentityTold::Left(identity)
            | IdentityTold::RemoveEnded {
                identity,
                ending: interweave_human_ui_model::RemoveEnding::Done,
            } => self.notices.clear_identity(identity.as_str()),
            _ => {}
        }
        let kept = told.clone();
        if slot
            .viewer
            .as_ref()
            .is_some_and(|v| v.send(ToView::Identity(told)))
        {
            return;
        }
        slot.viewer = None;
        if slot.identity_tolds.len() == IDENTITY_TOLD_CAP {
            slot.identity_tolds.remove(0);
        }
        slot.identity_tolds.push(kept);
    }

    /// Facade `generation` could not list the store for an identity it
    /// held while it runs: told to a listed view, as a listing's failure
    /// is. A view not listed yet is listed by the facade's next turn and
    /// hears its own.
    pub(crate) fn listing_failed(&self, generation: u64) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        if let Some(viewer) = slot.viewer.as_ref().filter(|v| v.listed)
            && !viewer.send(ToView::ListingFailed)
        {
            slot.viewer = None;
        }
    }

    /// Whether the platform gives this app network access, as the
    /// Service sees it: said to the attached view, and to each later one.
    pub(crate) fn set_network_access(&self, allowed: bool) {
        let mut slot = self.slot();
        if slot.network == allowed {
            return;
        }
        slot.network = allowed;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::NetworkAccess(allowed))
        {
            slot.viewer = None;
        }
    }

    /// Whether the person must authenticate before anything runs, as the
    /// Activity learns it: said to the attached view, and to each later
    /// one.
    pub fn set_authentication_needed(&self, needed: bool) {
        let mut slot = self.slot();
        if slot.authentication == needed {
            return;
        }
        slot.authentication = needed;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::AuthenticationNeeded(needed))
        {
            slot.viewer = None;
        }
    }

    /// The unlock facts of the start counted `start`, said to the
    /// attached view when they changed: a start not counted before
    /// forgets that a P-up line was seen, since that start retried and
    /// the notice is owed again (unlock note section 4).
    pub fn set_unlock(&self, facts: Option<UnlockFacts>, start: u64) {
        let mut slot = self.slot();
        let seen = slot
            .unlock
            .is_some_and(|said| said.start == start && said.seen);
        let said = UnlockSaid { facts, start, seen };
        if slot.unlock == Some(said) {
            return;
        }
        slot.unlock = Some(said);
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::Unlock(said))
        {
            slot.viewer = None;
        }
    }

    /// The person saw the P-up line in the start counted `start`: kept
    /// for that start alone, and said back to the view, whose model saw
    /// it already, so a model it makes again for the same start -- at a
    /// stop, or a lock -- starts seen too. A later start's count leaves it
    /// unset.
    pub fn unlock_line_seen(&self, start: u64) {
        let mut slot = self.slot();
        let Some(said) = slot
            .unlock
            .as_mut()
            .filter(|said| said.start == start && !said.seen)
        else {
            return;
        };
        said.seen = true;
        let said = *said;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::Unlock(said))
        {
            slot.viewer = None;
        }
    }

    /// A start's answer: said to the attached view, and to each later
    /// one. EVERY ANSWER IS SAID AND COUNTED, an unchanged one included:
    /// each answers a start, and a view that asked for a restart learns
    /// from it how the restart went (#377 review F3). The caller says it
    /// under the start lock (`ServiceHost`), so the count orders answers
    /// against a discard.
    pub(crate) fn set_store_answer(&self, answer: StoreAnswer) {
        self.answer(answer, false);
    }

    /// [`set_store_answer`](Self::set_store_answer) of
    /// [`StoreAnswer::OtherRefusal`] by a start that compared with C4's
    /// `PeerId` and was refused (identity note §6, An answer after the
    /// bound): `Refused` shows, with Try again enabled, until another
    /// answer takes it away.
    pub(crate) fn set_compared_refusal(&self) {
        self.answer(StoreAnswer::OtherRefusal, true);
    }

    fn answer(&self, answer: StoreAnswer, compared: bool) {
        let mut slot = self.slot();
        slot.store = Some(answer);
        slot.generation = StoreGeneration(slot.generation.0 + 1);
        let generation = slot.generation;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::Store(answer, generation))
        {
            slot.viewer = None;
        }
        // Every answer ends the start the notice waited on: refused with
        // the profile in use again, it shows with Try again enabled;
        // anything else takes it away (identity note §6, Its results; How
        // long).
        let busy = (answer == StoreAnswer::ProfileBusy).then_some(StartBusy::Shown);
        Self::say_busy(&mut slot, busy);
        Self::say_refused(&mut slot, compared.then_some(StartBusy::Shown));
    }

    /// A start was asked, `for_notice` when it is one a session notice
    /// waits on -- `IdStartBusy`, or the compared start's `Refused`
    /// (`set_compared_refusal`): its Try
    /// again, or a return's retry while it shows (identity note §6, Try
    /// again; A return or a recreation; The comparison outlasts the
    /// bound). Whichever notice shows then stays, its start running,
    /// until that start answers. Any other start -- a launch, a held
    /// identity screen's -- takes either notice away: a new launch shows
    /// its own start's answer, never a notice, and a held screen shows
    /// its own (§6, How long). Nothing changes for a retry asked while
    /// no notice shows.
    pub fn start_asked(&self, for_notice: bool) {
        let mut slot = self.slot();
        let running = |shown: Option<StartBusy>| match (for_notice, shown) {
            (true, Some(_)) => Some(StartBusy::Starting),
            (true, None) | (false, _) => None,
        };
        let busy = running(slot.busy);
        Self::say_busy(&mut slot, busy);
        // `Refused`'s Try again is the same one start, so it follows the
        // same rule (§6, The comparison outlasts the bound).
        let refused = running(slot.refused);
        Self::say_refused(&mut slot, refused);
    }

    /// The migration notice's OK was pressed: kept for the process, and
    /// said to the attached view the first time.
    fn migrated_acknowledged(&self) {
        let mut slot = self.slot();
        if slot.migrated_acknowledged {
            return;
        }
        slot.migrated_acknowledged = true;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::MigratedAcknowledged)
        {
            slot.viewer = None;
        }
    }

    /// `refused`, kept and said to the attached view when it changed.
    fn say_refused(slot: &mut MutexGuard<'_, Slot>, refused: Option<StartBusy>) {
        if slot.refused == refused {
            return;
        }
        slot.refused = refused;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::StartRefused(refused))
        {
            slot.viewer = None;
        }
    }

    /// `busy`, kept and said to the attached view when it changed.
    fn say_busy(slot: &mut MutexGuard<'_, Slot>, busy: Option<StartBusy>) {
        if slot.busy == busy {
            return;
        }
        slot.busy = busy;
        if let Some(viewer) = slot.viewer.as_ref()
            && !viewer.send(ToView::StartBusy(busy))
        {
            slot.viewer = None;
        }
    }

    /// The start answers said so far. Read before a start is asked, an
    /// answer counted higher is that start's or a later one's, never the
    /// earlier answer an attaching view hears again (add-a-peer §5.1's
    /// held start, [`crate::ViewSide::start_decided`]).
    #[must_use]
    pub fn store_generation(&self) -> StoreGeneration {
        self.slot().generation
    }

    /// Whether the attached view, if any, waits for a listing from facade
    /// `generation` -- never from a retired one: the relist count to hand
    /// back with it, when it does.
    pub(crate) fn wants_listing(&self, generation: u64) -> Option<u64> {
        let commands = self.commands();
        let slot = self.slot();
        (commands.current(generation)
            && slot.running
            && slot
                .viewer
                .as_ref()
                .is_some_and(|v| !v.listed || v.listed_at != commands.relists))
        .then_some(commands.relists)
    }

    /// Facade `generation` hands the listing to the view that waits for
    /// it -- each held identity's start, or its failure, in held order --
    /// read once `wants_listing` answered `relists`; refused, the view
    /// untouched, unless it is the hub's current facade. A late end
    /// counted since that answer leaves a listing still owed: this one may
    /// predate what the old facade last wrote.
    pub(crate) fn listed(
        &self,
        generation: u64,
        relists: u64,
        listing: impl IntoIterator<Item = ToView>,
    ) {
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        let shares = slot.shares.clone();
        let replaced = slot.replaced.clone();
        if let Some(viewer) = slot.viewer.as_mut() {
            viewer.listed = true;
            viewer.listed_at = relists;
            // After the starts, whose models they are told to; under the
            // slot lock, so no answer falls between the record read and
            // the view listed.
            if !listing.into_iter().all(|start| viewer.send(start))
                || (!shares.is_empty() && !viewer.send(ToView::SharesRunning(shares)))
                || replaced.is_some_and(|owed| !viewer.send(ToView::ReplacedWaits(owed)))
            {
                slot.viewer = None;
            }
        }
    }

    /// Facade `generation` hands `update`, for `identity`, to a listed
    /// view; with none, or
    /// when it is not the hub's current facade, it is dropped (the store
    /// keeps the rows) after a received message has been counted for a
    /// notice when no window has the person's focus: the notice counts
    /// committed rows, a retired facade's included.
    pub(crate) fn update(&self, generation: u64, identity: &EndpointId, update: Update) {
        #[cfg(feature = "dev-stand-ins")]
        std::thread::sleep(self.read_held(&update));
        if matches!(update, Update::Received(_)) {
            let _ = self.count_arrival(identity);
        }
        let commands = self.commands();
        if !commands.current(generation) {
            return;
        }
        let mut slot = self.slot();
        // A Share's answer, whether or not a view takes it: a view listed
        // later is not told it runs. A retired facade's is not: its
        // Shares went from the record at its stop, and an entry now is a
        // later facade's.
        if let Update::Done(command) | Update::Failed { command, .. } = &update {
            share_answered(&mut slot, identity, command);
        }
        if let Some(viewer) = slot.viewer.as_ref().filter(|v| v.listed)
            && !viewer.send(ToView::Update(identity.clone(), Box::new(update)))
        {
            slot.viewer = None;
        }
    }
}

/// What [`Hub::arrival_hook`] did with an arrival.
#[cfg(feature = "dev-stand-ins")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrivalHook {
    /// A notice count for the identity went up.
    Counted,
    /// A focused window shows the identity: read there, nothing counted.
    ReadInWindow,
    /// The hub holds no identity by that key: nothing counted.
    NotHeld,
}

/// A view's end of the hub.
pub struct ViewLink {
    from: Receiver<ToView>,
    woken: Arc<AtomicBool>,
    /// Shared with the hub's [`Viewer`]: cleared as this link is dropped.
    alive: Arc<AtomicBool>,
    /// The hub's parked add form ([`Hub::park_form`]).
    parked: ParkedSlot,
    lost: bool,
}

impl Drop for ViewLink {
    /// The window is gone, and the add form it showed with it: the hub
    /// keeps no form for a view that cannot show it.
    fn drop(&mut self) {
        self.alive.store(false, Ordering::SeqCst);
        *self.parked.lock().unwrap_or_else(PoisonError::into_inner) = FormSlot::default();
    }
}

impl ViewLink {
    /// What was sent since the last call, in order. Answers the
    /// outstanding wake, so the next message asks for another.
    #[must_use]
    pub fn take(&mut self) -> Vec<ToView> {
        self.woken.store(false, Ordering::SeqCst);
        let mut taken = Vec::new();
        loop {
            match self.from.try_recv() {
                Ok(message) => taken.push(message),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.lost = true;
                    break;
                }
            }
        }
        taken
    }

    /// The hub detached this view -- another attached, or it fell
    /// [`TO_VIEW`] behind -- and sends it nothing more. A view that is
    /// still shown attaches again, and starts again from a listing.
    #[must_use]
    pub const fn lost(&self) -> bool {
        self.lost
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use interweave_human_app_core::Start;
    use interweave_human_client_api::Diagnostics;

    use super::*;

    /// The one identity a facade of these tests holds.
    fn me() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("human")
    }

    fn held() -> Held {
        Held {
            held: vec![me()],
            front: me(),
        }
    }

    /// A view attached that has acted on the add form, as one that shows
    /// it has: a form parked while it is attached is kept for the next
    /// facade.
    fn showing(hub: &Hub) -> ViewLink {
        let link = hub.attach(counting().1);
        let mut slot = hub.slot();
        slot.form_view = slot.attaches;
        drop(slot);
        link
    }

    fn counting() -> (Arc<AtomicUsize>, Arc<dyn Fn() + Send + Sync>) {
        let count = Arc::new(AtomicUsize::new(0));
        let inner = Arc::clone(&count);
        (
            count,
            Arc::new(move || {
                inner.fetch_add(1, Ordering::SeqCst);
            }),
        )
    }

    /// The first update a facade hands a view: its windowed start.
    fn listed() -> ToView {
        ToView::Update(
            me(),
            Box::new(Update::Started(Box::new(Start {
                pending: Vec::new(),
                summaries: Vec::new(),
                counted_through: None,
                undecodable_unread: 0,
                undecodable_other: 0,
                set_aside: Vec::new(),
                kept: 0,
                contacts: Ok(Vec::new()),
                identity: None,
                migrated: None,
                cards_shared: Vec::new(),
                migrated_unread: None,
                channels: interweave_human_app_core::ChannelsStart::default(),
            }))),
        )
    }

    /// `me()`'s Share in the conversation with `peer`.
    fn share_with(peer: &str) -> Command {
        Command::ShareCard(interweave_human_ui_model::ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(peer).expect("a PeerId"),
            endpoint: Some(me()),
        })
    }

    const P: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
    const Q: &str = "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e";

    /// The Shares running a take told, in order.
    fn shares_in(taken: &[ToView]) -> Vec<Vec<(EndpointId, Command)>> {
        taken
            .iter()
            .filter_map(|m| match m {
                ToView::SharesRunning(shares) => Some(shares.clone()),
                _ => None,
            })
            .collect()
    }

    /// Item 31 (l), the hub's part: contact-cards §5.3, "One Share at a
    /// time in an identity" -- the state of a running Share "must outlive
    /// a window made again". A view attached while a Share runs is told it
    /// after its listing, never before (an update before the listing
    /// reaches no view); a Share answered since is not told, and neither
    /// is one a stop took away.
    ///
    /// Mutations (as run): `command` not recording the Share -- fails on
    /// "the window made again is told it"; `listed` not sending the Shares
    /// running -- fails on the same; `update` not clearing an answered
    /// Share -- fails on "answered: not told"; `say_running` not clearing
    /// them -- fails on "a stop takes them".
    #[test]
    fn a_view_attached_while_a_share_runs_is_told_it_after_its_listing() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        let mut first = hub.attach(Arc::clone(&wake));
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        assert!(shares_in(&first.take()).is_empty(), "none runs yet");
        assert_eq!(hub.command(None, share_with(P)), Ok(()));

        let mut again = hub.attach(Arc::clone(&wake));
        assert!(
            shares_in(&again.take()).is_empty(),
            "not before its listing"
        );
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        let taken = again.take();
        assert_eq!(
            shares_in(&taken),
            [vec![(me(), share_with(P))]],
            "the window made again is told it"
        );
        let start = taken
            .iter()
            .position(|m| matches!(m, ToView::Update(_, u) if matches!(**u, Update::Started(_))))
            .expect("its listing");
        let shares = taken
            .iter()
            .position(|m| matches!(m, ToView::SharesRunning(_)))
            .expect("told");
        assert!(start < shares, "after the start it is told to: {taken:?}");

        hub.update(g, &me(), Update::Done(share_with(P)));
        let mut later = hub.attach(Arc::clone(&wake));
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        assert!(shares_in(&later.take()).is_empty(), "answered: not told");

        assert_eq!(hub.command(None, share_with(Q)), Ok(()));
        hub.retire(g);
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let next = hub.started(commands, held());
        let mut after = hub.attach(Arc::clone(&wake));
        hub.listed(next, hub.wants_listing(next).unwrap_or(0), [listed()]);
        assert!(shares_in(&after.take()).is_empty(), "a stop takes them");
    }

    /// Contact-cards §5.3, "One Share at a time in an identity", the
    /// hub's record of it: one entry per identity, a later Share of an
    /// identity replacing its entry, entries of two identities side by
    /// side; an answer clears only its own identity's Share of its own
    /// conversation; a Share no facade takes is not recorded.
    ///
    /// Mutations (as run): `share_sent` not replacing the identity's entry
    /// -- fails on "one per identity"; `share_answered` not comparing the
    /// conversation -- fails on "another conversation's answer clears
    /// nothing"; `share_answered` not comparing the identity -- fails on
    /// "another conversation's answer clears nothing" (`me()`'s answer for
    /// P clearing `other()`'s Share of P); recording a Share no
    /// facade took -- fails on "none taken: none recorded".
    #[test]
    fn the_shares_running_are_one_per_identity_and_go_with_their_answer() {
        let hub = Hub::new();
        assert!(hub.command(Some(me()), share_with(P)).is_err());
        assert!(hub.slot().shares.is_empty(), "none taken: none recorded");

        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        assert_eq!(hub.command(None, share_with(P)), Ok(()));
        assert_eq!(hub.command(Some(me()), share_with(Q)), Ok(()));
        assert_eq!(
            hub.slot().shares,
            [(me(), share_with(Q))],
            "one per identity"
        );
        assert_eq!(hub.command(Some(other()), share_with(P)), Ok(()));
        assert_eq!(hub.slot().shares.len(), 2, "two identities side by side");

        hub.update(
            g,
            &me(),
            Update::Failed {
                command: share_with(P),
                why: interweave_human_app_core::Failure::CardNotSent,
            },
        );
        assert_eq!(
            hub.slot().shares.len(),
            2,
            "another conversation's answer clears nothing"
        );
        hub.update(g, &other(), Update::Done(share_with(Q)));
        assert_eq!(
            hub.slot().shares.len(),
            2,
            "another identity's answer clears nothing"
        );
        hub.update(g, &me(), Update::Done(share_with(Q)));
        assert_eq!(hub.slot().shares, [(other(), share_with(P))]);
    }
    #[test]
    fn a_view_hears_whether_the_service_runs_then_its_listing_then_updates() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        assert!(matches!(
            link.take()[..],
            [
                ToView::Running(false),
                ToView::NetworkAccess(true),
                ToView::AuthenticationNeeded(false)
            ]
        ));
        assert!(
            hub.wants_listing(1).is_none(),
            "nothing to list while none runs"
        );

        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        assert!(hub.wants_listing(g).is_some());
        // An update before the listing never reaches the view.
        hub.update(g, &me(), Update::Diagnostics(Diagnostics::default()));
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        hub.update(g, &me(), Update::Diagnostics(Diagnostics::default()));
        let taken = link.take();
        assert!(
            matches!(&taken[0], ToView::Held(h) if *h == held()),
            "{taken:?}"
        );
        assert!(matches!(taken[1], ToView::Start(s) if s == g), "{taken:?}");
        assert!(matches!(taken[2], ToView::Running(true)), "{taken:?}");
        assert!(
            matches!(&taken[3], ToView::Update(e, u) if *e == me() && matches!(**u, Update::Started(_))),
            "{taken:?}"
        );
        assert!(
            matches!(&taken[4], ToView::Update(e, u) if *e == me() && matches!(**u, Update::Diagnostics(_))),
            "{taken:?}"
        );
        assert_eq!(taken.len(), 5, "the pre-listing update was not sent");
    }

    /// A view attached again, or a window made again, hears the count of
    /// the start that runs before it hears that one runs, the same count
    /// while that start runs and another once a later one does: what lets
    /// the Activity's root tell the start it saw before from a later one
    /// (add-a-peer §5.1). Mutation: sending no count at an attach, or the
    /// count after `Running(true)`, fails the first two asserts.
    #[test]
    fn a_view_attached_again_hears_which_start_runs_first() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        let mut link = hub.attach(wake.clone());
        let taken = link.take();
        assert!(
            matches!(taken[..], [ToView::Held(_), ToView::Start(s), ToView::Running(true), ..] if s == g),
            "{taken:?}"
        );
        let mut again = hub.attach(wake.clone());
        assert!(
            matches!(again.take()[..], [ToView::Held(_), ToView::Start(s), ToView::Running(true), ..] if s == g),
            "the same start, attached again"
        );
        hub.retire(g);
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let later = hub.started(commands, held());
        assert_ne!(later, g);
        let taken = again.take();
        assert!(
            matches!(
                taken[..],
                [ToView::Running(false), ToView::Held(_), ToView::Start(s), ToView::Running(true), ..] if s == later
            ),
            "{taken:?}"
        );
        let mut last = hub.attach(wake);
        assert!(
            matches!(last.take()[..], [ToView::Held(_), ToView::Start(s), ToView::Running(true), ..] if s == later),
            "a later start's count at an attach"
        );
    }

    /// A view that attaches while a facade runs -- late, or a window made
    /// again -- is told the identities that facade holds before anything
    /// else of that start, and so before any update; a later facade's
    /// start names its own; and while none runs, none is named. Mutation:
    /// no `Held` at an attach fails the "named at the attach" assert; a
    /// later start not naming its own fails the "named at a later start"
    /// assert.
    #[test]
    fn a_view_attached_late_hears_the_held_identities_before_any_update() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        let mut late = hub.attach(Arc::clone(&wake));
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        let taken = late.take();
        assert!(
            matches!(
                &taken[..],
                [ToView::Held(h), ToView::Start(_), ToView::Running(true), ..] if *h == held()
            ),
            "named at the attach: {taken:?}"
        );
        assert!(
            taken.iter().any(|m| matches!(m, ToView::Update(..))),
            "the control: the listing followed: {taken:?}"
        );

        hub.retire(g);
        let other = interweave_test_support::endpoint_keys::endpoint_id("other");
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let later = hub.started(
            commands,
            Held {
                held: vec![other.clone()],
                front: other.clone(),
            },
        );
        let taken = late.take();
        assert!(
            matches!(
                &taken[..],
                [ToView::Running(false), ToView::Held(h), ToView::Start(_), ..] if h.front == other
            ),
            "named at a later start: {taken:?}"
        );

        hub.retire(later);
        let stopped = hub.attach(wake).take();
        assert!(
            !stopped.iter().any(|m| matches!(m, ToView::Held(_))),
            "nothing runs, nothing named: {stopped:?}"
        );
    }

    /// A switch the facade took is what a view attached afterwards is told
    /// is in front, not the identity the start named; one handed back --
    /// no facade takes it -- changes nothing. Mutations: `cross_front` not
    /// recording the front -- the attach is told the start's; recording it
    /// before the send is known to be taken -- the handed-back case names
    /// `other`.
    #[test]
    fn an_accepted_switch_is_what_a_later_attach_is_told() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let other = interweave_test_support::endpoint_keys::endpoint_id("other");
        let both = Held {
            held: vec![me(), other.clone()],
            front: me(),
        };
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, both.clone());
        assert!(hub.cross(Crossing::Front(other.clone())).is_ok());
        assert_eq!(rx.try_recv().ok(), Some(ToFacade::Front(other.clone())));
        let told = |hub: &Hub| {
            hub.attach(Arc::clone(&wake))
                .take()
                .into_iter()
                .find_map(|m| match m {
                    ToView::Held(h) => Some(h),
                    _ => None,
                })
        };
        assert_eq!(
            told(&hub),
            Some(Held {
                front: other.clone(),
                ..both.clone()
            }),
            "the switched front, the held list as it was"
        );

        hub.retire(g);
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, both.clone());
        drop(rx);
        assert!(
            hub.cross(Crossing::Front(other)).is_err(),
            "handed back: the facade's receiver is gone"
        );
        assert_eq!(
            told(&hub),
            Some(both),
            "a handed-back switch changes nothing"
        );
        hub.retire(g);
    }

    /// Rows for the identities `names`, the first first.
    fn rows(names: &[&str]) -> Vec<HeldIdentity> {
        names
            .iter()
            .enumerate()
            .map(|(i, name)| HeldIdentity {
                key: interweave_human_ui_model::IdentityKey::new(*name),
                card_name: None,
                card_saved: false,
                alias: (*name).to_owned(),
                state: interweave_human_ui_model::IdentityState::Ready,
                is_first: i == 0,
                is_default: false,
                unread: 0,
                not_sent: false,
                key_problem: None,
            })
            .collect()
    }

    fn identities_in(taken: &[ToView]) -> Vec<Vec<HeldIdentity>> {
        taken
            .iter()
            .filter_map(|m| match m {
                ToView::Identities(rows) => Some(rows.clone()),
                _ => None,
            })
            .collect()
    }

    /// The identities a facade tells reach the view attached, and a view
    /// that attaches later is told the last told, after the running
    /// state; a retired facade's are refused and a stop forgets them, and
    /// a later start's facade tells its own. Mutations: `attach` not
    /// sending the kept list -- the late view hears none; `identities`
    /// not keeping it -- the same; the generation not checked -- the
    /// retired facade's reach the view; `say_running` not forgetting them
    /// -- the view attached after the stop hears them.
    #[test]
    fn a_view_attached_late_is_told_the_identities_last_told() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        let mut early = hub.attach(Arc::clone(&wake));
        let _ = early.take();
        hub.identities(g, rows(&["a"]));
        hub.identities(g, rows(&["a", "b"]));
        assert_eq!(
            identities_in(&early.take()),
            [rows(&["a"]), rows(&["a", "b"])],
            "each told to the view attached"
        );

        let taken = hub.attach(Arc::clone(&wake)).take();
        assert_eq!(identities_in(&taken), [rows(&["a", "b"])], "the last told");
        let running = taken
            .iter()
            .position(|m| matches!(m, ToView::Running(true)))
            .expect("running");
        let told = taken
            .iter()
            .position(|m| matches!(m, ToView::Identities(_)))
            .expect("told");
        assert!(running < told, "after the running state: {taken:?}");

        hub.retire(g);
        let mut after_stop = hub.attach(Arc::clone(&wake));
        hub.identities(g, rows(&["late"]));
        assert!(
            identities_in(&after_stop.take()).is_empty(),
            "a stop forgets them and a retired facade's are refused"
        );
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let later = hub.started(commands, held());
        hub.identities(later, rows(&["c"]));
        assert_eq!(identities_in(&after_stop.take()), [rows(&["c"])]);
    }

    /// An add act crosses in the order sent among commands and switches,
    /// and is handed back once no facade takes it. Mutation: `Hub::add`
    /// sending another act than it was given -- the first assert fails.
    #[test]
    fn an_add_act_reaches_the_facade_in_the_order_sent_and_none_once_nothing_runs() {
        let hub = Hub::new();
        assert_eq!(
            hub.add(AddAct::Opened),
            Err(AddAct::Opened),
            "no facade runs"
        );
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        assert_eq!(hub.add(AddAct::Opened), Ok(()));
        assert!(hub.cross(Crossing::Front(me())).is_ok());
        assert_eq!(hub.add(AddAct::Left), Ok(()));
        let stamp = std::time::Instant::now();
        let mut order = Vec::new();
        while let Ok(message) = rx.try_recv() {
            order.push(message.stamped_as(stamp));
        }
        assert_eq!(
            order,
            vec![
                ToFacade::Command {
                    identity: None,
                    command: Command::Reopen,
                    asked: stamp,
                },
                ToFacade::Add(AddAct::Opened),
                ToFacade::Front(me()),
                ToFacade::Add(AddAct::Left),
            ]
        );
        hub.retire(g);
        assert_eq!(hub.add(AddAct::ListOpened), Err(AddAct::ListOpened));
    }

    /// An identity held while the facade runs is in what a view attached
    /// later is told, and the view attached already hears it as
    /// `HeldMore`; a retired facade's is refused. Mutations: `held_more`
    /// not growing the slot's list -- the late view's `Held` lacks it;
    /// not checking the generation -- the retired facade's reaches the
    /// view. The late view's `HeldMore` assert holds `attach` to telling
    /// no `HeldMore` of its own; it says nothing of an attach inside
    /// `held_more`'s lock hold, which the method's doc names untested.
    #[test]
    fn a_view_attached_after_a_create_is_told_the_new_identity_held() {
        let hub = Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        let mut early = hub.attach(Arc::new(|| {}));
        let _ = early.take();
        let other = interweave_test_support::endpoint_keys::endpoint_id("created");
        hub.held_more(g, vec![other.clone()]);
        hub.held_more(g, vec![other.clone()]);
        let heard = early.take();
        assert!(
            matches!(&heard[..], [ToView::HeldMore(m), ToView::HeldMore(_)] if *m == [other.clone()]),
            "{heard:?}"
        );
        let mut late = hub.attach(Arc::new(|| {}));
        let told = late.take();
        assert!(
            matches!(&told[0], ToView::Held(h) if h.held == [me(), other.clone()] && h.front == me()),
            "named once, front unchanged: {told:?}"
        );
        assert!(
            !told.iter().any(|t| matches!(t, ToView::HeldMore(_))),
            "a late view is told them in its list and not again: {told:?}"
        );
        hub.retire(g);
        let again = hub.started(tokio::sync::mpsc::unbounded_channel().0, held());
        hub.held_more(
            g,
            vec![interweave_test_support::endpoint_keys::endpoint_id("stale")],
        );
        let mut view = hub.attach(Arc::new(|| {}));
        assert!(
            matches!(&view.take()[0], ToView::Held(h) if h.held == [me()]),
            "a retired facade's identity is not told (generation {again})"
        );
    }

    fn adds_in(taken: &[ToView]) -> Vec<AddTold> {
        taken
            .iter()
            .filter_map(|t| match t {
                ToView::Add(told) => Some(told.clone()),
                _ => None,
            })
            .collect()
    }

    /// An add told while no view is attached is handed to the view that
    /// attaches next, in the order told, once; one told to an attached
    /// view is not kept; what waits is bounded and a retired facade's is
    /// not the next one's. Mutations: `add_told` keeping nothing -- the
    /// first assert fails; `attach` not replaying them -- the first
    /// assert fails; not clearing on replay -- the second attach assert
    /// fails; no bound -- the length assert fails; the bound dropping
    /// the newest -- the first-entry assert fails; `say_running` not
    /// clearing them -- the last assert fails.
    #[test]
    fn add_told_kept_with_no_viewer_is_handed_to_the_next_view_once() {
        let hub = Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        hub.add_told(g, AddTold::Offered);
        hub.add_told(g, AddTold::WaitsSeed);
        let mut first = hub.attach(Arc::new(|| {}));
        assert_eq!(
            adds_in(&first.take()),
            [AddTold::Offered, AddTold::WaitsSeed],
            "told once, in order"
        );
        let mut second = hub.attach(Arc::new(|| {}));
        assert!(adds_in(&second.take()).is_empty(), "not told again");
        hub.add_told(g, AddTold::NoSeed);
        assert_eq!(adds_in(&second.take()), [AddTold::NoSeed], "told live");
        let mut third = hub.attach(Arc::new(|| {}));
        assert!(adds_in(&third.take()).is_empty(), "a live told is not kept");

        drop(third);
        hub.add_told(g, AddTold::Offered);
        for _ in 0..ADD_TOLD_CAP {
            hub.add_told(g, AddTold::NotStarted);
        }
        hub.add_told(g, AddTold::WaitsSeed);
        let mut late = hub.attach(Arc::new(|| {}));
        let kept = adds_in(&late.take());
        assert_eq!(kept.len(), ADD_TOLD_CAP, "bounded");
        assert_eq!(kept[0], AddTold::NotStarted, "the oldest went");
        assert_eq!(kept.last(), Some(&AddTold::WaitsSeed), "the newest stayed");

        drop(late);
        hub.add_told(g, AddTold::Offered);
        hub.retire(g);
        let (commands, _rx2) = tokio::sync::mpsc::unbounded_channel();
        hub.started(commands, held());
        let mut after = hub.attach(Arc::new(|| {}));
        assert!(
            adds_in(&after.take()).is_empty(),
            "a retired facade's told is not the next one's"
        );
    }

    fn identity_tolds_in(taken: &[ToView]) -> Vec<IdentityTold> {
        taken
            .iter()
            .filter_map(|t| match t {
                ToView::Identity(told) => Some(told.clone()),
                _ => None,
            })
            .collect()
    }

    fn counted(count: u64) -> IdentityTold {
        IdentityTold::RemoveCount {
            identity: me(),
            count,
        }
    }

    /// An identity act crosses in the order sent among commands, switches
    /// and add acts, carrying the act it was given, and is handed back
    /// whole once no facade takes it; one handed back is not carried into
    /// a facade that starts later, as a Create is not. Mutation (as
    /// run): `Hub::identity_act` answering `Ok` for an act no facade took
    /// -- the first assert fails.
    #[test]
    fn an_identity_act_with_no_facade_is_handed_back_and_not_carried_into_a_later_one() {
        let hub = Hub::new();
        assert_eq!(
            hub.identity_act(IdentityAct::Remove(me())),
            Err(IdentityAct::Remove(me())),
            "no facade runs"
        );
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        assert_eq!(hub.identity_act(IdentityAct::RemoveAsked(me())), Ok(()));
        assert_eq!(hub.add(AddAct::Opened), Ok(()));
        assert_eq!(hub.identity_act(IdentityAct::MakeDefault(me())), Ok(()));
        // The stamp is the clock's, so the order is read without it.
        let mut shape = Vec::new();
        while let Ok(message) = rx.try_recv() {
            shape.push(match message {
                ToFacade::Command { .. } => "command".to_owned(),
                ToFacade::Add(_) => "add".to_owned(),
                ToFacade::Front(_) => "front".to_owned(),
                ToFacade::Identity { act, .. } => format!("{act:?}"),
                ToFacade::MoveRace { .. } => "move race".to_owned(),
            });
        }
        assert_eq!(
            shape,
            [
                "command".to_owned(),
                format!("{:?}", IdentityAct::RemoveAsked(me())),
                "add".to_owned(),
                format!("{:?}", IdentityAct::MakeDefault(me())),
            ]
        );
        hub.retire(g);
        assert_eq!(
            hub.identity_act(IdentityAct::Remove(me())),
            Err(IdentityAct::Remove(me())),
            "the facade is retired"
        );
        let (later, mut later_rx) = tokio::sync::mpsc::unbounded_channel();
        hub.started(later, held());
        assert!(
            later_rx.try_recv().is_err(),
            "an act handed back is not carried into the next facade"
        );
    }

    /// An identity told while no view is attached is handed to the view
    /// that attaches next, in the order told, once; one told to an
    /// attached view is not kept; what waits is bounded, the oldest going;
    /// a retired facade's is not the next one's, and a facade no longer
    /// the hub's tells nothing. Mutations (as run): no bound -- the
    /// "bounded" assert fails; `say_running` not clearing them -- the
    /// retired-facade assert fails; `identity_told` not asking the
    /// generation -- the retired-facade assert fails.
    #[test]
    fn identity_told_kept_with_no_viewer_is_handed_to_the_next_view_once() {
        let hub = Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        hub.identity_told(g, counted(1));
        hub.identity_told(g, counted(2));
        let mut first = hub.attach(Arc::new(|| {}));
        assert_eq!(
            identity_tolds_in(&first.take()),
            [counted(1), counted(2)],
            "told once, in order"
        );
        let mut second = hub.attach(Arc::new(|| {}));
        assert!(
            identity_tolds_in(&second.take()).is_empty(),
            "not told again"
        );
        hub.identity_told(g, counted(3));
        assert_eq!(
            identity_tolds_in(&second.take()),
            [counted(3)],
            "told live, in order with the rest"
        );
        let mut third = hub.attach(Arc::new(|| {}));
        assert!(
            identity_tolds_in(&third.take()).is_empty(),
            "a live told is not kept"
        );

        drop(third);
        for count in 0..=u64::try_from(IDENTITY_TOLD_CAP).expect("small") {
            hub.identity_told(g, counted(count));
        }
        let mut late = hub.attach(Arc::new(|| {}));
        let kept = identity_tolds_in(&late.take());
        assert_eq!(kept.len(), IDENTITY_TOLD_CAP, "bounded");
        assert_eq!(kept[0], counted(1), "the oldest went");
        assert_eq!(
            kept.last(),
            Some(&counted(u64::try_from(IDENTITY_TOLD_CAP).expect("small"))),
            "the newest stayed"
        );

        drop(late);
        hub.identity_told(g, counted(7));
        hub.retire(g);
        let (commands, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let next = hub.started(commands, held());
        hub.identity_told(g, counted(8));
        let mut after = hub.attach(Arc::new(|| {}));
        assert!(
            identity_tolds_in(&after.take()).is_empty(),
            "a retired facade's told is not the next one's"
        );
        drop(after);
        hub.identity_told(next, counted(9));
        hub.identity_told(g, counted(10));
        let mut last = hub.attach(Arc::new(|| {}));
        assert_eq!(
            identity_tolds_in(&last.take()),
            [counted(9)],
            "only the current generation's"
        );
    }

    /// What the model side sends across reaches the facade naming the
    /// identity it is for, a command or a switch, in the order sent; with
    /// no facade it is handed back whole. Mutations: `cross` sending the
    /// command as `None`, or dropping the switch.
    #[test]
    fn a_crossing_reaches_the_facade_naming_its_identity() {
        let hub = Hub::new();
        let command = Crossing::Command {
            identity: me(),
            command: Command::Reopen,
        };
        assert_eq!(hub.cross(command.clone()), Err(command.clone()));
        assert_eq!(hub.cross(Crossing::Front(me())), Err(Crossing::Front(me())));
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        hub.started(commands, held());
        assert!(hub.cross(command).is_ok());
        assert!(hub.cross(Crossing::Front(me())).is_ok());
        let stamp = std::time::Instant::now();
        assert_eq!(
            rx.try_recv().ok().map(|m| m.stamped_as(stamp)),
            Some(ToFacade::Command {
                identity: Some(me()),
                command: Command::Reopen,
                asked: stamp,
            })
        );
        assert_eq!(rx.try_recv().ok(), Some(ToFacade::Front(me())));
    }

    /// The unlock note's section 4: the P-up line seen is kept for its
    /// start, said to a view attached again in that start, and forgotten
    /// by the next start's facts.
    #[test]
    fn a_seen_p_up_line_outlives_an_attach_and_not_a_start() {
        use interweave_human_ui_model::{KeyUnlock, UnlockFacts};
        let facts = Some(UnlockFacts {
            in_force: KeyUnlock::BackgroundCompatible,
            configured: Some(KeyUnlock::UserPresence),
            pending: None,
            restart_needs_unlock: Some(false),
        });
        let unlock = |link: &mut ViewLink| {
            link.take().into_iter().find_map(|m| match m {
                ToView::Unlock(said) => Some(said),
                _ => None,
            })
        };
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(Arc::clone(&wake));
        assert_eq!(unlock(&mut link), None, "nothing said before a start");
        hub.set_unlock(facts, 1);
        assert_eq!(
            unlock(&mut link),
            Some(UnlockSaid {
                facts,
                start: 1,
                seen: false
            })
        );
        hub.unlock_line_seen(0);
        assert_eq!(
            unlock(&mut link),
            None,
            "another start's seen is not this one's"
        );
        hub.unlock_line_seen(1);
        assert_eq!(
            unlock(&mut link).map(|s| s.seen),
            Some(true),
            "said back to the view"
        );
        let mut again = hub.attach(Arc::clone(&wake));
        assert_eq!(
            unlock(&mut again).map(|s| s.seen),
            Some(true),
            "an Activity made again in the start"
        );
        hub.set_unlock(facts, 1);
        assert_eq!(
            unlock(&mut again),
            None,
            "the same start said again changes nothing"
        );
        hub.set_unlock(facts, 2);
        assert_eq!(
            unlock(&mut again),
            Some(UnlockSaid {
                facts,
                start: 2,
                seen: false
            }),
            "the next start owes the notice again"
        );
    }

    #[test]
    fn one_wake_per_take_however_many_messages_wait() {
        let hub = Hub::new();
        let (woken, wake) = counting();
        let mut link = hub.attach(wake);
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        assert_eq!(
            woken.load(Ordering::SeqCst),
            1,
            "Running(false), then nothing taken"
        );
        let _ = link.take();
        hub.update(g, &me(), Update::Diagnostics(Diagnostics::default()));
        hub.update(g, &me(), Update::Diagnostics(Diagnostics::default()));
        assert_eq!(woken.load(Ordering::SeqCst), 2, "one wake for both");
    }

    #[test]
    fn a_view_that_falls_behind_is_detached_and_told() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        hub.listed(g, hub.wants_listing(g).unwrap_or(0), [listed()]);
        // Running(false), Running(true) and the listing are queued already.
        for _ in 0..TO_VIEW {
            hub.update(g, &me(), Update::Diagnostics(Diagnostics::default()));
        }
        let taken = link.take();
        assert_eq!(taken.len(), TO_VIEW, "the queue held exactly its bound");
        assert!(link.lost(), "and the view was dropped, not waited for");
        assert!(hub.wants_listing(g).is_none(), "no viewer remains");
    }

    #[test]
    fn a_view_hears_a_change_of_network_access_once_and_a_later_view_hears_it_too() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let _ = link.take();
        hub.set_network_access(false);
        hub.set_network_access(false);
        assert!(
            matches!(link.take()[..], [ToView::NetworkAccess(false)]),
            "said once, at the change"
        );
        let (_, wake) = counting();
        let mut later = hub.attach(wake);
        assert!(matches!(
            later.take()[..],
            [
                ToView::Running(false),
                ToView::NetworkAccess(false),
                ToView::AuthenticationNeeded(false)
            ]
        ));
    }

    /// The person's authentication, needed or not, is said at the change
    /// and to every later view, as access is.
    #[test]
    fn a_view_hears_that_authentication_is_needed_once_and_a_later_view_hears_it_too() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let _ = link.take();
        hub.set_authentication_needed(true);
        hub.set_authentication_needed(true);
        assert!(
            matches!(link.take()[..], [ToView::AuthenticationNeeded(true)]),
            "said once, at the change"
        );
        let (_, wake) = counting();
        let mut later = hub.attach(wake);
        assert!(matches!(
            later.take()[..],
            [
                ToView::Running(false),
                ToView::NetworkAccess(true),
                ToView::AuthenticationNeeded(true)
            ]
        ));
    }

    #[test]
    fn a_second_view_replaces_the_first() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut first = hub.attach(Arc::clone(&wake));
        let mut second = hub.attach(wake);
        let _ = first.take();
        assert!(first.lost());
        assert!(matches!(
            second.take()[..],
            [
                ToView::Running(false),
                ToView::NetworkAccess(true),
                ToView::AuthenticationNeeded(false)
            ]
        ));
        assert!(!second.lost());
    }

    fn arrival() -> Update {
        use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
        use interweave_human_client_api::{Origin, Received};
        let peer = interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id");
        Update::Received(Received {
            row: interweave_human_core::RowId::from_stored(1),
            origin: Origin::Direct {
                peer,
                endpoint: interweave_test_support::endpoint_keys::endpoint_id("human"),
            },
            envelope: HumanChatV2 {
                v: 2,
                kind: MessageKind::Text,
                app_message_id: format!("{:032x}", 1),
                text: "hello".to_owned(),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: 1,
        })
    }

    /// human-client-android.md, "Notifications": an arrival no focused
    /// window reads asks a notice; one a focused window reads does not;
    /// and focus withdraws what waited (review F4).
    #[test]
    fn an_arrival_asks_a_notice_only_while_no_window_has_focus() {
        let now = std::time::Duration::ZERO;
        let hub = Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        std::mem::forget(rx);
        hub.started(commands, held());
        // Generation 0 is no facade's, as a retired one is not the hub's:
        // the notice counts the committed row all the same.
        hub.update(0, &me(), arrival());
        assert_eq!(
            hub.notices().wait_change(now),
            Some(vec![(me().as_str().to_owned(), 1)]),
            "unfocused: noticed"
        );

        hub.set_focused(true);
        assert_eq!(
            hub.notices().wait_change(now),
            Some(Vec::new()),
            "focus withdraws it"
        );
        hub.update(0, &me(), arrival());
        assert_eq!(hub.notices().wait_change(now), None, "focused: read there");

        hub.set_focused(false);
        hub.update(0, &me(), Update::Diagnostics(Diagnostics::default()));
        assert_eq!(
            hub.notices().wait_change(now),
            None,
            "the control: an update that is no arrival asks nothing"
        );
    }

    fn other() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("second")
    }

    /// A hub whose facade holds `me()` in front and `other()` behind.
    fn two_held() -> (Hub, u64) {
        let hub = Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        // The facade's receiving end stays open for the hub's life.
        std::mem::forget(rx);
        let generation = hub.started(
            commands,
            Held {
                held: vec![me(), other()],
                front: me(),
            },
        );
        (hub, generation)
    }

    /// What a [`ToView::HeldAt`] tells, with the count it carries.
    fn held_at(message: ToView) -> Option<Held> {
        match message {
            ToView::HeldAt(held, _) => Some(held),
            _ => None,
        }
    }

    fn waiting(hub: &Hub) -> Vec<(String, u32)> {
        hub.notices()
            .wait_change(std::time::Duration::ZERO)
            .unwrap_or_default()
    }

    /// Identities §9: one notification per identity with news. A window
    /// with focus reads the identity in front and no other: its notice
    /// goes and the others stay. Mutation: `set_focused` clearing every
    /// identity fails it.
    #[test]
    fn focus_withdraws_the_front_identitys_notice_alone() {
        let (hub, g) = two_held();
        hub.update(g, &me(), arrival());
        hub.update(g, &other(), arrival());
        hub.update(g, &other(), arrival());
        let _ = waiting(&hub);
        hub.set_focused(true);
        assert_eq!(waiting(&hub), vec![(other().as_str().to_owned(), 2)]);
    }

    /// The debug build's arrival hook counts as a received update does:
    /// read in a focused window showing its identity, a notice for the
    /// identity behind. Mutation: `arrival_hook` calling
    /// `notices.received` directly, past `count_arrival`, fails the first
    /// assertion.
    #[test]
    fn the_arrival_hook_counts_as_a_received_update_counts() {
        let (hub, _) = two_held();
        hub.set_focused(true);
        assert_eq!(hub.arrival_hook(&me()), ArrivalHook::ReadInWindow);
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
        assert_eq!(hub.arrival_hook(&other()), ArrivalHook::Counted);
        assert_eq!(waiting(&hub), vec![(other().as_str().to_owned(), 1)]);
    }

    /// A key no held identity has counts nothing, and says so. Mutation:
    /// `arrival_hook` without the held test fails it (the outcome would
    /// be `Counted` and the notices would change).
    #[test]
    fn the_arrival_hook_counts_nothing_for_an_identity_not_held() {
        let (hub, _) = two_held();
        assert_eq!(hub.arrival_hook(&third()), ArrivalHook::NotHeld);
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
        let bare = Hub::new();
        assert_eq!(bare.arrival_hook(&me()), ArrivalHook::NotHeld, "no facade");
        assert_eq!(bare.notices().wait_change(std::time::Duration::ZERO), None);
    }

    /// A focused window shows the identity in front, so an arrival for
    /// another is not read there. Mutation: `read_here` without the
    /// front test fails it.
    #[test]
    fn an_arrival_for_another_identity_is_noticed_while_the_window_has_focus() {
        let (hub, g) = two_held();
        hub.set_focused(true);
        hub.update(g, &me(), arrival());
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
        hub.update(g, &other(), arrival());
        assert_eq!(waiting(&hub), vec![(other().as_str().to_owned(), 1)]);
    }

    /// Switching, with the window focused, reads the new front's waiting
    /// messages there. Mutation: the clear in `cross_front` removed
    /// fails it.
    #[test]
    fn a_switch_under_focus_withdraws_the_new_fronts_notice() {
        let (hub, g) = two_held();
        hub.set_focused(true);
        hub.update(g, &other(), arrival());
        let _ = waiting(&hub);
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        assert_eq!(waiting(&hub), Vec::new(), "withdrawn");
        hub.update(g, &me(), arrival());
        assert_eq!(
            waiting(&hub),
            vec![(me().as_str().to_owned(), 1)],
            "the old front is now another identity"
        );
    }

    /// A plan alerts only for a new message: the plan an arrival asks
    /// does, and a rename's refresh, the clear of one identity while
    /// another waits, a Remove done and a leaving do not. Mutations:
    /// `alert` always true fails the quiet asserts; `alert` always false
    /// fails the arrival's and the encoded `1`.
    #[test]
    fn only_a_plan_after_an_arrival_alerts() {
        use interweave_human_ui_model::RemoveEnding;
        let (hub, g) = two_held();
        let now = std::time::Duration::ZERO;
        hub.identities(g, vec![named(&me(), "Ann"), named(&other(), "Bo")]);
        hub.update(g, &me(), arrival());
        hub.update(g, &other(), arrival());
        let arrived = hub.wait_notice_plan(now).expect("changed");
        assert!(arrived.alert, "an arrival alerts");
        assert!(arrived.encode().starts_with("P\tNew messages\t1\n"));

        hub.identities(g, vec![named(&me(), "Ann"), named(&other(), "Bea")]);
        assert!(!hub.wait_notice_plan(now).expect("posted").alert, "refresh");

        hub.set_focused(true);
        let cleared = hub.wait_notice_plan(now).expect("one cleared");
        assert_eq!(cleared.items.len(), 1, "the other still waits");
        assert!(!cleared.alert, "a clear");
        hub.set_focused(false);

        hub.update(g, &me(), arrival());
        assert!(hub.wait_notice_plan(now).expect("again").alert);
        hub.identity_told(
            g,
            IdentityTold::RemoveEnded {
                identity: other(),
                ending: RemoveEnding::Done,
            },
        );
        assert!(
            !hub.wait_notice_plan(now).expect("removed").alert,
            "a Remove done"
        );
        hub.update(g, &me(), arrival());
        let _ = hub.wait_notice_plan(now);
        hub.identity_told(g, IdentityTold::Left(me()));
        assert!(!hub.wait_notice_plan(now).expect("left").alert, "a leaving");
    }

    /// A Remove done of the front moves the front with no switch the view
    /// started: the roster's front and list then replace the hub's. An
    /// arrival for the new front under focus posts nothing, one for the
    /// removed identity's place is not read there, the new front's waiting
    /// notice is read at once, and a view attached after is told the list
    /// without the removed identity. Mutations: `held_now` not replacing
    /// `slot.held` fails the arrival, the later-attach and the list
    /// asserts; its `clear_identity` removed fails "read at once".
    #[test]
    fn a_front_the_roster_moved_is_what_the_notices_read() {
        let (hub, g) = two_held();
        hub.set_focused(true);
        hub.update(g, &other(), arrival());
        assert_eq!(waiting(&hub), vec![(other().as_str().to_owned(), 1)]);
        hub.held_now(
            g,
            Held {
                held: vec![other()],
                front: other(),
            },
        );
        assert_eq!(
            hub.notices().wait_change(std::time::Duration::ZERO),
            Some(Vec::new()),
            "the new front is read at once"
        );
        hub.update(g, &other(), arrival());
        assert_eq!(
            hub.notices().wait_change(std::time::Duration::ZERO),
            None,
            "an arrival for the new front under focus is read there"
        );
        let mut late = hub.attach(Arc::new(|| {}));
        assert!(
            matches!(&late.take()[0], ToView::Held(h) if h.held == [other()] && h.front == other()),
            "a view attached after is not named the removed identity"
        );
    }

    /// The same for a Left of the front under `.cleaning()`, which the
    /// roster tells as a held list and front alone. Mutation: `held_now`
    /// not telling the attached view `HeldAt` fails the told assert.
    #[test]
    fn a_front_the_roster_moved_is_told_to_the_attached_view() {
        let (hub, g) = two_held();
        let mut view = hub.attach(Arc::new(|| {}));
        let _ = view.take();
        let now = Held {
            held: vec![other()],
            front: other(),
        };
        hub.held_now(g, now.clone());
        hub.held_now(g, now.clone());
        let told: Vec<_> = view.take().into_iter().filter_map(held_at).collect();
        assert_eq!(told, vec![now], "once, replacing the view side's copy");
        hub.held_now(
            g + 1,
            Held {
                held: vec![me()],
                front: me(),
            },
        );
        assert!(view.take().is_empty(), "a retired facade's is refused");
    }

    /// A relay's first answer is the plan as the counts are now, changed
    /// or not: none counted is an empty plan that withdraws every notice
    /// a process left, counts waiting are posted again, and neither
    /// alerts nor takes the change a later wait answers. Mutations:
    /// `notice_plan_now` reading the plan only after a change (through
    /// `wait_notice_plan`, an empty plan when nothing changed) and setting
    /// `alert` from the arrival (`plan_of(.., true)`) both fail the
    /// "posted again, not alerted" assert; `counts_now` taking the change
    /// flag fails "kept for the wait".
    #[test]
    fn the_plan_now_is_answered_unchanged_and_never_alerts() {
        let (hub, g) = two_held();
        let empty = hub.notice_plan_now();
        assert!(empty.items.is_empty() && empty.summary.is_none());
        assert!(!empty.alert);
        hub.update(g, &other(), arrival());
        let live = hub.notice_plan_now();
        assert_eq!(live.items.len(), 1, "counts waiting are planned");
        assert!(!live.alert, "posted again, not alerted");
        let waited = hub
            .wait_notice_plan(std::time::Duration::ZERO)
            .expect("kept for the wait");
        assert!(waited.alert, "the arrival still alerts once");
        assert_eq!(
            hub.notice_plan_now().items.len(),
            1,
            "answered again with no change"
        );
    }

    /// A relay superseded by a newer one takes no change. Mutation:
    /// `wait_notice_plan_for` through the relay-less wait fails it.
    #[test]
    fn an_older_relay_leaves_the_change_to_the_newer() {
        let (hub, g) = two_held();
        let old = hub.begin_notice_relay();
        let new = hub.begin_notice_relay();
        assert!(!hub.notice_relay_current(old) && hub.notice_relay_current(new));
        hub.update(g, &other(), arrival());
        let zero = std::time::Duration::ZERO;
        assert!(hub.wait_notice_plan_for(old, zero).is_none());
        assert!(hub.wait_notice_plan_for(new, zero).is_some());
    }

    fn third() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("third")
    }

    /// A hub whose facade holds `me()`, `other()` and `third()`, `me()` in
    /// front, with a view attached whose start messages are taken.
    fn three_held() -> (Hub, u64, ViewLink) {
        let hub = Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        std::mem::forget(rx);
        let generation = hub.started(
            commands,
            Held {
                held: vec![me(), other(), third()],
                front: me(),
            },
        );
        let mut view = hub.attach(Arc::new(|| {}));
        let _ = view.take();
        (hub, generation, view)
    }

    /// The roster moved its front itself (`me()` removed, `third()` in
    /// front) while a switch to `other()` was accepted and not carried: the
    /// hub's front stays the switch's target, the list is the roster's,
    /// and a view attached meanwhile is named the target. Once the switch
    /// is carried and the roster agrees, nothing more is told. Mutation:
    /// `held_now` applying the roster's front while a switch is pending
    /// tells `third()` and fails the first assert.
    #[test]
    fn a_roster_front_move_while_a_switch_waits_keeps_the_switch_target() {
        let (hub, g, mut view) = three_held();
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        hub.held_now(
            g,
            Held {
                held: vec![other(), third()],
                front: third(),
            },
        );
        let told: Vec<_> = view.take().into_iter().filter_map(held_at).collect();
        assert_eq!(
            told,
            vec![Held {
                held: vec![other(), third()],
                front: other()
            }],
            "the list is the roster's, the front the switch's"
        );
        let mut late = hub.attach(Arc::new(|| {}));
        assert!(
            matches!(&late.take()[0], ToView::Held(h) if h.front == other()),
            "a view attached meanwhile is named the target"
        );
        let mut view = late;
        hub.front_carried(
            g,
            Held {
                held: vec![other(), third()],
                front: other(),
            },
        );
        assert!(view.take().is_empty(), "carried and agreed: nothing told");
        assert_eq!(hub.front(), Some(other()));
    }

    /// The switch's target left the roster's list before the switch was
    /// carried: the hub takes the roster's front at once, with the switch
    /// still pending. Mutation: `held_now` keeping the hub's front when it
    /// is not in the list (dropping `&& now.held.contains(&held.front)`)
    /// tells `HeldAt` naming the dropped `other()` as the front, and the
    /// `assert_eq!` on what was told fails on that content.
    #[test]
    fn a_switch_target_the_roster_dropped_is_replaced_at_once() {
        let (hub, g, mut view) = three_held();
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        hub.held_now(
            g,
            Held {
                held: vec![third()],
                front: third(),
            },
        );
        let told: Vec<_> = view.take().into_iter().filter_map(held_at).collect();
        assert_eq!(
            told,
            vec![Held {
                held: vec![third()],
                front: third()
            }]
        );
        assert_eq!(hub.front(), Some(third()));
    }

    /// A switch the roster turned down (`Unchanged`) is taken back when
    /// it is carried. Mutation: `front_carried` not applying the roster's
    /// front (the `apply_roster` call under `switches_pending == 0`) leaves
    /// the hub on `other()` and fails the first front assert after the
    /// carry.
    #[test]
    fn a_switch_the_roster_turned_down_is_taken_back_when_carried() {
        let (hub, g, mut view) = three_held();
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        assert_eq!(hub.front(), Some(other()));
        hub.front_carried(g, held_of(me()));
        assert_eq!(hub.front(), Some(me()));
        let told: Vec<_> = view.take().into_iter().filter_map(held_at).collect();
        assert_eq!(told, vec![held_of(me())]);
    }

    fn held_of(front: EndpointId) -> Held {
        Held {
            held: vec![me(), other(), third()],
            front,
        }
    }

    /// Only the last of several pending switches reconciles: a carry with
    /// another still waiting leaves the hub's front. Mutation:
    /// `front_carried` applying at every carry fails the first assert.
    #[test]
    fn the_front_is_reconciled_when_the_last_pending_switch_is_carried() {
        let (hub, g, _view) = three_held();
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        assert!(hub.cross(Crossing::Front(third())).is_ok());
        hub.front_carried(g, held_of(other()));
        assert_eq!(hub.front(), Some(third()), "one still waits");
        hub.front_carried(g, held_of(third()));
        assert_eq!(hub.front(), Some(third()));
    }

    /// A switch handed back counts for nothing: with no facade taking it,
    /// the roster's front is the hub's, whether the facade took its
    /// commands away (`withdraw`, no sender) or dropped its receiver (a
    /// sender whose `send` hands the command back). Mutation: counting the
    /// switch just before `sender.send` in `cross_front`, not after it
    /// succeeded, fails the "receiver dropped: sent back" assert; the
    /// withdraw case, which returns before any count, does not reach it.
    #[test]
    fn a_switch_handed_back_is_not_pending() {
        let (hub, g, _view) = three_held();
        hub.withdraw(g);
        assert!(hub.cross(Crossing::Front(other())).is_err());
        hub.held_now(g, held_of(third()));
        assert_eq!(hub.front(), Some(third()), "withdrawn: no sender");

        let hub = Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held_of(me()));
        drop(rx);
        assert!(hub.cross(Crossing::Front(other())).is_err());
        hub.held_now(g, held_of(third()));
        assert_eq!(hub.front(), Some(third()), "receiver dropped: sent back");
    }

    /// A facade started with a switch of the one before still pending
    /// (replaced with no retire between) starts from none pending: the
    /// roster's front is the hub's, and a switch of the new facade is the
    /// only one a carry counts down. The switch numbers go on across the
    /// start. Mutations: removing `slot.switches_pending = 0` in
    /// `say_running` fails the first front assert ("no switch of the new
    /// one"); resetting `switch_seq` to 0 there fails the "numbers go on"
    /// assert; `front_carried` not applying the roster's front fails the
    /// last assert.
    #[test]
    fn a_new_facade_starts_with_no_switch_pending_and_the_numbers_go_on() {
        let (hub, old, _view) = three_held();
        let first = hub.cross(Crossing::Front(other())).expect("accepted");
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        std::mem::forget(rx);
        let new = hub.started(commands, held_of(me()));
        hub.held_now(new, held_of(third()));
        assert_eq!(hub.front(), Some(third()), "no switch of the new one");
        let second = hub.cross(Crossing::Front(other())).expect("accepted");
        assert!(second > first, "numbers go on: {first} then {second}");
        hub.front_carried(new, held_of(third()));
        assert_eq!(hub.front(), Some(third()), "its one carried is the last");
        let _ = old;
    }

    /// A facade retired between a switch's accept and its carry: its late
    /// carry changes nothing, not the next facade's count. Mutation:
    /// `front_carried` not asking `current` lets the late carry count down
    /// the new facade's switch and the roster's front replaces its target:
    /// the "the late carry is refused" assert fails.
    #[test]
    fn a_retired_facades_late_carry_changes_nothing() {
        let (hub, old, _view) = three_held();
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        hub.retire(old);
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        std::mem::forget(rx);
        let new = hub.started(commands, held_of(me()));
        assert!(hub.cross(Crossing::Front(other())).is_ok());
        hub.front_carried(old, held_of(me()));
        assert_eq!(hub.front(), Some(other()), "the late carry is refused");
        hub.held_now(new, held_of(third()));
        assert_eq!(hub.front(), Some(other()), "the new switch still waits");
    }

    /// An unknown front is not every identity's (restart's gap: no facade
    /// holds identities): focus withdraws no notice. Mutation: `set_focused`
    /// clearing every identity's count fails it.
    #[test]
    fn focus_with_no_front_known_withdraws_no_notice() {
        let hub = Hub::new();
        hub.update(0, &me(), arrival());
        hub.update(0, &other(), arrival());
        let _ = waiting(&hub);
        hub.set_focused(true);
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
        hub.set_focused(false);
        hub.set_focused(true);
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
    }

    /// With no front known a focused window reads nobody's arrival.
    /// Mutation: `is_none_or` restored in `update` fails it.
    #[test]
    fn an_arrival_with_no_front_known_is_counted() {
        let hub = Hub::new();
        hub.set_focused(true);
        hub.update(0, &me(), arrival());
        assert_eq!(waiting(&hub), vec![(me().as_str().to_owned(), 1)]);
    }

    /// A start under a focused window puts an identity in front of it: a
    /// count made while no front was known is read there (identities §9).
    /// Mutation: `set_held` without the focused clear fails it; `say_running`
    /// writing `slot.held` directly, not through `set_held`, fails it too.
    #[test]
    fn a_start_under_focus_withdraws_the_new_fronts_notice() {
        let hub = Hub::new();
        hub.set_focused(true);
        hub.update(0, &me(), arrival());
        assert_eq!(waiting(&hub), vec![(me().as_str().to_owned(), 1)]);
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        std::mem::forget(rx);
        let g = hub.started(commands, held());
        assert_eq!(
            hub.notices().wait_change(std::time::Duration::ZERO),
            Some(Vec::new()),
            "withdrawn by the start"
        );
        hub.update(g, &me(), arrival());
        assert_eq!(hub.notices().wait_change(std::time::Duration::ZERO), None);
    }

    /// Notice counts follow the roster's held list: a Replace's old
    /// identity is dropped from the list before `Replaced` is told, and its
    /// count goes then, with no other variant needed, and is not posted in
    /// the total; an identity a Remove left held (`UnfinishedRows`) keeps
    /// its notice. Mutations: `set_held` not retaining the held list's
    /// counts fails "the old one's count goes"; the `UnfinishedRows` ending
    /// matching in `identity_told`'s clear fails "stays".
    #[test]
    fn a_replaced_identitys_count_goes_with_the_held_list() {
        use interweave_human_ui_model::RemoveEnding;
        let (hub, g) = two_held();
        let now = std::time::Duration::ZERO;
        hub.update(g, &me(), arrival());
        hub.update(g, &other(), arrival());
        let _ = waiting(&hub);
        hub.identity_told(
            g,
            IdentityTold::RemoveEnded {
                identity: me(),
                ending: RemoveEnding::UnfinishedRows,
            },
        );
        assert_eq!(hub.notices().wait_change(now), None, "stays");
        hub.held_now(
            g,
            Held {
                held: vec![me()],
                front: me(),
            },
        );
        assert_eq!(
            waiting(&hub),
            vec![(me().as_str().to_owned(), 1)],
            "the old one's count goes"
        );
        hub.identity_told(
            g,
            IdentityTold::Replaced {
                new: me(),
                old: other(),
            },
        );
        let plan = hub.wait_notice_plan(now);
        assert_eq!(plan, None, "told after the list: nothing more to say");
        hub.update(g, &me(), arrival());
        let plan = hub.wait_notice_plan(now).expect("an arrival");
        assert_eq!(plan.items.len(), 1);
        assert_eq!(
            plan.items[0].title,
            crate::notice_plan::messages_title(2),
            "no facade has told the rows: the total is the held identity's own"
        );
    }

    fn named(identity: &EndpointId, name: &str) -> HeldIdentity {
        HeldIdentity {
            key: interweave_human_ui_model::IdentityKey::new(identity.as_str()),
            card_name: Some(name.to_owned()),
            card_saved: true,
            alias: String::new(),
            state: interweave_human_ui_model::IdentityState::Ready,
            is_first: false,
            is_default: false,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }
    }

    /// The Service posts with no window: the plan is read from what the
    /// facade told the hub, and a rename posts again. Mutation: no
    /// `refresh` in `identities` fails the second half.
    #[test]
    fn the_plan_names_the_identities_the_facade_told() {
        let (hub, g) = two_held();
        let now = std::time::Duration::ZERO;
        hub.identities(g, vec![named(&me(), "Ann"), named(&other(), "Bo")]);
        hub.update(g, &other(), arrival());
        let plan = hub.wait_notice_plan(now).expect("changed");
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].subtext.as_deref(), Some("Bo"));
        hub.identities(g, vec![named(&me(), "Ann"), named(&other(), "Bea")]);
        let again = hub.wait_notice_plan(now).expect("posted again");
        assert_eq!(again.items[0].subtext.as_deref(), Some("Bea"));
    }

    /// Identities §9: Remove of an identity removes its notification, and
    /// the summary goes with the group's last one. An identity that left
    /// does the same. Mutations: the `RemoveEnded` arm removed fails at
    /// "its count left"; the `Left` arm removed fails at "the last left";
    /// `RemoveEnded` matching any ending fails the `Refused` assert.
    #[test]
    fn a_removed_identitys_notice_goes_and_the_plan_changes_with_it() {
        use interweave_human_ui_model::RemoveEnding;
        let (hub, g) = two_held();
        let now = std::time::Duration::ZERO;
        hub.identities(g, vec![named(&me(), "Ann"), named(&other(), "Bo")]);
        hub.update(g, &me(), arrival());
        hub.update(g, &other(), arrival());
        let both = hub.wait_notice_plan(now).expect("changed");
        assert_eq!(both.items.len(), 2);

        // A Remove that changed nothing leaves the notice.
        hub.identity_told(
            g,
            IdentityTold::RemoveEnded {
                identity: other(),
                ending: RemoveEnding::Refused,
            },
        );
        assert_eq!(hub.wait_notice_plan(now), None, "nothing was removed");

        hub.identity_told(
            g,
            IdentityTold::RemoveEnded {
                identity: other(),
                ending: RemoveEnding::Done,
            },
        );
        let one = hub.wait_notice_plan(now).expect("its count left");
        assert_eq!(one.items.len(), 1);
        assert_eq!(one.items[0].identity, me().as_str());
        assert_eq!(
            one.summary.map(|s| s.with_news),
            Some(vec![me().as_str().to_owned()])
        );

        hub.identity_told(g, IdentityTold::Left(me()));
        let none = hub.wait_notice_plan(now).expect("the last left");
        assert_eq!(none, NoticePlan::default(), "the summary goes with it");
    }

    #[test]
    fn a_command_goes_nowhere_while_no_facade_runs() {
        let hub = Hub::new();
        assert_eq!(hub.command(None, Command::Reopen), Err(Command::Reopen));
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let g = hub.started(commands, held());
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        assert!(matches!(
            rx.try_recv(),
            Ok(ToFacade::Command {
                identity: None,
                command: Command::Reopen,
                ..
            })
        ));
        hub.retire(g);
        assert_eq!(hub.command(None, Command::Reopen), Err(Command::Reopen));
    }

    /// A start over an older facade that is still alive finds no form yet
    /// -- the older one may still park -- and reads the one it parked
    /// when it ended (`human-client-android.md`, a facade past its stop).
    /// Mutation (as run): `take_form` not counting the older facade as
    /// alive -- the first assert fails (`Done`, not `Waiting`).
    #[test]
    fn a_start_over_an_older_facade_waits_for_its_park() {
        use interweave_human_app_core::ParkedForm;
        let hub = Hub::new();
        let _link = showing(&hub);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.retire(old);
        assert!(matches!(hub.take_form(None), FormWait::Waiting));
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        assert!(
            matches!(hub.take_form(Some(new)), FormWait::Waiting),
            "the older facade is alive"
        );
        let (form, _answer) = ParkedForm::photo_only_for_test(4);
        hub.park_form(old, Some(form));
        assert!(
            matches!(hub.take_form(Some(new)), FormWait::Waiting),
            "its park is not its end"
        );
        hub.ended(old);
        match hub.take_form(Some(new)) {
            FormWait::Done(Some(form)) => assert_eq!(form.photo_choice(), Some(4)),
            _ => panic!("the older facade's form reaches the newer one"),
        }
        assert!(matches!(hub.take_form(Some(new)), FormWait::Done(None)));
    }

    /// A facade the hub retired takes no parked form, whatever it last
    /// read of the hub before: the form stays for the next facade. The
    /// check and the take are one step under the commands lock, so a
    /// retire between a facade's `serves` and its `take_form` leaves no
    /// window. Mutation (as run): `take_form` not refusing a generation
    /// the hub no longer serves -- the retired facade takes the form and
    /// the first assert fails.
    #[test]
    fn a_retired_facade_takes_no_parked_form() {
        use interweave_human_app_core::ParkedForm;
        let hub = Hub::new();
        let _link = showing(&hub);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        let (form, _answer) = ParkedForm::photo_only_for_test(7);
        hub.park_form(old, Some(form));
        hub.ended(old);
        hub.retire(new);
        assert!(
            matches!(hub.take_form(Some(new)), FormWait::Waiting),
            "a retired facade takes nothing"
        );
        hub.ended(new);
        match hub.take_form(None) {
            FormWait::Done(Some(form)) => assert_eq!(form.photo_choice(), Some(7)),
            _ => panic!("the form stays for the next facade"),
        }
    }

    /// An older facade that ends with no park -- it held no form, or it
    /// panicked -- releases the newer one's hold with nothing. Mutation
    /// (as run): `ended` not counting the thread out -- `Waiting` after
    /// its end.
    #[test]
    fn an_older_facade_ending_with_no_park_releases_the_hold_with_none() {
        let hub = Hub::new();
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        assert!(matches!(hub.take_form(Some(new)), FormWait::Waiting));
        hub.ended(old);
        assert!(matches!(hub.take_form(Some(new)), FormWait::Done(None)));
    }

    /// A facade's serving flag is set while the hub serves it and cleared
    /// the moment the hub retires it, whatever the facade is doing then; a
    /// newer facade's is its own, and a generation not current is handed
    /// a cleared one. Mutation: `retire` not clearing the flag -- the
    /// "cleared by the retire" assert fails.
    #[test]
    fn a_retired_generations_flag_is_cleared_and_a_new_ones_is_not() {
        let hub = Hub::new();
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        let flag = hub.serving_flag(old);
        assert!(flag.load(Ordering::SeqCst), "served");
        hub.retire(old);
        assert!(!flag.load(Ordering::SeqCst), "cleared by the retire");
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        assert!(hub.serving_flag(new).load(Ordering::SeqCst), "its own");
        assert!(!hub.serving_flag(old).load(Ordering::SeqCst), "not current");
        assert!(!flag.load(Ordering::SeqCst));
    }

    /// A park of an older generation does not replace a newer one's.
    /// Mutation (as run): `park_form` dropping the generation check -- the
    /// photo choice read is 1, not 2.
    #[test]
    fn an_older_facades_park_does_not_replace_a_newer_ones() {
        use interweave_human_app_core::ParkedForm;
        let hub = Hub::new();
        let _link = showing(&hub);
        let (older, _a) = ParkedForm::photo_only_for_test(1);
        let (newer, _b) = ParkedForm::photo_only_for_test(2);
        hub.park_form(2, Some(newer));
        hub.park_form(1, Some(older));
        match hub.take_form(None) {
            FormWait::Done(Some(form)) => assert_eq!(form.photo_choice(), Some(2)),
            _ => panic!("a form was parked"),
        }
    }

    /// A facade that ended while still held parks only the acts it
    /// deferred, and they never replace the form an older facade parks:
    /// whichever parks first, the slot holds the older facade's form and
    /// the acts after it, and the acts of two held facades are in
    /// generation order whichever arrived first. Mutations (as run):
    /// `park_form` writing a held facade's park over the form -- the
    /// photo choice is gone in the first case; joining the acts in
    /// arrival order -- the last case reads `[Left]`.
    #[test]
    fn a_held_facades_park_keeps_the_older_facades_form_in_either_order() {
        use interweave_human_app_core::ParkedForm;
        let parked_by = |held_first: bool| {
            let hub = Hub::new();
            let _link = showing(&hub);
            let (form, _answer) = ParkedForm::photo_only_for_test(4);
            let acts = ParkedForm::held_for_test(vec![AddAct::Left, AddAct::Opened]);
            if held_first {
                hub.park_form(2, Some(acts));
                hub.park_form(1, Some(form));
            } else {
                hub.park_form(1, Some(form));
                hub.park_form(2, Some(acts));
            }
            match hub.take_form(None) {
                FormWait::Done(Some(form)) => form,
                _ => panic!("something was parked"),
            }
        };
        for held_first in [true, false] {
            let form = parked_by(held_first);
            assert_eq!(form.photo_choice(), Some(4), "held first: {held_first}");
            assert_eq!(form.carried_acts(), [AddAct::Left, AddAct::Opened]);
        }

        let hub = Hub::new();
        let _link = showing(&hub);
        hub.park_form(3, Some(ParkedForm::held_for_test(vec![AddAct::Opened])));
        hub.park_form(2, Some(ParkedForm::held_for_test(vec![AddAct::Left])));
        match hub.take_form(None) {
            FormWait::Done(Some(form)) => {
                assert_eq!(form.carried_acts(), [AddAct::Left, AddAct::Opened]);
            }
            _ => panic!("acts were parked"),
        }
    }

    /// Owner's finding P2-2: a closing facade takes no command -- it is
    /// handed back for the view to fail -- and an old facade's withdraw or
    /// late stop never touches a newer one. Mutations: withdraw leaving the
    /// sender; a stop of any generation clearing the current one.
    #[test]
    fn a_closing_facade_takes_no_command_and_an_old_one_never_stops_a_new_one() {
        let hub = Hub::new();
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.withdraw(old);
        assert_eq!(
            hub.command(None, Command::Reopen),
            Err(Command::Reopen),
            "closing"
        );
        let (second, mut rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        assert_ne!(old, new);
        hub.withdraw(old);
        hub.ended(old);
        assert_eq!(
            hub.command(None, Command::Reopen),
            Ok(()),
            "the new one still takes it"
        );
        assert!(matches!(
            rx2.try_recv(),
            Ok(ToFacade::Command {
                identity: None,
                command: Command::Reopen,
                ..
            })
        ));
        hub.ended(new);
        assert_eq!(hub.command(None, Command::Reopen), Err(Command::Reopen));
    }

    /// #483 F2: an old facade's stop racing a new facade's start never
    /// leaves the hub saying "not running" while the new one takes
    /// commands: what is said is what holds the commands. Many rounds of the
    /// race, since its window is narrow. Mutation: `say_running` after the
    /// commands lock is released (caught in most runs, not every one).
    #[test]
    fn a_racing_old_stop_never_says_not_running_over_a_new_start() {
        for _ in 0..2_000 {
            let hub = Arc::new(Hub::new());
            let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
            let old = hub.started(first, held());
            let gate = Arc::new(std::sync::Barrier::new(2));
            let stopping = {
                let (hub, gate) = (Arc::clone(&hub), Arc::clone(&gate));
                std::thread::spawn(move || {
                    gate.wait();
                    hub.ended(old);
                })
            };
            let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
            gate.wait();
            let _new = hub.started(second, held());
            stopping.join().expect("the stop");
            assert!(hub.slot().running, "the new facade runs and is said to");
            assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        }
    }

    /// Every answer is said and counted, an unchanged one included: a
    /// view that asked for a restart learns it was refused again (#377
    /// review F3); and a view attached later hears the last answer with
    /// the hub's count, never a count of its own from zero (#377 review
    /// r3, risk 1).
    #[test]
    fn every_answer_is_said_with_the_hubs_count_and_an_attach_hears_the_last() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let _ = link.take();
        let answers = |link: &mut ViewLink| {
            link.take()
                .into_iter()
                .filter_map(|m| match m {
                    ToView::Store(answer, generation) => Some((answer, generation.0)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let key_lost = StoreAnswer::Refused(StoreRefusal::KeyLost);
        hub.set_store_answer(key_lost);
        hub.set_store_answer(key_lost);
        assert_eq!(answers(&mut link), [(key_lost, 1), (key_lost, 2)]);
        hub.set_store_answer(StoreAnswer::OtherRefusal);
        hub.set_store_answer(StoreAnswer::Opened);
        hub.set_store_answer(StoreAnswer::Opened);
        assert_eq!(
            answers(&mut link),
            [
                (StoreAnswer::OtherRefusal, 3),
                (StoreAnswer::Opened, 4),
                (StoreAnswer::Opened, 5)
            ]
        );
        assert_eq!(hub.store_generation(), StoreGeneration(5));

        let (_, wake) = counting();
        let mut again = hub.attach(wake);
        assert_eq!(
            answers(&mut again),
            [(StoreAnswer::Opened, 5)],
            "the last answer, at the hub's count"
        );
    }

    fn the_listing(taken: &[ToView]) -> bool {
        taken
            .iter()
            .any(|t| matches!(t, ToView::Update(_, u) if matches!(**u, Update::Started(_))))
    }

    /// `human-client-android.md`, a facade past its stop, rules 1 and 2:
    /// retired at its stop, a facade takes no command, the view hears that
    /// nothing runs, and nothing it does on the hub -- asking for a
    /// listing, supplying one, an update -- reaches the next facade's view
    /// or marks it listed; an arrival it commits still asks a notice.
    /// Mutations: `retire` leaving the generation current; `wants_listing`,
    /// `listed` and `update` each not asking the generation.
    #[test]
    fn a_retired_facade_takes_no_command_and_publishes_nothing() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.listed(old, hub.wants_listing(old).unwrap_or(0), [listed()]);
        let _ = link.take();

        hub.retire(old);
        assert!(matches!(link.take()[..], [ToView::Running(false)]));
        assert_eq!(hub.command(None, Command::Reopen), Err(Command::Reopen));
        assert!(
            hub.wants_listing(old).is_none(),
            "not asked to list for no facade"
        );
        hub.listed(old, hub.wants_listing(old).unwrap_or(0), [listed()]);
        hub.update(old, &me(), Update::Diagnostics(Diagnostics::default()));
        assert!(link.take().is_empty(), "nor heard before the next start");

        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        let _ = link.take();
        assert!(
            hub.wants_listing(old).is_none(),
            "nor for the new facade's view"
        );
        hub.listed(old, hub.wants_listing(old).unwrap_or(0), [listed()]);
        hub.update(old, &me(), Update::Diagnostics(Diagnostics::default()));
        assert!(link.take().is_empty(), "the old facade reaches no view");
        assert!(hub.wants_listing(new).is_some(), "nor marks it listed");

        hub.listed(new, hub.wants_listing(new).unwrap_or(0), [listed()]);
        assert!(the_listing(&link.take()), "control: the new one lists");
        hub.update(old, &me(), Update::Diagnostics(Diagnostics::default()));
        hub.update(old, &me(), arrival());
        assert!(link.take().is_empty(), "a listed view hears nothing old");
        assert_eq!(
            hub.notices().wait_change(std::time::Duration::ZERO),
            Some(vec![(me().as_str().to_owned(), 1)]),
            "the old facade's arrival is noticed"
        );
        hub.update(new, &me(), Update::Diagnostics(Diagnostics::default()));
        assert_eq!(link.take().len(), 1, "control: the new one's update");
    }

    /// Rule 3's end: a retired facade whose thread ends after a newer
    /// facade started makes the newer one's view list again, so what the
    /// old one wrote is shown; one that ended before the start changes
    /// nothing. Rule 4's count: a retired facade is alive until its thread
    /// ends. Mutations: `ended` not owing the view a listing; `retire`
    /// counting the facade as ended.
    #[test]
    fn a_retired_facade_ending_late_makes_the_next_view_list_again() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let _link = hub.attach(wake);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.retire(old);
        assert!(hub.facade_alive(), "retired, its thread still runs");
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        hub.listed(new, hub.wants_listing(new).unwrap_or(0), [listed()]);
        assert!(hub.wants_listing(new).is_none());

        hub.ended(old);
        assert!(
            hub.wants_listing(new).is_some(),
            "listed again after the late end"
        );
        assert!(hub.facade_alive(), "the new facade's thread");
        hub.retire(new);
        hub.ended(new);
        assert!(!hub.facade_alive());

        // The control: an end before the next start leaves its listing.
        let (third, _rx3) = tokio::sync::mpsc::unbounded_channel();
        let before = hub.started(third, held());
        hub.retire(before);
        hub.ended(before);
        let (fourth, _rx4) = tokio::sync::mpsc::unbounded_channel();
        let after = hub.started(fourth, held());
        hub.listed(after, hub.wants_listing(after).unwrap_or(0), [listed()]);
        assert!(
            hub.wants_listing(after).is_none(),
            "nothing ended since its listing"
        );
    }

    /// #495 review F1: a retired facade's late end owes the newer view a
    /// listing without unlisting it, so the newer facade's answer to the
    /// command it is carrying out still reaches the view, and the listing
    /// it owes follows. Mutation: `ended` clearing the view's `listed`.
    #[test]
    fn a_late_end_leaves_the_newer_facades_answers_flowing() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let mut link = hub.attach(wake);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.retire(old);
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        let owed = hub.wants_listing(new).expect("the first listing");
        hub.listed(new, owed, [listed()]);
        let _ = link.take();

        hub.ended(old);
        hub.update(new, &me(), Update::Done(Command::Reopen));
        assert!(
            matches!(
                &link.take()[..],
                [ToView::Update(_, u)] if matches!(**u, Update::Done(Command::Reopen))
            ),
            "the answer reaches the view"
        );
        assert!(hub.wants_listing(new).is_some(), "and a listing is owed");
    }

    /// #495 review F2: a listing read before a retired facade's late end
    /// does not pay the listing that end owes -- it may predate the old
    /// facade's last write -- so the next turn lists again; one read
    /// after it does. Mutation: `listed` not recording the count its
    /// listing answered.
    #[test]
    fn a_listing_read_before_a_late_end_leaves_a_listing_owed() {
        let hub = Hub::new();
        let (_, wake) = counting();
        let _link = hub.attach(wake);
        let (first, _rx1) = tokio::sync::mpsc::unbounded_channel();
        let old = hub.started(first, held());
        hub.retire(old);
        let (second, _rx2) = tokio::sync::mpsc::unbounded_channel();
        let new = hub.started(second, held());
        let before = hub.wants_listing(new).expect("the first listing");
        hub.ended(old);
        hub.listed(new, before, [listed()]);
        let after = hub.wants_listing(new).expect("still owed");
        assert_ne!(before, after);
        hub.listed(new, after, [listed()]);
        assert!(hub.wants_listing(new).is_none(), "paid by the later one");
    }

    /// The debug build's reads hold: each answer waits what is left of the
    /// hold since its read was asked, once each, and nothing else waits
    /// (add-a-peer §8 item 12's hook). Mutation: counting from the answer
    /// rather than the ask, or holding a second time, fails here.
    #[cfg(feature = "dev-stand-ins")]
    #[test]
    fn the_reads_hold_counts_from_the_ask_and_is_taken_once() {
        use interweave_human_client_api::AddressList;
        use std::time::Duration;

        let hub = Hub::new();
        let list = || {
            Update::AddressesRead(Ok(AddressList {
                addresses: Vec::new(),
            }))
        };
        assert_eq!(hub.read_held(&list()), Duration::ZERO, "unarmed");
        hub.hold_next_start_reads(Duration::from_millis(400));
        assert_eq!(hub.read_held(&list()), Duration::ZERO, "not asked yet");
        let _ = hub.command(None, Command::ReadAddresses);
        let _ = hub.command(None, Command::ReadTrust);
        std::thread::sleep(Duration::from_millis(150));
        let left = hub.read_held(&list());
        assert!(
            left > Duration::ZERO && left <= Duration::from_millis(250),
            "{left:?}"
        );
        assert_eq!(hub.read_held(&list()), Duration::ZERO, "once");
        let trust = Update::TrustRead(Err(interweave_human_client_api::TrustProblem::Unavailable));
        assert!(
            hub.read_held(&trust) > Duration::ZERO,
            "the trust read, held too"
        );
        assert_eq!(hub.read_held(&trust), Duration::ZERO, "once");
    }
}
