// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The window's side of the root: the model side over the view, fed by
//! the facade thread. One `pump` applies what the facade sent, renders,
//! takes what the person did -- draining the view's queue, which its bound
//! depends on -- and hands the commands over.

use interweave_human_app_core::{
    AddAct, Command, Crossing, Failure, ModelSide, Opener, Problem, Surface, Update,
};
use interweave_human_transport_client::{ClientEvent, SessionState};
use interweave_human_ui_model::{AddIntent, IdentityIntent, UiModel, ViewEvent, WindowEvent};
use interweave_human_ui_slint::View;
use interweave_transport_api::EndpointId;

use crate::facade_thread::{FacadeFault, FacadeThread, FromFacade};

/// The view as the root drives it.
pub struct SlintSurface(pub View);

impl Surface for SlintSurface {
    fn render(&mut self, model: &UiModel) {
        self.0.render(model);
    }

    fn take_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.0.take_events(model)
    }

    fn take_window(&mut self) -> Vec<WindowEvent> {
        self.0.take_window_events()
    }

    fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
        self.0.take_identity_intents()
    }

    fn unsaved_edit(&self) -> bool {
        self.0.unsaved_edit()
    }

    // The view holds the old front's open conversation, composer text and
    // pages, which the next render would otherwise draw over the new
    // front's model; what closing those pages tells the old front's model
    // goes back to it (`tests/switching.rs`).
    fn front_changed(
        &mut self,
        _old: &EndpointId,
        _new: &EndpointId,
        left: &UiModel,
    ) -> Vec<ViewEvent> {
        self.0.front_changed(left)
    }

    fn take_add_intents(&mut self) -> Vec<AddIntent> {
        self.0.take_add_intents()
    }

    fn render_page(&mut self, model: &UiModel) {
        self.0.render_page(model);
    }

    fn take_page_events(&mut self, model: &UiModel) -> Vec<ViewEvent> {
        self.0.take_page_events(model)
    }
}

/// Opens an activated link with the desktop's handler: `xdg-open`, one
/// argument, no shell, so nothing in the link is ever interpreted. The
/// link is content: a failure is reported by its kind alone, never with
/// the link.
pub struct DesktopOpener {
    program: std::path::PathBuf,
    report: fn(&str),
    spawned: fn(u32),
}

impl DesktopOpener {
    /// The desktop's handler, failures to stderr.
    #[must_use]
    pub fn new() -> Self {
        Self::with(std::path::PathBuf::from("xdg-open"), |line| {
            eprintln!("human-desktop: {line}");
        })
    }

    /// `program` in place of `xdg-open`, failures to `report`: how a test
    /// sees what is run and what is said.
    #[must_use]
    pub const fn with(program: std::path::PathBuf, report: fn(&str)) -> Self {
        Self {
            program,
            report,
            spawned: |_| {},
        }
    }

    /// Told each handler's process id as it starts: how a test checks the
    /// process is reaped.
    #[must_use]
    pub const fn on_spawn(mut self, spawned: fn(u32)) -> Self {
        self.spawned = spawned;
        self
    }
}

impl Default for DesktopOpener {
    fn default() -> Self {
        Self::new()
    }
}

impl Opener for DesktopOpener {
    fn open(&mut self, destination: &str) {
        match std::process::Command::new(&self.program)
            .arg(destination)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            // Reaped on a thread of its own, so an opened link leaves no
            // defunct process behind for the window's lifetime.
            Ok(mut child) => {
                (self.spawned)(child.id());
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => (self.report)(&format!("a link could not be opened: {}", e.kind())),
        }
    }

    fn ask_network_access(&mut self) {
        // The desktop root does not report access withheld, so the model
        // raises no such ask here; if one came, there is no platform
        // prompt to show, and the report says so.
        (self.report)("network access was asked for: the desktop has no prompt for it");
    }

    fn authenticate(&mut self) {
        // The desktop's daemon holds the key, with no presence policy, so
        // the root never reports authentication needed; if an ask came,
        // there is no prompt here, and the report says so.
        (self.report)("authentication was asked for: the desktop has no prompt for it");
    }
}

/// The window's side of the root.
pub struct App<S: Surface, O: Opener> {
    side: ModelSide<S, O>,
    facade: Option<FacadeThread>,
    listing_failed: bool,
    /// The pump has said the facade thread is gone: said once, though
    /// every later pump that hands it something finds it gone again.
    stop_logged: bool,
    /// When the root was made, and whether it has turned yet: the session
    /// log says how long after start each state came.
    started: std::time::Instant,
    turned: bool,
    /// Where each log line goes, without its `human-desktop: ` prefix:
    /// stderr unless a test reads it ([`Self::with_log`]). The shipped
    /// binary's stderr is read as the client's log by
    /// `tests/desktop-e2e/tests/human_app/content_free_logs.rs`.
    log: fn(&str),
    /// TEST BUILDS ONLY: the Move dialog's last moment told the facade
    /// (`src/move_race.rs`).
    #[cfg(any(test, feature = "test-hooks"))]
    move_seen: Option<(u64, bool)>,
}

impl<S: Surface, O: Opener> App<S, O> {
    /// The root over `surface`, fed by `facade`.
    pub fn new(surface: S, opener: O, facade: FacadeThread) -> Self {
        let mut side = ModelSide::new(surface, opener);
        // The desktop's roster is always given its add factory
        // (`ipc.rs`, `Roster::adding`), so this root can add: Add and Add
        // another identity are drawn, and their acts reach the roster.
        side.can_add(true);
        // And with it the roster changes identities (`Roster::change`):
        // Remove and Make default are drawn on an identity's page, and
        // their acts reach the roster, stamped as each pump takes them.
        side.can_change(true);
        // And its roster replaces the first identity, its step 5 a turning
        // off (`ipc.rs`, `Roster::replacing_first`): the first identity's
        // page offers Replace. Android's root says so too
        // (android-platform's `ViewSide::replacing_first`).
        side.can_replace_first(true);
        // Each pump ends with `page_turn` (below), which draws the page of
        // an identity behind the front and carries out what is done on it.
        side.carries_pages(true);
        Self {
            side,
            facade: Some(facade),
            listing_failed: false,
            stop_logged: false,
            started: std::time::Instant::now(),
            turned: false,
            log: |line| eprintln!("human-desktop: {line}"),
            #[cfg(any(test, feature = "test-hooks"))]
            move_seen: None,
        }
    }

    /// Every log line to `log` instead of stderr: how a test reads what
    /// the client says about a failure.
    #[must_use]
    pub const fn with_log(mut self, log: fn(&str)) -> Self {
        self.log = log;
        self
    }

    /// The model side.
    #[must_use]
    pub const fn side(&self) -> &ModelSide<S, O> {
        &self.side
    }

    /// The model side, to drive the surface's platform half.
    pub const fn side_mut(&mut self) -> &mut ModelSide<S, O> {
        &mut self.side
    }

    /// Whether the store could not be listed at start.
    #[must_use]
    pub const fn listing_failed(&self) -> bool {
        self.listing_failed
    }

    /// One turn: apply what the facade sent, render, take the person's
    /// actions until the view's queue is empty, and hand the commands to
    /// the facade. Problems are logged as classes, never content.
    pub fn pump(&mut self) {
        let Some(facade) = &self.facade else {
            return;
        };
        let log = self.log;
        if !self.turned {
            self.turned = true;
            log(&format!("first turn at {} ms", self.elapsed_ms()));
        }
        let messages = facade.take();
        // Set once the facade thread is found gone: by a send it refused,
        // or by the `Closed` `take` hands over (sent by the thread, or
        // made of a disconnected channel). What waits on it is ended below
        // by `end_what_waits`.
        let mut stopped = false;
        // Named before the updates are applied: the facade sets what it
        // holds before it sends anything.
        if self.side.front().is_none()
            && let Some(held) = facade.held()
        {
            self.side.hold(&held.held, &held.front);
        }
        for message in messages {
            match message {
                FromFacade::Update(identity, update) => {
                    if let Update::Client(ClientEvent::Session(state)) = &*update {
                        log(&format!(
                            "session {} at {} ms",
                            session_class(state),
                            self.elapsed_ms()
                        ));
                    }
                    // Each identity's update to its own model; only the
                    // front's is drawn.
                    self.side.apply_as(&identity, *update);
                }
                FromFacade::Daemon(present) => self.side.daemon_seen(present),
                FromFacade::Held(held) => {
                    if let Err(problem) = self.side.held_changed(&held) {
                        log(&format!("the identities held were not taken: {problem:?}"));
                    }
                }
                // Before the updates and the held list that name them: the
                // facade thread sends them in that order.
                FromFacade::HeldMore(more) => {
                    if !self.side.hold_more(&more) {
                        log("the identities held later were not taken");
                    }
                }
                // The form and the list show it; the log takes its class,
                // never the identity, its alias or the card's name.
                FromFacade::Add(told) => {
                    log(&format!("add: {}", told.class()));
                    self.side.add_told(told);
                }
                // Likewise: the class alone
                // (`the_remove_logs_classes_and_never_an_id_an_alias_or_a_name`).
                FromFacade::Identity(told) => {
                    log(&format!("identity: {}", told.class()));
                    self.side.change_told(told);
                }
                FromFacade::ListingFailed => {
                    self.listing_failed = true;
                    log("the message store could not be listed");
                }
                FromFacade::FacadeFailed(FacadeFault::Store) => {
                    log("the message store could not be read at start");
                }
                FromFacade::FacadeFailed(FacadeFault::OverBound) => {
                    log("more identities are held than a client holds");
                }
                // The thread's last step. `FacadeThread::close` takes it
                // itself and no pump runs after that, so one a pump takes
                // came from a thread that ended on its own.
                FromFacade::Closed => stopped = true,
            }
        }
        // The person's acts on the identities before the turn: a switch
        // drains and sends the old front's acts as its own ahead of its
        // crossing, and the turn below then draws the new front's model
        // and asks as it, with no second wake needed to show the switch.
        // Try again names its identity, whichever is in front.
        let now = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let mut crossed = Vec::new();
        self.side.take_identity_acts(now, |crossing| {
            hand_over(facade, &mut stopped, &mut crossed, crossing);
        });
        // The list's and the form's acts, in the person's order -- the
        // list's Add just taken among them -- before the turn, whose
        // render then shows what they did to the form.
        for act in self.side.take_add_acts() {
            if !stopped && !facade.add(act) {
                stopped = true;
            }
        }
        // The acts that change an identity, taken from the overflow and
        // the Remove dialog just above, stamped now: the press's moment,
        // from which the roster bounds how long one waits in the facade's
        // queue. Taken twice: here, ahead of the turn, in the person's
        // order with the acts above; and after the turn, for the ones the
        // turn itself makes (a channel's Leave and its counts), which
        // would otherwise wait for whatever next wakes the window
        // (`a_leave_pressed_reaches_the_facade_in_the_same_pump`).
        let asked = std::time::Instant::now();
        for act in self.side.take_identity_change_acts() {
            if !stopped && !facade.change(act, asked) {
                stopped = true;
            }
        }
        // The front's, by name once the facade said what it holds: before
        // that the one model is the front's, whichever it is.
        let front = self.side.front().cloned();
        // A command the facade did not take, and every one the turn made
        // after it, is ended below as refused: not one will be answered.
        let mut refused = Vec::new();
        for command in self.side.turn() {
            if stopped {
                refused.push(command);
            } else if let Err(command) = facade.command_back(front.clone(), command) {
                stopped = true;
                refused.push(command);
            }
        }
        // TEST BUILDS ONLY: where the front's Move dialog stands now, told
        // once per dialog and stage, after the turn's commands, so the
        // race acts on what the dialog shows (src/move_race.rs).
        #[cfg(any(test, feature = "test-hooks"))]
        if let Some(front) = front.clone()
            && !stopped
            && let Some(moment) =
                crate::move_race::moment_to_send(self.side.model(), &mut self.move_seen)
            && !facade.race_move(front, moment)
        {
            stopped = true;
        }
        // What the turn just made of the person's presses, stamped as it
        // is taken: the press was this pump's.
        let asked = std::time::Instant::now();
        for act in self.side.take_identity_change_acts() {
            if !stopped && !facade.change(act, asked) {
                stopped = true;
            }
        }
        // The page of an identity behind the front, drawn from its own
        // model; what the person did there is carried out as it.
        self.side.page_turn(|crossing| {
            hand_over(facade, &mut stopped, &mut crossed, crossing);
        });
        if stopped {
            if !self.stop_logged {
                self.stop_logged = true;
                log("the transport side has stopped");
            }
            self.end_what_waits(refused, crossed);
        }
        self.log_problems();
    }

    /// The facade thread is gone and answers nothing more: `refused` (the
    /// commands of the front's turn this pump could not hand over, window
    /// reads and Forgets among them, which no model holds in flight),
    /// `crossed` (the commands of the crossings it could not hand over, as
    /// the identity each names: a switch's drain of the old front, a Try
    /// again, a page behind the front's own) and the ones one more turn
    /// asks end failed as [`Failure::ServiceStopped`], as Android's
    /// `ViewSide::refused` ends one; every command in flight in a model
    /// ends as `ModelSide::fail_in_flight` ends it (a Share the facade
    /// took as `AnswerLost`, any other as `ServiceStopped`); and the
    /// window is drawn once for it. A crossing that is the
    /// switch itself owes no ending: the model side has swapped its models
    /// already, and nothing waits on the facade's answer to it. The
    /// session notice and the daemon flag stay as they were: a thread that
    /// ended says nothing of the daemon (`ModelSide::fail_in_flight`).
    fn end_what_waits(&mut self, refused: Vec<Command>, crossed: Vec<(EndpointId, Command)>) {
        let stop = |command| Update::Failed {
            command,
            why: Failure::ServiceStopped,
        };
        self.fail_crossed(crossed);
        // Before the sweep of what is in flight: a refused Save is in
        // flight as well, and its failure applied first takes it out of
        // the sweep.
        for command in refused {
            self.side.apply(stop(command));
        }
        self.side.fail_in_flight();
        // The turn renders what the failures above changed, and takes what
        // the person did meanwhile; what it asks is refused as well, and
        // is drawn by the one render that follows.
        for command in self.side.turn() {
            self.side.apply(stop(command));
        }
        self.side.redraw();
    }

    /// Hand what the person did with the add form or the list of
    /// identities to the facade thread. False, and nothing sent, once the
    /// facade is gone.
    pub fn add(&mut self, act: AddAct) -> bool {
        let Some(facade) = &self.facade else {
            return false;
        };
        let sent = facade.add(act);
        if !sent {
            (self.log)("the transport side has stopped");
        }
        sent
    }

    /// Bring `to` in front: the model side drains the old front's acts and
    /// sends them as its own, then the switch, all to the facade thread in
    /// that order (`ModelSide::switch`). False, and nothing done, when `to`
    /// is in front or not held.
    pub fn switch(&mut self, to: &EndpointId) -> bool {
        let Some(facade) = &self.facade else {
            return false;
        };
        let log = self.log;
        let mut stopped = false;
        let mut crossed = Vec::new();
        let switched = self.side.switch(to, |crossing| {
            let was = stopped;
            hand_over(facade, &mut stopped, &mut crossed, crossing);
            if stopped && !was {
                log("the transport side has stopped");
            }
        });
        // The old front's drained commands are in no model's in-flight
        // set, so only this ends them.
        self.fail_crossed(crossed);
        self.log_problems();
        switched
    }

    /// End the commands of crossings the facade did not take as failed to
    /// the model of the identity each names.
    fn fail_crossed(&mut self, crossed: Vec<(EndpointId, Command)>) {
        for (identity, command) in crossed {
            let _ = self.side.apply_as(
                &identity,
                Update::Failed {
                    command,
                    why: Failure::ServiceStopped,
                },
            );
        }
    }

    fn log_problems(&mut self) {
        let log = self.log;
        for problem in self.side.take_problems() {
            match problem {
                Problem::Command { command, why } => {
                    log(&format!("{} failed: {why:?}", command_name(&command)));
                }
                Problem::UnreadNotListed(why) => {
                    log(&format!("unread messages could not be read again: {why:?}"));
                }
                Problem::CardsNotRead(why) => {
                    log(&format!("cards or contacts could not be read: {why:?}"));
                }
                Problem::ShareNotRecorded(why) => {
                    log(&format!(
                        "a card was accepted and its share could not be recorded yet: {why:?}"
                    ));
                }
                // The class alone: the row's counts are content-free, and
                // still not the log's (no notice shows them either).
                Problem::MigratedNotRead(why) => {
                    log(&format!(
                        "what the update removed could not be read: {why:?}"
                    ));
                }
            }
        }
    }

    /// Close the session -- the lease is released, the daemon keeps
    /// running -- and wait for the facade thread, at most `wait`.
    pub fn close(&mut self, wait: std::time::Duration) -> bool {
        self.facade.take().is_none_or(|facade| facade.close(wait))
    }
}

/// A command's name for a log line: never its content.
const fn command_name(command: &interweave_human_app_core::Command) -> &'static str {
    use interweave_human_app_core::Command;
    match command {
        Command::Send { .. } => "send",
        Command::MarkRead(_) => "mark read",
        Command::Keep { .. } => "keep",
        Command::Unkeep(_) => "unkeep",
        Command::Retry(_) => "retry",
        Command::Cancel(_) => "cancel",
        Command::Restore(_) => "restore",
        Command::ForgetCancelled(_) => "forget cancelled",
        Command::ForgetCopy(_) => "forget copy",
        Command::ForgetCard(_) => "forget card",
        Command::ForgetContact(_) => "forget contact",
        Command::JoinChannel(_) => "join channel",
        Command::JoinAgain(_) => "join channel again",
        Command::Reopen => "reopen",
        Command::RecheckStorage => "recheck storage",
        Command::ForgetMigrated => "forget migrated",
        // Named only because the match is whole: the failure line is the
        // one place this is used, and a trust command never reaches it --
        // its outcome is the settings' to say, and the daemon audits every
        // set (LOCAL-CLIENT.md section 5). This client logs nothing of a
        // trust change, the peer least of all.
        Command::ReadTrust => "read trust",
        Command::SetTrust(_) => "set trust",
        // Likewise: an address names where a peer is, and its outcome is
        // Peers' to say.
        Command::ReadAddresses => "read addresses",
        Command::ReadOwnAddresses => "read this device's addresses",
        Command::AddAddresses(_) => "add addresses",
        Command::RemoveAddress(_) => "remove address",
        Command::AcceptCard { .. } => "accept card",
        Command::DeclineCard(_) => "decline card",
        Command::UndoCard(_) => "undo card",
        Command::RetryKey => "retry key",
        Command::Window(interweave_human_app_core::WindowCommand::FetchPage(_)) => "fetch page",
        Command::Window(interweave_human_app_core::WindowCommand::ReadContacts) => "read contacts",
        Command::Window(interweave_human_app_core::WindowCommand::ReadPhoto(_)) => "read photo",
        Command::Window(interweave_human_app_core::WindowCommand::ReadNewest(_)) => {
            "read newest row"
        }
        Command::Window(interweave_human_app_core::WindowCommand::ReadReplyTarget(_)) => {
            "read reply target"
        }
        Command::ShareCard(_) => "share card",
        Command::ShareCardWithoutPhoto(_) => "share card without photo",
        Command::PrepareOwnPhoto { .. } => "prepare own photo",
        Command::RemoveOwnPhoto => "remove own photo",
        Command::ForgetOwnPhoto => "forget own photo",
        Command::SetOwnCard { .. } => "set own card",
        Command::RenameContact { .. } => "rename contact",
        Command::DeleteContact(_) => "delete contact",
        Command::UndoContact { .. } => "undo contact",
        Command::DeleteRoute { .. } => "delete route",
        Command::MoveRoute(_) => "move route",
        Command::SetContactPhoto { .. } => "set contact photo",
    }
}

impl<S: Surface, O: Opener> App<S, O> {
    fn elapsed_ms(&self) -> u128 {
        self.started.elapsed().as_millis()
    }
}

/// Hand `crossing` to the facade unless the stop was found already (a
/// send refused, or `take`'s `Closed`); one
/// refused, and every one after it, is not lost: a command among them is
/// kept in `failed` with the identity it names, for the caller to end as
/// failed (`ModelSide::switch` drains the old front's window reads and
/// Forgets this way, and no model holds them in flight). A
/// [`Crossing::Front`] is dropped: the model side swapped its models
/// before it was sent.
fn hand_over(
    facade: &FacadeThread,
    stopped: &mut bool,
    failed: &mut Vec<(EndpointId, Command)>,
    crossing: Crossing,
) {
    let back = if *stopped {
        Err(crossing)
    } else {
        facade.cross_back(crossing)
    };
    if let Err(crossing) = back {
        *stopped = true;
        if let Crossing::Command { identity, command } = crossing {
            failed.push((identity, command));
        }
    }
}

/// A session state as the log names it: its class and attempt, never an
/// endpoint or anything a message carried.
fn session_class(state: &SessionState) -> String {
    match state {
        SessionState::Ready { .. } => "ready".to_owned(),
        SessionState::Reconnecting { attempt, .. } => format!("reconnecting, attempt {attempt}"),
        SessionState::Refused { problem } => format!("refused: {problem:?}"),
        SessionState::StorageDegraded => "storage degraded".to_owned(),
        SessionState::Closed => "closed".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use interweave_human_app_core::{Opener, Surface, Update};
    use interweave_human_transport_client::{SessionProblem, SessionState};
    use interweave_human_ui_model::{IdentityIntent, IdentityKey, UiModel, ViewEvent, WindowEvent};
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::{App, FacadeThread, FromFacade, session_class};

    /// The log names a state's class and attempt, and no endpoint.
    #[test]
    fn a_session_state_is_logged_as_its_class() {
        let endpoint = endpoint_id("human-secret-label");
        let ready = session_class(&SessionState::Ready {
            endpoint: Some(endpoint),
        });
        assert_eq!(ready, "ready");
        assert_eq!(
            session_class(&SessionState::Reconnecting {
                attempt: 3,
                next_at: 99
            }),
            "reconnecting, attempt 3"
        );
        assert_eq!(
            session_class(&SessionState::Refused {
                problem: SessionProblem::EndpointInUse
            }),
            "refused: EndpointInUse"
        );
        assert_eq!(
            session_class(&SessionState::StorageDegraded),
            "storage degraded"
        );
        // Never written by the shipped desktop: not at its close
        // (`tests/log_lines.rs::a_closed_session_writes_no_closed_line`),
        // and not by a Remove, whose identity's side is turned no more
        // once its session is closed, so its `Closed` is never taken
        // (`tests/removing.rs::a_remove_writes_no_closed_line`). Its text
        // is held here alone.
        assert_eq!(session_class(&SessionState::Closed), "closed");
    }

    thread_local! {
        static LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    fn record(line: &str) {
        LINES.with(|lines| lines.borrow_mut().push(line.to_owned()));
    }

    fn said(line: &str) -> bool {
        LINES.with(|lines| lines.borrow().iter().any(|l| l == line))
    }

    /// A surface that does what the test queued, once: no window.
    #[derive(Default)]
    struct Scripted {
        window: Vec<WindowEvent>,
        identity: Vec<IdentityIntent>,
    }

    impl Surface for Scripted {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }

        fn take_window(&mut self) -> Vec<WindowEvent> {
            std::mem::take(&mut self.window)
        }

        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut self.identity)
        }
    }

    struct NoLinks;

    impl Opener for NoLinks {
        fn open(&mut self, _destination: &str) {}
        fn ask_network_access(&mut self) {}
        fn authenticate(&mut self) {}
    }

    /// The app over a thread whose command receiver is gone while the
    /// sender of what the window takes lives (the returned sender): the
    /// first send is the refused one, and `take` finds no disconnect and
    /// no `Closed`, so the stop is found by that send alone.
    fn app_over_a_gone_receiver(
        surface: Scripted,
    ) -> (
        App<Scripted, NoLinks>,
        std::sync::mpsc::SyncSender<FromFacade>,
    ) {
        let (thread, alive) = FacadeThread::without_thread();
        (App::new(surface, NoLinks, thread).with_log(record), alive)
    }

    /// The contacts read failed once, so the Contacts list's Try again
    /// asks a read (`UiModel::contacts_try_again` asks only from there).
    fn unread_contacts(app: &mut App<Scripted, NoLinks>) {
        app.side_mut().apply(Update::ContactDirectory(Err(
            interweave_human_app_core::Failure::StorageUnavailable,
        )));
    }

    /// A command the turn made and the facade refused to take, which no
    /// model holds in flight -- a window read -- ends failed: the send's
    /// `Err` arm in `pump` is the only way it reaches the failure.
    /// Mutation: `refused.push(command)` deleted from that arm -- the
    /// `read contacts failed` line is missing.
    #[test]
    fn a_send_the_facade_refused_ends_its_command_failed() {
        let surface = Scripted {
            window: vec![WindowEvent::ContactsTryAgain],
            ..Scripted::default()
        };
        let (mut app, _alive) = app_over_a_gone_receiver(surface);
        unread_contacts(&mut app);
        app.pump();
        assert!(said("the transport side has stopped"), "control: refused");
        assert!(said("read contacts failed: ServiceStopped"));
    }

    /// A crossing the pump could not hand over, a Try again's `Reopen`
    /// (which no model marks in flight), ends failed to the identity it
    /// names. Mutation: `hand_over` dropping the command of a
    /// refused crossing -- the `reopen failed` line is missing.
    #[test]
    fn a_crossing_the_pump_could_not_hand_over_ends_failed() {
        let first = endpoint_id("first");
        let (mut app, _alive) = app_over_a_gone_receiver(Scripted {
            identity: vec![IdentityIntent::TryAgain(IdentityKey::new(first.as_str()))],
            ..Scripted::default()
        });
        assert!(app.side_mut().hold(std::slice::from_ref(&first), &first));
        app.pump();
        assert!(said("the transport side has stopped"), "control: refused");
        assert!(said("reopen failed: ServiceStopped"));
    }

    /// A switch drains the old front's window reads as crossings of its
    /// own; the facade refuses them, and they end failed to the old
    /// front's model. Mutation: `switch` not failing what `hand_over`
    /// kept -- the `read contacts failed` line is missing.
    #[test]
    fn a_switch_the_facade_refused_ends_what_it_drained_failed() {
        let first = endpoint_id("first");
        let second = endpoint_id("second");
        let (mut app, _alive) = app_over_a_gone_receiver(Scripted {
            window: vec![WindowEvent::ContactsTryAgain],
            ..Scripted::default()
        });
        assert!(
            app.side_mut()
                .hold(&[first.clone(), second.clone()], &first)
        );
        unread_contacts(&mut app);
        assert!(app.switch(&second));
        assert!(said("the transport side has stopped"), "control: refused");
        assert!(said("read contacts failed: ServiceStopped"));
    }
}
