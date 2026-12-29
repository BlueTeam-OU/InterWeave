// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The Activity's model side, fed by the hub: what the window shows
//! follows whether the network service runs, as well as what it sends.
//!
//! A change of running state starts a fresh model either way. Started:
//! the listing that follows is a new runtime's, and only the drafts carry
//! over, so what is written waits. Stopped: the window holds no rows and
//! no Ready session, so it shows the service as not running and offers
//! nothing that sends -- a kept model would still read Ready, show no
//! notice, and mark a Send in flight that no facade would ever answer
//! (review F3).
//!
//! One exception: a stop the person's lock follows. A restart refused
//! until the person authenticates neither empties the list nor closes a
//! conversation (unlock note §11), so the stopped model is set aside --
//! stopped, which fails what it held in flight and drops its Ready
//! session -- and shown again once the lock is said while nothing runs.
//! A store answer other than the lock's drops it: the start it answers
//! ran or was refused for another reason, and what it showed replaced the
//! stopped model, so the set-aside rows are no longer the list as it was
//! (a refused or discarded store's rows never come back).
//!
//! The share sheet closes at every stop, the lock's included: which kind
//! a stop is is known only once the restart is refused, after the stopped
//! window was drawn, so the root closes it at each one
//! ([`ViewSide::take_stopped`]; contact-cards design 5.3, "The network
//! service stopping or starting under the sheet"). An opening held
//! behind that sheet's Share is not put away with the stopped model: it
//! waits here as an opening made in a stopped window waits
//! ([`ViewSide::open_owed`]).
//!
//! Every model made here is named with the identities the hub last said
//! are held ([`ToView::Held`]) as it is made, and every update applies to
//! the model of the identity it names, as the desktop's window does: a
//! model side applies an update naming an identity it does not hold to
//! none (`an_update_reaches_the_model_of_the_identity_it_names`).

use interweave_human_app_core::{
    AddAct, Command, Crossing, Failure, IdentityAct, ModelSide, Opener, ReplacedOwed, Surface,
    Update,
};
use interweave_human_ui_model::{
    ConnectPhase, ContactChange, HeldIdentity, HeldProblem, NotificationOpened, StartBusy,
};
use interweave_transport_api::EndpointId;

use crate::hub::{Held, StoreAnswer, StoreGeneration, ToView, UnlockSaid};
use crate::notice::NoticeOpened;

/// The store could not be listed for this view: what it holds stays
/// unshown until the view attaches again. A class, never content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListingFailed;

/// Whether the root draws the add form ([`ViewSide::adding`]); an enum so
/// the struct holds no more flags than its lint allows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Adds {
    Not,
    Yes,
}

/// Whether the root carries out the identity acts
/// ([`ViewSide::changing`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Changes {
    Not,
    Yes,
}

/// How many add classes wait for [`ViewSide::take_add_classes`], and how
/// many change classes for [`ViewSide::take_change_classes`], at most;
/// past it the oldest goes (`add_classes_name_no_id_alias_or_card`,
/// `change_classes_keep_the_newest_past_the_cap`).
const ADD_CLASS_CAP: usize = 32;

/// The model side a view attached to the hub drives.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the hub or the platform last said, read apart"
)]
pub struct ViewSide<S: Surface, O: Opener> {
    side: ModelSide<S, O>,
    fresh: Box<dyn FnMut() -> ModelSide<S, O>>,
    /// The identities held, as the hub last said them; `None` until it
    /// has.
    held: Option<Held>,
    /// The hub's count of switches accepted when this view side made its
    /// own last one (what [`crate::Hub::cross`] answered), 0 before any:
    /// a [`ToView::HeldAt`] counted before it names an older front.
    switched: u64,
    /// The held identities' rows, as the hub last said them; `None` until
    /// it has. Told to every model made, as `held` names it.
    identities: Option<Vec<HeldIdentity>>,
    /// Why the last list told was refused by the model, until the root
    /// takes it ([`Self::take_held_refused`]).
    held_refused: Option<HeldProblem>,
    /// Network access as the hub last said it.
    network: bool,
    /// Whether the person must authenticate first, as the hub last said.
    authentication: bool,
    /// The last start's answer and the hub's count with it, as the hub
    /// last said; `None` until a start has answered.
    store: Option<(StoreAnswer, StoreGeneration)>,
    /// Whether the service runs, as the hub last said.
    running: bool,
    /// The count of the start the hub last said runs; `None` until one
    /// has.
    start: Option<u64>,
    /// The unlock facts, as the hub last said them.
    unlock: Option<UnlockSaid>,
    /// The hub's count of answers when a running service last stopped:
    /// the start that answered last before it ran and ended.
    stopped: Option<StoreGeneration>,
    /// The model the last stop set aside, stopped: shown again if the
    /// lock is said while nothing runs, its drafts carried by the next
    /// start.
    kept: Option<ModelSide<S, O>>,
    /// `IdStartBusy`'s notice, as the hub last said it: the process's,
    /// so every model made here shows it.
    busy: Option<StartBusy>,
    /// `Refused`'s, for a start that compared with C4's `PeerId`
    /// ([`ToView::StartRefused`]), kept as `busy` is.
    refused: Option<StartBusy>,
    /// The migration notice's OK was pressed in this process, as the hub
    /// said ([`ToView::MigratedAcknowledged`]): told to every model made
    /// here, and to one set aside and shown again.
    migrated_acknowledged: bool,
    /// What the add form's acts and the settles came to, as classes for
    /// the platform log, until the root takes them
    /// ([`Self::take_add_classes`]): the form shows what concerns it, and
    /// the log is the only place a settle at the start, told with no form
    /// open, is seen.
    add_classes: Vec<&'static str>,
    /// Whether this root draws the add form and the pages of identities
    /// behind the front ([`Self::adding`]): every model made here is told.
    adds: Adds,
    /// Whether this root carries out the identity acts
    /// ([`Self::changing`]): every model made here is told.
    changes: Changes,
    /// Whether this root's roster replaces the first identity
    /// ([`Self::replacing_first`]): every model made here is told.
    replaces_first: bool,
    /// What the identity acts and a contact's route acts came to, as
    /// classes for the platform log, until the root takes them
    /// ([`Self::take_change_classes`]); at most [`ADD_CLASS_CAP`], the
    /// oldest going.
    change_classes: Vec<&'static str>,
    /// An [`AddAct::Left`] no facade took, the form having been left
    /// while the service did not run: sent first at the next start.
    left_owed: bool,
    /// An [`AddAct::PreparePhoto`] no facade took, a photo chosen while
    /// the service did not run: sent at the next start, if the form still
    /// waits for that choice, so the form keeps its photo across the stop
    /// (identities §6.2).
    photo_owed: Option<AddAct>,
    /// A notification's opening held behind the share sheet's Share when a
    /// stop put its model away before the Share answered: carried out as
    /// if opened at the stop, once the window can open a notification
    /// ([`Self::open_owed`]); a later opening replaces it, and a window
    /// made again, a new view side, has none (contact-cards design 5.3).
    opening_owed: Option<NotificationOpened>,
    /// A stop of the service was applied and the root has not closed the
    /// share sheet for it yet ([`Self::take_stopped`]).
    stop_owed: bool,
    /// A replacement's switch that waited when a stop put its model side
    /// away: handed to the model side shown next once it knows the
    /// identities held ([`Self::hand_replaced`]) -- at once after the
    /// lock's stop, whose set-aside model comes back, else once the
    /// service runs again -- so the stop never loses it (contact-cards
    /// design 5.3, "A replacement that finishes while Share runs").
    replaced_owed: Option<ReplacedOwed>,
    /// What this view last told the hub of the switch that waits
    /// ([`Self::take_replaced_report`]); `None` until it has told
    /// anything, which it does only once a listing reached it.
    #[expect(
        clippy::option_option,
        reason = "not told yet, told none waits, told one: three facts"
    )]
    replaced_reported: Option<Option<ReplacedOwed>>,
    /// A listing reached this view: what the hub tells after one, the
    /// switch that waits among it, is in.
    listed: bool,
    /// DEBUG BUILDS ONLY: the Move dialog and stage last told
    /// ([`Self::move_moment`]); cleared with every model made or shown
    /// again, whose dialogs count afresh.
    #[cfg(feature = "dev-stand-ins")]
    move_seen: Option<(u64, bool)>,
}

impl<S: Surface, O: Opener> ViewSide<S, O> {
    /// `fresh` makes a model side over the view: called now, and again at
    /// every change of the service's running state.
    pub fn new(mut fresh: impl FnMut() -> ModelSide<S, O> + 'static) -> Self {
        Self {
            side: fresh(),
            fresh: Box::new(fresh),
            held: None,
            switched: 0,
            identities: None,
            held_refused: None,
            network: true,
            authentication: false,
            store: None,
            running: false,
            start: None,
            unlock: None,
            stopped: None,
            kept: None,
            busy: None,
            refused: None,
            migrated_acknowledged: false,
            add_classes: Vec::new(),
            adds: Adds::Not,
            changes: Changes::Not,
            replaces_first: false,
            change_classes: Vec::new(),
            left_owed: false,
            photo_owed: None,
            opening_owed: None,
            stop_owed: false,
            replaced_owed: None,
            replaced_reported: None,
            listed: false,
            #[cfg(feature = "dev-stand-ins")]
            move_seen: None,
        }
    }

    /// This root can add an identity and carries the pages of identities
    /// behind the front, as the desktop's root does
    /// (`ModelSide::can_add`, `ModelSide::carries_pages`): the model now
    /// shown and every model made after it is told, so none draws an Add
    /// it cannot carry out or lacks one it can
    /// (`every_model_made_can_add_once_the_root_says_it_adds`).
    #[must_use]
    pub fn adding(mut self) -> Self {
        self.adds = Adds::Yes;
        Self::told_adds(&mut self.side);
        self
    }

    /// This root carries out the identity acts (app-core's
    /// `IdentityAct`), as the desktop's does (`ModelSide::can_change`): the roster behind the hub is given
    /// its add factory, which `Roster::change` needs. The model now shown
    /// and every model made after it is told, so none draws an item it
    /// cannot carry out
    /// (`every_model_made_can_change_once_the_root_says_it_changes`).
    #[must_use]
    pub fn changing(mut self) -> Self {
        self.changes = Changes::Yes;
        self.side.can_change(true);
        self
    }

    /// This root's roster replaces the first identity, its step 5 a
    /// turning off (app-core's `Roster::replacing_first`), as the
    /// desktop's does (`ModelSide::can_replace_first`): the model now
    /// shown and every model made after it offers the first identity
    /// Replace where its key cannot be used, as it offers an added one
    /// (`every_model_made_offers_the_first_replace_once_the_root_says_it_replaces_it`).
    #[must_use]
    pub fn replacing_first(mut self) -> Self {
        self.replaces_first = true;
        self.side.can_replace_first(true);
        self
    }

    fn told_adds(side: &mut ModelSide<S, O>) {
        side.can_add(true);
        side.carries_pages(true);
    }

    /// The last start's answer as the store saw it (ADR-0060 decision 6),
    /// with the hub's count of answers when it was said, which a view
    /// attached again hears unchanged; `None` until a start has answered.
    #[must_use]
    pub const fn store_answer(&self) -> Option<(StoreAnswer, StoreGeneration)> {
        self.store
    }

    /// A model made again, named with the identities held and told their
    /// rows as the hub last said them, none once the service stopped
    /// (`a_model_made_again_is_told_the_identities_again`).
    fn made(&mut self) -> ModelSide<S, O> {
        #[cfg(feature = "dev-stand-ins")]
        {
            self.move_seen = None;
        }
        let mut side = (self.fresh)();
        if self.adds == Adds::Yes {
            Self::told_adds(&mut side);
        }
        if self.changes == Changes::Yes {
            side.can_change(true);
        }
        if self.replaces_first {
            side.can_replace_first(true);
        }
        if let Some(held) = &self.held {
            side.hold(&held.held, &held.front);
        }
        if let Some(identities) = &self.identities
            && let Err(problem) = side.held_changed(identities)
        {
            self.held_refused = Some(problem);
        }
        if self.migrated_acknowledged {
            side.migrated_acknowledged();
        }
        side
    }

    /// Why the last held list told was refused by the model, if it was,
    /// once: a class for the platform log.
    pub const fn take_held_refused(&mut self) -> Option<HeldProblem> {
        self.held_refused.take()
    }

    /// Apply one message from the hub.
    ///
    /// # Errors
    /// [`ListingFailed`] when the hub says the store could not be listed,
    /// for the root to report.
    pub fn apply(&mut self, message: ToView) -> Result<(), ListingFailed> {
        match message {
            ToView::Running(running) => {
                if !running {
                    // As the hub drops its rows at a stop, and tells a view
                    // attached after one none: the model made now is not
                    // told rows no facade holds.
                    self.identities = None;
                }
                let made = self.made();
                let mut last = std::mem::replace(&mut self.side, made);
                // The add form open stays open across the change, as the
                // drafts do: the person did not leave it, and the app did
                // not end (identities §6.2, "When the network service
                // stops or starts under the form").
                self.side.add_service(running);
                if let Some(carry) = last.take_add_carry() {
                    self.side.carry_add(carry, running);
                }
                // That a channel was left is told for the life of this
                // process, and a stop and a start of the service are a new
                // reading of the configuration in it, ending nothing of the
                // telling (STATE.md, "An identity's joined channels", A
                // 2026-12-07): each identity's left channels go from the
                // model shown to the one made now, at a stop as at a
                // start, ended there by a row or the start's configuration
                // standing for the join. No Leave runs while nothing
                // serves, so the model a stop sets aside holds none the
                // model shown since does not
                // (`a_leave_is_still_told_after_a_stop_and_a_start`,
                // `a_leave_is_still_told_after_a_stop_under_the_lock`).
                self.side.carry_held_left(last.held_left());
                if running {
                    // The model set aside first, then the one shown since,
                    // whose edits are the later.
                    let mut drafts = self
                        .kept
                        .take()
                        .map(|kept| kept.held_drafts())
                        .unwrap_or_default();
                    drafts.extend(last.held_drafts());
                    self.side.carry_held_drafts(drafts);
                } else if self.running {
                    // Recorded as it is applied, so a stop and the next
                    // start drained in one pump still show it.
                    self.stopped = self.store.map(|(_, generation)| generation);
                    let mut last = last;
                    last.stopped();
                    // The sheet closes at the stop, its Share's answer lost:
                    // an opening held behind it is not set aside with the
                    // model, which a start drops, but waits here
                    // (`an_opening_held_behind_a_share_outlives_a_stop`).
                    // A replacement's switch that waits goes with neither:
                    // taken with the opening held behind the same Share,
                    // which it drops once carried out
                    // (`a_switch_waiting_at_a_stop_is_carried_out_after_it`).
                    if let Some(owed) = last.take_replaced_owed() {
                        self.replaced_owed = Some(owed);
                    }
                    if let Some(opened) = last.take_opening_owed() {
                        self.opening_owed = Some(opened);
                    }
                    self.stop_owed = true;
                    self.kept = Some(last);
                }
                self.running = running;
                self.side.daemon_seen(Some(running));
                // Access is the platform's, not the service's: a fresh
                // model keeps what the hub last said of it.
                self.side.network_access(self.network);
                self.side.authentication_needed(self.authentication);
                self.side.start_busy(self.busy);
                self.side.start_refused(self.refused);
                self.say_unlock();
                if !running && self.authentication {
                    self.show_kept();
                }
            }
            ToView::Held(held) => {
                // The model shown is named now too: no update can reach it
                // before, and a model already named keeps its names.
                self.side.hold(&held.held, &held.front);
                self.held = Some(held);
            }
            ToView::HeldAt(mut held, seq) => {
                // The list is the roster's whenever it is told. The front
                // is the person's own, when the person switched after the
                // hub told this: the message was queued before the switch
                // was accepted.
                if seq < self.switched
                    && let Some(own) = self.held.as_ref().map(|h| h.front.clone())
                    && held.held.contains(&own)
                {
                    held.front = own;
                }
                self.side.hold(&held.held, &held.front);
                self.held = Some(held);
            }
            // Before the updates and the held list that name them: the
            // facade sends them in that order. The held list the model
            // side is made with again names them too.
            ToView::HeldMore(more) => {
                if let Some(held) = self.held.as_mut() {
                    for identity in &more {
                        if !held.held.contains(identity) {
                            held.held.push(identity.clone());
                        }
                    }
                }
                self.side.hold_more(&more);
            }
            ToView::Add(told) => {
                if self.add_classes.len() == ADD_CLASS_CAP {
                    self.add_classes.remove(0);
                }
                // The told names its own class, never the identity, its
                // alias or its card (app-core's
                // `every_told_class_names_no_id_alias_or_name`).
                self.add_classes.push(told.class());
                // The form and the list show it, as on the desktop.
                self.side.add_told(told);
            }
            ToView::Identity(told) => {
                // The class alone, never the identity, its alias or the
                // card's name (app-core's
                // `every_identity_told_class_names_no_id_alias_or_name`).
                self.change_class(told.class());
                // After the held list it lands on, in the order told: a
                // Remove done, a leaving and the profile's facts reach
                // the models as on the desktop.
                self.side.change_told(told);
            }
            ToView::Identities(identities) => {
                if let Err(problem) = self.side.held_changed(&identities) {
                    self.held_refused = Some(problem);
                }
                self.identities = Some(identities);
            }
            ToView::Start(start) => self.start = Some(start),
            ToView::NetworkAccess(allowed) => {
                self.network = allowed;
                self.side.network_access(allowed);
            }
            ToView::AuthenticationNeeded(needed) => {
                let lifted = self.authentication && !needed;
                self.authentication = needed;
                self.side.authentication_needed(needed);
                if needed && !self.running {
                    self.show_kept();
                }
                // Lifted while nothing runs: a start is on its way -- the
                // grant's, or any start's, which lifts it first -- so the
                // session reads re-opening rather than "not running" until
                // the start answers (j98 A17 finding 3).
                if lifted && !self.running {
                    self.side.daemon_seen(None);
                }
            }
            // An identity not held has no model to apply to: with the
            // hub saying the held before the start it names, none comes.
            ToView::Update(identity, update) => {
                if matches!(*update, Update::Started(_)) {
                    self.listed = true;
                }
                let class = act_class(self.side.model_of(&identity), &update);
                let _ = self.side.apply_as(&identity, *update);
                if let Some(class) = class {
                    self.change_class(class);
                }
            }
            ToView::ListingFailed => return Err(ListingFailed),
            ToView::Unlock(said) => {
                self.unlock = Some(said);
                self.say_unlock();
            }
            ToView::StartBusy(busy) => {
                self.busy = busy;
                self.side.start_busy(busy);
            }
            ToView::StartRefused(refused) => {
                self.refused = refused;
                self.side.start_refused(refused);
            }
            ToView::MigratedAcknowledged => {
                self.migrated_acknowledged = true;
                self.side.migrated_acknowledged();
            }
            // Each identity's running Share, after the listing that made
            // its model: a window made again knows it, and its sheet over
            // that conversation shows it running (contact-cards design 5.3,
            // "One Share at a time in an identity";
            // `a_window_made_again_while_a_share_runs_knows_it`).
            ToView::SharesRunning(shares) => {
                for (identity, command) in &shares {
                    let _ = self.side.share_running_told(identity, command);
                }
            }
            // A replacement's switch that waited in the window before this
            // one: carried to this window, which shows no sheet, and
            // carried out at once (design 5.3, the sub-bullet on a window
            // made again). Only a view that has told the hub nothing
            // takes it: one that has knows its own switch, which a relist
            // must not bring back once carried out
            // (`a_window_made_again_while_the_switch_waits_carries_it_out`).
            ToView::ReplacedWaits(owed) => {
                if self.replaced_reported.is_none() && self.side.replaced_waiting().is_none() {
                    self.replaced_owed = Some(owed);
                }
            }
            ToView::Store(answer, generation) => {
                // Any other answer is a start that ran or was refused for
                // a reason other than the lock: what it showed replaced the
                // stopped model, so a later lock must not bring the stopped
                // rows back (a refused or discarded store's among them).
                if answer != StoreAnswer::Locked {
                    self.kept = None;
                }
                // A refused start leaves nothing running; an opened one's
                // service says so itself, whichever message comes first.
                if !self.running && answer != StoreAnswer::Opened {
                    self.side.daemon_seen(Some(false));
                }
                self.store = Some((answer, generation));
            }
        }
        Ok(())
    }

    /// The classes of what the add form's acts and the settles came to
    /// since the last call, in order, for the platform log.
    pub fn take_add_classes(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.add_classes)
    }

    /// The classes of what the identity acts and a contact's route acts
    /// came to since the last call, in order, for the platform log; also
    /// an act no facade took.
    pub fn take_change_classes(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.change_classes)
    }

    /// One class more for [`Self::take_change_classes`], the oldest going
    /// past [`ADD_CLASS_CAP`].
    fn change_class(&mut self, class: &'static str) {
        if self.change_classes.len() == ADD_CLASS_CAP {
            self.change_classes.remove(0);
        }
        self.change_classes.push(class);
    }

    /// What the person did that changes an identity (app-core's
    /// `IdentityAct`), taken as the desktop's pump takes it
    /// (`ModelSide::take_identity_change_acts`) and handed to `send` --
    /// the hub's [`identity_act`](crate::Hub::identity_act) -- in the
    /// person's order. True when one was handed back, and the rest not
    /// sent: no facade takes them. A root that does not change sends
    /// none (`a_root_that_cannot_change_sends_no_identity_act`).
    ///
    /// An act no facade took is dropped, not owed to the next facade: a
    /// Remove the person pressed when nothing ran is not one they would
    /// have pressed at the start that follows, and the model it was
    /// pressed on is made again at that start. The drop is logged by
    /// class ([`Self::take_change_classes`];
    /// `an_identity_act_no_facade_took_is_dropped_and_not_owed_to_the_next`).
    pub fn take_identity_change_acts(
        &mut self,
        mut send: impl FnMut(IdentityAct) -> Result<(), IdentityAct>,
    ) -> bool {
        let mut stopped = false;
        for act in self.side.take_identity_change_acts() {
            if !stopped && send(act).is_err() {
                stopped = true;
                self.change_class("an identity act found no running network service");
            }
        }
        stopped
    }

    /// Hand what the person did with the add form or the list of
    /// identities to the facade through `send` -- the hub's
    /// [`add`](crate::Hub::add) -- in the order it was sent among the
    /// commands and switches. False once nothing runs to take it
    /// (`an_add_act_reaches_the_facade_in_the_order_sent_and_none_once_nothing_runs`).
    pub fn add(&mut self, act: AddAct, send: impl FnOnce(AddAct) -> Result<(), AddAct>) -> bool {
        send(act).is_ok()
    }

    /// What the person did on the add form and the list of identities,
    /// taken as the desktop's pump takes it (`ModelSide::take_add_acts`)
    /// and handed to `send` -- the hub's [`add`](crate::Hub::add) -- in
    /// the person's order, before the model's turn. True when one was
    /// handed back, and the rest not sent: no facade takes them. A root
    /// that cannot add sends none
    /// (`a_root_that_cannot_add_sends_no_add_act`).
    ///
    /// An act no facade took is not lost with the form still showing what
    /// it was meant to change: a Left is sent first at the next start, a
    /// photo's preparation is sent again then, and a Create, which no
    /// add began, puts the form back to not running
    /// (`a_photo_chosen_while_stopped_is_prepared_at_the_start`,
    /// `a_create_handed_back_is_not_running_and_a_stop_ends_nothing`).
    pub fn take_add_acts(&mut self, mut send: impl FnMut(AddAct) -> Result<(), AddAct>) -> bool {
        let mut stopped = false;
        let mut acts = self.side.take_add_acts();
        // A form left while nothing ran was left at no roster: the one
        // that took it over at the start is told, first, so it holds no
        // form the person has left
        // (`a_form_left_while_stopped_is_left_at_the_start`).
        if self.left_owed && self.running {
            acts.insert(0, AddAct::Left);
            self.left_owed = false;
        }
        if self.running
            && let Some(AddAct::PreparePhoto { chosen, seq }) = self.photo_owed.take()
            && self.side.add_photo_waits(seq)
        {
            let at = usize::from(acts.first() == Some(&AddAct::Left));
            acts.insert(at, AddAct::PreparePhoto { chosen, seq });
        }
        for act in acts {
            let handed = if stopped {
                act
            } else {
                match send(act) {
                    Ok(()) => continue,
                    Err(act) => act,
                }
            };
            stopped = true;
            match handed {
                AddAct::Left => self.left_owed = true,
                AddAct::PreparePhoto { .. } => self.photo_owed = Some(handed),
                AddAct::Create { .. } => self.side.add_unsent(),
                AddAct::Opened | AddAct::ListOpened => {}
            }
        }
        stopped
    }

    /// The page of an identity behind the front, after the model's turn:
    /// drawn from that identity's own model, what is done there crossed
    /// as it (`ModelSide::page_turn`). True when a crossing was handed
    /// back, the rest not sent and each command failed to its model.
    pub fn page_turn(&mut self, cross: impl FnMut(Crossing) -> Result<u64, Crossing>) -> bool {
        self.carry(cross, |side, send| side.page_turn(send))
    }

    /// The model the last stop set aside, shown again: the restart is
    /// refused for the person, and the list and an open conversation stay
    /// as they were (unlock note §11). The share sheet does not: the root
    /// closed it at the stop ([`Self::take_stopped`]), and the set-aside
    /// model's Share state shows no line without it.
    fn show_kept(&mut self) {
        if let Some(mut kept) = self.kept.take() {
            kept.network_access(self.network);
            kept.authentication_needed(self.authentication);
            kept.start_busy(self.busy);
            kept.start_refused(self.refused);
            if self.migrated_acknowledged {
                kept.migrated_acknowledged();
            }
            kept.carry_held_drafts(self.side.held_drafts());
            kept.add_service(self.running);
            if let Some(carry) = self.side.take_add_carry() {
                kept.carry_add(carry, self.running);
            }
            kept.remade();
            self.side = kept;
            #[cfg(feature = "dev-stand-ins")]
            {
                self.move_seen = None;
            }
            // Set aside before the facts a refused restart learnt: the
            // locked Trust page shows the hub's last word, not the
            // running client's (unlock note A13(b); #610 review F1).
            self.say_unlock();
        }
    }

    /// The unlock facts as the hub last said them, to the model shown:
    /// they outlive a change of the running state, as the record does.
    fn say_unlock(&mut self) {
        if let Some(said) = self.unlock {
            self.side.unlock_facts(said.facts, said.start, said.seen);
        }
    }

    /// Whether the start a held C4 or R4 waits on has decided which screen
    /// opens (add-a-peer §5.1). `asked_at` is the hub's
    /// [`store_generation`](crate::Hub::store_generation) read before
    /// the start was asked, so an earlier start's answer, which a view
    /// attaching hears again, decides nothing. Decided when the start was
    /// refused -- for the person, whose locked notice Chats shows, or by
    /// any later answer other than an opened store -- and, once the service
    /// runs, when nothing is owed (the start's success decides) or the
    /// model's reads settled, opened or deferred Connect.
    #[must_use]
    pub fn start_decided(&self, asked_at: StoreGeneration) -> bool {
        if self.authentication {
            return true;
        }
        if let Some((answer, generation)) = self.store
            && generation > asked_at
            && answer != StoreAnswer::Opened
        {
            return true;
        }
        self.running && self.side.model().connect_phase() != ConnectPhase::Owed
    }

    /// Whether the start a held screen waits on was refused with the
    /// profile in use (identity note §6): an answer counted past
    /// `asked_at`, as [`start_decided`](Self::start_decided) reads one,
    /// that is [`StoreAnswer::ProfileBusy`]. Before the bound the screen
    /// shows `IdStartBusy` rather than handing over to Chats; after it,
    /// Chats shows the notice ([`ToView::StartBusy`]).
    #[must_use]
    pub fn start_busy(&self, asked_at: StoreGeneration) -> bool {
        self.store.is_some_and(|(answer, generation)| {
            generation > asked_at && answer == StoreAnswer::ProfileBusy
        })
    }

    /// Whether the start a held C4 or R4 waits on ran and then ended
    /// without a refusal (add-a-peer §5.1): a running service stopped
    /// after an answer counted past `asked_at`. On a foreground-only
    /// profile that is Home letting go of the binding, and the return is
    /// a new launch, not this start's to decide. True also once a later
    /// start runs, so a turn that comes only at the return, with the stop
    /// and the next start in one pump, still ends the held screen. A
    /// refusal never ran, so it is [`start_decided`](Self::start_decided)'s.
    #[must_use]
    pub fn start_ended(&self, asked_at: StoreGeneration) -> bool {
        self.stopped.is_some_and(|generation| generation > asked_at)
    }

    /// Whether the service runs, as the hub last said.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.running
    }

    /// The count of the start that runs, while one does: the hub says it
    /// before it says the service runs, so it is never an earlier start's
    /// while [`running`](Self::running) is true.
    #[must_use]
    pub const fn start(&self) -> Option<u64> {
        if self.running { self.start } else { None }
    }

    /// The place in the held list of the identity the window shows in
    /// front, for the debug trace's `front=` line; `None` until the hub
    /// said what is held (`the_front_index_follows_a_switch`).
    #[must_use]
    pub fn front_index(&self) -> Option<usize> {
        let front = self.side.front()?;
        self.held.as_ref()?.held.iter().position(|e| e == front)
    }

    /// DEBUG BUILDS ONLY: where the front's Move dialog stands, with the
    /// front, when it stands somewhere not told yet -- each dialog's picker
    /// and its confirmation once -- for the root to hand to the hub's
    /// [`race_move`](crate::Hub::race_move) after its turn's commands, as
    /// the desktop's pump does (`crate::race_hook`;
    /// `each_stage_of_a_move_dialog_is_told_once`). `None` while no
    /// identity is named in front.
    #[cfg(feature = "dev-stand-ins")]
    pub fn move_moment(
        &mut self,
    ) -> Option<(
        EndpointId,
        interweave_human_app_core::test_hooks::MoveMoment,
    )> {
        use interweave_human_app_core::test_hooks::MoveMoment;
        let front = self.side.front()?.clone();
        let dialog = self.side.model().move_dialog()?;
        let key = MoveMoment::key(dialog);
        if self.move_seen == Some(key) {
            return None;
        }
        self.move_seen = Some(key);
        Some((front, MoveMoment::of(dialog)))
    }

    /// Bring `to` in front, as the desktop's window does: the model side
    /// drains the old front's acts and hands them to `send` as that
    /// identity's, then the switch (`ModelSide::switch`), for the root to
    /// cross to the facade ([`crate::Hub::cross`]), each crossing carried
    /// as [`Self::take_identity_acts`] carries them: a switch handed back
    /// names no model made later with `to`, and a command handed back is
    /// failed to its identity's model. False, and nothing sent, when `to`
    /// is in front or not held -- with one identity held, always
    /// (`a_switch_crosses_to_the_hub_and_with_one_held_none_can`).
    pub fn switch(
        &mut self,
        to: &EndpointId,
        cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
    ) -> bool {
        let mut switched = false;
        self.carry(cross, |side, send| switched = side.switch(to, send));
        switched
    }

    /// Whether a notification can be opened now: the model side is named
    /// and its identities' rows are told, so the notification's identity
    /// is found (`an_open_waits_until_the_identities_are_told`).
    #[must_use]
    pub fn notice_open_ready(&self) -> bool {
        self.side.front().is_some() && !self.side.model().identities().held().is_empty()
    }

    /// Open `opened` as the model decides it
    /// ([`ModelSide::open_notification`]), each crossing handed to `cross`
    /// as a switch's are ([`Self::switch`]). True when it was taken. An
    /// opening owed from a stop ([`Self::open_owed`]) is replaced by it,
    /// as a later open replaces one waiting in the hub.
    pub fn open_notification(
        &mut self,
        opened: &NoticeOpened,
        now: u64,
        cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
    ) -> bool {
        self.opening_owed = None;
        self.hand_replaced();
        self.open_model(opened.to_model(), now, cross)
    }

    /// The opening a stop took from under a running Share
    /// ([`ModelSide::take_opening_owed`]), carried out at `now` as
    /// [`Self::open_notification`] carries one, once the window can open a
    /// notification ([`Self::notice_open_ready`]): until then it waits, as
    /// an opening made while the service is stopped waits in the hub. True
    /// when one was taken (contact-cards design 5.3;
    /// `an_opening_held_behind_a_share_outlives_a_stop`).
    pub fn open_owed(
        &mut self,
        now: u64,
        cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
    ) -> bool {
        if !self.notice_open_ready() {
            return false;
        }
        self.hand_replaced();
        let Some(opened) = self.opening_owed.take() else {
            return false;
        };
        self.open_model(opened, now, cross)
    }

    fn open_model(
        &mut self,
        opened: NotificationOpened,
        now: u64,
        cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
    ) -> bool {
        let mut taken = false;
        self.carry(cross, |side, send| {
            taken = side.open_notification(opened, now, send);
        });
        taken
    }

    /// The transition's time passed to `now` (ms): when it next ends, if
    /// one is under way ([`ModelSide::opening_turn`]).
    pub fn opening_turn(&mut self, now: u64) -> Option<u64> {
        self.side.opening_turn(now)
    }

    /// The identity in front is `to`: a model made again is named with it
    /// ([`Self::made`]) and not with the one the start named
    /// (`a_model_made_after_a_switch_is_named_with_the_new_front`).
    /// `seq` is the hub's count of switches accepted with this one
    /// ([`crate::Hub::cross`]): a [`ToView::HeldAt`] older than it names a
    /// front older than this one.
    fn fronted(&mut self, to: &EndpointId, seq: u64) {
        self.switched = self.switched.max(seq);
        if let Some(held) = self.held.as_mut() {
            held.front = to.clone();
        }
    }

    /// What the person did to the identities, before the model's turn,
    /// as the desktop's window takes them (`ModelSide::take_identity_acts`):
    /// each crossing handed to `cross` -- the hub's
    /// [`cross`](crate::Hub::cross) -- in its order, a switch's drained
    /// commands of the old front before its [`Crossing::Front`]. Once
    /// `cross` hands one back, no facade takes them: nothing more is
    /// crossed, and each command handed back or not crossed is failed
    /// explicitly to the model of the identity it names, so none waits in
    /// flight for an answer no facade will give (owner's finding P2-2).
    /// True when one was handed back
    /// (`a_switch_intent_reaches_the_facade_after_the_old_fronts_commands`).
    pub fn take_identity_acts(
        &mut self,
        now: u64,
        cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
    ) -> bool {
        self.hand_replaced();
        self.carry(cross, |side, send| side.take_identity_acts(now, send))
    }

    /// The replacement's switch carried over a stop or from a window
    /// before this one, handed to the model side shown once it knows the
    /// identities held, so the switch finds its new identity held, or
    /// knows it is not ([`ModelSide::owe_replaced`]). Until then it waits
    /// here, as an opening of a stopped window waits: after the lock's
    /// stop the set-aside model shown again knows them at once, after any
    /// other stop the model the start makes knows them once the start
    /// has told them (contact-cards design 5.3, the sub-bullet on a stop).
    fn hand_replaced(&mut self) {
        if self.notice_open_ready()
            && let Some(owed) = self.replaced_owed.take()
        {
            self.side.owe_replaced(owed);
        }
    }

    /// Whether a replacement's switch waits here for the model side to
    /// know its identities: a root opens a notification that waited with
    /// it before the identity acts carry the switch out, so that the
    /// opening, made while the switch waited for the service, is dropped
    /// with it and not carried out as one made after it (design 5.3, "An
    /// opening held with the switch").
    #[must_use]
    pub const fn switch_owed(&self) -> bool {
        self.replaced_owed.is_some()
    }

    /// What the hub is to be told of the replacement's switch that waits,
    /// when it changed since last told: the switch, held here or in the
    /// model side shown, or `None` once it was carried out or dropped.
    /// Nothing until a listing reached this view, so a window made again
    /// never tells the hub "none" before it has been told the switch
    /// ([`crate::Hub::replaced_waits`]; `a_window_made_again_while_the_switch_waits_carries_it_out`).
    pub fn take_replaced_report(&mut self) -> Option<Option<ReplacedOwed>> {
        if !self.listed {
            return None;
        }
        let now = self
            .side
            .replaced_waiting()
            .cloned()
            .or_else(|| self.replaced_owed.clone());
        if self.replaced_reported.as_ref() == Some(&now) {
            return None;
        }
        self.replaced_reported = Some(now.clone());
        Some(now)
    }

    /// Run `act` on the model side, each crossing it sends handed to
    /// `cross` until one is handed back; the front is recorded only from
    /// an accepted [`Crossing::Front`]
    /// (`a_switch_crosses_to_the_hub_and_with_one_held_none_can`,
    /// `a_model_made_after_a_switch_is_named_with_the_new_front`), and every
    /// command handed back or not crossed is failed to its identity's
    /// model. True when one was handed back.
    fn carry(
        &mut self,
        mut cross: impl FnMut(Crossing) -> Result<u64, Crossing>,
        act: impl FnOnce(&mut ModelSide<S, O>, &mut dyn FnMut(Crossing)),
    ) -> bool {
        let mut stopped = false;
        let mut failed: Vec<(EndpointId, Command)> = Vec::new();
        let mut fronted: Option<(EndpointId, u64)> = None;
        act(&mut self.side, &mut |crossing| {
            let front = match &crossing {
                Crossing::Front(to) => Some(to.clone()),
                Crossing::Command { .. } => None,
            };
            let back = if stopped {
                Err(crossing)
            } else {
                cross(crossing)
            };
            match back {
                Ok(seq) => {
                    if let Some(to) = front {
                        fronted = Some((to, seq));
                    }
                }
                Err(crossing) => {
                    stopped = true;
                    if let Crossing::Command { identity, command } = crossing {
                        failed.push((identity, command));
                    }
                }
            }
        });
        if let Some((to, seq)) = fronted {
            self.fronted(&to, seq);
        }
        for (identity, command) in failed {
            let failed = Update::Failed {
                command,
                why: Failure::ServiceStopped,
            };
            // A Save, or a route's Remove or Move, that no service took is
            // refused as much as one the store refused, and logged as one,
            // as [`Self::refused`] does
            // (`a_save_a_switch_drains_and_no_facade_takes_is_logged_refused_naming_nothing`).
            let class = act_class(self.side.model_of(&identity), &failed);
            let _ = self.side.apply_as(&identity, failed);
            if let Some(class) = class {
                self.change_class(class);
            }
        }
        stopped
    }

    /// A command of the front's that no running service took, failed
    /// explicitly to the front's model so it lets go of it rather than
    /// holding it in flight with no answer (owner's finding P2-2); a
    /// Save of the own card's, or a route's Remove or Move, is logged
    /// refused by class ([`Self::take_change_classes`]).
    pub fn refused(&mut self, command: Command) {
        let failed = Update::Failed {
            command,
            why: Failure::ServiceStopped,
        };
        let class = act_class(Some(self.side.model()), &failed);
        self.side.apply(failed);
        if let Some(class) = class {
            self.change_class(class);
        }
    }

    /// Whether a stop of the service was applied since the last call: the
    /// root closes the share sheet then, as Cancel closes it, at every
    /// stop -- the lock's, after which the set-aside conversation shows
    /// again, included -- whether a Share runs or not (contact-cards
    /// design 5.3, "The network service stopping or starting under the
    /// sheet"; `a_stop_is_told_once_at_every_stop`, ui-slint's
    /// `the_sheet_closes_at_every_stop_and_the_kept_model_shows_none`).
    pub const fn take_stopped(&mut self) -> bool {
        let stopped = self.stop_owed;
        self.stop_owed = false;
        stopped
    }

    /// The model side, for the root's turn.
    pub const fn side_mut(&mut self) -> &mut ModelSide<S, O> {
        &mut self.side
    }

    /// The model side, to read.
    #[must_use]
    pub const fn side(&self) -> &ModelSide<S, O> {
        &self.side
    }
}

/// What an update says of an act that changes something the person owns,
/// as a class for the platform log ([`ViewSide::take_change_classes`]):
/// the identity's own card (its Save refused, or the name it is shown by
/// changed -- the rename a Save makes) and a contact's routes (one
/// removed or moved, either undone, either refused). The own card is read
/// against `model`, the identity's model before the update applies: a
/// first view, or one told again with the same name (a key read again),
/// is no rename. Never a name, a peer, an endpoint or a contact
/// (`an_own_card_save_logs_a_rename_and_a_refusal_naming_nothing`,
/// `a_contacts_route_acts_log_by_class_naming_nothing`).
fn act_class(
    model: Option<&interweave_human_ui_model::UiModel>,
    update: &Update,
) -> Option<&'static str> {
    match update {
        Update::IdentityShown(view) => model
            .and_then(interweave_human_ui_model::UiModel::identity)
            .is_some_and(|was| was.name != view.name)
            .then_some("an identity's own card renamed it"),
        Update::Failed { command, .. } => match command {
            Command::SetOwnCard { .. } => Some("the own card's save refused, nothing changed"),
            Command::DeleteRoute { .. } => Some("a route's removal refused, nothing changed"),
            Command::MoveRoute(_) => Some("a route's move refused, nothing moved"),
            _ => None,
        },
        Update::RouteRemoved { .. } => Some("a route removed from its contact"),
        Update::RouteMoved { .. } => Some("a route moved to another contact"),
        Update::RouteNotMoved { .. } => Some("a route's move refused, nothing moved"),
        Update::ContactRestored { change, .. } => match change {
            ContactChange::RouteRemoved => Some("a route's removal undone"),
            ContactChange::RouteMoved => Some("a route's move undone"),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use interweave_human_app_core::{AddTold, IdentityTold, RouteMove, Update};
    use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
    use interweave_human_client_api::{ClientEvent, Origin, Received, SessionState};
    use interweave_human_core::RowId;
    use interweave_human_ui_model::{
        AddIntent, ContactChange, IdentityIntent, SessionNotice, StartBusy, UiModel, ViewEvent,
    };
    use interweave_profile_identity::ProfileIdentity;

    use super::*;

    struct Blank;

    impl Surface for Blank {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }
    }

    impl Opener for Blank {
        fn open(&mut self, _destination: &str) {}
        fn ask_network_access(&mut self) {}
        fn authenticate(&mut self) {}
    }

    /// A view side told the one identity held, as the hub tells it before
    /// a start.
    fn view_side() -> ViewSide<Blank, Blank> {
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(held())).expect("applied");
        side
    }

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

    fn arrival() -> Received {
        let peer = ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id");
        Received {
            row: RowId::from_stored(1),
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
        }
    }

    fn model(side: &ViewSide<Blank, Blank>) -> &UiModel {
        side.side().model()
    }

    fn other() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("other")
    }

    /// An update applies to the model of the identity it names: the one
    /// held, in front, shows it; one naming an identity not held applies
    /// to nothing. Mutation: applying every update to the model shown,
    /// whatever it names, fails the first assert.
    #[test]
    fn an_update_reaches_the_model_of_the_identity_it_names() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Update(
            other(),
            Box::new(Update::Received(arrival())),
        ))
        .expect("applied");
        assert!(
            model(&side).conversations().is_empty(),
            "another identity's arrival is not this model's"
        );
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        assert_eq!(model(&side).conversations().len(), 1, "its own is");
    }

    /// A view attached late -- or a window made again -- hears the held
    /// identities before the start, and names the model the start makes
    /// before its first update, which then applies. Mutations: the model a
    /// start makes left unnamed, or `Held` not kept for it, drops the
    /// update and fails the last assert.
    #[test]
    fn a_view_attached_late_names_the_held_before_its_first_update() {
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        assert_eq!(side.side().front(), None, "nothing said yet");
        side.apply(ToView::Held(held())).expect("applied");
        side.apply(ToView::Start(1)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(side.side().front(), Some(&me()));
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        assert_eq!(model(&side).conversations().len(), 1, "applied");
    }

    /// An identity held while the service runs is given a model of its
    /// own by `HeldMore`, before its first update, which then applies to
    /// it and to no other; and a model made again is named with it too.
    /// Mutations: `HeldMore` not reaching `ModelSide::hold_more` -- the
    /// update is dropped and the first assert fails; `held` not grown --
    /// the model made again lacks it and the last assert fails.
    #[test]
    fn an_identity_held_later_gets_a_model_before_its_first_update() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        assert!(side.side().model_of(&other()).is_none(), "not held yet");
        side.apply(ToView::HeldMore(vec![other()]))
            .expect("applied");
        side.apply(ToView::Update(
            other(),
            Box::new(Update::Received(arrival())),
        ))
        .expect("applied");
        let made = side.side().model_of(&other()).expect("a model of its own");
        assert_eq!(made.conversations().len(), 1, "its update applied to it");
        assert!(model(&side).conversations().is_empty(), "and to no other");
        assert_eq!(side.side().front(), Some(&me()), "the front unchanged");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(
            side.side().model_of(&other()).is_some(),
            "a model made again names it"
        );
    }

    /// What an add came to reaches the log as a class, in order, naming
    /// no identity, alias or card; and what waits is bounded. Mutation:
    /// no bound -- the length assert fails; the bound dropping the newest
    /// instead of the oldest -- the first-entry assert fails.
    #[test]
    fn add_classes_name_no_id_alias_or_card() {
        use interweave_human_app_core::CardSaved;
        use interweave_human_transport_client::AddOutcome;
        let made = other();
        let told = [
            AddTold::Offered,
            AddTold::Ended {
                outcome: AddOutcome::Created {
                    endpoint: made.clone(),
                    alias: Some("zelinda".to_owned()),
                },
                card: Some(CardSaved::Saved),
            },
            AddTold::Held(made.clone()),
            AddTold::NotHeld(made.clone()),
            AddTold::NotHeldUntilRestart(made.clone()),
        ];
        let mut side = view_side();
        for told in told.clone() {
            side.apply(ToView::Add(told)).expect("applied");
        }
        let classes = side.take_add_classes();
        assert_eq!(
            classes,
            [
                "create offered",
                "created, card saved",
                "an identity is held from now on",
                "an identity is not held yet, tried again",
                "an identity is not held, not tried again until restart",
            ]
        );
        for class in &classes {
            assert!(!class.contains(made.as_str()), "{class}");
            assert!(!class.contains("zelinda"), "{class}");
        }
        assert!(side.take_add_classes().is_empty(), "taken once");
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        for _ in 0..ADD_CLASS_CAP {
            side.apply(ToView::Add(AddTold::NotStarted))
                .expect("applied");
        }
        side.apply(ToView::Add(AddTold::WaitsSeed))
            .expect("applied");
        let kept = side.take_add_classes();
        assert_eq!(kept.len(), ADD_CLASS_CAP, "bounded");
        assert_eq!(kept[0], "create did not start", "the oldest went");
        assert_eq!(
            kept.last().copied(),
            Some("create waits for the first identity's seed"),
            "the newest stayed"
        );
    }

    /// The add act goes to the hub as it was given, in order with the
    /// commands, and the view side says false once no facade runs.
    /// Mutation: `add` answering true whatever `send` answers -- the last
    /// assert fails.
    #[test]
    fn an_add_act_goes_to_the_hub_and_is_refused_once_nothing_runs() {
        let hub = crate::Hub::new();
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(commands, held());
        let mut side = view_side();
        assert!(side.add(AddAct::Opened, |act| hub.add(act)));
        assert_eq!(
            rx.try_recv().ok(),
            Some(crate::ToFacade::Add(AddAct::Opened))
        );
        hub.retire(generation);
        assert!(!side.add(AddAct::Left, |act| hub.add(act)), "nothing runs");
    }

    /// What an own card's Save came to reaches the log as a class, never
    /// the name: a first view of an identity, and one told again with
    /// the same name, are no rename; a view with another name is; a Save
    /// the facade failed, and one no service took, are refused; another
    /// command no service took says nothing of the card. Mutations: the
    /// rename read without the model's view (every view a rename) -- the
    /// first assert fails; `refused` not classing -- the last list lacks
    /// its entry.
    #[test]
    fn an_own_card_save_logs_a_rename_and_a_refusal_naming_nothing() {
        use interweave_human_ui_model::{IdentityView, OwnKey, PhotoEdit};
        let view = |name: &str| IdentityView {
            endpoint: me(),
            name: name.to_owned(),
            given: name.to_owned(),
            surname: None,
            has_photo: false,
            photo: None,
            key: OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
            peer: None,
            person_saved: true,
        };
        let save = || Command::SetOwnCard {
            name: "Bettina".to_owned(),
            surname: None,
            photo: PhotoEdit::Keep,
        };
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        for name in ["Alda", "Alda"] {
            side.apply(ToView::Update(
                me(),
                Box::new(Update::IdentityShown(view(name))),
            ))
            .expect("applied");
        }
        assert!(side.take_change_classes().is_empty(), "no rename yet");

        side.apply(ToView::Update(
            me(),
            Box::new(Update::IdentityShown(view("Bettina"))),
        ))
        .expect("applied");
        side.apply(ToView::Update(
            me(),
            Box::new(Update::Failed {
                command: save(),
                why: Failure::OutOfBounds,
            }),
        ))
        .expect("applied");
        let classes = side.take_change_classes();
        assert_eq!(
            classes,
            [
                "an identity's own card renamed it",
                "the own card's save refused, nothing changed",
            ]
        );

        side.refused(save());
        side.refused(Command::ForgetOwnPhoto);
        let refused = side.take_change_classes();
        assert_eq!(refused, ["the own card's save refused, nothing changed"]);
        for class in classes.iter().chain(&refused) {
            for word in ["Alda", "Bettina", me().as_str()] {
                assert!(!class.contains(word), "{class}");
            }
        }
    }

    /// The change classes wait at most [`super::ADD_CLASS_CAP`], the oldest
    /// going: a rename and then a cap's worth of refused Saves leave only
    /// the Saves. Mutation: `change_class` with no cap -- one class too
    /// many, the rename still first.
    #[test]
    fn change_classes_keep_the_newest_past_the_cap() {
        use interweave_human_ui_model::{IdentityView, OwnKey, PhotoEdit};
        let view = |name: &str| IdentityView {
            endpoint: me(),
            name: name.to_owned(),
            given: name.to_owned(),
            surname: None,
            has_photo: false,
            photo: None,
            key: OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
            peer: None,
            person_saved: true,
        };
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        for name in ["Alda", "Bettina"] {
            side.apply(ToView::Update(
                me(),
                Box::new(Update::IdentityShown(view(name))),
            ))
            .expect("applied");
        }
        for _ in 0..super::ADD_CLASS_CAP {
            side.refused(Command::SetOwnCard {
                name: "Carla".to_owned(),
                surname: None,
                photo: PhotoEdit::Keep,
            });
        }
        let classes = side.take_change_classes();
        assert_eq!(classes.len(), super::ADD_CLASS_CAP, "bounded");
        assert!(
            classes
                .iter()
                .all(|c| *c == "the own card's save refused, nothing changed"),
            "the oldest, the rename, went: {classes:?}"
        );
    }

    /// A contact's route acts are logged by class and name nothing: a
    /// route's removal and its undo, its move and its undo, a Move the
    /// store found nothing to move, and the refusal of either command,
    /// whether the facade failed it (`ToView::Update`) or no service took
    /// it ([`ViewSide::refused`]); an unrelated update and an undo of
    /// another change say nothing. Mutations: any arm of `act_class`
    /// mapped to `None` -- the list of classes lacks its entry; the
    /// classes not applied at the `ToView::Update` site -- the first
    /// list is empty; a class carrying the route's endpoint or peer --
    /// the list differs, and the last check, against this route's own
    /// ids, would name it.
    #[test]
    fn a_contacts_route_acts_log_by_class_naming_nothing() {
        // One route, so the classes are checked against its own ids.
        let peer = ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id");
        let endpoint = interweave_test_support::endpoint_keys::endpoint_id("route-endpoint");
        let (source, target) = ("contact-source-id", "contact-target-id");
        let delete = |contact_id: &str| Command::DeleteRoute {
            contact_id: contact_id.to_owned(),
            peer: peer.clone(),
            endpoint: endpoint.clone(),
        };
        let moving = || {
            Command::MoveRoute(Box::new(RouteMove {
                source: source.to_owned(),
                peer: peer.clone(),
                endpoint: endpoint.clone(),
                target: target.to_owned(),
                said_last: None,
            }))
        };
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        let updates = [
            Update::RouteRemoved {
                contact_id: source.to_owned(),
                peer: peer.clone(),
                endpoint: endpoint.clone(),
                hold: 1,
            },
            Update::ContactRestored {
                contact_id: source.to_owned(),
                change: ContactChange::RouteRemoved,
            },
            Update::RouteMoved {
                source: source.to_owned(),
                target: target.to_owned(),
                peer: peer.clone(),
                endpoint: endpoint.clone(),
                source_deleted: false,
                hold: 2,
            },
            Update::ContactRestored {
                contact_id: source.to_owned(),
                change: ContactChange::RouteMoved,
            },
            Update::RouteNotMoved {
                source: source.to_owned(),
                peer: peer.clone(),
                endpoint: endpoint.clone(),
            },
            Update::Failed {
                command: delete(source),
                why: Failure::OutOfBounds,
            },
            Update::Failed {
                command: moving(),
                why: Failure::OutOfBounds,
            },
            // Neither says anything of a route.
            Update::ContactRestored {
                contact_id: source.to_owned(),
                change: ContactChange::Deleted,
            },
            Update::Failed {
                command: Command::ForgetOwnPhoto,
                why: Failure::OutOfBounds,
            },
        ];
        for update in updates {
            side.apply(ToView::Update(me(), Box::new(update)))
                .expect("applied");
        }
        let told = side.take_change_classes();
        assert_eq!(
            told,
            [
                "a route removed from its contact",
                "a route's removal undone",
                "a route moved to another contact",
                "a route's move undone",
                "a route's move refused, nothing moved",
                "a route's removal refused, nothing changed",
                "a route's move refused, nothing moved",
            ]
        );

        side.refused(delete(source));
        side.refused(moving());
        side.refused(Command::ForgetOwnPhoto);
        let refused = side.take_change_classes();
        assert_eq!(
            refused,
            [
                "a route's removal refused, nothing changed",
                "a route's move refused, nothing moved",
            ]
        );
        for class in told.iter().chain(&refused) {
            for word in [
                source,
                target,
                peer.as_str(),
                endpoint.as_str(),
                me().as_str(),
            ] {
                assert!(!class.contains(word), "{class}");
            }
        }
    }

    /// Every model made again at a change of the running state is named
    /// again with what the hub last said is held. Mutation: `made` not
    /// naming its model fails the first assert.
    #[test]
    fn a_model_made_again_is_named_again() {
        let mut side = view_side();
        for running in [true, false, true] {
            side.apply(ToView::Running(running)).expect("applied");
            assert_eq!(side.side().front(), Some(&me()), "running {running}");
        }
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        assert_eq!(model(&side).conversations().len(), 1, "and applies");
    }

    /// The switch crosses to the hub as the desktop's does, the switch
    /// naming the new front; with one identity held it cannot happen and
    /// sends nothing. Mutation: `switch` not handing
    /// the model side's crossings on fails the `ToFacade::Front(other())`
    /// assert.
    #[test]
    fn a_switch_crosses_to_the_hub_and_with_one_held_none_can() {
        let hub = crate::Hub::new();
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = hub.started(commands, held());
        let cross = |crossing| hub.cross(crossing);

        let mut one = view_side();
        assert!(!one.switch(&me(), cross), "in front already");
        assert!(!one.switch(&other(), cross), "not held");
        assert!(rx.try_recv().is_err(), "nothing crossed");

        let mut two = ViewSide::new(|| ModelSide::new(Blank, Blank));
        two.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        assert!(two.switch(&other(), cross), "two held: switched");
        assert_eq!(
            rx.try_recv().ok(),
            Some(crate::ToFacade::Front(other())),
            "the switch crossed"
        );
        assert_eq!(two.side().front(), Some(&other()));
        // `switch` names the new front for the model made next too, as
        // `take_identity_acts` does. Mutation: `switch` not recording it
        // -- the model made at the stop is named with `me`.
        two.apply(ToView::Running(false)).expect("applied");
        assert_eq!(two.side().front(), Some(&other()), "named with the new");

        // A switch no facade takes names no model made later with it
        // (round 2 F7). Mutation: `switch` recording the front whatever
        // `cross` answers -- the model made at the stop is named `other`.
        let stopped = crate::Hub::new();
        let mut three = ViewSide::new(|| ModelSide::new(Blank, Blank));
        three
            .apply(ToView::Held(Held {
                held: vec![me(), other()],
                front: me(),
            }))
            .expect("applied");
        assert!(
            three.switch(&other(), |c| stopped.cross(c)),
            "switched here"
        );
        three.apply(ToView::Running(false)).expect("applied");
        assert_eq!(three.side().front(), Some(&me()), "handed back: as it was");
    }

    /// The front's place in the held list is the one the window shows:
    /// none before the hub said, then the start's, then a switch's, a
    /// switch no facade took included, as the window shows it.
    /// Mutations: `front_index` answering `Some(0)` fails the `Some(1)`
    /// assert; answering the hub's last told front rather than the model
    /// side's fails the handed-back assert.
    #[test]
    fn the_front_index_follows_a_switch() {
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        assert_eq!(side.front_index(), None, "nothing said yet");
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: other(),
        }))
        .expect("applied");
        assert_eq!(side.front_index(), Some(1), "the start's front");
        assert!(side.switch(&me(), |_| Ok(0)));
        assert_eq!(side.front_index(), Some(0), "after the switch");

        let mut handed = ViewSide::new(|| ModelSide::new(Blank, Blank));
        handed
            .apply(ToView::Held(Held {
                held: vec![me(), other()],
                front: me(),
            }))
            .expect("applied");
        assert!(handed.switch(&other(), Err));
        assert_eq!(handed.front_index(), Some(1), "handed back: as shown");
    }

    /// The list and front the hub tells again -- the roster moved its
    /// front, a Remove done of it -- replace the view side's copy, so a
    /// model made at the service's stop names the roster's front and not
    /// the removed identity. Mutation: the `Held` arm keeping the first
    /// list told fails both asserts.
    #[test]
    fn a_model_made_after_a_removal_names_the_roster_not_the_removed() {
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        side.apply(ToView::Held(Held {
            held: vec![other()],
            front: other(),
        }))
        .expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(side.side().front(), Some(&other()), "the roster's front");
        assert!(side.side().model_of(&me()).is_none(), "the removed is gone");
    }

    /// A `HeldAt` counted before the view's own last switch names an older
    /// front than the one shown: its list is applied and its front is not;
    /// one counted at or after it is applied whole. Mutations: applying
    /// the front whatever the count fails the "older front is not taken"
    /// assert; dropping the old one's list altogether (an early return in
    /// the `HeldAt` arm, so neither the model side nor `self.held` takes
    /// it) fails "its list is"; recording no count at a switch fails
    /// "older front is not taken". Dropping the `self.side.hold` call in
    /// the `HeldAt` arm while still keeping the list in `self.held` fails
    /// nothing here: the
    /// model side is already named by the first `Held`
    /// (`ModelSide::hold` returns early on a named side) and the
    /// `Running(true)` that follows makes the model again from
    /// `self.held`; the call itself is pinned by
    /// `the_first_held_message_names_the_model_side_at_once`.
    #[test]
    fn a_held_older_than_the_last_switch_keeps_the_front() {
        let third = || interweave_test_support::endpoint_keys::endpoint_id("third");
        let all = |front: EndpointId| Held {
            held: vec![me(), other(), third()],
            front,
        };
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        assert!(side.switch(&other(), |_| Ok(5)));
        side.apply(ToView::HeldAt(all(me()), 4)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(
            side.side().front(),
            Some(&other()),
            "the older front is not taken"
        );
        assert!(side.side().model_of(&third()).is_some(), "its list is");
        side.apply(ToView::HeldAt(all(me()), 5)).expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            side.side().front(),
            Some(&me()),
            "one counted with it is taken"
        );
    }

    /// The first held list the view side is told names the model side's
    /// front at once, with no `Running` between, whichever message
    /// carried it. Mutations: deleting `self.side.hold` in the `Held` arm
    /// fails the first assert; deleting it in the `HeldAt` arm fails the
    /// second.
    #[test]
    fn the_first_held_message_names_the_model_side_at_once() {
        let held = || Held {
            held: vec![me(), other()],
            front: other(),
        };
        let mut plain = ViewSide::new(|| ModelSide::new(Blank, Blank));
        plain.apply(ToView::Held(held())).expect("applied");
        assert_eq!(plain.side().front(), Some(&other()), "Held names it");
        let mut at = ViewSide::new(|| ModelSide::new(Blank, Blank));
        at.apply(ToView::HeldAt(held(), 0)).expect("applied");
        assert_eq!(at.side().front(), Some(&other()), "HeldAt names it");
    }

    #[test]
    fn a_service_that_stops_leaves_no_ready_session_and_no_rows() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Update(
            me(),
            Box::new(Update::Client(ClientEvent::Session(SessionState::Ready {
                endpoint: None,
            }))),
        ))
        .expect("applied");
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            None,
            "the control: Ready, no notice"
        );
        assert_eq!(
            model(&side).conversations().len(),
            1,
            "the control: a row shown"
        );

        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::NoDaemon),
            "the window says the service is not running"
        );
        assert!(model(&side).conversations().is_empty(), "and shows no row");
    }

    /// A stop the lock follows keeps the list (unlock note §11): the
    /// stopped model comes back once the lock is said while nothing runs,
    /// reading locked and offline, with nothing Ready; with no lock, the
    /// stop shows none (the control, review F3).
    #[test]
    fn a_stop_the_lock_follows_keeps_the_rows() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Update(
            me(),
            Box::new(Update::Client(ClientEvent::Session(SessionState::Ready {
                endpoint: None,
            }))),
        ))
        .expect("applied");
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        assert!(
            model(&side).conversations().is_empty(),
            "control: no lock, no row"
        );

        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(model(&side).conversations().len(), 1, "the row is back");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::AuthenticationNeeded)
        );
        side.apply(ToView::AuthenticationNeeded(false))
            .expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::Reconnecting),
            "and no Ready session once the lock is gone"
        );
    }

    /// The lock lifted while nothing runs is a start on its way: the
    /// session reads re-opening, never "not running", until the start
    /// answers -- refused, it reads not running again; opened, its service
    /// says it runs (j98 A17 finding 3: one frame of "not running" between
    /// the grant and the start). Mutations: the lift leaving the stopped
    /// model's "not running"; a refusal leaving it re-opening.
    #[test]
    fn a_lifted_lock_reads_re_opening_until_the_start_answers() {
        let locked = || {
            let mut side = view_side();
            side.apply(ToView::Running(true)).expect("applied");
            side.apply(ToView::Running(false)).expect("applied");
            side.apply(ToView::Store(
                StoreAnswer::Locked,
                StoreGeneration::default(),
            ))
            .expect("applied");
            side.apply(ToView::AuthenticationNeeded(true))
                .expect("applied");
            side.apply(ToView::AuthenticationNeeded(false))
                .expect("applied");
            assert_eq!(
                model(&side).session_notice(),
                Some(SessionNotice::Reconnecting),
                "a start on its way"
            );
            side
        };

        let mut side = locked();
        side.apply(ToView::Store(
            StoreAnswer::OtherRefusal,
            StoreGeneration::default(),
        ))
        .expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::NoDaemon),
            "refused: nothing runs"
        );

        let mut side = locked();
        side.apply(ToView::Store(
            StoreAnswer::Opened,
            StoreGeneration::default(),
        ))
        .expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::Reconnecting),
            "opened: its service comes"
        );

        // The control: a view attached while nothing runs and nothing is
        // locked reads not running, since no start was asked.
        let mut side = view_side();
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(false))
            .expect("applied");
        assert_eq!(model(&side).session_notice(), Some(SessionNotice::NoDaemon));
    }

    /// A start the store answered between the stop and the lock drops the
    /// set-aside rows: after a refusal or a discard they are not the list
    /// as it was. The lock's own answer keeps them.
    #[test]
    fn a_store_answer_between_the_stop_and_the_lock_drops_the_rows() {
        let stopped_with_a_row = || {
            let mut side = view_side();
            side.apply(ToView::Running(true)).expect("applied");
            side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
                .expect("applied");
            side.apply(ToView::Running(false)).expect("applied");
            side
        };

        for answer in [
            StoreAnswer::Refused(crate::hub::StoreRefusal::Recovery),
            StoreAnswer::OtherRefusal,
        ] {
            let mut side = stopped_with_a_row();
            side.apply(ToView::Store(answer, StoreGeneration::default()))
                .expect("applied");
            side.apply(ToView::AuthenticationNeeded(true))
                .expect("applied");
            assert!(
                model(&side).conversations().is_empty(),
                "no row after {answer:?}"
            );
        }

        let mut side = stopped_with_a_row();
        side.apply(ToView::Store(
            StoreAnswer::Locked,
            StoreGeneration::default(),
        ))
        .expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(
            model(&side).conversations().len(),
            1,
            "control: the lock keeps it"
        );
    }

    /// A lock said before the stop shows the stopped model at once.
    #[test]
    fn a_stop_while_locked_keeps_the_rows() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(model(&side).conversations().len(), 1);
    }

    /// What is written waits: a draft carries into the model the next
    /// start makes, from the model set aside or the one shown (A17).
    #[test]
    fn a_draft_carries_into_the_next_start() {
        use interweave_human_ui_model::ConversationKey;
        let key = ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("general").expect("a channel"),
        );
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        // As the person's edit sets it.
        side.side_mut()
            .carry_held_drafts(vec![(me(), key.clone(), "half written".to_owned())]);
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(model(&side).composer(&key).draft, "half written");
    }

    /// A view whose events are the test's: what the person pressed.
    struct MovePresses(std::rc::Rc<std::cell::RefCell<Vec<ViewEvent>>>);

    impl Surface for MovePresses {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.0.borrow_mut())
        }
    }

    /// Each stage of a Move dialog of the front -- its picker, then its
    /// confirmation -- is told once, with the front; a dialog opened again
    /// is told again, and no dialog, nothing. Mutation: `move_seen` not
    /// consulted -- the second ask tells the picker again.
    #[test]
    fn each_stage_of_a_move_dialog_is_told_once() {
        use interweave_human_app_core::test_hooks::MoveMoment;
        use interweave_human_ui_model::{ContactView, DirectoryContact, MoveInput, RouteView};
        let presses = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let theirs = std::rc::Rc::clone(&presses);
        let mut side =
            ViewSide::new(move || ModelSide::new(MovePresses(std::rc::Rc::clone(&theirs)), Blank));
        side.apply(ToView::Held(held())).expect("applied");
        let (p, q) = (
            ProfileIdentity::generate()
                .transport_identity()
                .expect("a peer id"),
            ProfileIdentity::generate()
                .transport_identity()
                .expect("a peer id"),
        );
        let contact =
            |id: &str, peer: &interweave_transport_api::TransportIdentity| DirectoryContact {
                view: ContactView {
                    contact_id: id.to_owned(),
                    name: id.to_owned(),
                    name_from_card: true,
                    name_at: None,
                    photo_from_card: None,
                    photo_at: None,
                    photo: None,
                    routes: vec![RouteView {
                        peer: peer.clone(),
                        endpoint: me(),
                        fingerprint: None,
                    }],
                },
                has_photo: false,
            };
        side.apply(ToView::Update(
            me(),
            Box::new(Update::Started(Box::new(
                interweave_human_app_core::Start {
                    pending: Vec::new(),
                    summaries: Vec::new(),
                    counted_through: None,
                    undecodable_unread: 0,
                    undecodable_other: 0,
                    set_aside: Vec::new(),
                    kept: 0,
                    contacts: Ok(vec![contact("Ada", &p), contact("Bea", &q)]),
                    identity: None,
                    migrated: None,
                    cards_shared: Vec::new(),
                    migrated_unread: None,
                    channels: interweave_human_app_core::ChannelsStart {
                        joined: Vec::new(),
                        configured: Vec::new(),
                        refused: Vec::new(),
                    },
                },
            ))),
        ))
        .expect("applied");
        let press = |side: &mut ViewSide<MovePresses, Blank>, input: MoveInput| {
            presses.borrow_mut().push(ViewEvent::Move(input));
            let _ = side.side_mut().turn();
        };
        let open = MoveInput::Open {
            source: "Ada".to_owned(),
            peer: p.clone(),
            endpoint: me(),
        };
        assert_eq!(side.move_moment(), None, "no dialog");
        press(&mut side, open.clone());
        let id = side.side().model().move_dialog().expect("shown").id;
        assert!(matches!(
            side.move_moment(),
            Some((front, MoveMoment::PickerOpened { listed, .. }))
                if front == me() && listed == ["Bea"]
        ));
        assert_eq!(side.move_moment(), None, "the picker once");
        press(&mut side, MoveInput::Choose { dialog: id, row: 0 });
        assert!(matches!(
            side.move_moment(),
            Some((_, MoveMoment::ConfirmationShown { chosen, .. })) if chosen == "Bea"
        ));
        assert_eq!(side.move_moment(), None, "the confirmation once");
        press(&mut side, MoveInput::Cancel { dialog: id });
        assert_eq!(side.move_moment(), None, "cancelled: no dialog");
        press(&mut side, open);
        assert!(
            matches!(
                side.move_moment(),
                Some((_, MoveMoment::PickerOpened { .. }))
            ),
            "a new dialog, told again"
        );
    }

    fn ch(c: &str) -> interweave_transport_api::ChannelId {
        interweave_transport_api::ChannelId::parse(c).expect("a channel")
    }

    /// `identity`'s start, its stored joins `joined` and the
    /// configuration's channels `configured`.
    fn start_of(identity: &EndpointId, joined: &[&str], configured: &[&str]) -> ToView {
        ToView::Update(
            identity.clone(),
            Box::new(Update::Started(Box::new(
                interweave_human_app_core::Start {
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
                    channels: interweave_human_app_core::ChannelsStart {
                        joined: joined.iter().map(|c| (ch(c), 1)).collect(),
                        configured: configured.iter().map(|c| ch(c)).collect(),
                        refused: Vec::new(),
                    },
                },
            ))),
        )
    }

    /// `identity`'s Leave of `c` done, as the hub tells it.
    fn left_done(identity: &EndpointId, c: &str) -> ToView {
        ToView::Identity(IdentityTold::LeaveEnded {
            identity: identity.clone(),
            channel: ch(c),
            ending: interweave_human_ui_model::LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        })
    }

    fn standing(
        side: &ViewSide<Blank, Blank>,
        identity: &EndpointId,
        c: &str,
    ) -> Option<interweave_human_ui_model::ChannelStanding> {
        side.side()
            .model_of(identity)
            .expect("held")
            .channel_standing(&ch(c))
    }

    /// STATE.md, "An identity's joined channels", A 2026-12-07: that a
    /// channel was left is told in the process that ran the Leave, and a
    /// stop and a start of the service in it end nothing of the telling.
    /// Each identity's Leave is still told after both, in its own model --
    /// the tag and the conversation's line -- never in the other's; the
    /// next start whose stored join stands for one ends it. Mutations
    /// run, each failing it: the carry made at a start alone, or at a
    /// stop alone -- `x` reads `NotHeld`; `ModelSide::held_left` over the
    /// front's model alone -- `other`'s `y` reads `NotHeld`;
    /// `carry_held_left` writing every channel into the front's model --
    /// `other`'s `y` reads `NotHeld`, being `me`'s now.
    #[test]
    fn a_leave_is_still_told_after_a_stop_and_a_start() {
        use interweave_human_ui_model::{ChannelStanding, UiText};
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &["x"], &[])).expect("applied");
        side.apply(start_of(&other(), &["y"], &[]))
            .expect("applied");
        side.apply(left_done(&me(), "x")).expect("applied");
        side.apply(left_done(&other(), "y")).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Left));

        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &[], &[])).expect("applied");
        side.apply(start_of(&other(), &[], &[])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Left));
        assert_eq!(
            ChannelStanding::Left.row_tag(),
            Some(UiText::ChannelLeftTag),
            "control: the tag Left draws"
        );
        let line = model(&side)
            .channel_line(&interweave_human_ui_model::ConversationKey::Channel(ch(
                "x",
            )))
            .expect("a line");
        assert_eq!(line.text.text, UiText::ChannelLeftLine);
        assert_eq!(standing(&side, &other(), "y"), Some(ChannelStanding::Left));
        assert_eq!(standing(&side, &me(), "y"), Some(ChannelStanding::NotHeld));
        assert_eq!(
            standing(&side, &other(), "x"),
            Some(ChannelStanding::NotHeld)
        );

        // A row standing for the join at the next start ends the telling.
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &["x"], &[])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Joined));
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &[], &[])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::NotHeld));
    }

    /// The same through the lock: a stop the lock follows shows the model
    /// set aside, and the next start still tells the Leave; a start whose
    /// configuration names the channel ends the telling for the first
    /// identity, so the start after, whose configuration no longer names
    /// it, shows it not held. Mutation run, failing it: `listed` not
    /// pruning against the configuration -- the last start reads `Left`.
    #[test]
    fn a_leave_is_still_told_after_a_stop_under_the_lock() {
        use interweave_human_ui_model::ChannelStanding;
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &["x"], &[])).expect("applied");
        side.apply(left_done(&me(), "x")).expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Left));
        side.apply(ToView::AuthenticationNeeded(false))
            .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &[], &[])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Left));

        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &[], &["x"])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::Settings));
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(start_of(&me(), &[], &[])).expect("applied");
        assert_eq!(standing(&side, &me(), "x"), Some(ChannelStanding::NotHeld));
    }

    type Presses = std::rc::Rc<std::cell::RefCell<Vec<IdentityIntent>>>;
    type TwoHeld = (
        ViewSide<Pressing, Blank>,
        crate::Hub,
        u64,
        Presses,
        tokio::sync::mpsc::UnboundedReceiver<crate::hub::ToFacade>,
    );

    /// A view side over two held identities, a hub whose facade runs
    /// (its generation, to retire), and the identity presses the test
    /// scripts.
    fn two_held() -> TwoHeld {
        let hub = crate::Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let both = Held {
            held: vec![me(), other()],
            front: me(),
        };
        let generation = hub.started(commands, both.clone());
        let intents = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let pressed = std::rc::Rc::clone(&intents);
        let mut side = ViewSide::new(move || {
            ModelSide::new(
                Pressing {
                    events: Vec::new(),
                    intents: std::rc::Rc::clone(&pressed),
                },
                Blank,
            )
        });
        side.apply(ToView::Held(both)).expect("applied");
        (side, hub, generation, intents, rx)
    }

    fn choose(id: &EndpointId) -> [IdentityIntent; 2] {
        [
            IdentityIntent::OpenSwitcher,
            IdentityIntent::Choose(interweave_human_ui_model::IdentityKey::new(id.as_str())),
        ]
    }

    fn general() -> interweave_human_ui_model::ConversationKey {
        interweave_human_ui_model::ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("general").expect("a channel"),
        )
    }

    /// What is written waits across a restart for every identity held,
    /// each draft in its own identity's model, whichever is in front.
    /// Mutations run, each failing it: `ModelSide::held_drafts` over the
    /// front's model alone -- the draft of the identity not in front is
    /// gone; `ModelSide::carry_held_drafts` writing every draft into the
    /// front's model, as a carry keyed by conversation only does -- the
    /// first identity's model reads empty.
    #[test]
    fn a_restart_keeps_the_drafts_of_every_held_identity() {
        let (mut side, hub, _generation, intents, _rx) = two_held();
        side.apply(ToView::Running(true)).expect("applied");
        let told = || rows(&[(me(), "mine"), (other(), "work")]);
        side.apply(ToView::Identities(told())).expect("applied");
        side.side_mut()
            .carry_held_drafts(vec![(me(), general(), "of me".to_owned())]);
        intents.borrow_mut().extend(choose(&other()));
        assert!(!side.take_identity_acts(0, |c| hub.cross(c)), "taken");
        side.side_mut()
            .carry_held_drafts(vec![(other(), general(), "of other".to_owned())]);

        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Identities(told())).expect("applied");
        intents.borrow_mut().extend(choose(&me()));
        assert!(!side.take_identity_acts(0, |c| hub.cross(c)), "taken back");
        let draft = |e: &EndpointId| {
            side.side()
                .model_of(e)
                .expect("held")
                .composer(&general())
                .draft
        };
        assert_eq!(draft(&me()), "of me");
        assert_eq!(draft(&other()), "of other");
    }

    /// A switch taken locally while the kept model is shown under the
    /// lock, handed back by the hub (no facade runs), leaves the next
    /// start naming the old front; the drafts still land in the identity
    /// that wrote them, never in the one named. Mutations run, each
    /// failing it: `ModelSide::carry_held_drafts` writing every draft
    /// into the front's model (keyed by conversation only) -- the first
    /// identity's model reads the other's draft; `ModelSide::held_drafts`
    /// over the front's model alone -- the first identity's draft is
    /// gone.
    #[test]
    fn a_draft_stays_with_its_identity_across_a_switch_under_the_lock() {
        let (mut side, hub, generation, intents, rx) = two_held();
        side.apply(ToView::Running(true)).expect("applied");
        let told = || rows(&[(me(), "mine"), (other(), "work")]);
        side.side_mut().carry_held_drafts(vec![
            (me(), general(), "of me".to_owned()),
            (other(), general(), "of other".to_owned()),
        ]);
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(side.side().front(), Some(&me()), "the kept model shown");

        // The facade is gone: the hub hands the front's crossing back.
        drop(rx);
        hub.retire(generation);
        side.apply(ToView::Identities(told())).expect("applied");
        intents.borrow_mut().extend(choose(&other()));
        assert!(side.take_identity_acts(0, |c| hub.cross(c)), "handed back");
        assert_eq!(side.side().front(), Some(&other()), "applied locally");

        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(side.side().front(), Some(&me()), "named as before");
        let draft = |e: &EndpointId| {
            side.side()
                .model_of(e)
                .expect("held")
                .composer(&general())
                .draft
        };
        assert_eq!(draft(&me()), "of me");
        assert_eq!(draft(&other()), "of other");
    }

    /// A view whose events and identity presses a test scripts, any time:
    /// each press taken once, by the model side's turn and its identity
    /// acts.
    struct Scripted {
        events: std::rc::Rc<std::cell::RefCell<Vec<ViewEvent>>>,
        intents: std::rc::Rc<std::cell::RefCell<Vec<IdentityIntent>>>,
    }

    impl Surface for Scripted {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut *self.events.borrow_mut())
        }

        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut *self.intents.borrow_mut())
        }
    }

    /// With two identities held, the model brought in front by a switch
    /// while the service runs is that identity's own: its session and the
    /// sends it has in flight are its own, never the one switched from.
    /// The first is Ready with a send in flight, the other neither; a
    /// second press of Send is swallowed only by the identity whose send
    /// is in flight. Under the lock, with nothing to take the switch,
    /// the test holds that the switch is applied locally (the front is
    /// the other's) and that the first, which was in front at the stop,
    /// is brought back with its send failed and no Ready session; it does
    /// not hold that a model brought in front under the lock is that
    /// identity's own, since app-core's `ModelSide::stopped` sets aside
    /// the front's alone.
    /// Mutations run, each failing it: `ModelSide::exchange` not
    /// swapping `in_flight` -- the first identity's send is swallowed
    /// for the other; not swapping the model -- the other reads the
    /// first's Ready session.
    #[test]
    fn a_switch_brings_in_the_identitys_own_session_and_sends_in_flight() {
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let intents = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let hub = crate::Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let both = Held {
            held: vec![me(), other()],
            front: me(),
        };
        let generation = hub.started(commands, both.clone());
        let (e, i) = (std::rc::Rc::clone(&events), std::rc::Rc::clone(&intents));
        let mut side = ViewSide::new(move || {
            ModelSide::new(
                Scripted {
                    events: std::rc::Rc::clone(&e),
                    intents: std::rc::Rc::clone(&i),
                },
                Blank,
            )
        });
        side.apply(ToView::Held(both)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        let told = || rows(&[(me(), "mine"), (other(), "work")]);
        side.apply(ToView::Identities(told())).expect("applied");
        side.apply(ToView::Update(
            me(),
            Box::new(Update::Client(ClientEvent::Session(SessionState::Ready {
                endpoint: None,
            }))),
        ))
        .expect("applied");
        // One Send pressed as the identity in front; a press of the same
        // while it waits is not sent again.
        let press = |side: &mut ViewSide<Scripted, Blank>| {
            events
                .borrow_mut()
                .push(ViewEvent::Intent(interweave_human_ui_model::Intent::Send {
                    key: general(),
                    draft: "hi".to_owned(),
                }));
            side.side_mut()
                .turn()
                .iter()
                .filter(|c| matches!(c, Command::Send { .. }))
                .count()
        };
        let own = |side: &ViewSide<Scripted, Blank>, ready: bool| {
            assert_eq!(
                side.side().model().session_notice().is_none(),
                ready,
                "the session of the model in front"
            );
        };
        own(&side, true);
        assert_eq!(press(&mut side), 1, "sent");
        assert_eq!(press(&mut side), 0, "its send is in flight");

        // The other identity's own: not Ready, and no send of its own
        // waiting, whatever the first has.
        intents.borrow_mut().extend(choose(&other()));
        assert!(!side.take_identity_acts(0, |c| hub.cross(c)), "taken");
        assert_eq!(side.side().front(), Some(&other()));
        own(&side, false);
        assert_eq!(press(&mut side), 1, "not swallowed by the first's send");
        assert_eq!(press(&mut side), 0, "its own is in flight now");

        // And back: the first's own, Ready with its send still waiting.
        intents.borrow_mut().extend(choose(&me()));
        assert!(!side.take_identity_acts(0, |c| hub.cross(c)), "taken");
        own(&side, true);
        assert_eq!(press(&mut side), 0, "its own send is still in flight");

        // Under the lock, nothing to take the switch: the other is
        // brought in front all the same, and back again, each applied
        // locally. The stop failed the first's send and left it reading
        // nothing Ready, which is what the first brings back; the stop's
        // effect on an identity that was not in front is not held here.
        drop(rx);
        hub.retire(generation);
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        side.apply(ToView::Identities(told())).expect("applied");
        assert_eq!(side.side().front(), Some(&me()), "the kept model shown");
        intents.borrow_mut().extend(choose(&other()));
        assert!(side.take_identity_acts(0, |c| hub.cross(c)), "handed back");
        assert_eq!(side.side().front(), Some(&other()), "applied locally");
        intents.borrow_mut().extend(choose(&me()));
        assert!(side.take_identity_acts(0, |c| hub.cross(c)), "handed back");
        assert_eq!(side.side().front(), Some(&me()), "and back");
        side.apply(ToView::AuthenticationNeeded(false))
            .expect("applied");
        own(&side, false);
        assert_eq!(press(&mut side), 1, "the stop failed its send in flight");
    }

    /// A Save of the front's own card that a switch drains, and no
    /// facade takes, is logged refused by class as the one `refused` and
    /// the facade's refusal log are, and names nothing: the crossing is
    /// handed back to `carry`, which fails it to its identity's model.
    /// Mutation: `carry` not pushing the class -- the assert fails.
    #[test]
    fn a_save_a_switch_drains_and_no_facade_takes_is_logged_refused_naming_nothing() {
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let intents = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (e, i) = (std::rc::Rc::clone(&events), std::rc::Rc::clone(&intents));
        let mut side = ViewSide::new(move || {
            ModelSide::new(
                Scripted {
                    events: std::rc::Rc::clone(&e),
                    intents: std::rc::Rc::clone(&i),
                },
                Blank,
            )
        });
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        events.borrow_mut().push(ViewEvent::Intent(
            interweave_human_ui_model::Intent::SetOwnCard {
                name: "Bettina".to_owned(),
                surname: None,
                photo: interweave_human_ui_model::PhotoEdit::Keep,
            },
        ));
        intents.borrow_mut().extend(choose(&other()));
        assert!(
            side.take_identity_acts(0, Err),
            "the crossing was handed back"
        );
        let classes = side.take_change_classes();
        assert_eq!(classes, ["the own card's save refused, nothing changed"]);
        for word in ["Bettina", me().as_str(), other().as_str()] {
            assert!(!classes[0].contains(word), "{}", classes[0]);
        }
    }

    #[test]
    fn a_service_that_starts_again_starts_from_a_fresh_model() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Update(me(), Box::new(Update::Received(arrival()))))
            .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(
            model(&side).conversations().is_empty(),
            "nothing carries over"
        );
    }

    #[test]
    fn withheld_network_access_outlives_a_fresh_model() {
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::Reconnecting),
            "the control: access held"
        );
        side.apply(ToView::NetworkAccess(false)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::NetworkDenied)
        );
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::NetworkDenied),
            "a fresh model still knows access is withheld"
        );
        side.apply(ToView::NetworkAccess(true)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::Reconnecting)
        );
    }

    /// A restart refused for the person after the client ran shows the
    /// model the stop set aside, with the unlock facts that restart
    /// learnt, said before the lock: the locked P-up line, not the
    /// running client's none (unlock note A13(b); #610 review F1).
    #[test]
    fn the_kept_model_shown_at_a_lock_takes_the_last_unlock_facts() {
        use interweave_human_ui_model::{KeyUnlock, UnlockFacts, UnlockLine};
        let facts = |configured| {
            Some(UnlockFacts {
                in_force: KeyUnlock::BackgroundCompatible,
                configured: Some(configured),
                pending: None,
                restart_needs_unlock: Some(false),
            })
        };
        let mut side = view_side();
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Unlock(crate::hub::UnlockSaid {
            facts: facts(KeyUnlock::BackgroundCompatible),
            start: 1,
            seen: false,
        }))
        .expect("applied");
        assert!(model(&side).unlock_lines().is_empty(), "the control: N");
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Unlock(crate::hub::UnlockSaid {
            facts: facts(KeyUnlock::UserPresence),
            start: 1,
            seen: false,
        }))
        .expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::AuthenticationNeeded),
            "the kept model, locked"
        );
        assert!(
            matches!(
                model(&side).unlock_lines()[..],
                [UnlockLine::Pending { .. }]
            ),
            "{:?}",
            model(&side).unlock_lines()
        );
    }

    /// The person's authentication, while needed, outlives a fresh model
    /// as access does; the notice is the one that says so, never the
    /// "will connect" of no service, and the line reads offline (#309
    /// acceptance 10, conditions 1 and 3).
    #[test]
    fn a_needed_authentication_outlives_a_fresh_model_and_reads_offline() {
        use interweave_human_client_api::Connectivity;
        let mut side = view_side();
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::NoDaemon),
            "the control: no service, the notice that promises a connection"
        );
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            model(&side).session_notice(),
            Some(SessionNotice::AuthenticationNeeded),
            "a fresh model still knows"
        );
        assert_eq!(model(&side).connectivity(), Connectivity::Offline);
        side.apply(ToView::AuthenticationNeeded(false))
            .expect("applied");
        assert_ne!(
            model(&side).session_notice(),
            Some(SessionNotice::AuthenticationNeeded)
        );
    }

    #[test]
    fn a_listing_that_failed_is_said_to_the_root() {
        let mut side = view_side();
        assert_eq!(side.apply(ToView::ListingFailed), Err(ListingFailed));
    }

    /// The held start decides on its own answers only (add-a-peer §5.1):
    /// a refusal said for it, or the service running with nothing owed or
    /// the reads settled. An earlier start's answer heard again at the
    /// attach, and a running service whose owed reads are unanswered,
    /// decide nothing. Mutation: dropping the generation's comparison, or
    /// the phase's, fails here.
    #[test]
    fn a_held_start_decides_on_its_own_answers_only() {
        use interweave_human_client_api::{AddressList, TrustList};

        use crate::hub::{StoreGeneration, StoreRefusal};

        let asked_at = StoreGeneration::default();
        let earlier = (StoreAnswer::Refused(StoreRefusal::Recovery), asked_at);

        // Nothing owed: the start's success decides.
        let mut not_owed = view_side();
        not_owed
            .apply(ToView::Store(earlier.0, earlier.1))
            .expect("applied");
        assert!(!not_owed.start_decided(asked_at), "an earlier answer");
        not_owed.apply(ToView::Running(true)).expect("applied");
        assert!(not_owed.start_decided(asked_at), "running, nothing owed");

        // Owed: running is not enough; the reads decide.
        let mut owed = ViewSide::new(|| {
            let mut side = ModelSide::new(Blank, Blank);
            side.connect_owed();
            side
        });
        owed.apply(ToView::Held(held())).expect("applied");
        owed.apply(ToView::Running(true)).expect("applied");
        assert!(!owed.start_decided(asked_at), "owed, the reads unanswered");
        owed.side_mut().apply(Update::TrustRead(Ok(TrustList {
            local_peer: None,
            allowed: Vec::new(),
        })));
        owed.side_mut().apply(Update::AddressesRead(Ok(AddressList {
            addresses: Vec::new(),
        })));
        let _ = owed.side_mut().turn();
        assert!(owed.start_decided(asked_at), "the reads settled it");

        // Refused, for the store or for the person: decided, not running.
        let mut refused = view_side();
        // A start answered after the ask: the hub counts it past `asked_at`.
        let hub = crate::Hub::new();
        hub.set_store_answer(StoreAnswer::Opened);
        let later = hub.store_generation();
        assert!(later > asked_at, "control");
        refused
            .apply(ToView::Store(StoreAnswer::OtherRefusal, later))
            .expect("applied");
        assert!(refused.start_decided(asked_at));
        let mut opened = view_side();
        opened
            .apply(ToView::Store(StoreAnswer::Opened, later))
            .expect("applied");
        assert!(!opened.start_decided(asked_at), "opened: the service says");
        let mut locked = view_side();
        locked
            .apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert!(locked.start_decided(asked_at), "locked: Chats' notice");
    }

    /// A held start that ran and then stopped has ended (add-a-peer §5.1,
    /// foreground-only Home), still so once the next start runs; one that
    /// runs, one only answered, one that never ran (refused), and a stop
    /// of an earlier start heard before the ask, have not. Mutation:
    /// recording nothing at the stop, or dropping the generation's
    /// comparison, fails here.
    #[test]
    fn a_held_start_that_ran_and_stopped_has_ended() {
        let hub = crate::Hub::new();
        let before = hub.store_generation();
        hub.set_store_answer(StoreAnswer::Opened);
        let earlier = hub.store_generation();

        // An earlier start ran and stopped before the ask.
        let mut side = view_side();
        side.apply(ToView::Store(StoreAnswer::Opened, earlier))
            .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(!side.start_ended(earlier), "running: not ended");
        side.apply(ToView::Running(false)).expect("applied");
        assert!(side.start_ended(before), "control: stopped past `before`");
        let asked_at = hub.store_generation();
        assert!(!side.start_ended(asked_at), "an earlier start's stop");

        // The held start answers: answered and running is not ended.
        hub.set_store_answer(StoreAnswer::Opened);
        let held = hub.store_generation();
        side.apply(ToView::Store(StoreAnswer::Opened, held))
            .expect("applied");
        assert!(!side.start_ended(asked_at), "answered, not yet running");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(!side.start_ended(asked_at), "running");
        // Home on foreground-only: stopped, and the return's start runs
        // in the same pump.
        side.apply(ToView::Running(false)).expect("applied");
        assert!(side.start_ended(asked_at), "ran and stopped");
        side.apply(ToView::Start(2)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(side.start_ended(asked_at), "still, once the next runs");

        // Refused: never ran, so never ended.
        let mut refused = view_side();
        hub.set_store_answer(StoreAnswer::OtherRefusal);
        refused
            .apply(ToView::Store(
                StoreAnswer::OtherRefusal,
                hub.store_generation(),
            ))
            .expect("applied");
        refused.apply(ToView::Running(false)).expect("applied");
        assert!(!refused.start_ended(asked_at), "refused: not ended");
    }

    /// Drives `side` with what the hub sent since the last take: one turn
    /// of the root's pump. True when the hub detached the link.
    fn pump(side: &mut ViewSide<Blank, Blank>, link: &mut crate::ViewLink) -> bool {
        for message in link.take() {
            let _ = side.apply(message);
        }
        link.lost()
    }

    /// A side whose every model owes Connect, as the root's does under a
    /// held C4 or R4: the marker is written at the seal and the restore
    /// (`onboard.rs`), and each fresh model asks it (`activity.rs`).
    fn owed_side() -> ViewSide<Blank, Blank> {
        ViewSide::new(|| {
            let mut side = ModelSide::new(Blank, Blank);
            side.connect_owed();
            side
        })
    }

    /// The held screen decides the running start: not while the owed
    /// reads are unanswered, and once they settle it.
    fn held_screen_decides(side: &mut ViewSide<Blank, Blank>, asked_at: StoreGeneration) {
        use interweave_human_client_api::{AddressList, TrustList};

        assert!(!side.start_decided(asked_at), "owed, the reads unanswered");
        side.side_mut().apply(Update::TrustRead(Ok(TrustList {
            local_peer: None,
            allowed: Vec::new(),
        })));
        side.side_mut().apply(Update::AddressesRead(Ok(AddressList {
            addresses: Vec::new(),
        })));
        let _ = side.side_mut().turn();
        assert!(side.start_decided(asked_at), "the reads settled it");
    }

    fn attached(hub: &crate::Hub) -> crate::ViewLink {
        hub.attach(std::sync::Arc::new(|| {}))
    }

    /// The service's start, as `service.rs` orders it: the facade runs
    /// (`Start`, `Running(true)`), then the start's answer is counted.
    fn service_starts(hub: &crate::Hub) -> u64 {
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(commands, held());
        hub.set_store_answer(StoreAnswer::Opened);
        generation
    }

    /// Add-a-peer §5.1, the first case the build of #678 had not run: Home
    /// pressed after a held start was asked for and before the service
    /// exists. No facade runs before the return, so no running service
    /// stops and the view reads no stop: the start made at the return is
    /// not ended (`start_ended`) and is decided by the held screen
    /// (`start_decided`, over a model owing Connect as a held one does), as
    /// the note says. Mutation: `start_ended` read from any answer counted
    /// past `asked_at` rather than from a stop the view saw fails here, and
    /// so does `start_decided` dropping its Connect-phase term.
    #[test]
    fn home_before_the_service_exists_leaves_the_return_to_the_held_screen() {
        let hub = crate::Hub::new();
        let mut link = attached(&hub);
        let mut side = owed_side();
        assert!(!pump(&mut side, &mut link));
        let asked_at = hub.store_generation();

        // Home: the binding goes before the service is made, and nothing
        // reaches the hub. The return binds again; the service's start
        // runs and answers.
        assert!(
            !pump(&mut side, &mut link),
            "nothing said before the return"
        );
        assert!(!side.start_ended(asked_at), "no stop to read");
        let _ = service_starts(&hub);
        assert!(!pump(&mut side, &mut link));
        assert!(side.running(), "control: the return's start runs");
        assert!(
            !side.start_ended(asked_at),
            "the return's start is not ended"
        );
        // And the held screen decides it, as the note says.
        held_screen_decides(&mut side, asked_at);
    }

    /// The second case: the service's messages to the window fill the
    /// queue ([`crate::hub::TO_VIEW`]) while the held start runs, and it
    /// stops. The hub detaches the view, so the stop is never queued for
    /// it; the view that attaches again hears `Running(false)` as its
    /// first word, which records no stop. So the held start that ran and
    /// ended is NOT ended for the view (`start_ended` false), and the
    /// start made at the return is decided by the held screen -- unlike
    /// the same start read through a queue with room (the control).
    /// What the test shows, reported to architect-cto with the note's
    /// case; the rule is unchanged. Mutation: recording nothing at the
    /// stop fails the control; `start_ended` read from any answer counted
    /// past `asked_at` fails after the attach; `start_decided` dropping
    /// its Connect-phase term fails at the return.
    #[test]
    fn a_stop_lost_with_a_full_queue_leaves_the_return_to_the_held_screen() {
        use interweave_human_client_api::Diagnostics;

        // The control: room in the queue, the stop is read and the held
        // start has ended.
        let hub = crate::Hub::new();
        let mut link = attached(&hub);
        let mut side = owed_side();
        let asked_at = hub.store_generation();
        let generation = service_starts(&hub);
        assert!(!pump(&mut side, &mut link));
        hub.retire(generation);
        assert!(!pump(&mut side, &mut link));
        assert!(side.start_ended(asked_at), "control: the stop read");

        // The queue full while the held start runs.
        let hub = crate::Hub::new();
        let mut link = attached(&hub);
        let mut side = owed_side();
        let asked_at = hub.store_generation();
        let generation = service_starts(&hub);
        let relists = hub.wants_listing(generation).expect("a listing owed");
        hub.listed(
            generation,
            relists,
            [ToView::Update(
                me(),
                Box::new(Update::Diagnostics(Diagnostics::default())),
            )],
        );
        for _ in 0..crate::hub::TO_VIEW {
            hub.update(
                generation,
                &me(),
                Update::Diagnostics(Diagnostics::default()),
            );
        }
        hub.retire(generation);
        assert!(pump(&mut side, &mut link), "detached by the full queue");
        assert!(side.running(), "the last word it read: running");
        assert!(!side.start_ended(asked_at), "the stop never reached it");

        // Attached again, as the root does on a lost link: a fresh side.
        let mut link = attached(&hub);
        let mut side = owed_side();
        assert!(!pump(&mut side, &mut link));
        assert!(!side.running(), "control: told nothing runs");
        assert!(!side.start_ended(asked_at), "and still no stop recorded");

        // The return's start: decided by the held screen.
        let _ = service_starts(&hub);
        assert!(!pump(&mut side, &mut link));
        assert!(side.running());
        assert!(
            !side.start_ended(asked_at),
            "the return's start is not ended"
        );
        held_screen_decides(&mut side, asked_at);
    }

    /// The third case: the stop and the next start read in two turns
    /// rather than one. The first turn reads the stop alone and the held
    /// start has ended there, so the root's `held_ended` sends the screen
    /// to Chats at that turn; the second turn's start does not undo it.
    /// The one-pump case is `a_held_start_that_ran_and_stopped_has_ended`.
    /// Mutation: recording nothing at the stop fails here at the first
    /// turn.
    #[test]
    fn a_stop_and_the_next_start_read_in_two_turns_end_the_held_start_at_the_first() {
        let hub = crate::Hub::new();
        let mut link = attached(&hub);
        let mut side = owed_side();
        let asked_at = hub.store_generation();
        let generation = service_starts(&hub);
        assert!(!pump(&mut side, &mut link));
        assert!(!side.start_ended(asked_at), "control: running, not ended");

        // Turn one: Home on foreground-only, the stop alone.
        hub.retire(generation);
        assert!(!pump(&mut side, &mut link));
        assert!(!side.running());
        assert!(side.start_ended(asked_at), "ended at the first turn");

        // Turn two: the return's start.
        let next = service_starts(&hub);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(side.start(), Some(next), "the return's start runs");
        assert!(side.start_ended(asked_at), "still ended");
    }

    /// `IdStartBusy` after the bound (identity note §6, A start refused
    /// with the profile in use after the bound; §11d Q12): a held
    /// screen's start refused with the profile in use is told apart from
    /// any other refused start by its answer -- this start's, counted past
    /// the ask, never an earlier one an attach hears again -- and Chats
    /// shows the notice, never `NoDaemon` and never the locked notice. The
    /// notice is the process's: a reattach (a foreground-only Home and
    /// return) shows it, and a model made again at a stop keeps it. A
    /// return's retry shows it with Try again disabled until that start
    /// answers; `LockHeld` again shows it enabled; any other answer, or a
    /// new launch's start, takes it away.
    ///
    /// Mutations: the hub not saying the notice at an attach, the fresh
    /// model at `Running` not given it, `start_busy` reading an earlier
    /// answer, or `start_asked(false)` keeping it, fails here.
    #[test]
    fn a_start_refused_busy_shows_its_notice_until_another_answer() {
        let busy = |side: &ViewSide<Blank, Blank>| model(side).session_notice();
        let hub = crate::Hub::new();
        hub.set_store_answer(StoreAnswer::ProfileBusy);
        // A held screen asks its start: an earlier busy answer is not its.
        hub.start_asked(false);
        let asked_at = hub.store_generation();
        let mut link = hub.attach(std::sync::Arc::new(|| {}));
        let mut side = view_side();
        assert!(!pump(&mut side, &mut link));
        assert!(!side.start_busy(asked_at), "an earlier start's answer");
        assert!(side.start_busy(StoreGeneration::default()), "control: read");
        assert_eq!(busy(&side), Some(SessionNotice::NoDaemon), "control");

        hub.set_store_answer(StoreAnswer::ProfileBusy);
        assert!(!pump(&mut side, &mut link));
        assert!(side.start_busy(asked_at), "this start's: refused busy");
        assert!(side.start_decided(asked_at), "and decided");
        assert_eq!(
            busy(&side),
            Some(SessionNotice::StartBusy(StartBusy::Shown)),
            "in NoDaemon's place, no locked notice"
        );

        // A foreground-only Home and return: attached again.
        let mut link = hub.attach(std::sync::Arc::new(|| {}));
        let mut side = view_side();
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            busy(&side),
            Some(SessionNotice::StartBusy(StartBusy::Shown))
        );
        // The return's retry: shown, Try again disabled, through a model
        // made again.
        hub.start_asked(true);
        assert!(!pump(&mut side, &mut link));
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            busy(&side),
            Some(SessionNotice::StartBusy(StartBusy::Starting))
        );
        hub.set_store_answer(StoreAnswer::ProfileBusy);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            busy(&side),
            Some(SessionNotice::StartBusy(StartBusy::Shown)),
            "LockHeld again: Try again enabled"
        );
        hub.set_store_answer(StoreAnswer::OtherRefusal);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(busy(&side), Some(SessionNotice::NoDaemon), "another answer");

        // A new launch's start: its own answer, never this notice.
        hub.set_store_answer(StoreAnswer::ProfileBusy);
        assert!(!pump(&mut side, &mut link));
        hub.start_asked(false);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(busy(&side), Some(SessionNotice::NoDaemon), "a launch");
        hub.start_asked(true);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            busy(&side),
            Some(SessionNotice::NoDaemon),
            "a retry with no notice shows none"
        );
    }

    /// `Refused` after the bound (identity note §6, An answer after the
    /// bound): a start that compared with C4's `PeerId` and was refused
    /// shows it on Chats, in `IdStartBusy`'s place and never `NoDaemon`;
    /// the process keeps it, so a reattach and a model made again at a
    /// stop show it; its Try again's start shows it disabled until that
    /// start answers, refused the same way it shows enabled again
    /// (The comparison outlasts the bound), and any other answer or a
    /// new launch's start takes it away. It is still a refusal: the held
    /// screen's start is decided by it.
    ///
    /// Mutations: `set_compared_refusal` saying no notice, the hub not
    /// saying it at an attach, the fresh model at `Running` not given it,
    /// `start_asked(true)` not marking its start, or an ordinary answer
    /// keeping it, fails here.
    #[test]
    fn a_compared_start_refused_shows_refused_until_another_answer() {
        let notice = |side: &ViewSide<Blank, Blank>| model(side).session_notice();
        let hub = crate::Hub::new();
        let asked_at = hub.store_generation();
        let mut link = hub.attach(std::sync::Arc::new(|| {}));
        let mut side = view_side();
        assert!(!pump(&mut side, &mut link));
        hub.set_compared_refusal();
        assert!(!pump(&mut side, &mut link));
        assert!(side.start_decided(asked_at), "a refusal: decided");
        assert!(!side.start_busy(asked_at), "not the profile in use");
        assert_eq!(
            notice(&side),
            Some(SessionNotice::StartRefused(StartBusy::Shown)),
            "in NoDaemon's place"
        );

        // A foreground-only Home and return: attached again.
        let mut link = hub.attach(std::sync::Arc::new(|| {}));
        let mut side = view_side();
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            notice(&side),
            Some(SessionNotice::StartRefused(StartBusy::Shown))
        );
        // Its Try again: disabled through a model made again.
        hub.start_asked(true);
        assert!(!pump(&mut side, &mut link));
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            notice(&side),
            Some(SessionNotice::StartRefused(StartBusy::Starting))
        );
        hub.set_compared_refusal();
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            notice(&side),
            Some(SessionNotice::StartRefused(StartBusy::Shown)),
            "refused the same again: Try again enabled"
        );
        hub.set_store_answer(StoreAnswer::ProfileBusy);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            notice(&side),
            Some(SessionNotice::StartBusy(StartBusy::Shown)),
            "LockHeld: IdStartBusy in its place"
        );
        hub.set_compared_refusal();
        hub.set_store_answer(StoreAnswer::OtherRefusal);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(
            notice(&side),
            Some(SessionNotice::NoDaemon),
            "another answer"
        );

        // A new launch's start: its own answer, never this notice.
        hub.set_compared_refusal();
        assert!(!pump(&mut side, &mut link));
        hub.start_asked(false);
        assert!(!pump(&mut side, &mut link));
        assert_eq!(notice(&side), Some(SessionNotice::NoDaemon), "a launch");
    }

    /// Rows for `ids`, the first first, each aliased by `names`.
    fn rows(ids: &[(EndpointId, &str)]) -> Vec<HeldIdentity> {
        ids.iter()
            .enumerate()
            .map(|(i, (id, name))| HeldIdentity {
                key: interweave_human_ui_model::IdentityKey::new(id.as_str()),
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

    fn held_rows(side: &ViewSide<Blank, Blank>) -> Vec<HeldIdentity> {
        model(side).identities().held().to_vec()
    }

    /// The identities' rows the hub tells reach the model shown, and
    /// every model made again while the service runs is told them again;
    /// a stop drops them, as the hub drops its rows, so a model made at
    /// the stop, and at the next start until the facade tells its own, is
    /// told none; a list the model refuses is kept for the root to log.
    /// Two identities are held. Mutations: `Identities` not told to the
    /// model shown -- the first assert; `made` not telling them -- the
    /// "made again" assert; the rows kept at a stop -- the "stopped"
    /// assert; the refusal dropped -- `take_held_refused` answers `None`.
    #[test]
    fn a_model_made_again_is_told_the_identities_again() {
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        let told = rows(&[(me(), "mine"), (other(), "work")]);
        side.apply(ToView::Identities(told.clone()))
            .expect("applied");
        assert_eq!(held_rows(&side), told, "told to the model shown");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(held_rows(&side), told, "made again (running)");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(held_rows(&side), [], "stopped: no facade holds rows");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(held_rows(&side), [], "started: the facade tells its own");
        side.apply(ToView::Identities(told.clone()))
            .expect("applied");
        assert_eq!(held_rows(&side), told, "told again");
        assert_eq!(side.take_held_refused(), None);
        let twice = rows(&[(me(), "mine"), (me(), "again")]);
        side.apply(ToView::Identities(twice)).expect("applied");
        assert_eq!(
            side.take_held_refused(),
            Some(HeldProblem::DuplicateKey),
            "kept for the log"
        );
        assert_eq!(side.take_held_refused(), None, "once");
        assert_eq!(held_rows(&side), told, "the model keeps what it held");
    }

    /// A view whose events and identity presses a test scripts, each
    /// taken once.
    struct Pressing {
        events: Vec<ViewEvent>,
        intents: std::rc::Rc<std::cell::RefCell<Vec<IdentityIntent>>>,
    }

    impl Surface for Pressing {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.events)
        }

        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut *self.intents.borrow_mut())
        }
    }

    /// A model made after a switch is named with the identity switched
    /// to, not the one in front at the start: the facade took the switch,
    /// so a stop's model, and the next start's, show it. A switch handed
    /// back -- no facade takes it -- leaves the naming as it was.
    /// Mutation: `take_identity_acts` not recording the front taken --
    /// the first assert names `me`.
    #[test]
    fn a_model_made_after_a_switch_is_named_with_the_new_front() {
        let hub = crate::Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let both = Held {
            held: vec![me(), other()],
            front: me(),
        };
        let generation = hub.started(commands, both.clone());
        let intents = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let pressed = std::rc::Rc::clone(&intents);
        let mut side = ViewSide::new(move || {
            ModelSide::new(
                Pressing {
                    events: Vec::new(),
                    intents: std::rc::Rc::clone(&pressed),
                },
                Blank,
            )
        });
        side.apply(ToView::Held(both)).expect("applied");
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        let choose = |id: &EndpointId| {
            [
                IdentityIntent::OpenSwitcher,
                IdentityIntent::Choose(interweave_human_ui_model::IdentityKey::new(id.as_str())),
            ]
        };
        intents.borrow_mut().extend(choose(&other()));
        assert!(!side.take_identity_acts(0, |c| hub.cross(c)), "taken");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(side.side().front(), Some(&other()), "named with the new");

        // A facade that stopped holds no rows: the next start tells its own.
        hub.retire(generation);
        drop(rx);
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        intents.borrow_mut().extend(choose(&me()));
        assert!(side.take_identity_acts(0, |c| hub.cross(c)), "handed back");
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(side.side().front(), Some(&other()), "a handed-back switch");
    }

    /// A choice in the switcher reaches the facade through the hub as the
    /// switch, after the command the old front's view had not yet asked,
    /// which crosses naming the old front; once the hub hands a crossing
    /// back -- no facade runs -- the take says so and crosses nothing
    /// more. Mutations: `take_identity_acts` not handing the model
    /// side's crossings to `cross` -- nothing reaches the facade; a
    /// handed-back crossing not reported -- the take answers false; a
    /// handed-back command not failed to its model -- no problem said.
    #[test]
    fn a_switch_intent_reaches_the_facade_after_the_old_fronts_commands() {
        let hub = crate::Hub::new();
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(
            commands,
            Held {
                held: vec![me(), other()],
                front: me(),
            },
        );
        let intents = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let pressed = std::rc::Rc::clone(&intents);
        let mut side = ViewSide::new(move || {
            ModelSide::new(
                Pressing {
                    events: vec![ViewEvent::Intent(interweave_human_ui_model::Intent::Reopen)],
                    intents: std::rc::Rc::clone(&pressed),
                },
                Blank,
            )
        });
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        intents.borrow_mut().push(IdentityIntent::OpenSwitcher);
        assert!(
            !side.take_identity_acts(0, |c| hub.cross(c)),
            "opening crosses nothing"
        );
        assert!(rx.try_recv().is_err(), "nothing crossed yet");
        intents.borrow_mut().push(IdentityIntent::Choose(
            interweave_human_ui_model::IdentityKey::new(other().as_str()),
        ));
        assert!(
            !side.take_identity_acts(0, |c| hub.cross(c)),
            "a facade took them"
        );
        let stamp = std::time::Instant::now();
        assert_eq!(
            rx.try_recv().ok().map(|m| m.stamped_as(stamp)),
            Some(crate::ToFacade::Command {
                identity: Some(me()),
                command: Command::Reopen,
                asked: stamp,
            }),
            "the old front's command first, naming it"
        );
        assert_eq!(rx.try_recv().ok(), Some(crate::ToFacade::Front(other())));
        assert!(rx.try_recv().is_err());
        assert_eq!(side.side().front(), Some(&other()));

        hub.retire(generation);
        intents.borrow_mut().extend([
            IdentityIntent::OpenSwitcher,
            IdentityIntent::Choose(interweave_human_ui_model::IdentityKey::new(me().as_str())),
        ]);
        assert!(
            side.take_identity_acts(0, |c| hub.cross(c)),
            "handed back: said"
        );
        assert!(rx.try_recv().is_err(), "nothing crossed after the stop");

        // A command no facade took is failed to its identity's model, not
        // left waiting for an answer.
        let _ = side.side_mut().take_problems();
        intents.borrow_mut().push(IdentityIntent::TryAgain(
            interweave_human_ui_model::IdentityKey::new(me().as_str()),
        ));
        assert!(side.take_identity_acts(0, |c| hub.cross(c)), "handed back");
        assert!(
            side.side_mut().take_problems().iter().any(|p| matches!(
                p,
                interweave_human_app_core::Problem::Command {
                    command: Command::Reopen,
                    why: Failure::ServiceStopped
                }
            )),
            "failed explicitly"
        );
    }

    type Pressed = std::rc::Rc<std::cell::RefCell<(Vec<IdentityIntent>, Vec<AddIntent>)>>;

    /// A view whose identity and add presses a test scripts, each taken
    /// once.
    struct Forming(Pressed);

    impl Surface for Forming {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }

        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut self.0.borrow_mut().0)
        }

        fn take_add_intents(&mut self) -> Vec<AddIntent> {
            std::mem::take(&mut self.0.borrow_mut().1)
        }
    }

    fn forming(adds: bool) -> (ViewSide<Forming, Blank>, Pressed) {
        forming_with(adds, false)
    }

    fn forming_with(adds: bool, changes: bool) -> (ViewSide<Forming, Blank>, Pressed) {
        let pressed: Pressed = Pressed::default();
        let made = std::rc::Rc::clone(&pressed);
        let mut side =
            ViewSide::new(move || ModelSide::new(Forming(std::rc::Rc::clone(&made)), Blank));
        if adds {
            side = side.adding();
        }
        if changes {
            side = side.changing();
        }
        let both = Held {
            held: vec![me(), other()],
            front: me(),
        };
        side.apply(ToView::Held(both)).expect("applied");
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        (side, pressed)
    }

    fn hub_holding_two(hub: &crate::Hub) -> tokio::sync::mpsc::UnboundedReceiver<crate::ToFacade> {
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        hub.started(
            commands,
            Held {
                held: vec![me(), other()],
                front: me(),
            },
        );
        rx
    }

    /// The acts the presses came to, sent to a hub whose facade the test
    /// reads.
    fn sent_adds(
        side: &mut ViewSide<Forming, Blank>,
        hub: &crate::Hub,
        rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::ToFacade>,
    ) -> Vec<AddAct> {
        assert!(
            !side.take_add_acts(|act| hub.add(act)),
            "a facade took them"
        );
        let mut sent = Vec::new();
        while let Ok(crate::ToFacade::Add(act)) = rx.try_recv() {
            sent.push(act);
        }
        sent
    }

    fn open_form(side: &mut ViewSide<Forming, Blank>, pressed: &Pressed) {
        pressed
            .borrow_mut()
            .0
            .extend([IdentityIntent::OpenIdentities, IdentityIntent::Add]);
        side.take_identity_acts(0, |_| Ok(0));
    }

    fn anna() -> AddIntent {
        AddIntent::Edited {
            name: "Anna".to_owned(),
            surname: String::new(),
        }
    }

    /// A root that adds sends Your identities' opening and the form's
    /// opening in the person's order, and Create only once the seed was
    /// answered `Offered` in the run: before it Create sends nothing
    /// (plan section 30, note of 2026-11-27); the answer reaches the form
    /// through `ToView::Add`. Mutations: `apply` not handing the told to
    /// the model -- the Create assert fails; `take_add_acts` dropping the
    /// acts -- the first assert fails.
    #[test]
    fn a_root_that_adds_sends_the_forms_acts_in_order_and_create_only_once_offered() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        open_form(&mut side, &pressed);
        assert_eq!(
            sent_adds(&mut side, &hub, &mut rx),
            [AddAct::ListOpened, AddAct::Opened],
            "the list's opening, then the form's"
        );
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(
            sent_adds(&mut side, &hub, &mut rx).is_empty(),
            "no Create before the seed was answered"
        );
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.push(AddIntent::Create);
        let sent = sent_adds(&mut side, &hub, &mut rx);
        assert!(
            matches!(sent.as_slice(), [AddAct::Create { name, .. }] if name == "Anna"),
            "{sent:?}"
        );
    }

    /// A root that does not say it adds sends no add act, whatever was
    /// pressed. Mutation: `new` turning `can_add` on -- the assert fails.
    #[test]
    fn a_root_that_cannot_add_sends_no_add_act() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(false);
        open_form(&mut side, &pressed);
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(sent_adds(&mut side, &hub, &mut rx).is_empty());
    }

    /// Every model made -- at a start, a stop, a start again -- can add:
    /// the form opens and sends its acts after each. Mutation: `made`
    /// not telling the model it makes -- the later rounds send nothing.
    #[test]
    fn every_model_made_can_add_once_the_root_says_it_adds() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        for running in [true, false, true] {
            side.apply(ToView::Running(running)).expect("applied");
            side.apply(ToView::Identities(rows(&[
                (me(), "mine"),
                (other(), "work"),
            ])))
            .expect("applied");
            open_form(&mut side, &pressed);
            let sent = sent_adds(&mut side, &hub, &mut rx);
            // Opened while the service runs; carried over a stop, the
            // form asks its seed at the next start, not before.
            assert_eq!(
                sent.contains(&AddAct::Opened),
                running,
                "running {running}: {sent:?}"
            );
        }
    }

    /// The Remove dialog opened on the other identity and Remove pressed.
    fn press_remove(pressed: &Pressed) {
        let key = interweave_human_ui_model::IdentityKey::new(other().as_str());
        pressed
            .borrow_mut()
            .0
            .extend([IdentityIntent::Remove(key), IdentityIntent::RemoveConfirm]);
    }

    /// The identity acts the presses came to, as the hub carried them to
    /// the facade whose queue the test reads.
    fn sent_changes(
        side: &mut ViewSide<Forming, Blank>,
        hub: &crate::Hub,
        rx: &mut tokio::sync::mpsc::UnboundedReceiver<crate::ToFacade>,
    ) -> Vec<IdentityAct> {
        side.take_identity_acts(0, |_| Ok(0));
        assert!(
            !side.take_identity_change_acts(|act| hub.identity_act(act)),
            "a facade took them"
        );
        let mut sent = Vec::new();
        while let Ok(message) = rx.try_recv() {
            if let crate::ToFacade::Identity { act, .. } = message {
                sent.push(act);
            }
        }
        sent
    }

    /// A root that does not say it changes identities sends no identity
    /// act, whatever was pressed. Mutation: `new` turning `can_change`
    /// on -- the assert fails.
    #[test]
    fn a_root_that_cannot_change_sends_no_identity_act() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming_with(true, false);
        press_remove(&pressed);
        assert!(sent_changes(&mut side, &hub, &mut rx).is_empty());
    }

    /// Every model made -- at a start, a stop, a start again -- can change
    /// identities once the root says so: Remove sends the dialog's opening
    /// and the Remove, in the person's order, after each. Mutation: `made`
    /// not telling the model it makes -- the later rounds send nothing.
    #[test]
    fn every_model_made_can_change_once_the_root_says_it_changes() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming_with(true, true);
        for running in [true, false, true] {
            side.apply(ToView::Running(running)).expect("applied");
            side.apply(ToView::Identities(rows(&[
                (me(), "mine"),
                (other(), "work"),
            ])))
            .expect("applied");
            press_remove(&pressed);
            assert_eq!(
                sent_changes(&mut side, &hub, &mut rx),
                [
                    IdentityAct::RemoveAsked(other()),
                    IdentityAct::Remove(other())
                ],
                "running {running}"
            );
        }
    }

    /// Every model made -- at a start, a stop, a start again -- offers the
    /// first identity Replace once the root says its roster replaces it:
    /// with the first's key missing and a card's name, its Replace sends
    /// the dialog's opening for it after each; a root that changes
    /// identities and does not say so sends none. Mutation (as run):
    /// `made` not telling the model it makes -- the first round, a model
    /// made at the start, sends nothing.
    #[test]
    fn every_model_made_offers_the_first_replace_once_the_root_says_it_replaces_it() {
        let lost = || {
            let mut rows = rows(&[(me(), "mine"), (other(), "work")]);
            rows[0].card_name = Some("Mine".to_owned());
            rows[0].card_saved = true;
            rows[0].key_problem = Some(interweave_human_ui_model::KeyProblem::Missing);
            rows
        };
        let replace = |pressed: &Pressed| {
            let key = interweave_human_ui_model::IdentityKey::new(me().as_str());
            pressed
                .borrow_mut()
                .0
                .push(IdentityIntent::ReplaceAction(key));
        };
        for replaces in [false, true] {
            let hub = crate::Hub::new();
            let mut rx = hub_holding_two(&hub);
            let (side, pressed) = forming_with(true, true);
            let mut side = if replaces {
                side.replacing_first()
            } else {
                side
            };
            for running in [true, false, true] {
                side.apply(ToView::Running(running)).expect("applied");
                side.apply(ToView::Identities(lost())).expect("applied");
                replace(&pressed);
                let want = if replaces {
                    vec![IdentityAct::ReplaceAsked(me())]
                } else {
                    Vec::new()
                };
                assert_eq!(
                    sent_changes(&mut side, &hub, &mut rx),
                    want,
                    "replaces {replaces}, running {running}"
                );
            }
        }
    }

    /// Identity-key §5.1 and acceptance 21 (j258) on Android's root: every
    /// model made -- at a start, a stop, a start again -- shows the first
    /// identity made at onboarding whose card page was never saved, its
    /// key missing, `KeyReplaceNeedsName` and no Replace once the root
    /// says its roster replaces the first, and neither on a root that
    /// does not; with the card's name told, Replace in the line's place.
    /// The added identity in the same state reads the line on both roots.
    /// What is drawn of it is ui-slint's shared view, which the APK draws
    /// too. Mutation (as run): `made` not telling the model it makes that
    /// the root replaces the first -- the first round, a model made at
    /// the start, shows no line.
    #[test]
    fn every_model_made_says_a_saved_name_brings_replace_on_a_nameless_card() {
        use interweave_human_ui_model::{IdentityKey, ReplaceActionKind, UiText};
        let lost = |named: bool| {
            let mut rows = rows(&[(me(), "mine"), (other(), "work")]);
            for row in &mut rows {
                row.card_name = named.then(|| "A name".to_owned());
                row.card_saved = named;
                row.key_problem = Some(interweave_human_ui_model::KeyProblem::Missing);
            }
            rows
        };
        let parts = |side: &ViewSide<Forming, Blank>, who: &EndpointId| {
            let block = side
                .side()
                .model()
                .identities()
                .replace_block(&IdentityKey::new(who.as_str()))
                .expect("a block");
            (
                block.no_new_key.map(|s| s.text),
                block.needs_name.map(|s| s.text),
                block.action.map(|a| a.kind),
            )
        };
        let no_new_key = Some(UiText::KeyNoNewKey);
        let line = Some(UiText::KeyReplaceNeedsName);
        for replaces in [false, true] {
            let (side, _) = forming_with(true, true);
            let mut side = if replaces {
                side.replacing_first()
            } else {
                side
            };
            for running in [true, false, true] {
                side.apply(ToView::Running(running)).expect("applied");
                side.apply(ToView::Identities(lost(false)))
                    .expect("applied");
                let first = if replaces { line } else { None };
                assert_eq!(
                    parts(&side, &me()),
                    (no_new_key, first, None),
                    "replaces {replaces}, running {running}"
                );
                assert_eq!(
                    parts(&side, &other()),
                    (no_new_key, line, None),
                    "replaces {replaces}, running {running}: the added"
                );
                side.apply(ToView::Identities(lost(true))).expect("applied");
                let first = replaces.then_some(ReplaceActionKind::Replace);
                assert_eq!(
                    parts(&side, &me()),
                    (no_new_key, None, first),
                    "replaces {replaces}, running {running}: named"
                );
            }
        }
    }

    /// An identity act no facade took is dropped, the rest of its batch
    /// not sent, and none is owed to a facade that starts later; the drop
    /// is logged by class. Mutation (as run): `take_identity_change_acts`
    /// going on after a handed-back act -- the count assert fails.
    #[test]
    fn an_identity_act_no_facade_took_is_dropped_and_not_owed_to_the_next() {
        let nobody = crate::Hub::new();
        let (mut side, pressed) = forming_with(true, true);
        press_remove(&pressed);
        side.take_identity_acts(0, |_| Ok(0));
        let mut offered = 0;
        let handed_back = side.take_identity_change_acts(|act| {
            offered += 1;
            nobody.identity_act(act)
        });
        assert!(handed_back, "handed back");
        assert_eq!(offered, 1, "the rest of the batch not sent");
        assert_eq!(
            side.take_change_classes(),
            ["an identity act found no running network service"]
        );

        let mut rx = hub_holding_two(&nobody);
        assert!(sent_changes(&mut side, &nobody, &mut rx).is_empty());
        assert!(rx.try_recv().is_err(), "nothing carried into the next");
    }

    /// The profile's facts a facade tells reach the model, so the bound on
    /// adding is counted from the endpoint list, not from the identities
    /// held: two held and a list of 64 endpoints open no Add; before any
    /// list, two held leave Add open (the held count as the bound is the
    /// model's own test). Mutation: `apply` not handing the
    /// told to the model -- the second assert fails.
    #[test]
    fn a_profile_told_makes_the_endpoint_list_the_bound() {
        use interweave_human_ui_model::{IDENTITY_CAP, IdentityKey, ProfileEndpoint, ProfileFacts};
        let (mut side, _pressed) = forming_with(true, true);
        assert!(
            side.side().model().identities().can_add(),
            "no list: held count"
        );
        let endpoints = (0..IDENTITY_CAP)
            .map(|n| ProfileEndpoint {
                key: IdentityKey::new(format!("route-{n}")),
                on: true,
            })
            .collect();
        side.apply(ToView::Identity(IdentityTold::Profile(ProfileFacts {
            endpoints,
            default: None,
        })))
        .expect("applied");
        assert!(
            !side.side().model().identities().can_add(),
            "64 endpoints listed, two held"
        );
        assert_eq!(
            side.take_change_classes(),
            [IdentityTold::Profile(ProfileFacts::default()).class()]
        );
    }

    /// The form as the front's model shows it.
    fn shown(side: &ViewSide<Forming, Blank>) -> interweave_human_ui_model::AddFormView {
        side.side()
            .model()
            .identities()
            .add_form()
            .expect("a form is open")
            .view()
    }

    /// The service stopping and starting under an open form with no
    /// Create chosen (identities §6.2): the form is the same one -- the
    /// card typed stays -- with `IdentityAddWaitsSeed` at the stop and no
    /// act sent, exactly one seed ask at the start, and Create back once
    /// the seed is answered. Mutations run, each failing it: `apply`
    /// not carrying the form -- the first `shown` panics; the form
    /// carried and the start asking nothing -- the `Opened` assert
    /// fails; the start asking at every pump -- the empty assert fails.
    #[test]
    fn a_stop_and_a_start_keep_the_open_form_and_ask_the_seed_once() {
        use interweave_human_ui_model::UiText;
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.push(anna());
        assert!(sent_adds(&mut side, &hub, &mut rx).is_empty());

        side.apply(ToView::Running(false)).expect("applied");
        let view = shown(&side);
        assert_eq!(view.create, None);
        assert_eq!(
            view.in_place.map(|p| p.said.text),
            Some(UiText::IdentityAddWaitsSeed)
        );
        assert_eq!(
            side.side()
                .model()
                .identities()
                .add_form()
                .map(|f| f.values().name.clone()),
            Some("Anna".to_owned()),
            "the card typed stays"
        );
        assert!(
            sent_adds(&mut side, &hub, &mut rx).is_empty(),
            "no act at a stop"
        );

        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(
            sent_adds(&mut side, &hub, &mut rx),
            [AddAct::Opened],
            "one ask"
        );
        assert!(sent_adds(&mut side, &hub, &mut rx).is_empty(), "once");
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        assert!(shown(&side).create.is_some_and(|c| !c.inert), "Create back");
    }

    /// A Create running at the stop ends unknown; chosen while stopped,
    /// it sends nothing and ends unknown again; the start shows no seed
    /// line, and tells the roster the form is open. Mutations run, each
    /// failing it: the model not told the service stopped -- the Create
    /// is sent while stopped; the start's `Opened` left out for a keyed
    /// form -- the `Opened` assert fails.
    #[test]
    fn a_create_running_at_a_stop_ends_unknown_and_the_start_asks_no_seed() {
        use interweave_human_ui_model::UiText;
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(matches!(
            sent_adds(&mut side, &hub, &mut rx).as_slice(),
            [AddAct::Create { .. }]
        ));

        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            shown(&side).line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown)
        );
        pressed.borrow_mut().1.push(AddIntent::Create);
        assert!(
            sent_adds(&mut side, &hub, &mut rx).is_empty(),
            "no connection"
        );
        assert_eq!(
            shown(&side).line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown),
            "unknown again"
        );

        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(
            sent_adds(&mut side, &hub, &mut rx),
            [AddAct::Opened],
            "told open, so a roster that adopted no form makes one"
        );
        assert_eq!(shown(&side).in_place, None, "and no line of the seed");
    }

    /// A form opened while the service does not run waits: its seed is
    /// not answered, nothing is sent, and the start asks it once.
    /// Mutation: the model made at a stop not told the service stopped --
    /// `Opened` is sent at once, into no facade.
    #[test]
    fn a_form_opened_while_the_service_does_not_run_asks_its_seed_at_the_start() {
        use interweave_human_ui_model::UiText;
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        // The rows a stop drops, told again as a card editor's Add
        // another identity has them with one identity held.
        side.apply(ToView::Identities(rows(&[
            (me(), "mine"),
            (other(), "work"),
        ])))
        .expect("applied");
        open_form(&mut side, &pressed);
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::ListOpened]);
        assert_eq!(
            shown(&side).in_place.map(|p| p.said.text),
            Some(UiText::IdentityAddWaitsSeed)
        );
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Opened]);
    }

    /// A photo chosen while the service does not run is prepared once it
    /// does (identities §6.2: the form keeps the photo): the preparation
    /// the hub could not take is sent again at the start, with its
    /// number, and Create is held until it is told prepared. One for a
    /// choice since removed is not sent. Mutations: the handed-back
    /// `PreparePhoto` dropped -- the start sends no preparation; the owed
    /// one sent with no check of the form -- the removed photo's is sent.
    #[test]
    fn a_photo_chosen_while_stopped_is_prepared_at_the_start() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let nobody = crate::Hub::new();
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.push(anna());
        sent_adds(&mut side, &hub, &mut rx);

        side.apply(ToView::Running(false)).expect("applied");
        pressed
            .borrow_mut()
            .1
            .push(AddIntent::ChoosePhoto(vec![7, 7]));
        assert!(
            side.take_add_acts(|act| nobody.add(act)),
            "handed back: nothing runs"
        );
        side.apply(ToView::Running(true)).expect("applied");
        let sent = sent_adds(&mut side, &hub, &mut rx);
        assert!(
            sent.contains(&AddAct::Opened)
                && sent.contains(&AddAct::PreparePhoto {
                    chosen: vec![7, 7],
                    seq: 1
                }),
            "{sent:?}"
        );
        assert!(sent_adds(&mut side, &hub, &mut rx).is_empty(), "once");
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        assert!(
            shown(&side).create.is_some_and(|c| c.inert),
            "Create waits for the photo"
        );
        side.apply(ToView::Add(AddTold::PhotoPrepared {
            seq: 1,
            photo: None,
        }))
        .expect("applied");
        assert!(
            shown(&side).create.is_some_and(|c| !c.inert),
            "Create offered once the photo is told"
        );

        // A choice removed before the start is not prepared at it.
        side.apply(ToView::Running(false)).expect("applied");
        pressed.borrow_mut().1.push(AddIntent::ChoosePhoto(vec![8]));
        assert!(side.take_add_acts(|act| nobody.add(act)));
        pressed.borrow_mut().1.push(AddIntent::RemovePhoto);
        side.take_add_acts(|act| nobody.add(act));
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Opened]);
    }

    /// A Create the hub handed back -- the facade closing while the view
    /// still reads running -- was never sent: the form is not running, so
    /// the stop that follows ends no add unknown, the start tells the
    /// roster the form is open, and Create is offered again. Mutations:
    /// the handed-back Create dropped with the form still running -- the
    /// first assert fails; the stop then ends it unknown.
    #[test]
    fn a_create_handed_back_is_not_running_and_a_stop_ends_nothing() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let nobody = crate::Hub::new();
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(side.take_add_acts(|act| nobody.add(act)), "handed back");
        assert!(
            shown(&side).create.is_some_and(|c| !c.inert),
            "not running: Create offered again"
        );

        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            shown(&side).line_above.map(|s| s.text),
            None,
            "a Create never sent ends no add unknown"
        );
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Opened]);
    }

    /// A Create that ended Failed before its add -- the form keyed, the
    /// roster holding nothing for it -- is told open at the next start,
    /// so the roster makes a form and the next Create is not refused as
    /// not started. Mutation: the start sending no `Opened` for a keyed
    /// form.
    #[test]
    fn a_keyed_form_that_failed_before_its_add_is_opened_at_the_start() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(matches!(
            sent_adds(&mut side, &hub, &mut rx).as_slice(),
            [AddAct::Create { .. }]
        ));
        side.apply(ToView::Add(AddTold::NotStarted))
            .expect("applied");
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Opened]);
    }

    /// The start's one `Opened` for a keyed form the new roster may not
    /// have adopted: Create is offered at once, and the roster's answer
    /// to a Create that comes before its seed -- `CreateWaitsSeed`, or
    /// `CreateNoSeed` once the ask ended -- ends nothing and sends
    /// nothing: the form is not running (Create no longer reads
    /// creating), Create waits, a stop that follows ends nothing unknown,
    /// shows Try again and leaving is not inert. Mutation:
    /// `ModelSide::add_told` ignoring `CreateWaitsSeed` / `CreateNoSeed`
    /// for a running Create -- the creating assert fails.
    #[test]
    fn a_create_before_the_new_rosters_seed_answers_is_not_left_running() {
        use interweave_human_ui_model::UiText;
        for told in [AddTold::CreateWaitsSeed, AddTold::CreateNoSeed] {
            let hub = crate::Hub::new();
            let mut rx = hub_holding_two(&hub);
            let (mut side, pressed) = forming(true);
            side.apply(ToView::Running(true)).expect("applied");
            open_form(&mut side, &pressed);
            sent_adds(&mut side, &hub, &mut rx);
            side.apply(ToView::Add(AddTold::Offered)).expect("applied");
            pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
            assert!(matches!(
                sent_adds(&mut side, &hub, &mut rx).as_slice(),
                [AddAct::Create { .. }]
            ));
            side.apply(ToView::Add(AddTold::NotStarted))
                .expect("applied");
            side.apply(ToView::Running(false)).expect("applied");
            side.apply(ToView::Running(true)).expect("applied");
            assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Opened]);
            // The new roster's seed is not answered: a Create that waits.
            pressed.borrow_mut().1.push(AddIntent::Create);
            assert!(matches!(
                sent_adds(&mut side, &hub, &mut rx).as_slice(),
                [AddAct::Create { .. }]
            ));
            side.apply(ToView::Add(told.clone())).expect("applied");
            let creating = shown(&side)
                .create
                .and_then(|c| c.name)
                .map(|n| n.text == UiText::IdentityCreating);
            assert_ne!(creating, Some(true), "not creating after {told:?}");
            pressed.borrow_mut().1.push(AddIntent::Create);
            assert!(
                sent_adds(&mut side, &hub, &mut rx).is_empty(),
                "Create waits for the seed after {told:?}"
            );
            side.apply(ToView::Running(false)).expect("applied");
            assert_eq!(shown(&side).line_above, None, "nothing ended unknown");
            assert!(
                shown(&side).in_place.is_some_and(|p| p.try_again.is_some()),
                "the stop shows Try again after {told:?}"
            );
        }
    }

    /// A `WaitsSeed` the start's `Opened` was answered, told after a
    /// Create was sent, ends nothing: the seed is answered, the roster
    /// starts the add and its end shows Done. Mutation: `ModelSide::add_told`
    /// ending a running Create on `WaitsSeed` -- the form stays open and
    /// the final assert fails.
    #[test]
    fn a_stale_opened_answer_does_not_end_the_create_sent_after_it() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        assert!(matches!(
            sent_adds(&mut side, &hub, &mut rx).as_slice(),
            [AddAct::Create { .. }]
        ));
        side.apply(ToView::Add(AddTold::WaitsSeed))
            .expect("applied");
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        side.apply(ToView::Add(AddTold::Ended {
            outcome: interweave_human_transport_client::AddOutcome::Created {
                endpoint: other(),
                alias: None,
            },
            card: None,
        }))
        .expect("applied");
        assert!(
            side.side().model().identities().add_form().is_none(),
            "the add's end closed the form"
        );
    }

    /// A Create told `CreateWaitsSeed` leaves the form not running, so leaving
    /// it goes: `Left` reaches the facade. Mutation: as above -- Leave is
    /// inert and nothing is sent.
    #[test]
    fn a_form_whose_create_waited_for_the_seed_can_be_left() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.extend([anna(), AddIntent::Create]);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::CreateWaitsSeed))
            .expect("applied");
        pressed
            .borrow_mut()
            .1
            .extend([AddIntent::Leave, AddIntent::Discard(true)]);
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Left]);
    }

    /// A stop the lock follows shows the stopped model again, and the
    /// form open under it with it: carried back from the model shown in
    /// the meantime. Mutation: `show_kept` not carrying it back -- the
    /// form is gone from the model shown again.
    #[test]
    fn a_stop_the_lock_follows_keeps_the_open_form() {
        use interweave_human_ui_model::UiText;
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Add(AddTold::Offered)).expect("applied");
        pressed.borrow_mut().1.push(anna());
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(
            shown(&side).in_place.map(|p| p.said.text),
            Some(UiText::IdentityAddWaitsSeed)
        );
        assert_eq!(
            side.side()
                .model()
                .identities()
                .add_form()
                .map(|f| f.values().name.clone()),
            Some("Anna".to_owned())
        );
    }

    /// A form left while the service did not run was left at no facade:
    /// the one that starts next is told it first, so it holds no form the
    /// person has left. Mutation: the owed `Left` not sent -- the assert
    /// fails.
    #[test]
    fn a_form_left_while_stopped_is_left_at_the_start() {
        let hub = crate::Hub::new();
        let mut rx = hub_holding_two(&hub);
        let nobody = crate::Hub::new();
        let (mut side, pressed) = forming(true);
        side.apply(ToView::Running(true)).expect("applied");
        open_form(&mut side, &pressed);
        sent_adds(&mut side, &hub, &mut rx);
        side.apply(ToView::Running(false)).expect("applied");
        pressed.borrow_mut().1.push(AddIntent::Leave);
        assert!(
            side.take_add_acts(|act| nobody.add(act)),
            "handed back: nothing runs"
        );
        assert!(
            side.side().model().identities().add_form().is_none(),
            "left"
        );

        side.apply(ToView::Running(true)).expect("applied");
        assert_eq!(sent_adds(&mut side, &hub, &mut rx), [AddAct::Left]);
        assert!(sent_adds(&mut side, &hub, &mut rx).is_empty(), "once");
    }

    /// With no facade running the acts are handed back: said, and none is
    /// sent past the first. Mutation: the result always false.
    #[test]
    fn an_add_act_handed_back_is_said_by_the_turn() {
        let hub = crate::Hub::new();
        let (mut side, pressed) = forming(true);
        open_form(&mut side, &pressed);
        let mut offered = 0;
        assert!(side.take_add_acts(|act| {
            offered += 1;
            hub.add(act)
        }));
        assert_eq!(offered, 1, "none after the first handed back");
    }

    /// A view whose events a test pushes, shared by every model made.
    struct Pushed(std::rc::Rc<std::cell::RefCell<Vec<ViewEvent>>>);

    impl Surface for Pushed {
        fn render(&mut self, _model: &UiModel) {}

        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut *self.0.borrow_mut())
        }
    }

    /// Where a test pushes the person's OK.
    type OkButton = std::rc::Rc<std::cell::RefCell<Vec<ViewEvent>>>;

    /// A view side as the Activity's root makes one, with OK pressable.
    fn pressable() -> (ViewSide<Pushed, Blank>, OkButton) {
        let events: OkButton = std::rc::Rc::default();
        let shared = std::rc::Rc::clone(&events);
        let side =
            ViewSide::new(move || ModelSide::new(Pushed(std::rc::Rc::clone(&shared)), Blank));
        (side, events)
    }

    fn drain(side: &mut ViewSide<Pushed, Blank>, link: &mut crate::ViewLink) {
        for message in link.take() {
            let _ = side.apply(message);
        }
    }

    const COUNTS: interweave_human_ui_model::MigratedCounts =
        interweave_human_ui_model::MigratedCounts {
            not_sent: 1,
            may_have_reached: 0,
            cards: 0,
            unread: 0,
            kept: 0,
            conversations: 0,
            contacts: 0,
            combined: 0,
        };

    /// Each identity's windowed start, carrying the row's counts: what a
    /// facade lists whose side has not carried OK's command out -- the
    /// command still waits behind the relist, or another identity's side
    /// was never told.
    fn listing_with_counts(ids: &[EndpointId]) -> Vec<ToView> {
        ids.iter()
            .map(|id| {
                ToView::Update(
                    id.clone(),
                    Box::new(Update::Started(Box::new(
                        interweave_human_app_core::Start {
                            pending: Vec::new(),
                            summaries: Vec::new(),
                            counted_through: None,
                            undecodable_unread: 0,
                            undecodable_other: 0,
                            set_aside: Vec::new(),
                            kept: 0,
                            contacts: Ok(Vec::new()),
                            identity: None,
                            migrated: Some(COUNTS),
                            cards_shared: Vec::new(),
                            migrated_unread: None,
                            channels: interweave_human_app_core::ChannelsStart::default(),
                        },
                    ))),
                )
            })
            .collect()
    }

    /// Two identities held and their starts listed with the row's counts
    /// to a view attached now, which shows the banner: the hub, the
    /// facade's generation and command queue, the view and its OK.
    fn banner_shown() -> (
        crate::Hub,
        u64,
        tokio::sync::mpsc::UnboundedReceiver<crate::hub::ToFacade>,
        ViewSide<Pushed, Blank>,
        crate::ViewLink,
        OkButton,
    ) {
        let hub = crate::Hub::new();
        let (commands, rx) = tokio::sync::mpsc::unbounded_channel();
        let both = Held {
            held: vec![me(), other()],
            front: me(),
        };
        let generation = hub.started(commands, both);
        let (mut side, ok) = pressable();
        let mut link = attached(&hub);
        drain(&mut side, &mut link);
        let relists = hub.wants_listing(generation).expect("a listing owed");
        hub.listed(generation, relists, listing_with_counts(&[me(), other()]));
        drain(&mut side, &mut link);
        assert!(side.side().model().migrated_banner(), "control: shown");
        (hub, generation, rx, side, link, ok)
    }

    /// OK pressed: the model's turn hands its command to the hub, as the
    /// Activity's pump does.
    fn press_ok(hub: &crate::Hub, side: &mut ViewSide<Pushed, Blank>, ok: &OkButton) {
        ok.borrow_mut().push(ViewEvent::Intent(
            interweave_human_ui_model::Intent::AcknowledgeMigrated,
        ));
        let front = side.side().front().cloned();
        let commands = side.side_mut().turn();
        assert_eq!(commands, [Command::ForgetMigrated]);
        for command in commands {
            hub.command(front.clone(), command)
                .expect("a facade takes it");
        }
        assert!(!side.side().model().migrated_banner(), "gone at OK");
    }

    /// A view attached again -- the Activity made again, or its lost link
    /// reattached -- with a new model side, listed by the facade.
    fn made_again(
        hub: &crate::Hub,
        generation: u64,
        ids: &[EndpointId],
    ) -> ViewSide<Pushed, Blank> {
        let (mut side, _ok) = pressable();
        let mut link = attached(hub);
        drain(&mut side, &mut link);
        let relists = hub.wants_listing(generation).expect("a listing owed");
        hub.listed(generation, relists, listing_with_counts(ids));
        drain(&mut side, &mut link);
        side
    }

    /// After OK, the delete refused, a model side made again shows no
    /// banner, though the second identity's start still carries the row's
    /// counts; nor does a model made at a later start of the service, nor
    /// one shown for a switch; and it sends no second delete (design
    /// section 5: gone for the session). Mutations: the hub not saying the
    /// acknowledgement at an attach fails the first assertion after the
    /// reattach; `made` not telling a model it makes fails the one after
    /// the restart.
    #[test]
    fn a_model_made_again_after_ok_shows_no_notice() {
        let (hub, generation, mut rx, mut side, _link, ok) = banner_shown();
        press_ok(&hub, &mut side, &ok);
        assert!(
            matches!(
                rx.try_recv(),
                Ok(crate::hub::ToFacade::Command {
                    command: Command::ForgetMigrated,
                    ..
                })
            ),
            "the facade takes OK's command"
        );
        hub.update(
            generation,
            &me(),
            Update::Failed {
                command: Command::ForgetMigrated,
                why: Failure::StorageUnavailable,
            },
        );

        let mut again = made_again(&hub, generation, &[me(), other()]);
        assert!(
            !again.side().model().migrated_banner(),
            "a model made again after OK"
        );
        assert!(
            !again
                .side()
                .model_of(&other())
                .expect("held")
                .migrated_banner(),
            "nor the identity behind"
        );
        assert!(again.side_mut().turn().is_empty(), "no second delete");

        // The service stops and starts again in the same process: the
        // view's model is made again from `made`.
        again.apply(ToView::Running(false)).expect("applied");
        again.apply(ToView::Running(true)).expect("applied");
        for start in listing_with_counts(&[me(), other()]) {
            again.apply(start).expect("applied");
        }
        assert!(
            !again.side().model().migrated_banner(),
            "a model made at a later start"
        );
    }

    /// After OK, the delete refused, the service stops -- its facade's
    /// thread ends -- and starts again in the same process (the RESTART
    /// hook, a Stay-reachable restart, Try again): a view made then, whose
    /// own side never heard OK, attaches to the new facade, whose start
    /// carries the row's counts again, and shows no banner (design
    /// section 5, requirement 4: none again in the session, across later
    /// starts, the delete refused included). The hub's acknowledgement is
    /// what tells it. Mutation: unsetting it when a facade ends or starts
    /// fails the assertion.
    #[test]
    fn a_view_made_after_the_service_starts_again_shows_no_notice() {
        let (hub, generation, _rx, mut side, _link, ok) = banner_shown();
        press_ok(&hub, &mut side, &ok);
        hub.update(
            generation,
            &me(),
            Update::Failed {
                command: Command::ForgetMigrated,
                why: Failure::StorageUnavailable,
            },
        );

        hub.retire(generation);
        hub.ended(generation);
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let later = hub.started(
            commands,
            Held {
                held: vec![me(), other()],
                front: me(),
            },
        );
        assert_ne!(later, generation, "control: a later facade");

        let again = made_again(&hub, later, &[me(), other()]);
        assert!(
            !again.side().model().migrated_banner(),
            "a view made at a later start of the service"
        );
        assert!(
            !again
                .side()
                .model_of(&other())
                .expect("held")
                .migrated_banner(),
            "nor the identity behind"
        );
    }

    /// The model a stop set aside, showing the banner, is shown again
    /// when authentication is needed while nothing runs (`show_kept`); an
    /// acknowledgement the view heard while stopped -- the hub's word,
    /// replayed at a reattach or said as OK was handed over -- reached
    /// only the model shown then, and the kept one is told it as it comes
    /// back: no banner. The control shows the kept model carrying the
    /// banner without the word. Mutation: deleting `show_kept`'s telling
    /// fails the last assertion.
    #[test]
    fn a_kept_model_shown_again_after_ok_shows_no_notice() {
        let kept_after = |acknowledged: bool| {
            let (hub, generation, _rx, mut side, mut link, _ok) = banner_shown();
            hub.retire(generation);
            drain(&mut side, &mut link);
            assert!(
                !side.side().model().migrated_banner(),
                "control: the model made at the stop has no counts"
            );
            if acknowledged {
                side.apply(ToView::MigratedAcknowledged).expect("applied");
            }
            side.apply(ToView::AuthenticationNeeded(true))
                .expect("applied");
            side.side().model().migrated_banner()
        };
        assert!(kept_after(false), "control: the kept model shows it");
        assert!(!kept_after(true), "the kept model is told OK");
    }

    /// OK's command still queued for the facade when a view attaches
    /// again, and the facade's relist -- read before it drains its
    /// commands -- carrying the counts: the new model shows no banner.
    /// Mutation: the hub recording the acknowledgement from the facade's
    /// answer to the command, rather than as the view hands it over --
    /// here, not recording it in `Hub::command` -- fails it.
    #[test]
    fn a_view_attached_before_ok_is_carried_out_shows_no_notice() {
        let (hub, generation, mut rx, mut side, _link, ok) = banner_shown();
        press_ok(&hub, &mut side, &ok);
        let again = made_again(&hub, generation, &[me(), other()]);
        assert!(
            !again.side().model().migrated_banner(),
            "the relist ran before the command"
        );
        assert!(
            matches!(
                rx.try_recv(),
                Ok(crate::hub::ToFacade::Command {
                    command: Command::ForgetMigrated,
                    ..
                })
            ),
            "control: the command was still queued"
        );
    }

    /// Identities §9: a notification opened before the identities' rows
    /// are told cannot find its identity, so none is applied until they
    /// are; then it switches as a switch does, crossing to the facade,
    /// with the transition under way. Mutations: `notice_open_ready`
    /// true as soon as the model side is named fails the first assert;
    /// `open_notification` not handing the crossings on fails the
    /// `ToFacade::Front` assert.
    #[test]
    fn an_open_waits_until_the_identities_are_told() {
        let hub = crate::Hub::new();
        let (commands, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let _ = hub.started(commands, held());
        let mut side = ViewSide::new(|| ModelSide::new(Blank, Blank));
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        assert!(!side.notice_open_ready(), "named, rows not told");
        side.apply(ToView::Identities(rows(&[(me(), "Ann"), (other(), "Bo")])))
            .expect("applied");
        assert!(side.notice_open_ready());

        let opened = NoticeOpened {
            identity: Some(other().as_str().to_owned()),
            with_news: vec![other().as_str().to_owned()],
        };
        assert!(side.open_notification(&opened, 0, |c| hub.cross(c)));
        assert_eq!(rx.try_recv().ok(), Some(crate::ToFacade::Front(other())));
        assert_eq!(side.side().front(), Some(&other()));
        let ends = side.opening_turn(1).expect("the transition is held");
        assert!(ends > 1);
        assert_eq!(side.opening_turn(ends), None, "left once held its time");
    }

    /// A direct conversation of the one identity held, for the share sheet.
    fn shared_in() -> interweave_human_ui_model::ConversationKey {
        interweave_human_ui_model::ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(
                "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
            )
            .expect("a PeerId"),
            endpoint: Some(me()),
        }
    }

    /// A view side running, the share sheet's Share pressed and handed to
    /// the facade, as the root's turn hands it.
    fn sharing() -> (ViewSide<Pushed, Blank>, OkButton) {
        let (mut side, pushed) = pressable();
        side.apply(ToView::Held(held())).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        pushed.borrow_mut().push(ViewEvent::Intent(
            interweave_human_ui_model::Intent::ShareCard(shared_in()),
        ));
        assert_eq!(
            side.side_mut().turn(),
            vec![Command::ShareCard(shared_in())],
            "control: handed over"
        );
        (side, pushed)
    }

    /// Item 31 (l), Android's part below the window: contact-cards §5.3,
    /// "One Share at a time in an identity", the window made again while
    /// a Share runs (the case of item 31 (h)). The first window's Share is
    /// handed to the hub as the root's turn hands it; a new view side,
    /// attached and listed as a window made again is, holds that Share in
    /// its identity's model, running and shown by no sheet, so neither a
    /// Share in its conversation nor one in another of its identity's
    /// conversations is sent again; and the Share's answer, reaching the
    /// new window, ends it.
    ///
    /// Mutation (as run): `ViewSide::apply` not telling the model side the
    /// Shares running -- fails on "the new window's model knows it".
    #[test]
    fn a_window_made_again_while_a_share_runs_knows_it() {
        use interweave_human_ui_model::{Intent, ShareState};
        let hub = crate::Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(commands, held());
        let list = |side: &mut ViewSide<Pushed, Blank>, link: &mut crate::ViewLink| {
            drain(side, link);
            let relists = hub.wants_listing(generation).expect("a listing owed");
            hub.listed(generation, relists, listing_with_counts(&[me()]));
            drain(side, link);
        };
        let (mut first, pushed) = pressable();
        let mut first_link = attached(&hub);
        list(&mut first, &mut first_link);
        pushed
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::ShareCard(shared_in())));
        let front = first.side().front().cloned();
        for command in first.side_mut().turn() {
            hub.command(front.clone(), command)
                .expect("a facade takes it");
        }

        let (mut again, pushed) = pressable();
        let mut link = attached(&hub);
        list(&mut again, &mut link);
        let state = again.side().model().share_state();
        assert!(
            state.running_in(&shared_in()),
            "the new window's model knows it"
        );
        assert!(!state.shown_running(), "no sheet shows it yet");
        let elsewhere = interweave_human_ui_model::ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(
                "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e",
            )
            .expect("a PeerId"),
            endpoint: Some(me()),
        };
        pushed
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::ShareCard(shared_in())));
        pushed
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::ShareCard(elsewhere)));
        assert!(
            again.side_mut().turn().is_empty(),
            "no second Share of the identity"
        );
        hub.update(
            generation,
            &me(),
            Update::Done(Command::ShareCard(shared_in())),
        );
        drain(&mut again, &mut link);
        assert_eq!(
            again.side().model().share_state(),
            &ShareState::Idle,
            "its answer ends it"
        );
    }

    /// The identity a replacement of `other()` makes, in j329's cases.
    fn third() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("third")
    }

    /// The three identities of j329's cases: `me()` in front, `other()`
    /// to be replaced by `third()`.
    fn three() -> Held {
        Held {
            held: vec![me(), other(), third()],
            front: me(),
        }
    }

    fn three_rows() -> Vec<HeldIdentity> {
        rows(&[(me(), "human"), (other(), "work"), (third(), "new")])
    }

    /// A view side of three identities, running, whose share sheet's
    /// Share runs in `me()`'s conversation, shown, and whose replacement
    /// of `other()` by `third()` is told done: the switch waits behind
    /// the Share (contact-cards design 5.3).
    fn switch_waiting_behind_a_share() -> (ViewSide<Pushed, Blank>, OkButton) {
        use interweave_human_ui_model::Intent;
        let (mut side, pushed) = pressable();
        side.apply(ToView::Held(three())).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Identities(three_rows()))
            .expect("applied");
        pushed
            .borrow_mut()
            .push(ViewEvent::Intent(Intent::ShareCard(shared_in())));
        assert_eq!(side.side_mut().turn(), [Command::ShareCard(shared_in())]);
        side.apply(ToView::Identity(IdentityTold::Replaced {
            new: third(),
            old: other(),
        }))
        .expect("applied");
        let _ = side.take_identity_acts(0, |_| Ok(0));
        assert_eq!(side.side().front(), Some(&me()), "control: it waits");
        (side, pushed)
    }

    /// Whether `third()`'s card page shows in front with `KeyReplaced`
    /// focused.
    fn key_replaced(side: &ViewSide<Pushed, Blank>) -> bool {
        side.side().front() == Some(&third())
            && side
                .side()
                .model()
                .identities()
                .focus_request()
                .map(|(_, f)| f)
                == Some(interweave_human_ui_model::IdentityFocus::KeyReplaced)
    }

    /// Item 31 (m)'s runs with (i)'s stops, Android's part below the
    /// window: contact-cards design 5.3, the sub-bullet on a stop of the
    /// network service while the replacement's switch waits. At the
    /// screen lock's stop -- the set-aside model shown again -- the switch
    /// is carried out at once, with `KeyReplaced`, though no facade takes
    /// its crossing. At any other stop it waits while the window knows no
    /// identities, and is carried out once the service runs again and the
    /// start has told them; the stop never loses it.
    ///
    /// Mutations (as run): `apply` not taking the switch from the model
    /// set aside at a stop -- fails on "carried over the stop" for both;
    /// `hand_replaced` not waiting for the identities to be known -- fails
    /// on "and is not lost" for the plain stop (handed to the stopped
    /// model, which holds no identity, it is dropped as not held);
    /// `take_identity_acts` not handing it over -- fails on both.
    #[test]
    fn a_switch_waiting_at_a_stop_is_carried_out_after_it() {
        for lock in [true, false] {
            let (mut side, _pushed) = switch_waiting_behind_a_share();
            side.apply(ToView::Running(false)).expect("applied");
            if lock {
                side.apply(ToView::AuthenticationNeeded(true))
                    .expect("applied");
                // No facade runs: the switch's crossing is refused.
                let _ = side.take_identity_acts(10, Err);
                assert!(key_replaced(&side), "lock: carried over the stop, at once");
                continue;
            }
            assert!(side.switch_owed());
            let _ = side.take_identity_acts(10, Err);
            assert!(!key_replaced(&side), "it waits for the service");
            assert!(side.switch_owed(), "and is not lost");
            side.apply(ToView::Held(Held {
                held: vec![me(), other(), third()],
                front: third(),
            }))
            .expect("applied");
            side.apply(ToView::Running(true)).expect("applied");
            side.apply(ToView::Identities(three_rows()))
                .expect("applied");
            let _ = side.take_identity_acts(20, |_| Ok(0));
            assert!(key_replaced(&side), "plain: carried over the stop");
            assert!(!side.switch_owed());
        }
    }

    /// Item 31 (m)'s run with the window made again while the switch
    /// waits, Android's part below the window: contact-cards design 5.3,
    /// the sub-bullet on a window made again. The first window tells the
    /// hub the switch that waits; a window made again is told it after its
    /// listing and carries it out at once, with `KeyReplaced`, showing no
    /// sheet; it then tells the hub that none waits, so a window made
    /// after it carries out nothing. A view tells the hub nothing until a
    /// listing reached it, and a view that has told it ignores a switch
    /// the hub tells it later.
    ///
    /// Mutations (as run): `listed` not sending `ReplacedWaits` -- fails on
    /// "the window made again carries it out"; `take_replaced_report`
    /// telling before a listing -- fails on "nothing told before its
    /// listing"; `ReplacedWaits` taken by a view that has told the hub --
    /// fails on "a view that told the hub ignores it".
    #[test]
    fn a_window_made_again_while_the_switch_waits_carries_it_out() {
        let hub = crate::Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(commands, three());
        hub.identities(generation, three_rows());
        let list = |side: &mut ViewSide<Pushed, Blank>, link: &mut crate::ViewLink| {
            drain(side, link);
            assert_eq!(
                side.take_replaced_report(),
                None,
                "nothing told before its listing"
            );
            let relists = hub.wants_listing(generation).expect("a listing owed");
            hub.listed(
                generation,
                relists,
                listing_with_counts(&[me(), other(), third()]),
            );
            drain(side, link);
        };
        // The first window, made before the hub's facade here: its
        // listing applied as the hub would hand it.
        let (mut first, _pushed) = switch_waiting_behind_a_share();
        assert_eq!(
            first.take_replaced_report(),
            None,
            "nothing told before its listing"
        );
        for message in listing_with_counts(&[me(), other(), third()]) {
            first.apply(message).expect("applied");
        }
        let _ = first.take_identity_acts(5, |_| Ok(0));
        let told = first.take_replaced_report().expect("told once listed");
        let owed = told.clone().expect("the switch that waits");
        hub.replaced_waits(told);

        let (mut again, _pushed) = pressable();
        let mut link = attached(&hub);
        list(&mut again, &mut link);
        let _ = again.take_identity_acts(10, |_| Ok(0));
        assert!(key_replaced(&again), "the window made again carries it out");
        assert_eq!(again.take_replaced_report(), Some(None), "none waits now");
        hub.replaced_waits(None);

        let (mut later, _pushed) = pressable();
        let mut link = attached(&hub);
        list(&mut later, &mut link);
        let _ = later.take_identity_acts(20, |_| Ok(0));
        assert!(
            !key_replaced(&later),
            "a window made after carries out nothing"
        );

        // A switch told again to a view that has told the hub.
        again.apply(ToView::ReplacedWaits(owed)).expect("applied");
        assert!(!again.switch_owed(), "a view that told the hub ignores it");
    }

    /// Contact-cards design 5.3, the sub-bullets on the identity in front
    /// leaving and on a window made again, together: the switch waits and
    /// the hub was told so; then the held list comes without the front,
    /// and the model side carries the switch out inside that listing's
    /// apply (`ModelSide::drop_departed`). The very next report -- the
    /// Activity's root asks it in the same pump that applied the listing,
    /// before the window can be destroyed (apps/human-android activity.rs
    /// `Root::pump`) -- tells the hub that none waits, so a window made
    /// again after it carries out nothing and shows no second
    /// `KeyReplaced`. A window destroyed before it applied the listing
    /// carried nothing out, and the window after it carries the switch out
    /// once, which `a_window_made_again_while_the_switch_waits_carries_it_out`
    /// pins.
    ///
    /// Mutation (as run): `drop_departed` cloning the switch it carries out
    /// instead of taking it -- fails on "none waits once carried out".
    #[test]
    fn a_switch_carried_out_by_the_front_leaving_is_told_spent_at_once() {
        let hub = crate::Hub::new();
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        let generation = hub.started(commands, three());
        hub.identities(generation, three_rows());
        let (mut first, _pushed) = switch_waiting_behind_a_share();
        for message in listing_with_counts(&[me(), other(), third()]) {
            first.apply(message).expect("applied");
        }
        let _ = first.take_identity_acts(5, |_| Ok(0));
        let told = first.take_replaced_report().expect("told once listed");
        assert!(told.is_some(), "control: the hub told the switch waits");
        hub.replaced_waits(told);

        // The front leaves: the switch is carried out with the leaving.
        first
            .apply(ToView::Identities(rows(&[
                (other(), "work"),
                (third(), "new"),
            ])))
            .expect("applied");
        assert!(
            key_replaced(&first),
            "control: carried out with the leaving"
        );
        let report = first.take_replaced_report();
        assert_eq!(report, Some(None), "none waits once carried out");
        hub.replaced_waits(report.flatten());

        // The window made again, after that pump.
        let (mut again, _pushed) = pressable();
        let mut link = attached(&hub);
        drain(&mut again, &mut link);
        let relists = hub.wants_listing(generation).expect("a listing owed");
        hub.listed(
            generation,
            relists,
            listing_with_counts(&[other(), third()]),
        );
        drain(&mut again, &mut link);
        let _ = again.take_identity_acts(10, |_| Ok(0));
        assert!(!again.switch_owed(), "no switch handed to it");
        assert!(
            !key_replaced(&again),
            "the window made again shows no second KeyReplaced"
        );
    }

    /// Contact-cards design 5.3, "The network service stopping or starting
    /// under the sheet", and item 31 (i), as far as the models go: a Share
    /// running at a stop is never told as one that sent nothing -- the
    /// model the stop makes holds no Share, and the stopped model the
    /// lock's stop shows again holds it lost (the root has closed the
    /// sheet at the stop, `a_stop_is_told_once_at_every_stop`; ui-slint's
    /// `the_sheet_closes_at_every_stop_and_the_kept_model_shows_none`).
    /// Mutation (as run): `ModelSide::stop_front` failing a Share
    /// `ServiceStopped` like any other command -- fails on "lost, not
    /// sent".
    #[test]
    fn a_share_running_at_a_stop_is_never_told_as_sent_nothing() {
        use interweave_human_ui_model::ShareState;
        let (mut side, _) = sharing();
        side.apply(ToView::Running(false)).expect("applied");
        assert_eq!(
            side.side().model().share_state(),
            &ShareState::Idle,
            "the model a stop makes holds no Share"
        );
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(
            side.side().model().share_state(),
            &ShareState::Lost { key: shared_in() },
            "the lock's stop: the stopped model, its Share lost, not sent"
        );
        assert_eq!(
            side.side()
                .model()
                .share_state()
                .not_sent_line(&shared_in()),
            None
        );
    }

    /// Design 5.3, "The network service stopping or starting under the
    /// sheet": a Share chosen while the service is not running ends at
    /// once as one that sent nothing, whichever stopped window it is
    /// chosen in -- here the lock's, the set-aside model shown again, its
    /// earlier Share lost at the stop: the root's turn finds no facade to
    /// take it and fails it to the model (`ViewSide::refused`). Mutation
    /// (as run): `refused` failing the command `AnswerLost` -- fails on
    /// "sent nothing, at once".
    #[test]
    fn a_share_chosen_while_stopped_under_the_lock_sends_nothing_at_once() {
        use interweave_human_ui_model::ShareState;
        let (mut side, pushed) = sharing();
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert_eq!(
            side.side().model().share_state(),
            &ShareState::Lost { key: shared_in() },
            "control: the set-aside model"
        );

        pushed.borrow_mut().push(ViewEvent::Intent(
            interweave_human_ui_model::Intent::ShareCard(shared_in()),
        ));
        for command in side.side_mut().turn() {
            // As the root's turn does with a command no facade took.
            side.refused(command);
        }
        assert!(
            matches!(
                side.side().model().share_state(),
                ShareState::NotSent { key, .. } if key == &shared_in()
            ),
            "sent nothing, at once: {:?}",
            side.side().model().share_state()
        );
    }

    /// Design 5.3 and section 9 item 1's row for a stop: the root closes
    /// the share sheet at every stop, so each stop of a running service is
    /// told once ([`ViewSide::take_stopped`]) -- with a Share running or
    /// none, at a plain stop and at the lock's, whose set-aside model is
    /// shown again after it, and at a stop and a start applied in one
    /// pump -- and a start alone tells none. Mutation (as run): the stop
    /// not recorded in `apply` -- fails on "no Share: a plain stop".
    #[test]
    fn a_stop_is_told_once_at_every_stop() {
        for share in [false, true] {
            for lock in [false, true] {
                let (mut side, _) = if share {
                    sharing()
                } else {
                    let (mut side, pushed) = pressable();
                    side.apply(ToView::Held(held())).expect("applied");
                    side.apply(ToView::Running(true)).expect("applied");
                    (side, pushed)
                };
                assert!(!side.take_stopped(), "control: a start tells none");
                side.apply(ToView::Running(false)).expect("applied");
                if lock {
                    side.apply(ToView::AuthenticationNeeded(true))
                        .expect("applied");
                }
                let case = format!(
                    "{}: {}",
                    if share { "a Share" } else { "no Share" },
                    if lock {
                        "the lock's stop"
                    } else {
                        "a plain stop"
                    }
                );
                assert!(side.take_stopped(), "{case}");
                assert!(!side.take_stopped(), "{case}: once");
            }
        }
        let (mut side, _) = sharing();
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        assert!(side.take_stopped(), "a stop and a start in one pump");
    }

    /// Two identities held and their rows told, the share sheet's Share
    /// pressed and handed over, and a notification of the other identity
    /// opened while it runs: held behind the Share, nothing crossed.
    fn sharing_with_an_opening() -> (ViewSide<Pushed, Blank>, Vec<Crossing>) {
        let (mut side, pushed) = pressable();
        side.apply(ToView::Held(Held {
            held: vec![me(), other()],
            front: me(),
        }))
        .expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Identities(rows(&[(me(), "Ann"), (other(), "Bo")])))
            .expect("applied");
        pushed.borrow_mut().push(ViewEvent::Intent(
            interweave_human_ui_model::Intent::ShareCard(shared_in()),
        ));
        assert_eq!(
            side.side_mut().turn(),
            vec![Command::ShareCard(shared_in())],
            "control: handed over"
        );
        let mut crossed = Vec::new();
        assert!(side.open_notification(&news_of_other(), 5, |c| {
            crossed.push(c);
            Ok(1)
        }));
        assert!(crossed.is_empty(), "control: held behind the Share");
        (side, crossed)
    }

    /// Every crossing into `crossed`, each taken.
    fn record(crossed: &mut Vec<Crossing>) -> impl FnMut(Crossing) -> Result<u64, Crossing> + '_ {
        move |c| {
            crossed.push(c);
            Ok(1)
        }
    }

    fn news_of_other() -> NoticeOpened {
        NoticeOpened {
            identity: Some(other().as_str().to_owned()),
            with_news: vec![other().as_str().to_owned()],
        }
    }

    /// Contact-cards design 5.3, "When something other than the person's
    /// action on the sheet closes the sheet": an opening held behind a
    /// Share whose sheet a stop closes is not dropped with the stopped
    /// model -- it waits as an opening made in a stopped window waits,
    /// until the window can open one (`notice_open_ready`: the service
    /// runs again and the identities' rows are told), then is carried out
    /// once, as if opened then; and an opening made since replaces it.
    /// Mutations (as run): the stop not taking the opening from the
    /// stopped model -- fails on "carried once the identities are told";
    /// `open_owed` not waiting for `notice_open_ready` -- fails on "the
    /// stopped window: waits".
    #[test]
    fn an_opening_held_behind_a_share_outlives_a_stop() {
        let (mut side, mut crossed) = sharing_with_an_opening();
        side.apply(ToView::Running(false)).expect("applied");
        assert!(
            !side.open_owed(10, record(&mut crossed)),
            "the stopped window: waits"
        );
        assert!(!side.take_identity_acts(10, record(&mut crossed)));
        side.apply(ToView::Running(true)).expect("applied");
        assert!(
            !side.open_owed(20, record(&mut crossed)),
            "rows not told: waits"
        );
        assert!(crossed.is_empty(), "nothing crossed yet: {crossed:?}");
        side.apply(ToView::Identities(rows(&[(me(), "Ann"), (other(), "Bo")])))
            .expect("applied");
        assert!(
            side.open_owed(30, record(&mut crossed)),
            "carried once the identities are told"
        );
        assert_eq!(crossed, vec![Crossing::Front(other())]);
        assert_eq!(side.side().front(), Some(&other()));
        assert_eq!(
            side.opening_turn(30),
            Some(30 + interweave_human_ui_model::SWITCHING_HOLD_MS),
            "as if opened then"
        );
        assert!(!side.open_owed(40, record(&mut crossed)), "once");
        assert!(!side.take_identity_acts(40, record(&mut crossed)));
        assert_eq!(crossed.len(), 1, "once: {crossed:?}");

        // An opening made since the stop replaces it.
        let (mut side, mut crossed) = sharing_with_an_opening();
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::Running(true)).expect("applied");
        side.apply(ToView::Identities(rows(&[(me(), "Ann"), (other(), "Bo")])))
            .expect("applied");
        let own = NoticeOpened {
            identity: Some(me().as_str().to_owned()),
            with_news: vec![me().as_str().to_owned()],
        };
        assert!(side.open_notification(&own, 50, record(&mut crossed)));
        assert!(!side.open_owed(60, record(&mut crossed)), "replaced");
        assert!(crossed.is_empty(), "the later opening switches nothing");
        assert_eq!(side.side().front(), Some(&me()));
    }

    /// The same at the lock's stop: the set-aside model shown again knows
    /// its identities, so the window can open a notification at once, and
    /// the opening is carried out at the next take of openings -- with no
    /// facade to take its switch, as any opening made in that window is --
    /// once, the set-aside model carrying nothing of it again. Mutation
    /// (as run): the stop not taking the opening from the stopped model
    /// -- fails on "offered once" (the set-aside model carries it at its
    /// take, `open_owed` none).
    #[test]
    fn an_opening_held_behind_a_share_at_the_locks_stop_is_offered_once() {
        let (mut side, _) = sharing_with_an_opening();
        side.apply(ToView::Running(false)).expect("applied");
        side.apply(ToView::AuthenticationNeeded(true))
            .expect("applied");
        assert!(side.notice_open_ready(), "control: the set-aside model");
        let mut offered = Vec::new();
        let mut refuse = |c: Crossing| -> Result<u64, Crossing> {
            offered.push(c.clone());
            Err(c)
        };
        assert!(side.open_owed(10, &mut refuse), "offered once");
        let _ = side.take_identity_acts(20, &mut refuse);
        assert!(!side.open_owed(30, &mut refuse));
        assert_eq!(offered, vec![Crossing::Front(other())], "once");
    }
}
