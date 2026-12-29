// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade on the Service's side: one thread for the process, turning
//! on the embedded runtime's own executor ([`EmbeddedHost::runtime`]), so
//! the process runs one executor, not two.
//!
//! Why its own thread, as on the desktop: a session whose events go
//! undrained loses its lease, so the facade turns on its own schedule
//! whatever the Activity is doing -- and here, whether there is an
//! Activity at all.
//!
//! [`EmbeddedHost::runtime`]: interweave_transport_embedded::EmbeddedHost::runtime

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use interweave_human_app_core::{
    Facade, FacadeSide, Roster, RosterError, Routed, SwitchOutcome, Update,
};
use interweave_human_store::StoreError;
use interweave_human_transport_client::{ClientEvent, SessionBinding};
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::EndpointId;
use tokio::sync::{mpsc, oneshot};

use crate::hub::{FormWait, Hub, ToFacade, ToView};

/// How long the loop waits for a command before it turns anyway.
const POLL: Duration = Duration::from_millis(100);

/// What a view that attaches late is told of a held identity's state
/// now, beside the store's rows. A trait of this crate's rather than a
/// method of app-core's `Facade`: the snapshot reads each identity's
/// client, which that trait does not expose.
pub trait HeldState {
    /// `identity`'s state now, as the updates that would have set it;
    /// nothing for an identity not held.
    fn state_now(&self, identity: &EndpointId) -> Vec<Update>;
}

/// Each identity's own client, session and counters; the connectivity
/// is the first identity's, as the roster tells every identity in a turn:
/// the others read no status.
impl<B: SessionBinding, A: AdminBinding> HeldState for Roster<B, A> {
    fn state_now(&self, identity: &EndpointId) -> Vec<Update> {
        match (self.side(identity), self.side(self.first())) {
            (Some(side), Some(first)) => snapshot(side, first),
            _ => Vec::new(),
        }
    }
}

/// `side`'s state now, its connectivity read from `status`'s client.
fn snapshot<B: SessionBinding, A: AdminBinding>(
    side: &FacadeSide<B, A>,
    status: &FacadeSide<B, A>,
) -> Vec<Update> {
    let client = side.client();
    // This node's PeerId, which a Ready brings and the late view missed:
    // Peers reads this device's own row by it (design section 5.2).
    let mut now: Vec<Update> = client
        .local_peer()
        .cloned()
        .map(Update::ThisDevice)
        .into_iter()
        .collect();
    now.extend([
        Update::Client(ClientEvent::Session(client.session_state().clone())),
        Update::Client(ClientEvent::Connectivity(status.client().connectivity())),
        Update::Diagnostics(client.diagnostics()),
    ]);
    now.extend(side.outbound_now());
    now
}

/// Why the facade did not start.
#[derive(Debug)]
pub enum SpawnError {
    /// Its thread could not be started.
    Thread(std::io::Error),
    /// Its store could not be read at start: the pending rows, a card's
    /// creation time, or an identity's stored joins.
    Store(StoreError),
    /// More identities than a client holds (`RosterError::OverBound`).
    OverBound,
}

impl From<RosterError> for SpawnError {
    fn from(e: RosterError) -> Self {
        match e {
            RosterError::Store(e) => Self::Store(e),
            RosterError::OverBound => Self::OverBound,
        }
    }
}

/// What the facade says for the platform log: a class, never what the
/// store holds, since a row names an identity. No variant carries a field:
/// the casts below are refused by the compiler for an enum any of whose
/// variants carries a field, of whatever size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacadeNote {
    /// The row naming the identity last in front could not be read: the
    /// start went on without it, the default or the first in front.
    FrontUnread,
    /// The identity in front changed, and the row remembering it could not
    /// be written: the next start is in front of what the row said before.
    FrontUnremembered,
}

// A FacadeNote is a class: `as` casts an enum only while no variant
// carries a field, so a variant given one, of any size, stops this from
// building.
const _: [u8; 2] = [
    FacadeNote::FrontUnread as u8,
    FacadeNote::FrontUnremembered as u8,
];

impl FacadeNote {
    /// Keep `self` in `notes` unless that class is there already, so a
    /// class said again before the app takes them is logged once
    /// (`a_note_is_kept_once`).
    pub fn keep_in(self, notes: &mut Vec<Self>) {
        if !notes.contains(&self) {
            notes.push(self);
        }
    }
}

/// Carry out `message` on `facade`: a command as the identity it names,
/// or as the one in front when it names none; a command naming an
/// identity not held is not carried out, `execute` answering `None`. A
/// switch brings `to` in front and answers nothing; a row it could not
/// write is told to `note`, once per switch
/// (`a_command_runs_as_the_identity_it_names_else_the_front`,
/// `a_switch_answers_nothing_and_says_an_unwritten_row`). An identity act
/// is carried out by the roster as asked at the moment the hub stamped it,
/// read on the loop's clock, which `start` is the zero of
/// (`an_identity_act_is_carried_to_the_facade_stamped_on_the_loops_clock`).
async fn carry<F: Facade>(
    facade: &mut F,
    message: ToFacade,
    now: u64,
    start: Instant,
    note: &dyn Fn(FacadeNote),
) -> Routed {
    match message {
        ToFacade::Command {
            identity,
            command,
            asked,
        } => {
            let identity = identity.unwrap_or_else(|| facade.front());
            let asked_at =
                u64::try_from(asked.saturating_duration_since(start).as_millis()).unwrap_or(0);
            facade
                .execute_asked(&identity, command, asked_at, now)
                .await
                .unwrap_or_default()
        }
        ToFacade::Front(to) => {
            if let SwitchOutcome::Switched { remembered: Err(_) } = facade.set_front(&to) {
                note(FacadeNote::FrontUnremembered);
            }
            Vec::new()
        }
        ToFacade::Add(act) => {
            facade.add(act, now);
            Vec::new()
        }
        ToFacade::Identity { act, asked } => {
            let asked_at =
                u64::try_from(asked.saturating_duration_since(start).as_millis()).unwrap_or(0);
            facade.change(act, asked_at, now).await;
            Vec::new()
        }
        // What a race armed from adb did is said in the app's log, where
        // the desktop says it on its standard error
        // (`a_move_moment_is_raced_and_its_line_said`).
        #[cfg(feature = "dev-stand-ins")]
        ToFacade::MoveRace { identity, moment } => match facade.race_move(&identity, &moment) {
            Some((routed, line)) => {
                crate::race_hook::say(&line);
                routed
            }
            None => Vec::new(),
        },
    }
}

/// Tell the hub the held identities' rows when the facade says they
/// changed since it last told them, then what came of the identity acts
/// since last asked: after the list, so an act's end lands on the list
/// as it now is
/// (`ModelSide::change_told`;
/// `what_came_of_an_identity_act_is_told_after_the_held_list`).
///
/// The held list and the front the roster has now follow, when they differ
/// from what the facade last told: a Remove done of the front, a leaving
/// under `.cleaning()` and a Replace move the front with no switch the
/// view started, and the hub's copy and the view's replace what they hold
/// with it (`Hub::held_now`;
/// `a_front_the_roster_moved_is_told_to_the_hub_and_the_view`). The hub
/// decides what becomes of the front, not this function's memory of what
/// it last told: while a switch it accepted is not carried the hub keeps
/// its front, the switch's target, and takes the roster's list alone; the
/// loop reconciles the front once the switch is carried
/// (`Hub::front_carried`;
/// `two_switches_around_one_turn_leave_the_later_front`,
/// `a_roster_front_move_while_a_switch_is_parked_is_told_once_it_is_carried`).
fn tell_identities<F: Facade>(
    facade: &mut F,
    hub: &Hub,
    generation: u64,
    told: &mut crate::hub::Held,
) {
    let now = crate::hub::Held {
        held: facade.held(),
        front: facade.front(),
    };
    if now != *told {
        hub.held_now(generation, now.clone());
        *told = now;
    }
    if let Some(identities) = facade.held_identities() {
        hub.identities(generation, identities);
    }
    for told in facade.take_change_told() {
        hub.identity_told(generation, told);
    }
}

/// Tell the hub what the facade held and was told of an add since it was
/// last asked: the identities held, named before anything else of the
/// turn or the message that held them (an update for an identity the view
/// has no model of is dropped by its model side), then each one's start
/// -- or its failure -- then what each add act and settle came to. Called
/// after every carried message and every turn, before that step's own
/// updates are published and before the held list is told
/// (`a_created_identity_is_named_before_any_update_for_it`).
fn tell_held_more<F: Facade>(facade: &mut F, hub: &Hub, generation: u64) {
    let more = facade.take_held_more();
    if !more.is_empty() {
        hub.held_more(
            generation,
            more.iter().map(|(identity, _)| identity.clone()).collect(),
        );
        for (identity, start) in more {
            match start {
                Ok(start) => hub.update(generation, &identity, Update::Started(Box::new(start))),
                Err(_) => hub.listing_failed(generation),
            }
        }
    }
    for told in facade.take_add_told() {
        hub.add_told(generation, told);
    }
}

/// Why the loop woke.
enum Woke {
    /// A command or a switch arrived.
    Message(ToFacade),
    /// The loop is asked to close, or nothing can command it any more.
    Closed,
    /// Nothing arrived within [`POLL`]: a turn is due anyway.
    Poll,
}

/// A facade closing: withdrawn from the hub, so a command sent from now
/// on is handed back to the view to fail, then every command the hub
/// accepted before, for the loop to carry out. Withdrawn first, so none
/// can arrive after the drain (owner's finding P2-2;
/// `closing_hands_back_every_command_accepted_before_it`).
fn closing(
    hub: &Hub,
    generation: u64,
    waiting: &mut mpsc::UnboundedReceiver<ToFacade>,
) -> Vec<ToFacade> {
    hub.withdraw(generation);
    let mut accepted = Vec::new();
    while let Ok(command) = waiting.try_recv() {
        accepted.push(command);
    }
    accepted
}

/// The running facade loop.
pub struct FacadeLoop {
    close: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    hub: Arc<Hub>,
    generation: u64,
}

/// Says the facade's thread ended to the hub however it ends, a panic
/// included: a thread counted alive forever would refuse every store
/// discard.
struct Ends {
    hub: Arc<Hub>,
    generation: u64,
}

impl Drop for Ends {
    fn drop(&mut self) {
        self.hub.ended(self.generation);
    }
}

/// What the facade's thread holds. Fields drop in order, so the facade --
/// its store connection with it, the WAL truncated and closed -- goes
/// before the hub hears the thread ended, on every path, an unwind
/// included: until then a store discard is refused (#495 review F3,
/// `the_side_drops_before_the_hub_hears_the_thread_ended`).
struct Held<S> {
    side: S,
    _ends: Ends,
}

impl FacadeLoop {
    /// Build the facade with `make` -- the roster the Service composes --
    /// on a thread of its own (a session is not `Send`, so it lives where
    /// it is made) and run it there, its futures driven on `executor`, its
    /// output to `hub`, each update tagged with the identity it is for.
    /// What it says for the log goes to `note`. The hub hears the facade
    /// running before this returns.
    ///
    /// # Errors
    /// When the thread cannot be started, or `make` fails: the store could
    /// not be read, or more identities were asked than a client holds.
    /// Nothing runs then.
    pub fn spawn<F>(
        executor: tokio::runtime::Handle,
        make: impl FnOnce() -> Result<F, RosterError> + Send + 'static,
        hub: &Arc<Hub>,
        note: impl Fn(FacadeNote) + Send + 'static,
    ) -> Result<Self, SpawnError>
    where
        F: Facade + HeldState + 'static,
    {
        // Not bounded by a number, as the desktop's is not
        // (apps/human-desktop/src/facade_thread.rs). Every command comes
        // through a view's ModelSide (the window's, or a test build's e2e
        // client), which drops a command while the same one is in flight:
        // one send per conversation, and each other command by its value,
        // a MarkRead per unread row (app-core model_side.rs `InFlight`;
        // tests/root.rs
        // `a_second_send_while_one_is_in_flight_is_not_sent_twice`). What can
        // wait is at most one per action and per unread row the model
        // holds: rows the store holds, bounded by its quota; a switch,
        // one per the person's choice in the switcher; and an add act,
        // one per the person's act on the add form or the list of
        // identities. The Activity's pump sends them through
        // `ViewSide::take_add_acts`, which takes what the form's
        // `ModelSide` queued (one Create at a time, one Opened per
        // opening, Try again or start, one preparation per photo
        // choice, as the form's own rules allow; a preparation sent
        // again for a start is the same choice, not a press) and hands
        // each to `Hub::add`; no act is deduplicated by an in-flight
        // set, as a command is, so what can wait is one act per press and
        // per start. The loop below
        // takes every waiting command each turn, which is latency, not the
        // bound. The other direction is bounded (hub.rs `TO_VIEW`).
        let (commands, mut waiting) = mpsc::unbounded_channel();
        let (close, mut closed) = oneshot::channel();
        let (report, reported) = std::sync::mpsc::sync_channel(1);
        let on_thread = Arc::clone(hub);
        let spawned = std::thread::Builder::new()
            .name("human-facade".to_owned())
            .spawn(move || {
                let hub = on_thread;
                let mut facade = match make() {
                    Ok(facade) => facade,
                    Err(e) => {
                        let _ = report.send(Err(SpawnError::from(e)));
                        return;
                    }
                };
                // The form the facade before this one left open, taken
                // over before the first turn, so the settle that turn
                // owes skips its record as it skips any open form's. An
                // older facade still alive -- the service stopped it past
                // its grace -- may park its form later: this one holds its
                // settle and defers every act on the form until that
                // facade ends, and takes what it left then (`hold_form`,
                // the loop's `waiting_form`).
                let mut waiting_form = false;
                match hub.take_form(None) {
                    FormWait::Waiting => {
                        facade.hold_form();
                        waiting_form = true;
                    }
                    // Held and released at once: what was parked may carry
                    // acts a held facade deferred, which go after the
                    // adoption. Before the first turn, so the clock is 0.
                    FormWait::Done(Some(parked)) => {
                        facade.hold_form();
                        facade.release_form(Some(*parked), 0);
                    }
                    FormWait::Done(None) => {}
                }
                // Said once, by class, before the start returns: the row
                // names an identity (`an_unread_front_is_said_at_spawn`).
                if facade.front_unread() {
                    note(FacadeNote::FrontUnread);
                }
                // Named before the hub says the facade runs, so a view
                // hears whose updates follow before the first of them.
                let mut told_held = crate::hub::Held {
                    held: facade.held(),
                    front: facade.front(),
                };
                let generation = hub.started(commands, told_held.clone());
                let mut held = Held {
                    side: facade,
                    _ends: Ends {
                        hub: Arc::clone(&hub),
                        generation,
                    },
                };
                let facade = &mut held.side;
                // The hub clears it when it retires this facade, so a
                // turn already under way stops at its next step on the
                // add form, not only the loop before its next turn.
                facade.serve_while(hub.serving_flag(generation));
                let _ = report.send(Ok(generation));
                let start = Instant::now();
                let now = || u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
                // Every update goes out under the identity the facade
                // answered it for: the listing's snapshot, a command's
                // answer, a turn.
                let publish = |routed: Routed| {
                    for (identity, updates) in routed {
                        for update in updates {
                            hub.update(generation, &identity, update);
                        }
                    }
                };
                executor.block_on(async {
                    loop {
                        // A facade the hub no longer serves takes no step
                        // on the add form, and takes nothing from the slot:
                        // `take_form` refuses it under the lock a retire
                        // takes, so the form an older facade parked stays
                        // for the next facade. A retire landing after a
                        // take is the stop of a facade holding the form,
                        // which parks it as it stands.
                        let serving = hub.serves(generation);
                        if !serving {
                            facade.stop_serving();
                        }
                        if serving
                            && waiting_form
                            && let FormWait::Done(parked) = hub.take_form(Some(generation))
                        {
                            waiting_form = false;
                            facade.release_form(parked.map(|parked| *parked), now());
                            // The deferred acts' answers are told now, not at
                            // the next turn.
                            tell_held_more(facade, &hub, generation);
                        }
                        if let Some(relists) = hub.wants_listing(generation) {
                            // The windowed start, as on the desktop
                            // (design/2026-10-27-start-window.md): the
                            // summaries and the contacts, no backlog; the
                            // open conversation reads its rows a page at a
                            // time. A view started already re-bases on it
                            // (ui-model `started`). One per identity held,
                            // each naming its identity.
                            let listing: Vec<ToView> = facade
                                .start()
                                .into_iter()
                                .map(|(identity, start)| match start {
                                    Ok(start) => ToView::Update(
                                        identity,
                                        Box::new(Update::Started(Box::new(start))),
                                    ),
                                    Err(_) => ToView::ListingFailed,
                                })
                                .collect();
                            hub.listed(generation, relists, listing);
                            // A view attaching to a facade that has run
                            // for a while missed the events that set its
                            // state: they went out with no view to take
                            // them. It is told, for each identity held,
                            // this node's PeerId, the session,
                            // connectivity, counters and each pending
                            // row's status as they are now. NOT a peer's
                            // path: the facade keeps no current path to
                            // replay, so a route indicator shows nothing
                            // until the path next changes (carried to the
                            // Android client's batch 2).
                            let states: Routed = facade
                                .held()
                                .into_iter()
                                .map(|identity| {
                                    let state = facade.state_now(&identity);
                                    (identity, state)
                                })
                                .collect();
                            publish(states);
                        }
                        // The held identities' rows, when the facade says
                        // they changed since it last told them: before the
                        // first wait, and then after each round of commands
                        // and its turn, either of which may change them
                        // (`the_view_is_told_the_identities_at_start_and_on_change_alone`).
                        tell_identities(facade, &hub, generation, &mut told_held);
                        // A close is taken first when both are ready: what
                        // was accepted before it is carried out by the
                        // close's own drain below, never dropped.
                        let woke = tokio::select! {
                            biased;
                            _ = &mut closed => Woke::Closed,
                            message = waiting.recv() => message.map_or(Woke::Closed, Woke::Message),
                            () = tokio::time::sleep(POLL) => Woke::Poll,
                        };
                        // Every command waiting now rather than one per
                        // turn, as the desktop does: a burst of reads is
                        // carried out before the next turn.
                        let (mut batch, closing_now) = match woke {
                            // Every command accepted before the close is
                            // carried out, never dropped (owner's finding
                            // P2-2); past the stop's grace its answer is
                            // refused at the retired hub, which is enough
                            // for a command and not for an add act: that
                            // one is carried to a roster told it is no
                            // longer served, which defers it (below).
                            Woke::Closed => (closing(&hub, generation, &mut waiting), true),
                            Woke::Message(message) => (vec![message], false),
                            Woke::Poll => (Vec::new(), false),
                        };
                        if !closing_now {
                            while let Ok(more) = waiting.try_recv() {
                                batch.push(more);
                            }
                        }
                        // In the order sent: a switch's commands of the old
                        // front come before the switch itself.
                        for message in batch {
                            // Asked again for each message: the stop can
                            // land while an earlier one of the batch, or
                            // of the drain, was carried out. An add act
                            // carried after it reaches a roster that takes
                            // no step on the form
                            // (`a_stop_during_a_batch_stops_the_acts_after_it`).
                            if !hub.serves(generation) {
                                facade.stop_serving();
                            }
                            if matches!(message, ToFacade::Command { .. }) {
                                hub.before_command();
                            }
                            let fronts = matches!(message, ToFacade::Front(_));
                            let routed = carry(facade, message, now(), start, &note).await;
                            tell_held_more(facade, &hub, generation);
                            if fronts {
                                // Whatever came of the switch, the hub
                                // counts it carried and, once no switch
                                // waits, takes the roster's front over its
                                // own (`Hub::front_carried`).
                                hub.front_carried(
                                    generation,
                                    crate::hub::Held {
                                        held: facade.held(),
                                        front: facade.front(),
                                    },
                                );
                            }
                            publish(routed);
                        }
                        if closing_now {
                            break;
                        }
                        // A facade past its stop takes no turn: it closes
                        // at its next wait, and a turn's add answers would
                        // end its Create on a hub that no longer hears it,
                        // closing the form the next facade takes over
                        // without telling anyone of the identity made
                        // (`a_form_left_while_the_start_waits_for_the_older_facade_is_settled`).
                        if !hub.serves(generation) {
                            facade.stop_serving();
                        } else if !hub.turns_held() {
                            let routed = facade.turn(now()).await;
                            tell_held_more(facade, &hub, generation);
                            publish(routed);
                        }
                    }
                    // What the drain of a close carried out told rows and
                    // answers the top of the loop was not reached for.
                    tell_identities(facade, &hub, generation, &mut told_held);
                    facade.close().await;
                });
                hub.park_form(generation, facade.park_form());
                // Its own generation only: a facade that outlived its close
                // never stops one started after it, and owes it a listing.
                drop(held);
            });
        let thread = spawned.map_err(SpawnError::Thread)?;
        match reported.recv() {
            Ok(Ok(generation)) => Ok(Self {
                close: Some(close),
                thread: Some(thread),
                hub: Arc::clone(hub),
                generation,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            // The thread ended without a word: it panicked in `make`.
            Err(_) => {
                let _ = thread.join();
                Err(SpawnError::Thread(std::io::Error::other(
                    "the facade's thread ended while it was built",
                )))
            }
        }
    }

    /// Close the session -- the lease is released -- and wait for the
    /// thread, at most `wait`; then retire the facade at the hub, whether
    /// or not it ended. True when it ended in time.
    ///
    /// Left running, it finishes the commands it accepted against the
    /// store and publishes nothing (`human-client-android.md`, a facade
    /// past its stop): it is not waited for, since a command that never
    /// returns would hold the service.
    #[must_use]
    pub fn close(mut self, wait: Duration) -> bool {
        let ended = self.wait_closed(wait);
        self.hub.retire(self.generation);
        ended
    }

    fn wait_closed(&mut self, wait: Duration) -> bool {
        if let Some(close) = self.close.take() {
            let _ = close.send(());
        }
        let Some(thread) = self.thread.take() else {
            return true;
        };
        let deadline = Instant::now() + wait;
        while !thread.is_finished() {
            if Instant::now() >= deadline {
                // Left running: the runtime's stop closes the session
                // under it, and the process may end before it does.
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = thread.join();
        true
    }
}

#[cfg(test)]
mod closing_tests {
    use super::{FacadeLoop, FacadeNote, HeldState, carry, closing};
    use crate::hub::{Held, Hub, ToFacade};
    use interweave_human_app_core::{
        AddAct, AddTold, Command, Facade, IdentityAct, IdentityTold, Routed, Start, SwitchOutcome,
        Update,
    };
    use interweave_human_store::StoreError;
    use interweave_human_ui_model::HeldIdentity;
    use interweave_transport_api::EndpointId;
    use std::cell::RefCell;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn me() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("human")
    }

    fn other() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("other")
    }

    fn held() -> Held {
        Held {
            held: vec![me()],
            front: me(),
        }
    }

    /// A facade holding `held`, `front` in front, that records what it is
    /// asked: the roster's answers by its contract (`Facade::execute`
    /// answers `None` for an identity not held; `set_front` is `Unchanged`
    /// for the front or one not held), without a store behind it.
    struct Recorder {
        held: Vec<EndpointId>,
        front: EndpointId,
        /// Whether the last-front row was unreadable at start.
        unread: bool,
        /// Whether a switch's row write fails.
        unwritable: bool,
        ran: Vec<(EndpointId, Command)>,
        fronted: Vec<EndpointId>,
        /// The rows to tell at the next ask, as the roster's
        /// `held_if_changed` answers: set at build and by a command that
        /// changed them, taken by the ask.
        rows: Option<Vec<HeldIdentity>>,
        /// What a command changes the rows to.
        after_command: Option<Vec<HeldIdentity>>,
        /// The list and front a command leaves, as a Remove done of the
        /// front does.
        moves_front: Option<(Vec<EndpointId>, EndpointId)>,
        /// The `(asked_at, now)` each command was carried out with.
        command_times: Vec<(u64, u64)>,
        /// An identity the next turn holds, as a settle does: it is held
        /// before the turn answers, which routes an update to it.
        holds_in_turn: Option<EndpointId>,
        /// Identities held since `take_held_more` was asked.
        more: Vec<EndpointId>,
        /// What an add act or a settle came to, since asked.
        told: Vec<AddTold>,
        /// The add acts carried out.
        added: Vec<AddAct>,
        /// The identity acts carried out, with when they were asked and
        /// taken up.
        changed: Vec<(IdentityAct, u64, u64)>,
        /// What came of identity acts, since asked.
        change_told: Vec<IdentityTold>,
        /// How many turns it took.
        turned: Arc<std::sync::atomic::AtomicUsize>,
        /// A command blocks the thread: it says so on the first and waits
        /// on the second.
        blocks: Option<(
            std::sync::mpsc::SyncSender<()>,
            std::sync::mpsc::Receiver<()>,
        )>,
        /// What it was asked, in the order: "command", "add",
        /// "`stop_serving`".
        events: Arc<Mutex<Vec<&'static str>>>,
        /// The first ask for the held rows waits for this: the loop's
        /// first wait is not reached until the test lets it, so what the
        /// test sends before is taken in one batch.
        gate: Option<std::sync::mpsc::Receiver<()>>,
        /// The first switch, once the front is moved, says so on the first
        /// and waits on the second: another switch is accepted while it is
        /// carried out.
        parks_switch: Option<(
            std::sync::mpsc::SyncSender<()>,
            std::sync::mpsc::Receiver<()>,
        )>,
        /// The first turn says so on the first and waits on the second,
        /// then leaves the list and front `moves_in_turn` names: the
        /// roster moves its own front while a switch is accepted and not
        /// yet carried.
        parks_turn: Option<(
            std::sync::mpsc::SyncSender<()>,
            std::sync::mpsc::Receiver<()>,
        )>,
        /// What a parked turn leaves the roster holding.
        moves_in_turn: Option<(Vec<EndpointId>, EndpointId)>,
    }

    impl Recorder {
        fn new(held: Vec<EndpointId>, front: EndpointId) -> Self {
            Self {
                held,
                front,
                unread: false,
                unwritable: false,
                ran: Vec::new(),
                fronted: Vec::new(),
                rows: None,
                after_command: None,
                moves_front: None,
                command_times: Vec::new(),
                holds_in_turn: None,
                more: Vec::new(),
                told: Vec::new(),
                added: Vec::new(),
                changed: Vec::new(),
                change_told: Vec::new(),
                turned: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
                blocks: None,
                events: Arc::new(Mutex::new(Vec::new())),
                gate: None,
                parks_switch: None,
                parks_turn: None,
                moves_in_turn: None,
            }
        }
    }

    impl Facade for Recorder {
        fn held(&self) -> Vec<EndpointId> {
            self.held.clone()
        }
        fn front(&self) -> EndpointId {
            self.front.clone()
        }
        fn start(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
            Vec::new()
        }
        fn turn(&mut self, _now: u64) -> impl Future<Output = Routed> {
            self.turned
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if let Some((parked, release)) = self.parks_turn.take() {
                let _ = parked.send(());
                let _ = release.recv();
                if let Some((held, front)) = self.moves_in_turn.take() {
                    self.held = held;
                    self.front = front;
                }
            }
            let Some(held) = self.holds_in_turn.take() else {
                return std::future::ready(Vec::new());
            };
            self.held.push(held.clone());
            self.more.push(held.clone());
            self.told.push(AddTold::Held(held.clone()));
            std::future::ready(vec![(held, vec![Update::Done(Command::Reopen)])])
        }
        fn take_held_more(&mut self) -> Vec<(EndpointId, Result<Start, StoreError>)> {
            std::mem::take(&mut self.more)
                .into_iter()
                .map(|identity| (identity, Ok(a_start())))
                .collect()
        }
        fn execute_asked(
            &mut self,
            identity: &EndpointId,
            command: Command,
            asked_at: u64,
            now: u64,
        ) -> impl Future<Output = Option<Routed>> {
            self.command_times.push((asked_at, now));
            self.execute(identity, command, now)
        }
        fn add(&mut self, act: AddAct, _now: u64) {
            self.events.lock().expect("unpoisoned").push("add");
            self.added.push(act);
        }
        fn stop_serving(&mut self) {
            self.events.lock().expect("unpoisoned").push("stop_serving");
        }
        fn change(
            &mut self,
            act: IdentityAct,
            asked_at: u64,
            now: u64,
        ) -> impl Future<Output = ()> {
            self.changed.push((act, asked_at, now));
            std::future::ready(())
        }
        fn take_change_told(&mut self) -> Vec<IdentityTold> {
            std::mem::take(&mut self.change_told)
        }
        fn take_add_told(&mut self) -> Vec<AddTold> {
            std::mem::take(&mut self.told)
        }
        fn execute(
            &mut self,
            identity: &EndpointId,
            command: Command,
            _now: u64,
        ) -> impl Future<Output = Option<Routed>> {
            self.events.lock().expect("unpoisoned").push("command");
            if let Some((parked, release)) = &self.blocks {
                let _ = parked.send(());
                let _ = release.recv();
            }
            let answer = self.held.contains(identity).then(|| {
                if let Some((held, front)) = self.moves_front.take() {
                    self.held = held;
                    self.front = front;
                }
                if let Some(rows) = self.after_command.take() {
                    self.rows = Some(rows);
                }
                self.ran.push((identity.clone(), command.clone()));
                vec![(identity.clone(), vec![Update::Done(command)])]
            });
            std::future::ready(answer)
        }
        fn set_front(&mut self, to: &EndpointId) -> SwitchOutcome {
            self.fronted.push(to.clone());
            if !self.held.contains(to) || to == &self.front {
                return SwitchOutcome::Unchanged;
            }
            self.front = to.clone();
            if let Some((parked, release)) = self.parks_switch.take() {
                let _ = parked.send(());
                let _ = release.recv();
            }
            SwitchOutcome::Switched {
                remembered: if self.unwritable {
                    Err(StoreError::Degraded)
                } else {
                    Ok(())
                },
            }
        }
        fn close(&mut self) -> impl Future<Output = ()> {
            std::future::ready(())
        }
        fn front_unread(&self) -> bool {
            self.unread
        }
        fn held_identities(&mut self) -> Option<Vec<HeldIdentity>> {
            if let Some(gate) = self.gate.take() {
                let _ = gate.recv();
            }
            self.rows.take()
        }
        /// A confirmation's moment races, answering under its identity;
        /// a picker's races nothing.
        fn race_move(
            &mut self,
            identity: &EndpointId,
            moment: &interweave_human_app_core::test_hooks::MoveMoment,
        ) -> Option<(Routed, String)> {
            use interweave_human_app_core::test_hooks::MoveMoment;
            let MoveMoment::ConfirmationShown { chosen, .. } = moment else {
                return None;
            };
            Some((
                vec![(identity.clone(), vec![Update::Done(Command::Reopen)])],
                format!("move race delete-chosen: deleted {chosen}"),
            ))
        }
    }

    fn a_start() -> Start {
        Start {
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
        }
    }

    impl HeldState for Recorder {
        fn state_now(&self, _identity: &EndpointId) -> Vec<Update> {
            Vec::new()
        }
    }

    /// A class said twice before the take is kept once. Mutation:
    /// `keep_in` pushing whatever it is given fails the "kept once"
    /// assert.
    #[test]
    fn a_note_is_kept_once() {
        let mut notes = Vec::new();
        FacadeNote::FrontUnread.keep_in(&mut notes);
        FacadeNote::FrontUnremembered.keep_in(&mut notes);
        FacadeNote::FrontUnread.keep_in(&mut notes);
        assert_eq!(
            notes,
            vec![FacadeNote::FrontUnread, FacadeNote::FrontUnremembered],
            "kept once"
        );
    }

    /// A facade whose last-front row was unreadable says so once, by
    /// class, before `spawn` returns; one whose row was read says
    /// nothing. Mutation: dropping the `front_unread` check in `spawn`
    /// fails the "said at spawn" assert.
    #[test]
    fn an_unread_front_is_said_at_spawn() {
        for unread in [true, false] {
            let executor = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .expect("a runtime");
            let hub = Arc::new(Hub::new());
            let said = Arc::new(Mutex::new(Vec::new()));
            let into = Arc::clone(&said);
            let facade = FacadeLoop::spawn(
                executor.handle().clone(),
                move || {
                    let mut recorder = Recorder::new(vec![me()], me());
                    recorder.unread = unread;
                    Ok(recorder)
                },
                &hub,
                move |n| into.lock().expect("unpoisoned").push(n),
            )
            .expect("spawned");
            let notes = said.lock().expect("unpoisoned").clone();
            let expected = if unread {
                vec![FacadeNote::FrontUnread]
            } else {
                Vec::new()
            };
            assert_eq!(notes, expected, "said at spawn (unread: {unread})");
            let _ = facade.close(std::time::Duration::from_secs(5));
        }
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

    /// The facade tells the view the held identities' rows at its start
    /// and after a command that changed them, and on no turn that changed
    /// nothing: only what `held_identities` answers is told. Mutations:
    /// the loop's ask dropped -- no rows are told; every turn telling a
    /// list whether or not the facade answered one -- more than two lists
    /// are told.
    #[test]
    fn the_view_is_told_the_identities_at_start_and_on_change_alone() {
        // A worker of its own drives the poll's timer, as the Service's
        // executors do: the turns that change nothing then run.
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let mut link = hub.attach(Arc::new(|| {}));
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me(), other()], me());
                recorder.rows = Some(rows(&["a", "b"]));
                recorder.after_command = Some(rows(&["a", "b", "c"]));
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        let told = |link: &mut crate::hub::ViewLink, told: &mut Vec<Vec<HeldIdentity>>| {
            for message in link.take() {
                if let crate::hub::ToView::Identities(rows) = message {
                    told.push(rows);
                }
            }
        };
        let mut seen = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while seen.is_empty() {
            assert!(std::time::Instant::now() < deadline, "told at start");
            told(&mut link, &mut seen);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(seen, [rows(&["a", "b"])], "at start");
        // Several polls' turns, none changing anything.
        std::thread::sleep(super::POLL * 4);
        told(&mut link, &mut seen);
        assert_eq!(seen.len(), 1, "no turn that changed nothing tells");
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        while seen.len() < 2 {
            assert!(
                std::time::Instant::now() < deadline,
                "told after the change"
            );
            told(&mut link, &mut seen);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        std::thread::sleep(super::POLL * 3);
        told(&mut link, &mut seen);
        assert_eq!(seen, [rows(&["a", "b"]), rows(&["a", "b", "c"])]);
        let _ = facade.close(std::time::Duration::from_secs(5));
    }

    /// The loop's clock zero, for the tests that read no stamp.
    fn start() -> Instant {
        Instant::now()
    }

    fn run<T>(future: impl std::future::Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("a runtime")
            .block_on(future)
    }

    fn command(identity: Option<EndpointId>) -> ToFacade {
        ToFacade::Command {
            identity,
            command: Command::Reopen,
            asked: Instant::now(),
        }
    }

    /// A command is carried to the facade with the moment the hub stamped
    /// it on the loop's clock -- not the moment the loop takes it up --
    /// and the clock it is taken up on, the counterpart of the identity
    /// act's. Mutations: `asked_at` read as `now` fails the stamp assert.
    #[test]
    fn a_command_is_carried_to_the_facade_stamped_on_the_loops_clock() {
        let mut facade = Recorder::new(vec![me()], me());
        let note = |_| {};
        let zero = Instant::now();
        let asked = zero + Duration::from_millis(1_500);
        let carried = run(carry(
            &mut facade,
            ToFacade::Command {
                identity: None,
                command: Command::Reopen,
                asked,
            },
            4_000,
            zero,
            &note,
        ));
        assert!(!carried.is_empty(), "the command was answered");
        assert_eq!(facade.command_times, vec![(1_500, 4_000)]);
    }

    /// A command naming no identity runs as the one in front and is
    /// answered under it; one naming a held identity runs as that one,
    /// whatever is in front; one naming an identity not held is not run
    /// and answers nothing. Mutations: `None` run as the first held
    /// rather than the front fails the "as the front" assert; an unheld
    /// command run as the front fails the "not held: nothing answered"
    /// and "not held: not run" asserts.
    #[test]
    fn a_command_runs_as_the_identity_it_names_else_the_front() {
        let mut facade = Recorder::new(vec![me(), other()], other());
        let said = RefCell::new(Vec::new());
        let note = |n| said.borrow_mut().push(n);
        let answered = run(carry(&mut facade, command(None), 0, start(), &note));
        assert_eq!(
            answered,
            vec![(other(), vec![Update::Done(Command::Reopen)])],
            "as the front"
        );
        let answered = run(carry(&mut facade, command(Some(me())), 0, start(), &note));
        assert_eq!(answered, vec![(me(), vec![Update::Done(Command::Reopen)])]);
        let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
        let answered = run(carry(
            &mut facade,
            command(Some(stranger)),
            0,
            start(),
            &note,
        ));
        assert!(answered.is_empty(), "not held: nothing answered");
        assert_eq!(
            facade.ran,
            vec![(other(), Command::Reopen), (me(), Command::Reopen)],
            "not held: not run"
        );
        assert!(said.borrow().is_empty());
    }

    /// A switch asks the facade to bring `to` in front and answers
    /// nothing; an unchanged front says nothing, and a row that could not
    /// be written is said once, by class. Mutations: a switch not passed
    /// to `set_front` fails the `fronted` assert; the unwritten row not
    /// said, or said for an unchanged front, fails a `said` assert.
    #[test]
    fn a_switch_answers_nothing_and_says_an_unwritten_row() {
        let mut facade = Recorder::new(vec![me(), other()], me());
        facade.unwritable = true;
        let said = RefCell::new(Vec::new());
        let note = |n| said.borrow_mut().push(n);
        assert!(run(carry(&mut facade, ToFacade::Front(me()), 0, start(), &note)).is_empty());
        assert!(said.borrow().is_empty(), "unchanged: nothing said");
        assert!(
            run(carry(
                &mut facade,
                ToFacade::Front(other()),
                0,
                start(),
                &note
            ))
            .is_empty()
        );
        assert_eq!(facade.fronted, vec![me(), other()]);
        assert_eq!(facade.front, other());
        assert_eq!(*said.borrow(), vec![FacadeNote::FrontUnremembered]);
        assert!(facade.ran.is_empty(), "a switch runs no command");
    }

    /// A Move dialog's moment is carried to the facade's race: what a race
    /// answers is routed under its identity and its line said, prefixed,
    /// where the arming named; a moment nothing races answers and says
    /// nothing. Mutations: the arm answering nothing fails the `answered`
    /// assert; the line not said fails the `SAID` assert.
    #[test]
    fn a_move_moment_is_raced_and_its_line_said() {
        use interweave_human_app_core::test_hooks::MoveMoment;
        static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
        fn keep(line: &str) {
            SAID.lock().expect("unpoisoned").push(line.to_owned());
        }
        // Names where the line goes; the race it arms in app-core is
        // taken by no facade in this binary.
        let _ = crate::race_hook::arm_move("delete-chosen", keep);
        let mut facade = Recorder::new(vec![me()], me());
        let peer = interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a PeerId");
        let picker = MoveMoment::PickerOpened {
            source: "Ada".to_owned(),
            peer: peer.clone(),
            endpoint: me(),
            listed: vec!["Bea".to_owned()],
        };
        let shown = MoveMoment::ConfirmationShown {
            source: "Ada".to_owned(),
            peer,
            endpoint: me(),
            chosen: "Bea".to_owned(),
            last: true,
        };
        let race = |facade: &mut Recorder, moment| {
            run(carry(
                facade,
                ToFacade::MoveRace {
                    identity: me(),
                    moment: Box::new(moment),
                },
                0,
                start(),
                &|_| {},
            ))
        };
        assert!(race(&mut facade, picker).is_empty(), "nothing raced");
        assert!(SAID.lock().expect("unpoisoned").is_empty(), "nothing said");
        let answered = race(&mut facade, shown);
        assert_eq!(answered, vec![(me(), vec![Update::Done(Command::Reopen)])]);
        assert_eq!(
            *SAID.lock().expect("unpoisoned"),
            ["race hook: move race delete-chosen: deleted Bea"]
        );
    }

    /// An add act is carried to the facade as the act itself, answering
    /// nothing. Mutation: the `ToFacade::Add` arm dropping the act fails
    /// the `added` assert.
    #[test]
    fn an_add_act_is_carried_to_the_facade() {
        let mut facade = Recorder::new(vec![me()], me());
        let note = |_| {};
        let act = AddAct::Create {
            name: "Work".to_owned(),
            surname: None,
            photo: None,
        };
        let add = |facade: &mut Recorder, act| {
            run(carry(facade, ToFacade::Add(act), 0, start(), &note)).is_empty()
        };
        assert!(add(&mut facade, AddAct::Opened));
        assert!(add(&mut facade, act.clone()));
        assert_eq!(facade.added, vec![AddAct::Opened, act]);
        assert!(facade.ran.is_empty(), "an add act runs no command");
    }

    /// An identity act is carried to the facade as the act itself with the
    /// moment the hub stamped it on the loop's clock -- not the moment the
    /// loop takes it up -- and the clock it is taken up on, answering
    /// nothing. Mutations: the arm dropping the act fails the `changed`
    /// assert; `asked_at` read as `now` fails the stamp assert.
    #[test]
    fn an_identity_act_is_carried_to_the_facade_stamped_on_the_loops_clock() {
        let mut facade = Recorder::new(vec![me()], me());
        let note = |_| {};
        let zero = Instant::now();
        let asked = zero + Duration::from_millis(1_500);
        let carried = run(carry(
            &mut facade,
            ToFacade::Identity {
                act: IdentityAct::MakeDefault(me()),
                asked,
            },
            4_000,
            zero,
            &note,
        ));
        assert!(carried.is_empty());
        assert_eq!(
            facade.changed,
            vec![(IdentityAct::MakeDefault(me()), 1_500, 4_000)]
        );
        assert!(facade.ran.is_empty(), "an identity act runs no command");
    }

    /// What came of an identity act reaches the view after the held rows
    /// of the same ask, never before them: the model lands a Remove done
    /// on the list as it now is. Mutations: `tell_identities` draining the
    /// tolds before the rows -- the order assert fails; never draining
    /// them -- the told assert fails.
    #[test]
    fn what_came_of_an_identity_act_is_told_after_the_held_list() {
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let mut link = hub.attach(Arc::new(|| {}));
        let counted = IdentityTold::RemoveCount {
            identity: other(),
            count: 3,
        };
        let sent = counted.clone();
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me(), other()], me());
                recorder.rows = Some(rows(&["a", "b"]));
                recorder.change_told = vec![sent];
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        let mut order = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !order.contains(&"told") {
            assert!(Instant::now() < deadline, "told within 10 s: {order:?}");
            for message in link.take() {
                match message {
                    crate::hub::ToView::Identities(_) => order.push("rows"),
                    crate::hub::ToView::Identity(told) => {
                        assert_eq!(told, counted);
                        order.push("told");
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(order, ["rows", "told"]);
        let _ = facade.close(Duration::from_secs(5));
    }

    /// A front the roster moved with no switch the view started -- a
    /// Remove done of the front -- reaches the hub's copy and the view,
    /// which are told the roster's list and front. Mutations:
    /// `tell_identities` not telling the held list -- the `Held` assert
    /// fails; telling it from `held_identities`' rows alone -- the same,
    /// the rows here being unchanged.
    #[test]
    fn a_front_the_roster_moved_is_told_to_the_hub_and_the_view() {
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let mut link = hub.attach(Arc::new(|| {}));
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me(), other()], me());
                recorder.moves_front = Some((vec![other()], other()));
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        hub.command(Some(me()), Command::Reopen).expect("sent");
        let moved = Held {
            held: vec![other()],
            front: other(),
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut told = Vec::new();
        while !told.contains(&moved) {
            assert!(Instant::now() < deadline, "told within 10 s: {told:?}");
            for message in link.take() {
                if let crate::hub::ToView::HeldAt(held, _) = message {
                    told.push(held);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut late = hub.attach(Arc::new(|| {}));
        assert!(
            late.take()
                .iter()
                .any(|m| matches!(m, crate::hub::ToView::Held(h) if *h == moved)),
            "a view attached after is named the roster's front"
        );
        let _ = facade.close(Duration::from_secs(5));
    }

    /// The roster moves its own front (the front removed, a turn's end) in
    /// the turn a switch to `other()` is accepted in and not yet carried:
    /// no `HeldAt` names the roster's front, a view attached meanwhile is
    /// named the target, and once the facade carries the switch the hub, a
    /// view attached after and the roster's list agree on it. With the
    /// target gone from the roster's list the hub is told the roster's
    /// front instead. Mutations: `held_now` applying the roster's front
    /// while a switch waits fails the `!fronts.contains(&third())` assert
    /// of the first case; keeping the hub's front for a target no longer
    /// held (dropping `&& now.held.contains(&held.front)` in `held_now`)
    /// fails the second case's `!fronts.contains(&other())` assert;
    /// `front_carried` never reconciling fails
    /// neither (the cases agree already) and is pinned by
    /// `hub::tests::a_switch_the_roster_turned_down_is_taken_back_when_carried`.
    #[test]
    fn a_roster_front_move_while_a_switch_is_parked_is_told_once_it_is_carried() {
        use crate::hub::ToView;
        use interweave_human_app_core::Crossing;
        fn third() -> EndpointId {
            interweave_test_support::endpoint_keys::endpoint_id("third")
        }
        // (the roster's list and front after the turn, the front told last)
        let cases = [
            (vec![other(), third()], third(), other()),
            (vec![third()], third(), third()),
        ];
        for (list, moved_to, settled) in cases {
            let executor = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_time()
                .build()
                .expect("a runtime");
            let hub = Arc::new(Hub::new());
            let (parked_tx, parked) = std::sync::mpsc::sync_channel(1);
            let (release, release_rx) = std::sync::mpsc::channel();
            let turned = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let turns = Arc::clone(&turned);
            let moves = (list.clone(), moved_to.clone());
            let facade = FacadeLoop::spawn(
                executor.handle().clone(),
                move || {
                    let mut recorder = Recorder::new(vec![me(), other(), third()], me());
                    recorder.parks_turn = Some((parked_tx, release_rx));
                    recorder.moves_in_turn = Some(moves);
                    recorder.turned = turns;
                    Ok(recorder)
                },
                &hub,
                |_| {},
            )
            .expect("spawned");
            parked
                .recv_timeout(Duration::from_secs(10))
                .expect("a turn is under way");
            hub.cross(Crossing::Front(other())).expect("accepted");
            let mut view = hub.attach(Arc::new(|| {}));
            let at_attach = view.take();
            assert!(
                at_attach
                    .iter()
                    .any(|m| matches!(m, ToView::Held(h) if h.front == other())),
                "a view attached meanwhile is named the target"
            );
            release.send(()).expect("released");
            let after = turned.load(std::sync::atomic::Ordering::SeqCst);
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut told = Vec::new();
            while turned.load(std::sync::atomic::Ordering::SeqCst) < after + 3 {
                assert!(Instant::now() < deadline, "turns went on");
                for message in view.take() {
                    if let ToView::HeldAt(held, _) = message {
                        told.push(held);
                    }
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            for message in view.take() {
                if let ToView::HeldAt(held, _) = message {
                    told.push(held);
                }
            }
            let fronts: Vec<_> = told.iter().map(|h| h.front.clone()).collect();
            assert_eq!(fronts.last(), Some(&settled), "{list:?}: {fronts:?}");
            if settled == other() {
                assert!(!fronts.contains(&third()), "never the roster's: {fronts:?}");
            } else {
                assert!(
                    !fronts.contains(&other()),
                    "a target no longer held is never told: {fronts:?}"
                );
            }
            let told_list = &told.last().expect("the list was told").held;
            assert_eq!(told_list, &list, "the roster's list is applied");
            let mut late = hub.attach(Arc::new(|| {}));
            assert!(
                late.take()
                    .iter()
                    .any(|m| matches!(m, ToView::Held(h) if h.front == settled && h.held == list)),
                "a view attached after agrees: {settled:?}"
            );
            let _ = facade.close(Duration::from_secs(5));
        }
    }

    /// Two switches accepted around one facade turn leave the later one:
    /// the loop's poll for a front the roster moved reads the facade's
    /// front after the first was carried out and the second accepted, and
    /// must not tell the first back over the hub's and the view's.
    /// Mutation: `front_carried` applying the roster's front at every
    /// carry, not when none is pending -- the view is told a `HeldAt`
    /// naming the first switch's front and the first assert fails.
    #[test]
    fn two_switches_around_one_turn_leave_the_later_front() {
        use crate::hub::ToView;
        use interweave_human_app_core::Crossing;
        fn third() -> EndpointId {
            interweave_test_support::endpoint_keys::endpoint_id("third")
        }
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let mut link = hub.attach(Arc::new(|| {}));
        let (parked_tx, parked) = std::sync::mpsc::sync_channel(1);
        let (release, release_rx) = std::sync::mpsc::channel();
        let turned = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let turns = Arc::clone(&turned);
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me(), other(), third()], me());
                recorder.parks_switch = Some((parked_tx, release_rx));
                recorder.turned = turns;
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        let mut fronts = Vec::new();
        let mut take = |link: &mut crate::hub::ViewLink| {
            for message in link.take() {
                if let ToView::HeldAt(held, _) = message {
                    fronts.push(held.front);
                }
            }
        };
        hub.set_focused(true);
        hub.cross(Crossing::Front(other())).expect("accepted");
        parked
            .recv_timeout(Duration::from_secs(10))
            .expect("the first switch is being carried out");
        hub.cross(Crossing::Front(third())).expect("accepted");
        release.send(()).expect("released");
        // Turns after the second is carried out: the loop's top, where the
        // front is read, has run between them.
        let after = turned.load(std::sync::atomic::Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(10);
        while turned.load(std::sync::atomic::Ordering::SeqCst) < after + 3 {
            assert!(Instant::now() < deadline, "turns went on");
            take(&mut link);
            std::thread::sleep(Duration::from_millis(10));
        }
        take(&mut link);
        assert!(
            !fronts.contains(&other()),
            "the first switch's front is not told back: {fronts:?}"
        );
        let mut late = hub.attach(Arc::new(|| {}));
        assert!(
            late.take()
                .iter()
                .any(|m| matches!(m, ToView::Held(h) if h.front == third())),
            "a view attached after is named the later front"
        );
        // An arrival for the later front, under focus, is read there.
        hub.update(0, &third(), received());
        assert_eq!(
            hub.notices().wait_change(Duration::ZERO),
            None,
            "posts nothing"
        );
        let _ = facade.close(Duration::from_secs(5));
    }

    /// A received message, as an arrival.
    fn received() -> Update {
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

    /// An identity the facade holds in a turn is named to the view before
    /// anything else of the turn: `HeldMore`, then its start, then what
    /// the add came to, then the turn's own updates, which name it. A
    /// model side drops an update for an identity it was not told of.
    /// Mutation: `tell_held_more` called after `publish` -- the turn's
    /// update for the identity comes before `HeldMore` and the order
    /// assert fails.
    #[test]
    fn a_created_identity_is_named_before_any_update_for_it() {
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let mut link = hub.attach(Arc::new(|| {}));
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me()], me());
                recorder.holds_in_turn = Some(other());
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        let mut seen: Vec<&'static str> = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !seen.contains(&"update") {
            assert!(std::time::Instant::now() < deadline, "told: {seen:?}");
            for message in link.take() {
                match message {
                    crate::hub::ToView::HeldMore(more) if more == [other()] => {
                        seen.push("held more");
                    }
                    crate::hub::ToView::Update(identity, update) if identity == other() => {
                        seen.push(if matches!(*update, Update::Started(_)) {
                            "started"
                        } else {
                            "update"
                        });
                    }
                    crate::hub::ToView::Add(AddTold::Held(held)) if held == other() => {
                        seen.push("told held");
                    }
                    _ => {}
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(seen, ["held more", "started", "told held", "update"]);
        // A view attached after it is told the identity held.
        let mut later = hub.attach(Arc::new(|| {}));
        let held = later.take().into_iter().find_map(|m| match m {
            crate::hub::ToView::Held(held) => Some(held),
            _ => None,
        });
        assert_eq!(
            held.map(|h| h.held),
            Some(vec![me(), other()]),
            "a later view is told the new identity"
        );
        let _ = facade.close(std::time::Duration::from_secs(5));
    }

    /// A facade kept past its stop's grace takes no turn after it: a turn
    /// there would end its Create on a hub that no longer hears it, the
    /// identity made and the form closed with nobody told
    /// (`tests/adding.rs`,
    /// `a_form_left_while_the_start_waits_for_the_older_facade_is_settled`).
    /// Mutation: the loop's turn not asking `Hub::serves` -- the turn after
    /// the release is counted.
    #[test]
    fn a_facade_past_its_stop_takes_no_turn() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration, Instant};
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let turned = Arc::new(AtomicUsize::new(0));
        let (parked_tell, parked) = std::sync::mpsc::sync_channel(1);
        let (release, released) = std::sync::mpsc::channel();
        let counted = Arc::clone(&turned);
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me()], me());
                recorder.turned = counted;
                recorder.blocks = Some((parked_tell, released));
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        parked
            .recv_timeout(Duration::from_secs(10))
            .expect("the command blocks the thread");
        assert!(
            !facade.close(Duration::from_millis(200)),
            "the facade is kept past its grace"
        );
        let at_stop = turned.load(Ordering::SeqCst);
        release.send(()).expect("the thread waits");
        let deadline = Instant::now() + Duration::from_secs(10);
        while hub.facade_alive() {
            assert!(Instant::now() < deadline, "the thread ends");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            turned.load(Ordering::SeqCst),
            at_stop,
            "no turn after the stop"
        );
    }

    /// A stop that lands while a batch is carried out reaches the facade
    /// before the add act after it in that batch: the facade is told
    /// `stop_serving` between the command that was running at the stop and
    /// the act, so the roster defers the act and polls no add on a hub
    /// that no longer hears it. The loop is held at its first wait, so the
    /// command and the act are taken in one batch, and the command blocks
    /// until the stop is retired. Mutation: the loop not asking
    /// `Hub::serves` before each message of a batch (the turn's own ask
    /// comes after the batch) -- the events read `command, add`.
    #[test]
    fn a_stop_during_a_batch_stops_the_acts_after_it() {
        use std::time::{Duration, Instant};
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .expect("a runtime");
        let hub = Arc::new(Hub::new());
        let events = Arc::new(Mutex::new(Vec::new()));
        let (parked_tell, parked) = std::sync::mpsc::sync_channel(1);
        let (release, released) = std::sync::mpsc::channel();
        let (go, gate) = std::sync::mpsc::channel();
        let into = Arc::clone(&events);
        let facade = FacadeLoop::spawn(
            executor.handle().clone(),
            move || {
                let mut recorder = Recorder::new(vec![me()], me());
                recorder.events = into;
                recorder.blocks = Some((parked_tell, released));
                recorder.gate = Some(gate);
                Ok(recorder)
            },
            &hub,
            |_| {},
        )
        .expect("spawned");
        assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        assert_eq!(hub.add(AddAct::Opened), Ok(()));
        go.send(()).expect("the loop waits at its gate");
        parked
            .recv_timeout(Duration::from_secs(10))
            .expect("the command blocks the thread");
        assert!(
            !facade.close(Duration::from_millis(200)),
            "the facade is kept past its grace"
        );
        release.send(()).expect("the thread waits");
        let deadline = Instant::now() + Duration::from_secs(10);
        while hub.facade_alive() {
            assert!(Instant::now() < deadline, "the thread ends");
            std::thread::sleep(Duration::from_millis(10));
        }
        let events = events.lock().expect("unpoisoned").clone();
        assert!(
            events.starts_with(&["command", "stop_serving", "add"]),
            "stopped before the act was carried: {events:?}"
        );
    }

    /// Every command the hub accepted before the close is handed to the
    /// loop to carry out, and none is accepted after it. Mutation: the
    /// close not draining what waits.
    #[test]
    fn closing_hands_back_every_command_accepted_before_it() {
        let hub = Hub::new();
        let (sender, mut waiting) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(sender, held());
        for _ in 0..3 {
            assert_eq!(hub.command(None, Command::Reopen), Ok(()));
        }
        let accepted = closing(&hub, generation, &mut waiting);
        let stamp = Instant::now();
        assert_eq!(
            accepted
                .into_iter()
                .map(|m| m.stamped_as(stamp))
                .collect::<Vec<_>>(),
            vec![
                ToFacade::Command {
                    identity: None,
                    command: Command::Reopen,
                    asked: stamp,
                };
                3
            ]
        );
        assert_eq!(hub.command(None, Command::Reopen), Err(Command::Reopen));
    }

    /// #495 review F3: the side drops while the facade still counts as
    /// alive, and the hub hears it ended only after, on a plain drop and on
    /// an unwind alike. Mutation: `Held`'s fields in the other order.
    #[test]
    fn the_side_drops_before_the_hub_hears_the_thread_ended() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        struct Probe {
            hub: Arc<Hub>,
            alive_at_drop: Arc<AtomicBool>,
        }
        impl Drop for Probe {
            fn drop(&mut self) {
                self.alive_at_drop
                    .store(self.hub.facade_alive(), Ordering::SeqCst);
            }
        }
        for unwind in [false, true] {
            let hub = Arc::new(Hub::new());
            let (sender, _waiting) = tokio::sync::mpsc::unbounded_channel();
            let generation = hub.started(sender, held());
            let seen = Arc::new(AtomicBool::new(false));
            let held = super::Held {
                side: Probe {
                    hub: Arc::clone(&hub),
                    alive_at_drop: Arc::clone(&seen),
                },
                _ends: super::Ends {
                    hub: Arc::clone(&hub),
                    generation,
                },
            };
            if unwind {
                let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                    let _held = held;
                    panic!("the facade's thread unwinds");
                }));
                assert!(ended.is_err());
            } else {
                drop(held);
            }
            assert!(
                seen.load(Ordering::SeqCst),
                "unwind {unwind}: alive as the side dropped"
            );
            assert!(!hub.facade_alive(), "unwind {unwind}: ended after");
        }
    }
}
