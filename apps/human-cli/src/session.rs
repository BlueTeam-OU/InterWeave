// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The command line's root: the facade side and the model side of
//! `app-core`, pumped on one thread as the desktop's two threads pump them
//! (`apps/human-desktop/src/facade_thread.rs` and `app.rs`), with a
//! scripted surface in the window's place. A verb is a script of view
//! events the model resolves into commands: the command line asks the
//! facade nothing the model would not, which is what makes a verb's test
//! at the model level a test of the verb.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use interweave_human_app_core::{
    Facade, FacadeSide, IdentityTold, ModelSide, Opener, Surface, Update,
};
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_human_ui_model::{UiModel, ViewEvent};
use interweave_local_client_api::AdminBinding;

use crate::Failure;

/// How long the session sleeps between turns while it waits.
pub(crate) const STEP: Duration = Duration::from_millis(20);

/// How often whether a daemon serves the profile is asked again, as the
/// desktop asks it.
const DAEMON_PROBE: Duration = Duration::from_secs(1);

/// How long nothing has to happen before what the daemon had queued for
/// this client counts as handed over.
const QUIET: Duration = Duration::from_millis(200);

/// One take of the scripted surface: resolved against the model as it is
/// when the model side takes it, as a person acts on what is on screen.
type Batch = Box<dyn FnOnce(&UiModel) -> Vec<ViewEvent>>;

/// The surface in the window's place: renders nothing, and hands over the
/// batches a verb scripted, one per take.
#[derive(Default)]
pub(crate) struct Script {
    batches: VecDeque<Batch>,
}

impl Surface for Script {
    fn render(&mut self, _model: &UiModel) {}

    fn take_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.batches
            .pop_front()
            .map_or_else(Vec::new, |batch| batch(model))
    }
}

/// No link is opened, and no platform prompt exists on a command line:
/// the model raises neither without a person activating it, and no verb
/// scripts one.
pub(crate) struct NoOpener;

impl Opener for NoOpener {
    fn open(&mut self, _destination: &str) {}
    fn ask_network_access(&mut self) {}
    fn authenticate(&mut self) {}
}

/// How opening the session ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Opening {
    /// Ready.
    Ready,
    /// No daemon serves the profile.
    NoDaemon,
    /// The facade is still re-opening at the deadline.
    NotYet,
    /// Opening was refused, as the facade says.
    Refused(SessionState),
    /// The store cannot hold unread content: the facade released the lease.
    StorageDegraded,
}

impl Opening {
    /// The failure a verb that needs the session returns.
    pub(crate) fn failure(&self, profile: &str) -> Option<Failure> {
        match self {
            Self::Ready => None,
            Self::NoDaemon => Some(Failure::Unreachable(format!(
                "no daemon is running for profile {profile:?}"
            ))),
            Self::NotYet => Some(Failure::Unreachable(format!(
                "the daemon for profile {profile:?} did not open a session in time"
            ))),
            Self::Refused(SessionState::Refused { problem }) => Some(Failure::Refused(format!(
                "the daemon refused the session: {}",
                crate::output::session_problem(*problem)
            ))),
            Self::Refused(_) => Some(Failure::Refused(
                "the daemon refused the session".to_owned(),
            )),
            Self::StorageDegraded => Some(Failure::Store(
                "the message store cannot hold new messages now".to_owned(),
            )),
        }
    }
}

/// The root.
pub(crate) struct Session<B: interweave_human_transport_client::SessionBinding, A: AdminBinding> {
    facade: FacadeSide<B, A>,
    /// Boxed: the model side grows with every state the human client
    /// holds, and a session is held by value across the `.await` of each
    /// verb and of `close`, so a model side held inline put its whole
    /// size into every one of those futures -- 16 KiB once it held a
    /// replacement's switch, past clippy's `large_futures` bound at about
    /// seventy call sites. Boxed here, the session's own size no longer
    /// follows the model side's, and a field added there next tips no
    /// future (`a_sessions_size_does_not_follow_the_model_sides`).
    model: Box<ModelSide<Script, NoOpener>>,
    state: Option<SessionState>,
    start: Instant,
    daemon: Box<dyn FnMut() -> Option<bool>>,
    probed: Option<Instant>,
    /// What the facade side reported in the last step: replaced at each,
    /// so a verb that never takes them holds one step's worth, not every
    /// message the run received
    /// (`what_a_step_reported_is_held_for_that_step_only`).
    updates: Vec<Update>,
    /// What the identity acts told, until a verb takes it: a Leave's
    /// counts and its ending, one of each per act.
    told: Vec<IdentityTold>,
}

impl<B: interweave_human_transport_client::SessionBinding, A: AdminBinding> Session<B, A> {
    /// A root over `facade`, started as the desktop starts: from the
    /// store's summaries, a conversation's rows read only when it is
    /// opened -- a verb that prints one walks it ([`crate::walk`]).
    /// `daemon` says whether a daemon serves the profile, `None` when it
    /// cannot tell.
    ///
    /// # Errors
    /// [`Failure::Store`] when the store cannot be read.
    pub(crate) fn new(
        mut facade: FacadeSide<B, A>,
        daemon: impl FnMut() -> Option<bool> + 'static,
    ) -> Result<Self, Failure> {
        let start = facade
            .start()
            .map_err(|e| Failure::Store(format!("the message store could not be read: {e}")))?;
        let mut model = Box::new(ModelSide::new(Script::default(), NoOpener));
        // A reply prints the id of what it answers, a send to `<peer>`
        // included, and is never a line to scroll up from (README, "A
        // conversation and a message id").
        model.name_replies_to_default_sends();
        model.apply(Update::Started(Box::new(start)));
        for update in facade.outbound_now() {
            model.apply(update);
        }
        Ok(Self {
            facade,
            model,
            state: None,
            start: Instant::now(),
            daemon: Box::new(daemon),
            probed: None,
            updates: Vec::new(),
            told: Vec::new(),
        })
    }

    fn now(&self) -> u64 {
        let elapsed = u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX);
        #[cfg(test)]
        let elapsed = elapsed.saturating_add(test_clock::skew());
        elapsed
    }

    /// The identity the run speaks as: the one its store's rows are read
    /// and written under, and the one its session leases.
    pub(crate) const fn identity(&self) -> &interweave_transport_api::EndpointId {
        self.facade.speaks_as()
    }

    /// The model.
    pub(crate) const fn model(&self) -> &UiModel {
        self.model.model()
    }

    /// The model side, for what a verb reads off it beyond the model.
    pub(crate) fn side(&mut self) -> &mut ModelSide<Script, NoOpener> {
        &mut self.model
    }

    /// The session as the facade last said it.
    pub(crate) const fn state(&self) -> Option<&SessionState> {
        self.state.as_ref()
    }

    /// What the facade side reported in the last step, in order.
    pub(crate) fn take_updates(&mut self) -> Vec<Update> {
        std::mem::take(&mut self.updates)
    }

    fn apply(&mut self, update: Update) {
        if let Update::Client(ClientEvent::Session(state)) = &update {
            self.state = Some(state.clone());
        }
        self.updates.push(update.clone());
        self.model.apply(update);
    }

    /// Script one take of the surface, for the next [`Self::step`].
    pub(crate) fn will(&mut self, batch: impl FnOnce(&UiModel) -> Vec<ViewEvent> + 'static) {
        self.model.surface_mut().batches.push_back(Box::new(batch));
    }

    /// One turn of both sides: the facade's, the daemon probed when due,
    /// the model's with every command it asks carried out, and the
    /// facade's again when there were any, as a send is attempted there.
    /// True when anything other than a counter changed.
    pub(crate) async fn step(&mut self) -> bool {
        self.updates.clear();
        #[cfg(test)]
        test_clock::on_step(!self.model.surface().batches.is_empty());
        let now = self.now();
        for update in self.facade.turn(now).await {
            self.apply(update);
        }
        if self.probed.is_none_or(|at| at.elapsed() >= DAEMON_PROBE) {
            self.probed = Some(Instant::now());
            let seen = (self.daemon)();
            self.model.daemon_seen(seen);
        }
        let commands = self.model.turn();
        let any = !commands.is_empty();
        for command in commands {
            let now = self.now();
            for update in self.facade.execute(command, now).await {
                self.apply(update);
            }
        }
        self.carry_changes().await;
        if any {
            let now = self.now();
            for update in self.facade.turn(now).await {
                self.apply(update);
            }
        }
        self.updates
            .iter()
            .any(|u| !matches!(u, Update::Diagnostics(_)))
    }

    /// One turn of the model side alone: the scripted take applied and
    /// any command it resolved into carried out, its identity acts too,
    /// with no turn of the facade side, the turn that opens a session:
    /// what a person sees on a page that asks nothing of the daemon (the
    /// Join page's limit, design §6.2), and a Leave, which needs no
    /// session (§7.3). Returns whether a command was carried out.
    pub(crate) async fn act(&mut self) -> bool {
        self.updates.clear();
        let commands = self.model.turn();
        let any = !commands.is_empty();
        for command in commands {
            let now = self.now();
            for update in self.facade.execute(command, now).await {
                self.apply(update);
            }
        }
        self.carry_changes().await;
        any
    }

    /// The identity acts the model decided on since the last turn, each
    /// carried out by the facade side as the desktop's facade thread
    /// carries them out (`Facade::change`), stamped with the moment it is
    /// taken, which is the press's; what they told is applied to the model
    /// and held for the verb ([`Self::take_told`]).
    async fn carry_changes(&mut self) {
        for act in self.model.take_identity_change_acts() {
            let now = self.now();
            Facade::change(&mut self.facade, act, now, now).await;
        }
        for told in Facade::take_change_told(&mut self.facade) {
            self.told.push(told.clone());
            self.model.change_told(told);
        }
    }

    /// What the identity acts told since this was last asked, in order.
    pub(crate) fn take_told(&mut self) -> Vec<IdentityTold> {
        std::mem::take(&mut self.told)
    }

    /// Say to the model side that the identity the run speaks as is the
    /// one in front and that the facade side carries out identity acts:
    /// what a Leave's acts need (`ModelSide::take_identity_change_acts`).
    /// Asked by the verb that leaves alone, so no other verb's model
    /// names an identity it did not before.
    pub(crate) fn changes_channels(&mut self) {
        let identity = self.facade.speaks_as().clone();
        self.model.hold(std::slice::from_ref(&identity), &identity);
        self.model.can_change(true);
    }

    /// Turn until the session is ready, cannot be, or `until`.
    pub(crate) async fn open(&mut self, until: Instant) -> Opening {
        loop {
            self.step().await;
            match &self.state {
                Some(SessionState::Ready { .. }) => return Opening::Ready,
                Some(state @ SessionState::Refused { .. }) => {
                    return Opening::Refused(state.clone());
                }
                Some(SessionState::StorageDegraded) => return Opening::StorageDegraded,
                _ => {}
            }
            // Asked at the first step: an absent daemon is said at once,
            // not after the whole wait.
            if self.model().session_notice()
                == Some(interweave_human_ui_model::SessionNotice::NoDaemon)
            {
                return Opening::NoDaemon;
            }
            if Instant::now() >= until {
                return Opening::NotYet;
            }
            tokio::time::sleep(STEP).await;
        }
    }

    /// Turn until nothing has happened for a while, or `until`: what the
    /// daemon held for this client's endpoint is handed over in the first
    /// turns after the session opens.
    pub(crate) async fn settle(&mut self, until: Instant) {
        let mut quiet_since = Instant::now();
        while Instant::now() < until && quiet_since.elapsed() < QUIET {
            if self.step().await {
                quiet_since = Instant::now();
            }
            tokio::time::sleep(STEP).await;
        }
    }

    /// Close the session: the lease is released, the daemon keeps running.
    pub(crate) async fn close(mut self) {
        self.facade.close().await;
    }
}

/// Test-only: moves the session's clock forward at a chosen scripted step,
/// so a retry comes due between a verb's deadline check and its cancel,
/// which real time cannot place (the wait loop steps every 20 ms). Kept
/// per thread, as each test runs its session on a thread of its own.
#[cfg(test)]
pub(crate) mod test_clock {
    use std::cell::Cell;

    thread_local! {
        static SKEW: Cell<u64> = const { Cell::new(0) };
        static JUMP: Cell<Option<(u32, u64)>> = const { Cell::new(None) };
    }

    /// After `skip` steps that carry scripted input, the clock jumps by
    /// `ms` at the next one.
    pub(crate) fn jump_at_scripted_step(skip: u32, ms: u64) {
        JUMP.with(|j| j.set(Some((skip, ms))));
    }

    pub(super) fn skew() -> u64 {
        SKEW.with(Cell::get)
    }

    pub(super) fn on_step(scripted: bool) {
        if !scripted {
            return;
        }
        JUMP.with(|j| match j.get() {
            Some((0, ms)) => {
                SKEW.with(|s| s.set(s.get() + ms));
                j.set(None);
            }
            Some((n, ms)) => j.set(Some((n - 1, ms))),
            None => {}
        });
    }
}

#[cfg(test)]
mod size {
    use interweave_human_app_core::ModelSide;
    use interweave_local_client_fake::FakeNode;

    use super::{NoOpener, Script, Session};

    /// The session holds its model side boxed (`Session::model`): its own
    /// size, which every verb's future and `close`'s carries, stays below
    /// the model side's however that grows, so a field added to the model
    /// side tips no future past clippy's `large_futures` bound. Mutation
    /// (as run, 2026-12-21): the field held inline -- fails here.
    #[test]
    fn a_sessions_size_does_not_follow_the_model_sides() {
        let session = std::mem::size_of::<Session<FakeNode, FakeNode>>();
        let model = std::mem::size_of::<ModelSide<Script, NoOpener>>();
        assert!(
            session < model,
            "a session of {session} bytes holds the model side of {model} inline"
        );
    }
}
