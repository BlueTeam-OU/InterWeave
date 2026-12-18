// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade side on a thread of its own, with its own runtime.
//!
//! Why not the window's thread: a session whose events go undrained stops
//! answering keepalive pings and loses its lease (`ipc-client`), so the
//! facade turns on its own schedule, whatever the window is doing. And
//! why a multi-thread runtime with one worker: the IPC client's reader
//! task then runs on that worker, so a store call that blocks this thread
//! (an fsync) cannot starve the pings either.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use interweave_human_app_core::{
    AddAct, AddTold, Command, Crossing, Facade, IdentityAct, IdentityTold, RosterError, Routed,
    SwitchOutcome, Update,
};
use interweave_human_store::StoreError;
use interweave_human_ui_model::HeldIdentity;
use interweave_transport_api::EndpointId;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// How many messages wait for the window at most. When the window falls
/// that far behind, the facade thread waits for it before it hands over
/// more: it then stops draining, so what is still arriving stays in the
/// daemon's bounded endpoint queue, and what was drained is in the store
/// already. A window that stalls costs the process this many messages of
/// memory, not one per message sent to it -- and, stalled past the
/// keepalive miss threshold under sustained traffic, its lease, as any
/// session that leaves its events undrained (LOCAL-IPC.md); it then
/// reconnects. Bounded memory is the side of that trade AGENTS.md
/// section 6 takes.
pub const TO_WINDOW: usize = 256;

/// How long the facade waits for a command before it turns anyway.
const POLL: Duration = Duration::from_millis(100);

/// How often whether a daemon serves the profile is asked again.
const DAEMON_PROBE: Duration = Duration::from_secs(1);

/// What the window's side sends.
#[derive(Debug)]
pub enum ToFacade {
    /// Carry out `command` as `identity`; `None` as the identity in
    /// front, which the window sends only before it was told the
    /// identities held ([`FacadeThread::held`]): no switch can come before
    /// that, so the identity in front is then the one its model shows.
    Command {
        /// The identity it is for, when the window knows it.
        identity: Option<EndpointId>,
        /// What to carry out.
        command: Command,
        /// When the window sent it: the press's moment, on the window's
        /// side like [`Self::Identity`]'s, for the own card's Save, which
        /// the facade bounds from the press (`CHANGE_QUEUE_WAIT_MS`).
        asked: Instant,
    },
    /// Bring this identity in front: sent after every command of the
    /// identity it replaces, which therefore runs first
    /// (`interweave_human_app_core::ModelSide::switch`).
    Front(EndpointId),
    /// What the person did with the add form or the list of identities
    /// (`Facade::add`): no identity's, so it names none.
    Add(AddAct),
    /// What the person did that changes an identity -- the Remove
    /// dialog's opening, its Remove, Make default or its Undo
    /// (`Facade::change`) -- and when the window took it, which is the
    /// press's moment: the roster judges how long the act waited in this
    /// queue against `CHANGE_QUEUE_WAIT_MS` from it, so it is stamped on
    /// the window's side, never when this thread takes it up
    /// (`a_remove_taken_up_past_its_bound_ends_failed_with_the_key_at_its_path`).
    Identity {
        /// The act.
        act: IdentityAct,
        /// When the window took it.
        asked: Instant,
    },
    /// TEST BUILDS ONLY: Move's dialog of `identity` stands at `moment`;
    /// the race `INTERWEAVE_TEST_MOVE_RACE` names acts there, once
    /// (`src/move_race.rs`).
    #[cfg(any(test, feature = "test-hooks"))]
    MoveRace {
        /// The identity whose model shows the dialog.
        identity: EndpointId,
        /// Where the dialog stands.
        moment: interweave_human_app_core::test_hooks::MoveMoment,
    },
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`; desktop-e2e's
    /// `the_client_this_suite_starts_has_no_relist_hook`): every held
    /// identity lists its conversation summaries again, as a real
    /// `ClientEvent::UnreadInStore` makes it
    /// (`Facade::relist_as_unread_in_store`), sent by SIGUSR2
    /// (`src/relist.rs`).
    #[cfg(any(test, feature = "test-hooks"))]
    Relist,
    /// Close the session and stop. The lease is released; the daemon is
    /// not asked to stop (ADR-0040).
    Close,
}

/// The identities a facade holds, as the window is told them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// In held order.
    pub held: Vec<EndpointId>,
    /// In front at start.
    pub front: EndpointId,
}

/// Why a facade could not be built: a class, never content, so the window
/// says what happened and not what the store holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FacadeFault {
    /// The store could not be read at start: its pending rows, a card's
    /// creation time, or an identity's joined channels.
    Store,
    /// More identities than a client holds (`RosterError::OverBound`).
    OverBound,
}

impl From<StoreError> for FacadeFault {
    fn from(_: StoreError) -> Self {
        Self::Store
    }
}

impl From<RosterError> for FacadeFault {
    fn from(e: RosterError) -> Self {
        match e {
            RosterError::Store(_) => Self::Store,
            RosterError::OverBound => Self::OverBound,
        }
    }
}

/// What the facade's side sends back.
#[derive(Debug)]
pub enum FromFacade {
    /// An update for the model side, for the identity it names (boxed:
    /// it is large, the others are not).
    Update(EndpointId, Box<Update>),
    /// Whether a daemon serves the profile changed.
    /// `None` when the lock cannot tell.
    Daemon(Option<bool>),
    /// The store could not be listed at start: what it holds stays
    /// unshown this session. A class, never content.
    ListingFailed,
    /// The facade could not be built, for the class it carries. Nothing
    /// is sent or received this session.
    FacadeFailed(FacadeFault),
    /// The held identities as their rows read them, sent at start and
    /// when they change, never at a turn that changed nothing
    /// (`Roster::held_if_changed`).
    Held(Vec<HeldIdentity>),
    /// Identities held since start, made while the facade runs
    /// (`Facade::take_held_more`): sent before any update for them and
    /// before the held list that names them, so the window gives each a
    /// model (`ModelSide::hold_more`) before it is told anything of it.
    HeldMore(Vec<EndpointId>),
    /// What came of an add form's act or of a settle
    /// (`Facade::take_add_told`).
    Add(AddTold),
    /// What came of an identity act, or what the endpoint list told
    /// (`Facade::take_change_told`): sent after the held list of the same
    /// turn, so a Remove done or an identity that left lands on the list
    /// without it.
    Identity(IdentityTold),
    /// The session is closed and the thread is ending.
    Closed,
}

/// The window's handle on the facade thread.
pub struct FacadeThread {
    // Not bounded by a number. What fills it: the person's actions, at
    // most one take of the view's bounded queue per turn of the window;
    // and a focused window's MarkRead for each unread row it shows, which
    // inbound traffic drives. ModelSide sends a command once while it is
    // in flight, so what can wait is at most one per action and per
    // unread row the model holds -- rows the store holds, bounded by its
    // quota, or the disk when none is set. The facade takes every command
    // waiting at each iteration, which is latency, not the bound.
    to_facade: UnboundedSender<ToFacade>,
    from_facade: mpsc::Receiver<FromFacade>,
    /// The thread's end has been handed to a take, as `Closed` sent or as
    /// a disconnected channel (a thread that panicked unwinds past its
    /// `Closed`): told once, however many takes follow.
    gone: AtomicBool,
    /// A wake is asked of the window and not yet answered by a take: one
    /// at a time, however many messages wait.
    woken: Arc<AtomicBool>,
    /// The identities held and the one in front at start, set once the
    /// facade is built and before its first message is sent, and grown
    /// by each identity held later before its [`FromFacade::HeldMore`]
    /// is sent; an identity that leaves is out of it before the held list
    /// without it is sent. Beside the queue rather than in it: the queue's bound
    /// counts what the window has not taken of the facade's output, as it
    /// did with one identity, and a facade waiting on a full queue must
    /// still have turned once
    /// (`closing_while_the_facade_waits_on_a_full_queue_completes`).
    held: Arc<Mutex<Option<Held>>>,
    thread: Option<JoinHandle<()>>,
}

impl FacadeThread {
    /// Start the facade `make` builds -- the roster, or a facade side
    /// alone -- on a thread of its own (`make` fails with the class of
    /// what could not be built, [`FacadeFault`]).
    /// `daemon_present` asks whether a daemon serves the profile (`Err`
    /// when it cannot tell: that is logged once per change, never read as
    /// "absent").
    /// `notify` is called, from the facade thread, when there is something
    /// to take and no wake is outstanding: the window schedules a turn
    /// with it, and its next [`take`](Self::take) answers it. `report`
    /// takes the thread's log lines (stderr, in the app).
    ///
    /// # Errors
    /// When the thread or its runtime cannot be started.
    pub fn spawn<F: Facade + 'static>(
        make: impl FnOnce() -> Result<F, FacadeFault> + Send + 'static,
        daemon_present: impl Fn() -> Result<bool, String> + Send + 'static,
        notify: Arc<dyn Fn() + Send + Sync>,
        report: fn(&str),
    ) -> std::io::Result<Self> {
        Self::spawn_bounded(make, daemon_present, notify, report, TO_WINDOW)
    }

    /// [`spawn`](Self::spawn), with at most `capacity` messages waiting
    /// for the window instead of [`TO_WINDOW`].
    ///
    /// # Errors
    /// When the thread or its runtime cannot be started.
    #[expect(
        clippy::too_many_lines,
        reason = "one thread body: the loop's one match over every ToFacade message, in the order sent"
    )]
    pub fn spawn_bounded<F: Facade + 'static>(
        make: impl FnOnce() -> Result<F, FacadeFault> + Send + 'static,
        daemon_present: impl Fn() -> Result<bool, String> + Send + 'static,
        notify: Arc<dyn Fn() + Send + Sync>,
        report: fn(&str),
        capacity: usize,
    ) -> std::io::Result<Self> {
        let (to_facade, mut commands) = unbounded_channel();
        let (send, from_facade) = mpsc::sync_channel(capacity);
        let woken = Arc::new(AtomicBool::new(false));
        let wake = Arc::clone(&woken);
        let held = Arc::new(Mutex::new(None));
        let named = Arc::clone(&held);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let thread = std::thread::Builder::new()
            .name("human-facade".to_owned())
            .spawn(move || {
                let start = Instant::now();
                let now = || u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
                // A moment the window stamped, on the same clock as `now`.
                let at = |moment: Instant| {
                    u64::try_from(moment.saturating_duration_since(start).as_millis())
                        .unwrap_or(u64::MAX)
                };
                let out = |message: FromFacade| {
                    // Waits while the window holds `capacity` untaken: the
                    // backpressure the bound is for. A window that closes
                    // drains it; one that is gone drops the receiver, and
                    // the send fails instead -- nothing to tell then.
                    if send.send(message).is_err() {
                        return;
                    }
                    // Sent before the flag is read, and the take clears
                    // the flag before it reads: a message is either in
                    // that take or asks a wake of its own.
                    if !wake.swap(true, Ordering::SeqCst) {
                        notify();
                    }
                };
                runtime.block_on(async move {
                    let mut side = match make() {
                        Ok(side) => side,
                        Err(fault) => {
                            out(FromFacade::FacadeFailed(fault));
                            return;
                        }
                    };
                    if side.front_unread() {
                        // The class only: the row names an identity. The
                        // line names no fallback: the roster chose the
                        // default or the first, and this thread does not
                        // know which.
                        report(
                            "the identity last in front could not be read; \
                             the start went on without it",
                        );
                    }
                    // Before any message: a take that holds an update
                    // finds the identities named.
                    *named.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held {
                        held: side.held(),
                        front: side.front(),
                    });
                    // The windowed start (design/2026-10-27-start-window.md):
                    // each conversation's summary and the contacts without
                    // their photos, no backlog; a conversation's rows are
                    // read a page at a time as its window asks
                    // (`the_desktop_starts_windowed_and_an_opened_conversation_reads_one_page`).
                    for (identity, start) in side.start() {
                        match start {
                            Ok(start) => out(FromFacade::Update(
                                identity,
                                Box::new(Update::Started(Box::new(start))),
                            )),
                            Err(_) => out(FromFacade::ListingFailed),
                        }
                    }
                    if let Some(held) = side.held_identities() {
                        out(FromFacade::Held(held));
                    }
                    let routed = |routed: Routed| {
                        for (identity, updates) in routed {
                            for update in updates {
                                out(FromFacade::Update(identity.clone(), Box::new(update)));
                            }
                        }
                    };
                    // After a turn and after an add act, either of which
                    // may hold an identity (`Roster::hold_added`), and
                    // before anything else is sent, the turn's own updates
                    // included: the identities held since, then each
                    // one's start, then -- after the caller's own -- the
                    // held list. The window drops an update for an
                    // identity it has no model of (`ModelSide::apply_as`
                    // answers false), and a held list told before that
                    // model existed reaches it at the list's next change
                    // (`ModelSide::hold_more`); the order is held by
                    // `a_record_left_by_an_earlier_run_is_settled_at_start_through_the_real_thread`.
                    let held_more = |side: &mut F| {
                        let more = side.take_held_more();
                        if !more.is_empty() {
                            if let Some(named) = named
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .as_mut()
                            {
                                named.held = side.held();
                            }
                            out(FromFacade::HeldMore(
                                more.iter().map(|(identity, _)| identity.clone()).collect(),
                            ));
                            for (identity, start) in more {
                                match start {
                                    Ok(start) => out(FromFacade::Update(
                                        identity,
                                        Box::new(Update::Started(Box::new(start))),
                                    )),
                                    Err(_) => out(FromFacade::ListingFailed),
                                }
                            }
                        }
                        for told in side.take_add_told() {
                            out(FromFacade::Add(told));
                        }
                    };
                    let mut daemon: Option<Option<bool>> = None;
                    let mut cannot_tell: Option<String> = None;
                    let mut probed: Option<Instant> = None;
                    loop {
                        let first = tokio::select! {
                            message = commands.recv() => Some(message),
                            () = tokio::time::sleep(POLL) => None,
                        };
                        // Every command waiting now rather than one per
                        // turn: a burst -- a focused window marking each
                        // unread row it shows -- is carried out before the
                        // next turn instead of a turn apart each. A
                        // latency choice: one per turn would carry out the
                        // same commands in the same order, later.
                        let mut waiting: Vec<Option<ToFacade>> = first.into_iter().collect();
                        while let Ok(more) = commands.try_recv() {
                            waiting.push(Some(more));
                        }
                        let mut closing = false;
                        for message in waiting {
                            // In the order sent: a switch's commands of
                            // the old front run before the switch itself.
                            match message {
                                Some(ToFacade::Command {
                                    identity,
                                    command,
                                    asked,
                                }) => {
                                    let identity = identity.unwrap_or_else(|| side.front());
                                    if let Some(answer) = side
                                        .execute_asked(&identity, command, at(asked), now())
                                        .await
                                    {
                                        routed(answer);
                                    }
                                }
                                Some(ToFacade::Front(to)) => {
                                    // A row that could not be written leaves
                                    // the next start in front of what it
                                    // said before; the switch stands.
                                    if let SwitchOutcome::Switched { remembered: Err(_) } =
                                        side.set_front(&to)
                                    {
                                        report("the identity in front could not be remembered");
                                    }
                                }
                                Some(ToFacade::Add(act)) => {
                                    side.add(act, now());
                                    held_more(&mut side);
                                }
                                // What came of it is sent after this
                                // iteration's turn and its held list.
                                Some(ToFacade::Identity { act, asked }) => {
                                    side.change(act, at(asked), now()).await;
                                }
                                // The line on standard error is what a
                                // tester reads to know what the race did,
                                // or that it wrote nothing.
                                #[cfg(any(test, feature = "test-hooks"))]
                                Some(ToFacade::MoveRace { identity, moment }) => {
                                    if let Some((answer, line)) = side.race_move(&identity, &moment)
                                    {
                                        eprintln!("human-desktop: test-hooks: {line}");
                                        routed(answer);
                                    }
                                }
                                #[cfg(any(test, feature = "test-hooks"))]
                                Some(ToFacade::Relist) => {
                                    crate::relist::hand_on(&mut side, routed, report);
                                }
                                Some(ToFacade::Close) | None => {
                                    closing = true;
                                    break;
                                }
                            }
                        }
                        if closing {
                            side.close().await;
                            break;
                        }
                        let turned = side.turn(now()).await;
                        // Before the turn's own updates: a turn that holds
                        // an identity routes it the first identity's
                        // connectivity in the same answer
                        // (`Roster::turn`), which its model must exist for.
                        held_more(&mut side);
                        routed(turned);
                        // After the commands and the turn: either may
                        // change what an identity's row says.
                        if let Some(held) = side.held_identities() {
                            // An identity a Remove or the rule took is out
                            // of the handle's list before the list without
                            // it is sent.
                            if let Some(named) = named
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .as_mut()
                            {
                                named.held = side.held();
                            }
                            out(FromFacade::Held(held));
                        }
                        // After the held list: a Remove done, an identity
                        // that left and a default set land on the list as
                        // it now is (`ModelSide::change_told`).
                        for told in side.take_change_told() {
                            out(FromFacade::Identity(told));
                        }
                        if probed.is_none_or(|at| at.elapsed() >= DAEMON_PROBE) {
                            probed = Some(Instant::now());
                            let answer = daemon_present();
                            let seen = answer.as_ref().ok().copied();
                            // The window hears every change, cannot-tell
                            // included: an earlier "no daemon" must not
                            // outlive a lock that can no longer answer.
                            if daemon != Some(seen) {
                                daemon = Some(seen);
                                out(FromFacade::Daemon(seen));
                            }
                            match answer {
                                Ok(_) => cannot_tell = None,
                                // Said once, and again only when the reason
                                // changes.
                                Err(why) => {
                                    if cannot_tell.as_ref() != Some(&why) {
                                        report(&format!(
                                            "whether the transport daemon runs cannot be told: \
                                             {why}"
                                        ));
                                        cannot_tell = Some(why);
                                    }
                                }
                            }
                        }
                    }
                });
                out(FromFacade::Closed);
            })?;
        Ok(Self {
            to_facade,
            from_facade,
            gone: AtomicBool::new(false),
            woken,
            held,
            thread: Some(thread),
        })
    }

    /// Ask the facade to carry out `command` as `identity`, or as the
    /// identity in front for `None` ([`ToFacade::Command`]). False once the
    /// facade thread has ended.
    #[must_use]
    pub fn command(&self, identity: Option<EndpointId>, command: Command) -> bool {
        self.command_back(identity, command).is_ok()
    }

    /// [`Self::command`], giving the command back when the thread has
    /// ended, so the caller can end it as failed.
    ///
    /// # Errors
    /// The command itself, once the facade thread has ended.
    pub fn command_back(
        &self,
        identity: Option<EndpointId>,
        command: Command,
    ) -> Result<(), Command> {
        self.to_facade
            .send(ToFacade::Command {
                identity,
                command,
                asked: Instant::now(),
            })
            .map_err(|refused| match refused.0 {
                ToFacade::Command { command, .. } => command,
                _ => unreachable!("the message sent was a command"),
            })
    }

    /// Hand over what the model side sends across: a command as the
    /// identity it names, or the switch. False once the facade thread has
    /// ended.
    #[must_use]
    pub fn cross(&self, crossing: Crossing) -> bool {
        self.cross_back(crossing).is_ok()
    }

    /// [`Self::cross`], giving the crossing back when the thread has
    /// ended, so the caller can end its command as failed.
    ///
    /// # Errors
    /// The crossing itself, once the facade thread has ended.
    pub fn cross_back(&self, crossing: Crossing) -> Result<(), Crossing> {
        let message = match crossing {
            Crossing::Command { identity, command } => ToFacade::Command {
                identity: Some(identity),
                command,
                asked: Instant::now(),
            },
            Crossing::Front(to) => ToFacade::Front(to),
        };
        self.to_facade
            .send(message)
            .map_err(|refused| match refused.0 {
                ToFacade::Command {
                    identity: Some(identity),
                    command,
                    ..
                } => Crossing::Command { identity, command },
                ToFacade::Front(to) => Crossing::Front(to),
                _ => unreachable!("the message sent was a crossing"),
            })
    }

    /// TEST BUILDS ONLY (unit tests): a handle on a thread that is not
    /// there. The command receiver is dropped while the sender of what
    /// the window takes is returned and alive, which is the state a
    /// thread is in between its future ending and its `Closed`: a send is
    /// refused, and `take` finds no disconnect.
    #[cfg(test)]
    pub(crate) fn without_thread() -> (Self, mpsc::SyncSender<FromFacade>) {
        let (to_facade, commands) = unbounded_channel();
        drop(commands);
        let (send, from_facade) = mpsc::sync_channel(1);
        let this = Self {
            to_facade,
            from_facade,
            gone: AtomicBool::new(false),
            woken: Arc::new(AtomicBool::new(false)),
            held: Arc::new(Mutex::new(None)),
            thread: None,
        };
        (this, send)
    }

    /// Hand over what the person did with the add form or the list of
    /// identities ([`ToFacade::Add`]); what came of it comes back as
    /// [`FromFacade::Add`]. False once the facade thread has ended.
    #[must_use]
    pub fn add(&self, act: AddAct) -> bool {
        self.to_facade.send(ToFacade::Add(act)).is_ok()
    }

    /// Hand over what the person did that changes an identity, taken by
    /// the window at `asked` ([`ToFacade::Identity`]); what came of it
    /// comes back as [`FromFacade::Identity`]. False once the facade
    /// thread has ended.
    #[must_use]
    pub fn change(&self, act: IdentityAct, asked: Instant) -> bool {
        self.to_facade
            .send(ToFacade::Identity { act, asked })
            .is_ok()
    }

    /// TEST BUILDS ONLY: tell the facade where `identity`'s Move dialog
    /// stands ([`ToFacade::MoveRace`]). False once the facade thread has
    /// ended.
    #[cfg(any(test, feature = "test-hooks"))]
    #[must_use]
    pub fn race_move(
        &self,
        identity: EndpointId,
        moment: interweave_human_app_core::test_hooks::MoveMoment,
    ) -> bool {
        self.to_facade
            .send(ToFacade::MoveRace { identity, moment })
            .is_ok()
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`; desktop-e2e's
    /// `the_client_this_suite_starts_has_no_relist_hook`): what asks the
    /// facade to list every held
    /// identity's summaries again ([`ToFacade::Relist`]), for a thread
    /// other than the window's (SIGUSR2's watch, `src/relist.rs`); it
    /// answers false once the facade thread has ended. Its sender keeps
    /// the command channel open, so a handle dropped without
    /// [`close`](Self::close) no longer ends the thread by dropping it;
    /// the window always closes (src/window.rs).
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn relister(&self) -> impl Fn() -> bool + Send + 'static {
        let to_facade = self.to_facade.clone();
        move || to_facade.send(ToFacade::Relist).is_ok()
    }

    /// The identities held, in held order, and the one in front at start:
    /// `None` until the facade is built, and set before its first message,
    /// so a [`take`](Self::take) that returns an update finds it set. An
    /// identity held later is in it before its [`FromFacade::HeldMore`]
    /// is sent, and one that left is out of it before the held list
    /// without it is sent.
    #[must_use]
    pub fn held(&self) -> Option<Held> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What the facade side sent since the last call, in order. Answers
    /// the outstanding wake, so the next message asks for another. A
    /// thread that ended without its `Closed` (it panicked) shows as a
    /// disconnected channel: the first take to find it ends with a
    /// `Closed` of its own making, and none after it does.
    #[must_use]
    pub fn take(&self) -> Vec<FromFacade> {
        self.woken.store(false, Ordering::SeqCst);
        let mut taken = Vec::new();
        loop {
            match self.from_facade.try_recv() {
                Ok(message) => {
                    if matches!(message, FromFacade::Closed) {
                        self.gone.store(true, Ordering::SeqCst);
                    }
                    taken.push(message);
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !self.gone.swap(true, Ordering::SeqCst) {
                        taken.push(FromFacade::Closed);
                    }
                    break;
                }
            }
        }
        taken
    }

    /// Close the session and wait for the thread, at most `wait`. The
    /// lease is released; the daemon keeps running. True when the thread
    /// ended in time.
    #[must_use]
    pub fn close(mut self, wait: Duration) -> bool {
        let _ = self.to_facade.send(ToFacade::Close);
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            match self.from_facade.recv_timeout(Duration::from_millis(20)) {
                // Closed now, or ended already: a thread that ended before
                // the window asked -- its facade could not be built, its
                // Closed taken by a pump -- has dropped its sender.
                Ok(FromFacade::Closed) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Some(thread) = self.thread.take() {
                        let _ = thread.join();
                    }
                    return true;
                }
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        // Past the deadline the process exits anyway: the OS closes the
        // socket, and the daemon releases the lease on its own.
        false
    }
}
