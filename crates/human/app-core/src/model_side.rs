// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The model side: owns the [`UiModel`], applies the facade side's
//! [`Update`]s to it, drives a view through [`Surface`], and turns the
//! intents the view resolves into [`Command`]s.

use std::collections::{HashSet, VecDeque};

use interweave_human_chat_protocol::is_allowed_link_scheme;
use interweave_human_client_api::{ClientEvent, SessionState};
use interweave_human_store::RowId;
use interweave_human_transport_client::AddOutcome;
use interweave_human_ui_model::{
    AddDone, AddEnding, AddForm, AddIntent, AddValues, ChannelAct, ConnectGate, ConversationKey,
    FrontOutcome, HeldChange, HeldIdentity, HeldProblem, Identities, IdentityIntent, IdentityKey,
    Intent, JoinOutcome, Leave, LeaveEnding, MigratedNotice, NotificationOpened, OwnSaveEnd,
    OwnSaveState, RemoveEnding, StartBusy, TrustInput, UiModel, UnlockFacts, ViewEvent,
    WindowEvent, WindowInput,
};
use interweave_transport_api::{ChannelId, EndpointId};

use crate::facade::CANCELLED_CAP;
use crate::protocol::{
    AddAct, AddTold, CardSaved, Command, Crossing, Failure, IdentityAct, IdentityTold, RouteMove,
    Update, WindowCommand,
};

/// A view as the root drives it: show the model, then hand back what the
/// person did. `ui-slint`'s `View` is one; a test can script one.
pub trait Surface {
    /// Show `model`.
    fn render(&mut self, model: &UiModel);
    /// What the person did since the last call, resolved against `model`.
    /// A call returns at most up to the first draft edit, which the root
    /// applies before calling again.
    fn take_events(&mut self, model: &UiModel) -> Vec<ViewEvent>;
    /// What the person did to the windowed mode since the last call: the
    /// open conversation's window, the avatars in view, the Contacts
    /// list's Try again. None by default: a surface that draws no window
    /// reports nothing.
    fn take_window(&mut self) -> Vec<WindowEvent> {
        Vec::new()
    }
    /// A fresh model now reads this surface: what it reported to an
    /// earlier one is reported again (Android makes a model per running
    /// state and per attach, under one view; #517 review F1). Nothing by
    /// default: a surface that reports nothing forgets nothing.
    fn model_made(&mut self) {}
    /// The identity in front changes from `old` to `new` (identities
    /// §5.3): `left` is `old`'s model, its switch snackbar closed, and the
    /// next render is of `new`'s. What the surface still holds of `old`
    /// -- an open conversation, a composer's text, a page of one identity
    /// -- is dropped here, so the next render does not draw it over
    /// `new`'s model (the desktop's view, apps/human-desktop's
    /// `tests/switching.rs`); so is any act of the person's it has not
    /// handed over, which is `old`'s and never `new`'s. A switch takes
    /// `old`'s queued acts against `left` before this call
    /// ([`ModelSide::switch`]); a front that LEFT the held list is told
    /// with nothing taken, as nothing of it is sent any more
    /// (`drop_departed`). Returned: what closing those pages hands the
    /// model, as any other way off them does -- a waiting trust change
    /// dropped, Peers' add page closed -- which a switch applies to
    /// `left` before it goes behind, and a departed front drops with its
    /// model (`a_switch_applies_what_the_surface_hands_back_to_the_old_model`).
    /// Nothing by default: a surface holding nothing per identity has
    /// nothing to change or hand back.
    fn front_changed(
        &mut self,
        _old: &EndpointId,
        _new: &EndpointId,
        _left: &UiModel,
    ) -> Vec<ViewEvent> {
        Vec::new()
    }
    /// Whether the card editor or an identity's page shows with an
    /// unsaved change: an act that would switch the identity in front
    /// then asks `CardDiscardChanges` first, the model holding the switch
    /// until the surface answers it with [`IdentityIntent::DiscardChanges`]
    /// or [`IdentityIntent::KeepEditing`] (cards §5.2, §5.7.3;
    /// `an_unsaved_edit_holds_the_switch_until_the_answer`). False by
    /// default: a surface that draws no editor holds no change.
    fn unsaved_edit(&self) -> bool {
        false
    }
    /// What the person did to the identity switch, the switcher and their
    /// rows since the last call ([`ModelSide::take_identity_acts`]). None
    /// by default: a surface that draws no switch reports nothing.
    fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
        Vec::new()
    }
    /// What the person did on the add form since the last call
    /// ([`ModelSide::take_add_acts`]). None by default: a surface that
    /// draws no form reports nothing.
    fn take_add_intents(&mut self) -> Vec<AddIntent> {
        Vec::new()
    }
    /// Show Chats of the identity in front with nothing open over it: no
    /// conversation, reader or page, whatever the person was on, in
    /// every layout. A notification that opens the switcher asks it; one
    /// of the identity in front asks [`Self::show_front_chats`]. Nothing
    /// by default: a surface that draws no pages has nothing to close.
    fn show_chats(&mut self) {}
    /// Show Chats for a notification of the identity already in front
    /// ([`ModelSide::open_notification`]; identities §9): a surface with
    /// the list beside the open conversation keeps that conversation, and
    /// one that shows them one at a time shows Chats as
    /// [`Self::show_chats`] does. Closes a page in either layout. As
    /// [`Self::show_chats`] by default.
    fn show_front_chats(&mut self) {
        self.show_chats();
    }
    /// Show the page of an identity behind the front, opened from its row
    /// of Your identities: `model` is THAT identity's, whose card the page
    /// edits ([`ModelSide::page_turn`]). Nothing by default: a surface
    /// that draws no such page has nothing to show.
    fn render_page(&mut self, _model: &UiModel) {}
    /// What the person did on that page since the last call, resolved
    /// against `model`, that identity's. None by default.
    fn take_page_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
        Vec::new()
    }
}

/// Whether `intent` is one a page of an identity behind the front
/// carries out as that identity: its card's Save, its photo, its key.
/// Anything else on that page is dropped, so no other act can be made as
/// an identity the person is not using
/// (`only_the_cards_acts_leave_a_page_of_an_identity_behind`).
const fn page_act(intent: &Intent) -> bool {
    matches!(
        intent,
        Intent::SetOwnCard { .. }
            | Intent::ChooseOwnPhoto(_)
            | Intent::ForgetOwnPhoto
            | Intent::RemoveOwnPhoto
            | Intent::RetryKey
            | Intent::CloseKeyStep
    )
}

/// The add form and the list's acts: the profile's, not one identity's,
/// so what they show is told to every model held
/// (`the_form_reaches_every_model_and_a_switch_keeps_it`).
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the root told, read apart"
)]
struct AddSide {
    /// The root can add an identity: false until it says so.
    adds: bool,
    /// A first-identity seed was answered in this run, as told: a form
    /// opened later does not ask again.
    seeded: bool,
    /// The one form open.
    form: Option<AddForm>,
    /// What goes to the facade side, in the person's order.
    out: Vec<AddAct>,
    /// Done, until the held list names its identity.
    done: Option<AddDone>,
    /// The last photo choice's number any form of the run gave: a form
    /// numbers its choices after it, so an answer for a form already left
    /// never matches a later form's choice
    /// (`a_photo_answer_for_a_form_left_changes_nothing_on_the_next`).
    photo_seq: u64,
    /// The root carries out Remove and Make default
    /// ([`ModelSide::can_change`]): false until it says so.
    changes: bool,
    /// The root replaces the first identity
    /// ([`ModelSide::can_replace_first`]): false until it says so.
    replaces_first: bool,
    /// The identity acts for the facade side, in the person's order
    /// ([`ModelSide::take_identity_change_acts`]).
    change_out: Vec<IdentityAct>,
    /// The network service does not run, as the root last said
    /// ([`ModelSide::add_service`]): a form opened or acted on now reaches
    /// no daemon (identities §6.2, "When the network service stops or
    /// starts under the form").
    stopped: bool,
    /// The profile's `channels.desired` names a channel, as the roster
    /// told it ([`IdentityTold::DesiredChannels`]): every model, one made
    /// later included, says `KeyReplaceDesired` in the first identity's
    /// Replace dialog (identity-key §5.2).
    desired_channels: bool,
}

/// An open add form, taken from one model side to carry into the next
/// one made over the same view ([`ModelSide::take_add_carry`],
/// [`ModelSide::carry_add`]): the form as it was, and the number of the
/// last photo choice, so an answer for a choice made before the change
/// still matches.
pub struct AddCarry {
    form: AddForm,
    photo_seq: u64,
}

impl AddSide {
    /// Tell `model` whether the root can add and change identities, and
    /// the form as it is.
    fn tell(&self, model: &mut UiModel) {
        let identities = model.identities_mut();
        identities.set_adds(self.adds);
        identities.set_changes(self.changes);
        identities.set_replaces_first(self.replaces_first);
        identities.set_desired_channels(self.desired_channels);
        identities.set_form(self.form.clone());
    }
}

/// How a Create ended, as the form shows it.
fn ending(outcome: AddOutcome, card: Option<CardSaved>) -> AddEnding {
    match outcome {
        AddOutcome::Created { endpoint, .. } => AddEnding::Done {
            key: IdentityKey::new(endpoint.as_str()),
            card_saved: card == Some(CardSaved::Saved),
        },
        AddOutcome::NotFinished => AddEnding::NotFinished,
        AddOutcome::Failed => AddEnding::Failed,
        AddOutcome::Unknown => AddEnding::Unknown,
        AddOutcome::Limit => AddEnding::Limit,
        AddOutcome::KeyGone => AddEnding::KeyGone,
    }
}

/// Opens a link a person activated, outside the client: a browser, a mail
/// program. It never reaches the facade.
pub trait Opener {
    /// Open `destination`, which is an allowlisted link.
    fn open(&mut self, destination: &str);

    /// Ask the person for the network access the platform withholds: its
    /// prompt while it still offers one, else the app's settings page
    /// (human-client-android.md, "Runtime permissions and the
    /// network-denied state"). Raised only after the root said access is
    /// withheld ([`ModelSide::network_access`]).
    fn ask_network_access(&mut self);

    /// Raise the platform's authentication prompt for a profile whose key
    /// needs the person. Raised only while the root says it is needed
    /// ([`ModelSide::authentication_needed`]).
    fn authenticate(&mut self);

    /// Onboarding's Connect is no longer owed: forget that it was, so no
    /// later start opens it (add-a-peer §5.1). Raised once, only after the
    /// root said it was owed ([`ModelSide::connect_owed`]); a platform
    /// with no onboarding never owes it
    /// (`connect_settled_reaches_the_platform_once_and_only_when_owed`).
    fn connect_settled(&mut self) {}

    /// The Trust page's P-up line was seen in the start counted `start`
    /// (unlock note section 4): kept by the platform, in memory and never
    /// stored, so a model made again for that start does not show the
    /// Chats notice again. Raised once per start, only after the root said
    /// that start's facts ([`ModelSide::unlock_facts`]); a platform with
    /// no unlock policy never says any.
    fn unlock_line_seen(&mut self, _start: u64) {}

    /// Make one service start for the notice of a start refused with the
    /// profile in use (`SessionNotice::StartBusy`), or of a start that
    /// compared with C4's `PeerId` and was refused after the bound, or
    /// before it from a held R2, R3 or R4 that opened Chats in its place
    /// (`SessionNotice::StartRefused`), by the path a granted Unlock uses
    /// (design/2026-10-19-android-identity.md §11d, Q12; §6, An answer
    /// after the bound; §8, A compared start answered before the bound).
    /// Raised only while the model offers it -- either
    /// notice shows and no start for it runs -- so at most once per
    /// answer; a platform that never says either notice never raises it
    /// (`a_busy_starts_try_again_reaches_the_platform_once`,
    /// `a_refused_starts_try_again_reaches_the_platform_once`).
    fn retry_start(&mut self) {}
}

/// An action still being carried out, so a second press of the same one
/// is not sent twice: a render's "viewed" can raise `MarkRead` again
/// before the first one is answered, and a person can press Send twice.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum InFlight {
    /// One send per conversation at a time.
    Send(ConversationKey),
    /// Any other command, by its value.
    Other(Command),
}

impl InFlight {
    fn of(command: &Command) -> Self {
        match command {
            Command::Send { key, .. } => Self::Send(key.clone()),
            other => Self::Other(other.clone()),
        }
    }
}

/// Something that did not happen and that a person or a log should hear
/// about: the root shows or records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// A command could not be carried out; nothing changed.
    Command {
        /// The command.
        command: Command,
        /// Why.
        why: Failure,
    },
    /// The store's unread content could not be read again: the summaries,
    /// or a card it committed.
    UnreadNotListed(Failure),
    /// The cards could not be read: back after an answer or its Undo, or
    /// the own cards on their way ([`Update::CardsNotRead`]).
    CardsNotRead(Failure),
    /// An own card was accepted and its share could not be recorded yet;
    /// the facade writes it again at each turn.
    ShareNotRecorded(Failure),
    /// The store's row of what schema v14 discarded could not be read at
    /// a start ([`crate::Start::migrated_unread`]): no migration notice
    /// at that start, and the row stays. Said once per model side,
    /// however many starts carry it
    /// (`a_row_read_that_fails_is_one_problem_by_class`).
    MigratedNotRead(Failure),
}

/// How many problems wait for [`ModelSide::take_problems`], at most; past
/// it the oldest goes and is counted in [`ModelSide::problems_dropped`].
/// A `MarkRead` the store keeps refusing is raised again at every focused
/// render, so a root that never takes them must not grow this.
pub const PROBLEM_CAP: usize = 32;

/// An identity's model while another identity is in front: what the
/// model side holds per identity (ux ruling U2), the same fields the
/// front's model is held in on [`ModelSide`] itself.
struct Behind {
    model: UiModel,
    in_flight: HashSet<InFlight>,
    hidden_unread: usize,
    hidden_other: usize,
    set_aside: Vec<(ConversationKey, RowId)>,
    kept: usize,
    reads_owed: bool,
}

impl Behind {
    fn new() -> Self {
        Self {
            model: UiModel::new(),
            in_flight: HashSet::new(),
            hidden_unread: 0,
            hidden_other: 0,
            set_aside: Vec::new(),
            kept: 0,
            reads_owed: false,
        }
    }
}

/// What the root tells the model side once, about the whole profile
/// rather than one identity: every model held, in front or behind, reads
/// it, so a switch never brings in a model that missed a fact told while
/// it was behind.
///
/// The start's facts are here too: they are the Service's start, which
/// every held identity starts in or not together. Two of them a model
/// also changes itself -- Try again turns a start notice to Starting
/// ([`UiModel::retry_start_asked`]), the Trust page marks the P-up line
/// seen ([`UiModel::unlock_line_seen`]) -- so each such change is made
/// here first and told to every model; a copy left behind would undo it
/// at the next tell
/// (`a_retry_and_a_seen_line_outlive_the_next_fact_and_a_switch`).
#[derive(Debug, Clone, Copy)]
struct RootFacts {
    daemon: Option<bool>,
    network_allowed: bool,
    authentication_needed: bool,
    start_busy: Option<StartBusy>,
    start_refused: Option<StartBusy>,
    unlock: Option<UnlockFacts>,
    unlock_start: u64,
    unlock_seen: bool,
    /// The migration notice: the client's, not an identity's (design
    /// 2026-11-19-stage22-migration-notice.md section 3), so one for the
    /// session, folded from every start any identity's model applies and
    /// told to every model held -- a switch neither loses a notice not yet
    /// acknowledged nor brings back one that was
    /// (`the_migration_notice_is_the_sessions_across_switches_and_starts`).
    migrated: MigratedNotice,
}

impl Default for RootFacts {
    fn default() -> Self {
        // What a fresh model reads before it is told anything.
        Self {
            daemon: None,
            network_allowed: true,
            authentication_needed: false,
            start_busy: None,
            start_refused: None,
            unlock: None,
            unlock_start: 0,
            unlock_seen: false,
            migrated: MigratedNotice::Absent,
        }
    }
}

impl RootFacts {
    /// Tell `model` every fact. The destructuring names every field, so a
    /// fact added to [`RootFacts`] does not build until it is carried.
    fn tell(self, model: &mut UiModel) {
        let Self {
            daemon,
            network_allowed,
            authentication_needed,
            start_busy,
            start_refused,
            unlock,
            unlock_start,
            unlock_seen,
            migrated,
        } = self;
        model.migrated_notice(migrated);
        model.daemon_seen(daemon);
        model.network_access(network_allowed);
        model.authentication_needed(authentication_needed);
        model.start_busy(start_busy);
        model.start_refused(start_refused);
        model.unlock_facts(unlock, unlock_start, unlock_seen);
    }

    /// [`UiModel::retry_start_asked`]'s change, made to the facts every
    /// model is told.
    fn retry_start_asked(&mut self) {
        for notice in [&mut self.start_busy, &mut self.start_refused] {
            if notice.is_some() {
                *notice = Some(StartBusy::Starting);
            }
        }
    }
}

/// The model side of the root.
///
/// One [`UiModel`] per held identity behind one [`Surface`] (ux ruling U2
/// of 2026-11-25): the front identity's model is held in the fields
/// below and is the one rendered; every other identity's is in `behind`,
/// where an update for it applies and draws nothing
/// (`an_update_for_an_identity_behind_applies_to_its_model_and_draws_nothing`).
pub struct ModelSide<S: Surface, O: Opener> {
    model: UiModel,
    surface: S,
    opener: O,
    in_flight: HashSet<InFlight>,
    problems: VecDeque<Problem>,
    problems_dropped: u64,
    hidden_unread: usize,
    hidden_other: usize,
    /// The unread cards this session's pages set aside as corrupt, each
    /// taken out of its conversation's unread count and counted among the
    /// rows not shown, until the session ends: the store still counts them
    /// as cards, so every listing of the counts has them applied again
    /// ([`Self::reapply_set_aside`]). At most
    /// [`crate::facade::TOLD_SET_ASIDE_CAP`], which the facade's own memory
    /// keeps and this checks again.
    set_aside: Vec<(ConversationKey, RowId)>,
    kept: usize,
    /// The trust and address lists are to be read: a session became
    /// ready with either unread, which is the start for a runtime that is
    /// up, and the first moment both can be answered for one that was not.
    reads_owed: bool,
    /// The identity in front, once the root named the identities held
    /// ([`Self::hold`]); `None` for a model side of one that was never
    /// named, which is every root before Stage 22.
    identity: Option<EndpointId>,
    /// The other identities held, each with its model, in held order.
    behind: Vec<(EndpointId, Behind)>,
    /// What the root said about the profile, told to every model held.
    facts: RootFacts,
    /// The add form and the list's acts.
    add: AddSide,
    /// The root carries the pages of identities behind the front: it
    /// calls [`Self::page_turn`], which draws them and takes what the
    /// person did on them. False until it says so ([`Self::carries_pages`]).
    pages: bool,
    /// [`Problem::MigratedNotRead`] was said: a relist carries the same
    /// failed read again, and the root logs it once.
    migrated_unread_said: bool,
    /// The name each old identity was shown by as its replacement began, as
    /// held and not isolated, read from its card while it still had one,
    /// the one `KeyReplaced` and a stop after its rows' delete name it by
    /// (identity-key §5.3): its card is gone by the time either is told.
    /// At most one an identity held.
    replace_names: Vec<(EndpointId, String)>,
    /// A replacement done, its switch to the new identity owed to the next
    /// [`Self::take_identity_acts`], which can send it.
    replaced_owed: Option<ReplacedOwed>,
    /// The Leave acts sent and not yet told, each with its identity, its
    /// channel and whether it asks the counts: a stop tells each failed
    /// ([`Self::stopped`]). A model holds one Leave in hand at a time.
    leaves: Vec<(EndpointId, ChannelId, bool)>,
}

/// A replacement done (`IdentityTold::Replaced`), as the switch owed for
/// it carries it out. A root that puts the model side away while the
/// switch waits -- a stop of the service, a window made again -- takes it
/// ([`ModelSide::take_replaced_owed`]) and hands it to the model side shown
/// next ([`ModelSide::owe_replaced`]), so the switch is never lost by the
/// wait (contact-cards design 5.3, "A replacement that finishes while
/// Share runs").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedOwed {
    new: EndpointId,
    old: EndpointId,
    /// The old identity's name, as it was shown.
    name: String,
    /// Step 5 stopped after the old identity's rows were deleted:
    /// `IdentityRemoveUnfinishedRows` follows `KeyReplaced`.
    rows_left: bool,
    /// The switch met a share sheet showing its Share running, so it
    /// waits behind that Share: until it answers, and after a Share that
    /// sent nothing until the sheet closes (contact-cards design 5.3, "A
    /// replacement that finishes while Share runs").
    behind_share: bool,
    /// A notification's opening that came while the switch waited for the
    /// sheet to close: it releases the switch, which drops it once carried
    /// out, and is carried out in its place where the switch is not, its
    /// new identity no longer held (design 5.3, "An opening held with the
    /// switch").
    released: Option<NotificationOpened>,
    /// Carried from a model side put away while it waited: the sheet it
    /// waited for is gone, so it waits for no ending, and an opening made
    /// before it is carried out is dropped for it, as one made while the
    /// switch waits for the service (design 5.3, "An opening held with
    /// the switch").
    carried: bool,
    /// The identity the put-away model side had in front, with the name
    /// it was shown by: where it has left the held list by the time the
    /// switch is carried out and the start put the new identity in front
    /// itself, `ConfirmIdentityRemoved` names it after `KeyReplaced` (design
    /// 5.3, the start that meets the condition of the sub-bullet on the
    /// identity in front leaving).
    left_front: Option<(EndpointId, String)>,
}

/// The model's standing for a replacement's state as the roster tells it.
fn standing(state: crate::protocol::ReplaceState) -> interweave_human_ui_model::ReplaceStanding {
    use crate::protocol::{ReplaceState, TrustLine};
    use interweave_human_ui_model::{ReplaceStanding, TrustLineKind};
    let key = |e: &EndpointId| IdentityKey::new(e.as_str());
    match state {
        ReplaceState::Offered => ReplaceStanding::Offered,
        ReplaceState::Running => ReplaceStanding::Running,
        ReplaceState::Failed => ReplaceStanding::Failed,
        ReplaceState::Unknown { new } => ReplaceStanding::Unknown { new: key(&new) },
        ReplaceState::Unfinished { new, trust_line } => ReplaceStanding::Unfinished {
            new: key(&new),
            trust: trust_line.map(|line| match line {
                TrustLine::Full { remove_line } => TrustLineKind::Full { remove_line },
                TrustLine::Outside => TrustLineKind::Outside,
                TrustLine::Inherited => TrustLineKind::Inherited,
            }),
        },
        ReplaceState::NewKeyMissing { new } => ReplaceStanding::NewKeyMissing { new: key(&new) },
        ReplaceState::ReplacedBy { new } => ReplaceStanding::ReplacedBy { new: key(&new) },
        ReplaceState::ReplacedByUnknown { new } => {
            ReplaceStanding::ReplacedByUnknown { new: key(&new) }
        }
        ReplaceState::ReplacedBySettling { new } => {
            ReplaceStanding::ReplacedBySettling { new: key(&new) }
        }
    }
}

impl<S: Surface, O: Opener> ModelSide<S, O> {
    /// A model side over `surface`, opening activated links with `opener`.
    pub fn new(mut surface: S, opener: O) -> Self {
        surface.model_made();
        Self {
            model: UiModel::new(),
            surface,
            opener,
            in_flight: HashSet::new(),
            problems: VecDeque::new(),
            problems_dropped: 0,
            hidden_unread: 0,
            hidden_other: 0,
            set_aside: Vec::new(),
            kept: 0,
            reads_owed: false,
            identity: None,
            behind: Vec::new(),
            facts: RootFacts::default(),
            add: AddSide::default(),
            pages: false,
            migrated_unread_said: false,
            replace_names: Vec::new(),
            replaced_owed: None,
            leaves: Vec::new(),
        }
    }

    /// Tell the front's model and every model behind it the facts.
    fn tell_all(&mut self) {
        self.facts.tell(&mut self.model);
        for (_, behind) in &mut self.behind {
            self.facts.tell(&mut behind.model);
        }
    }

    /// Name the identities held, `front` among them: the model shown so
    /// far becomes `front`'s, and every other identity in `held` is given
    /// a model of its own. The root calls it once, as the facade side says
    /// what it holds, before any update for a named identity; a model side
    /// already named is left as it is, and the call answers false
    /// (`naming_the_held_identities_keeps_the_model_shown_as_the_fronts`).
    pub fn hold(&mut self, held: &[EndpointId], front: &EndpointId) -> bool {
        if self.identity.is_some() {
            return false;
        }
        self.identity = Some(front.clone());
        for identity in held {
            if identity != front && !self.behind.iter().any(|(e, _)| e == identity) {
                let mut made = Behind::new();
                self.facts.tell(&mut made.model);
                self.add.tell(&mut made.model);
                self.behind.push((identity.clone(), made));
            }
        }
        true
    }

    /// Name identities held since [`Self::hold`]: one made while the
    /// client runs ([`crate::Roster::take_held_more`]). Each not yet held
    /// is given a model of its own behind the front, told the facts every
    /// model is told; the front does not change. Called before the held
    /// list that names them ([`Self::held_changed`]) and before any update
    /// for them. False, and nothing held, on a model side never named.
    /// (`an_identity_held_later_gets_a_model_of_its_own`)
    pub fn hold_more(&mut self, more: &[EndpointId]) -> bool {
        if self.identity.is_none() {
            return false;
        }
        for identity in more {
            if self.identity.as_ref() != Some(identity)
                && !self.behind.iter().any(|(e, _)| e == identity)
            {
                let mut made = Behind::new();
                self.facts.tell(&mut made.model);
                self.add.tell(&mut made.model);
                self.behind.push((identity.clone(), made));
            }
        }
        true
    }

    /// The held identities as the facade side read them, told to every
    /// model held, in front or behind
    /// ([`interweave_human_ui_model::Identities::held_changed`]): each
    /// model is its own identity's, so each is told it is in front of its
    /// own ([`interweave_human_ui_model::Identities::start`]) the first
    /// time it is not. The front's [`HeldChange`] is returned
    /// (`the_held_identities_reach_every_model_each_in_front_of_its_own`).
    ///
    /// # Errors
    /// A list the model refuses ([`HeldProblem`]): every model keeps what
    /// it held.
    pub fn held_changed(&mut self, held: &[HeldIdentity]) -> Result<HeldChange, HeldProblem> {
        let own = |identity: Option<&EndpointId>| identity.map(|e| IdentityKey::new(e.as_str()));
        let tell = |model: &mut UiModel, own: Option<IdentityKey>| {
            let identities = model.identities_mut();
            let change = identities.held_changed(held.to_vec());
            // An identity the list dropped is in front of none: its model
            // goes below.
            if change.is_ok()
                && let Some(own) = own
                && held.iter().any(|h| h.key == own)
                && identities.front() != Some(&own)
            {
                identities.start(Some(own));
            }
            change
        };
        // The front's first: a refused list is refused alike by every
        // model, so none is told when the front's is not.
        let mut change = tell(&mut self.model, own(self.identity.as_ref()))?;
        for (identity, behind) in &mut self.behind {
            let _ = tell(&mut behind.model, own(Some(identity)));
        }
        // The identity in front leaving while a replacement's switch waits,
        // its new identity held: the taking brings that identity in front,
        // not the default (STATE.md, A 2026-12-20; contact-cards design
        // 5.3, the sub-bullet on the identity in front leaving).
        let named = |e: &EndpointId| held.iter().any(|h| h.key.as_str() == e.as_str());
        let taking = self
            .replaced_owed
            .as_ref()
            .filter(|_| self.identity.as_ref().is_some_and(|f| !named(f)))
            .filter(|o| named(&o.new) && self.behind.iter().any(|(e, _)| *e == o.new))
            .map(|o| IdentityKey::new(o.new.as_str()));
        if taking.is_some() {
            change.came_in_front.clone_from(&taking);
        }
        self.drop_departed(held, change.came_in_front.as_ref(), taking.is_some());
        // Done waits for this list to name its identity, so the row it
        // focuses exists (F6).
        self.done_if_held();
        Ok(change)
    }

    /// The models of identities the held list no longer names are
    /// dropped: an identity that left has no model, and what is applied
    /// as it is dropped ([`Self::apply_as`] answers false;
    /// `an_identity_that_left_has_no_model_and_its_updates_are_dropped`).
    /// When the front left, the identity that came in front -- the
    /// default, else the first, as the model chose it -- takes the
    /// front's fields with its own model, the identities' shown state
    /// carried from the front's as a switch carries it, the surface told;
    /// and NOTHING of the old front is drained or sent, as a switch
    /// drains it: it is no identity the facade side holds any more
    /// (`the_front_removed_brings_the_next_fronts_model_and_sends_nothing_as_the_old`).
    ///
    /// With `taking`, `came` is the new identity of a replacement whose
    /// switch waits: the switch is carried out with the leaving, in this
    /// one change, the default never in front between, and spent --
    /// `KeyReplaced` focused on the new identity's page, then
    /// `ConfirmIdentityRemoved` naming the identity that left, taking no
    /// focus -- and a notification opening held with it is dropped
    /// (contact-cards design 5.3, the sub-bullet on the identity in front
    /// leaving while the switch waits, and "An opening held with the
    /// switch"; `the_front_leaving_while_the_switch_waits_brings_the_new_identity_in_front_at_once`).
    fn drop_departed(&mut self, held: &[HeldIdentity], came: Option<&IdentityKey>, taking: bool) {
        let named = |e: &EndpointId| held.iter().any(|h| h.key.as_str() == e.as_str());
        self.behind.retain(|(e, _)| named(e));
        let Some(old) = self.identity.clone() else {
            return;
        };
        if named(&old) {
            return;
        }
        let Some(i) = came.and_then(|key| {
            self.behind
                .iter()
                .position(|(e, _)| e.as_str() == key.as_str())
        }) else {
            return;
        };
        let carried = self.model.identities().clone();
        // The sheet goes with the identity before its Share answered: an
        // opening held behind that Share outlives the model dropped below,
        // handed to the model that comes in front and carried out at the
        // next take as if opened then (contact-cards design 5.3;
        // `an_opening_held_behind_a_share_outlives_its_front_leaving`). Held
        // in the model, not in a field of this side, whose size every
        // root's futures carry.
        self.model.share_lost();
        let owed = self.model.take_opening_after_share();
        let (new, mut behind) = self.behind.remove(i);
        // What the surface hands back is the departed front's, whose
        // model is dropped below: nothing of it is applied or sent.
        let _ = self.surface.front_changed(&old, &new, &self.model);
        self.exchange(&mut behind);
        // `behind` holds the old front's model now: dropped here.
        let gone_name = carried
            .shown_name(&IdentityKey::new(old.as_str()))
            .unwrap_or_default();
        *self.model.identities_mut() = carried;
        self.identity = Some(new);
        if taking && let Some(switch) = self.replaced_owed.take() {
            // Spent here: nothing later carries it out a second time. The
            // openings due with it go with it.
            drop((owed, switch.released.clone()));
            self.show_replaced(&switch);
            self.model
                .identities_mut()
                .removed_beside_replaced(&IdentityKey::new(old.as_str()), &gone_name);
            return;
        }
        if let Some(opened) = owed {
            self.model.owe_opening(opened);
        }
    }

    /// Carry out what the person did to the identities, sending what the
    /// facade side must do as crossings.
    ///
    /// Try again on an identity that could not start becomes a
    /// [`Command::Reopen`] run as THAT identity, whichever is in front
    /// (identities §5.2;
    /// `try_again_reopens_the_identity_it_names_and_no_other`); one
    /// naming an identity not held sends nothing.
    ///
    /// Every other act is the front's model's to decide
    /// ([`interweave_human_ui_model::Identities::act`]): opening and
    /// closing the switcher, a snackbar closing and Your identities change
    /// what is drawn and send no crossing -- the list's opening and its
    /// Add go to the facade side as add acts, taken by
    /// [`Self::take_add_acts`] -- and a choice or Switch back that the
    /// model decides is a switch brings that identity in front through
    /// [`Self::switch`], in its order, and the shown switch state -- the
    /// switcher closed, the switch's snackbar naming the new identity, the
    /// focus asked for the switch -- goes in front with it
    /// (`a_choice_in_the_switcher_brings_the_identity_in_front_in_the_switchs_order`).
    ///
    /// `now` (ms) is the moment the acts are taken: a notification's
    /// opening held behind `CardDiscardChanges` goes on at it when the
    /// person answers Close without saving
    /// (`close_without_saving_carries_on_a_held_notification_opening`), and
    /// one held behind a Share whose row has been made since, or whose
    /// sheet closed before it answered -- its answer lost, or its identity
    /// gone from the held list ([`Self::take_opening_owed`]) -- goes on at
    /// it first ([`Self::open_notification`]).
    pub fn take_identity_acts(&mut self, now: u64, mut send: impl FnMut(Crossing)) {
        // A replacement told done since the last take switches first: what
        // the person does next is the new identity's.
        let switch_waits = self.replaced_now(&mut send);
        // A notification's opening held behind a Share whose row is made
        // since, or whose sheet closed before it answered: carried out
        // now, as if it had been opened at this moment (contact-cards
        // design 5.3, "A notification opened while Share runs"). Not while
        // a replacement's switch waits behind the same Share: carried out
        // with it, the switch drops the opening ("An opening held with the
        // switch").
        if !switch_waits && let Some(opened) = self.take_opening_owed() {
            let _ = self.open_notification(opened, now, &mut send);
        }
        for intent in self.surface.take_identity_intents() {
            if let IdentityIntent::TryAgain(key) = intent {
                if let Some(identity) = self.held_endpoint(&key) {
                    send(Crossing::Command {
                        identity,
                        command: Command::Reopen,
                    });
                }
                continue;
            }
            self.identity_act(intent, now, &mut send);
        }
    }

    /// The held identity `key` names, in front or behind.
    fn held_endpoint(&self, key: &IdentityKey) -> Option<EndpointId> {
        self.identity
            .iter()
            .chain(self.behind.iter().map(|(e, _)| e))
            .find(|e| e.as_str() == key.as_str())
            .cloned()
    }

    /// One act on the switch, the switcher or the switch's snackbar.
    ///
    /// The act is decided on a copy of the front's identities, so that
    /// the old front's model, which the switch's drain draws once more,
    /// still names its own identity: no frame shows the new identity's
    /// name over the old identity's rows (identities §5.4). The decided
    /// copy is then the new front's: its snackbar and focus counts carry
    /// on from the ones the view last drew, so the view announces the new
    /// snackbar and moves focus once.
    fn identity_act(&mut self, intent: IdentityIntent, now: u64, send: &mut impl FnMut(Crossing)) {
        if let IdentityIntent::OpenRow(key) = &intent
            && !self.pages
            && self.identity.as_ref().map(EndpointId::as_str) != Some(key.as_str())
        {
            return;
        }
        let mut decided = self.model.identities().clone();
        let was_listed = decided.identities_open();
        // A switch over an unsaved card edit is held by the model and
        // asked first; the surface's answer comes back as an act, and
        // Close without saving switches here as any choice does. The add
        // form's leaving asks in the form ([`Self::take_add_acts`]).
        // A notification's opening is held the same way, and goes on at
        // `now`, which the act itself does not carry: Close without
        // saving is answered by `discard_confirmed`, which carries
        // whichever act the model holds.
        let discarding = matches!(intent, IdentityIntent::DiscardChanges);
        let outcome = if discarding {
            decided.discard_confirmed(now)
        } else {
            decided.act(intent, self.surface.unsaved_edit())
        };
        if discarding
            && matches!(
                outcome,
                FrontOutcome::Opening(_) | FrontOutcome::ShowChats | FrontOutcome::OpenSwitcher
            )
            && let Some(old) = self.identity.clone()
        {
            self.carry_opening(outcome, decided, &old, send);
            return;
        }
        // The list's opening is a settle moment, once per opening, and
        // only on a root that can add
        // (`opening_the_list_sends_one_settle_moment_per_opening`).
        if self.add.adds && !was_listed && decided.identities_open() {
            self.add.out.push(AddAct::ListOpened);
        }
        let switched = match outcome {
            FrontOutcome::Switched(switched) => switched,
            other => {
                *self.model.identities_mut() = decided;
                if self.add.changes
                    && let Some(act) = self.change_act(&other)
                {
                    self.add.change_out.push(act);
                }
                if let FrontOutcome::OpenAdd(from) = other
                    && self.add.adds
                    && self.add.form.is_none()
                {
                    let mut form = AddForm::open(from, self.add.seeded, self.add.photo_seq);
                    if self.add.stopped {
                        // No daemon to ask: the seed is not answered, and
                        // the start asks it
                        // (`a_form_opened_while_stopped_waits_for_the_start_and_photo_numbers_go_on`).
                        form.service_stopped();
                    } else {
                        self.add.out.push(AddAct::Opened);
                    }
                    self.add.form = Some(form);
                    self.tell_add();
                }
                return;
            }
        };
        let old = self.identity.clone();
        // The decided copy carried on whatever the front's model held for
        // `CardDiscardChanges`: the front's model, drawn once more by the
        // switch's drain and kept as it is when no switch follows, holds
        // nothing either, or no dialog would ask about what it held
        // (`close_without_saving_toward_no_model_leaves_nothing_held`).
        self.model.identities_mut().discard_cancelled();
        let switched_in = self
            .held_endpoint(&switched.to)
            .is_some_and(|to| self.switch(&to, &mut *send));
        if !switched_in {
            // Held by the list and with no model here (added after the
            // identities were named, and not named since by
            // `hold_more`): the switcher closes, nothing
            // switches, focus back on the switch, as a choice of the row
            // in front.
            self.model
                .identities_mut()
                .act(IdentityIntent::CloseSwitcher, false);
            return;
        }
        *self.model.identities_mut() = decided;
        // The model left behind names its own identity again, its switcher
        // closed: a later switch back replaces what it shows anyway, and
        // a held list told meanwhile finds it in front of its own.
        if let Some(old) = old
            && let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| *e == old)
        {
            behind
                .model
                .identities_mut()
                .start(Some(IdentityKey::new(old.as_str())));
        }
    }

    /// The page of an identity behind the front, while the front's Your
    /// identities shows it (identities §6.2 step 4): drawn from that
    /// identity's own model, and its card's acts -- Save, the photo, the
    /// key -- carried out as THAT identity, each sent as a crossing naming
    /// it, whichever identity is in front
    /// (`save_on_that_page_writes_that_identitys_card_and_no_other`). The
    /// page of the identity in front is its own model's editor, which
    /// [`Self::turn`] draws and carries; nothing is done here for it.
    pub fn page_turn(&mut self, mut send: impl FnMut(Crossing)) {
        let Some(page) = self.model.identities().identity_page() else {
            return;
        };
        let Some(i) = self
            .behind
            .iter()
            .position(|(e, _)| e.as_str() == page.key.as_str())
        else {
            return;
        };
        let (identity, mut behind) = self.behind.remove(i);
        // `KeyReplaceRefused` is decided by the front's model, which the
        // refusal is told to and which sees the page left; the page's own
        // model draws the key block, so it holds the line as the front's
        // does now -- shown, gone with a press, a standing or the page
        // left -- and never a copy of its own that outlives the page
        // (`a_refusal_on_a_page_behind_the_front_shows_and_goes_with_the_page`).
        let refused = self
            .model
            .identities()
            .replace_refused_line()
            .map(|(k, finishing)| (k.clone(), finishing));
        behind.model.identities_mut().set_replace_refused(refused);
        // That identity's model in the front's fields for the page, as
        // `apply_as` does, so its in-flight marks are its own.
        self.exchange(&mut behind);
        self.surface.render_page(&self.model);
        let mut commands = Vec::new();
        for event in self.surface.take_page_events(&self.model) {
            if let ViewEvent::Intent(intent) = event
                && page_act(&intent)
                && let Some(command) = self.command_for(intent)
            {
                commands.push(command);
            }
        }
        self.exchange(&mut behind);
        self.behind.insert(i, (identity.clone(), behind));
        for command in commands {
            send(Crossing::Command {
                identity: identity.clone(),
                command,
            });
        }
    }

    /// Tell every model held, in front or behind, the add form and whether
    /// the root can add.
    fn tell_add(&mut self) {
        self.add.tell(&mut self.model);
        for (_, behind) in &mut self.behind {
            self.add.tell(&mut behind.model);
        }
    }

    /// Whether this root can add an identity: a root composed with an add
    /// factory can (`crate::Roster::adding`). Until it says so no Add is
    /// drawn and no act is sent (`a_root_that_cannot_add_sends_no_act`).
    pub fn can_add(&mut self, adds: bool) {
        self.add.adds = adds;
        if !adds {
            self.add.form = None;
            self.add.out.clear();
        }
        self.tell_add();
    }

    /// Whether this root carries out Remove, Make default, Turn off and
    /// Turn on: a root whose facade is a roster with an add factory can
    /// ([`crate::Roster::change`]). Until it says so every model is told
    /// it cannot, so no page draws an item of them, and no act is taken
    /// (`a_remove_sends_one_act_naming_its_identity_and_no_crossing`).
    pub fn can_change(&mut self, changes: bool) {
        self.add.changes = changes;
        if !changes {
            self.add.change_out.clear();
        }
        self.tell_add();
    }

    /// Whether this root replaces the first identity: one whose roster
    /// is built with [`crate::Roster::replacing_first`]. Until it says
    /// so, every model offers the first identity no Replace
    /// (identity-key §5.1), as that roster would refuse it.
    pub fn can_replace_first(&mut self, replaces: bool) {
        self.add.replaces_first = replaces;
        self.tell_add();
    }

    /// The identity act an outcome of the model asks of the facade side:
    /// the Remove dialog's opening, its Remove, a change of the default,
    /// a Turn off or a Turn on. The endpoint is a held identity's, or --
    /// an Undo's route that is
    /// no identity (Q-B3) -- the one its key names.
    fn change_act(&self, outcome: &FrontOutcome) -> Option<IdentityAct> {
        let endpoint = |key: &IdentityKey| {
            self.held_endpoint(key)
                .or_else(|| EndpointId::parse_derived(key.as_str()).ok())
        };
        match outcome {
            FrontOutcome::RemoveAsked(key) => endpoint(key).map(IdentityAct::RemoveAsked),
            FrontOutcome::Removing(key) => endpoint(key).map(IdentityAct::Remove),
            FrontOutcome::SettingDefault(key) => endpoint(key).map(IdentityAct::MakeDefault),
            FrontOutcome::SettingEnabled { key, on } => {
                endpoint(key).map(|identity| IdentityAct::SetEnabled { identity, on: *on })
            }
            FrontOutcome::ReplaceAsked(key) => endpoint(key).map(IdentityAct::ReplaceAsked),
            FrontOutcome::Replacing { key, told } => {
                endpoint(key).map(|identity| IdentityAct::Replace {
                    identity,
                    told: *told,
                })
            }
            FrontOutcome::Finishing { key, told } => {
                endpoint(key).map(|identity| IdentityAct::FinishReplacing {
                    identity,
                    told: *told,
                })
            }
            FrontOutcome::ShareAgainAsked(key) => endpoint(key).map(IdentityAct::ShareAgainAsked),
            FrontOutcome::ShareAgainDone(key) => endpoint(key).map(IdentityAct::ShareAgainDone),
            _ => None,
        }
    }

    /// What the person did that changes an identity, since the last
    /// call, for the facade side to carry out ([`crate::Roster::change`]),
    /// in the person's order; the root stamps each with the moment it
    /// takes it, which is the press's. None on a root that cannot change.
    pub fn take_identity_change_acts(&mut self) -> Vec<IdentityAct> {
        std::mem::take(&mut self.add.change_out)
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): `act`
    /// sent to the facade side as if the person had made it, though no page
    /// offers it -- identity-key acceptance 44's seam for a Replace of the new
    /// identity of a kept record, which the client must answer with
    /// `KeyReplaceRefused`, not silence.
    #[cfg(feature = "test-hooks")]
    pub fn send_change_for_test(&mut self, act: IdentityAct) {
        self.add.change_out.push(act);
    }

    /// What came of an identity act, as the facade side told it. The
    /// root tells the held list ([`Self::held_changed`]) first, so a
    /// Remove done, a leaving and a default set land on the list as it
    /// now is.
    ///
    /// The dialog, the change's snackbar and where focus goes are the
    /// front's model's, whose identities' state a switch carries; the
    /// profile's facts reach every model, since every page reads them
    /// (`the_profiles_facts_reach_every_model`). A Remove that ended
    /// with its identity's rows deleted makes that identity's model new:
    /// its conversations, contacts and card are gone from the store, and
    /// a model kept would show them
    /// (`the_model_of_a_partly_removed_identity_holds_no_conversation`).
    pub fn change_told(&mut self, told: IdentityTold) {
        let key = |e: &EndpointId| IdentityKey::new(e.as_str());
        match told {
            IdentityTold::RemoveCount { identity, count } => {
                self.model
                    .identities_mut()
                    .remove_count(&key(&identity), count);
            }
            IdentityTold::RemoveEnded { identity, ending } => {
                if ending == RemoveEnding::UnfinishedRows {
                    self.made_new(&identity);
                    // A replacement's step 5 stopped after the rows'
                    // delete: Remove's snackbar follows `KeyReplaced`.
                    if let Some(owed) = self.replaced_owed.as_mut().filter(|o| o.old == identity) {
                        owed.rows_left = true;
                    }
                }
                self.model
                    .identities_mut()
                    .remove_ended(&key(&identity), ending);
            }
            IdentityTold::Left(identity) => {
                self.model.identities_mut().left(&key(&identity));
            }
            IdentityTold::DefaultEnded { to, ending } => {
                self.model.identities_mut().default_ended(&key(&to), ending);
            }
            IdentityTold::EnabledEnded {
                identity,
                on,
                ending,
            } => {
                self.model
                    .identities_mut()
                    .enabled_ended(&key(&identity), on, ending);
            }
            IdentityTold::Profile(facts) => {
                let models = std::iter::once(&mut self.model)
                    .chain(self.behind.iter_mut().map(|(_, b)| &mut b.model));
                for model in models {
                    // A list the model refuses changes nothing it shows.
                    let _ = model.identities_mut().profile_told(facts.clone());
                }
            }
            // Replace with a new identity (identity-key §5). The dialogs
            // and their focus are the front's model's, as Remove's are;
            // where a replacement stands and the share-again list are
            // every model's, since the page of an identity behind the
            // front is drawn from its own model
            // (`a_replacement_reaches_every_model_and_its_dialog_the_fronts`).
            IdentityTold::ReplaceCount {
                identity,
                matching,
                pending,
                joined,
            } => {
                // Pending rows that could not be read show no
                // `KeyReplacePending`: the design does not decide that
                // case (reported to the design owner). Stored joins that
                // could not be read show no `KeyReplaceChannels`, as
                // STATE.md decides (A 2026-12-03 (iv)).
                self.model.identities_mut().replace_count_joined(
                    &key(&identity),
                    matching,
                    pending.unwrap_or(false),
                    joined,
                );
            }
            IdentityTold::FinishCount { identity, matching } => {
                self.model
                    .identities_mut()
                    .finish_count(&key(&identity), matching);
            }
            IdentityTold::Replace { identity, state } => {
                if state == crate::protocol::ReplaceState::Running
                    && let Some(name) = self.model.identities().shown_name(&key(&identity))
                {
                    self.replace_names.retain(|(e, _)| *e != identity);
                    if self.replace_names.len() >= interweave_human_ui_model::IDENTITY_CAP {
                        self.replace_names.remove(0);
                    }
                    self.replace_names.push((identity.clone(), name));
                }
                let standing = standing(state);
                let models = std::iter::once(&mut self.model)
                    .chain(self.behind.iter_mut().map(|(_, b)| &mut b.model));
                for model in models {
                    model
                        .identities_mut()
                        .replace_told(&key(&identity), standing.clone());
                }
            }
            IdentityTold::ReplaceRefused {
                identity,
                finishing,
            } => {
                self.model
                    .identities_mut()
                    .replace_refused(&key(&identity), finishing);
            }
            IdentityTold::Replaced { new, old } => {
                let name = self
                    .replace_names
                    .iter()
                    .position(|(e, _)| *e == old)
                    .map(|at| self.replace_names.remove(at).1)
                    .or_else(|| self.model.identities().shown_name(&key(&old)))
                    .unwrap_or_default();
                // The run told Running for `old` ends here in every model:
                // a stop after its rows' delete keeps it held, partly
                // removed, with no replace state told after (ruling Q1),
                // and its standing would hold Make default and Remove off
                // until the next start
                // (`a_replacement_done_with_its_rows_left_lets_go_of_the_old_identity`).
                let models = std::iter::once(&mut self.model)
                    .chain(self.behind.iter_mut().map(|(_, b)| &mut b.model));
                for model in models {
                    model.identities_mut().replace_done(&key(&old));
                }
                self.replaced_owed = Some(ReplacedOwed {
                    new,
                    old,
                    name,
                    rows_left: false,
                    behind_share: self.model.share_state().shown_running(),
                    released: None,
                    carried: false,
                    left_front: None,
                });
            }
            IdentityTold::DesiredChannels => {
                self.add.desired_channels = true;
                self.tell_add();
            }
            // The Leave's dialog and snackbar are its identity's model's,
            // in front or behind: a switch since the press does not move
            // them. The model lets go of the cancelled posts itself, so
            // no cancel is applied for them here.
            IdentityTold::LeaveCount {
                identity,
                channel,
                counts,
            } => {
                self.leave_told(&identity, &channel, true);
                if let Some(model) = self.model_of_mut(&identity) {
                    model.leave_counted(&channel, counts);
                }
            }
            IdentityTold::LeaveEnded {
                identity,
                channel,
                ending,
            } => {
                self.leave_told(&identity, &channel, false);
                if let Some(model) = self.model_of_mut(&identity) {
                    model.leave_ended(&channel, &ending);
                }
            }
            IdentityTold::ShareAgain { new, rows } => {
                let rows: Vec<interweave_human_ui_model::ShareAgainEntry> = rows
                    .into_iter()
                    .map(|r| interweave_human_ui_model::ShareAgainEntry {
                        peer: r.peer,
                        endpoint: r.endpoint,
                        title: r.title,
                    })
                    .collect();
                let models = std::iter::once(&mut self.model)
                    .chain(self.behind.iter_mut().map(|(_, b)| &mut b.model));
                for model in models {
                    model
                        .identities_mut()
                        .share_again_told(&key(&new), rows.clone());
                }
            }
        }
    }

    /// The replacement done since the last call, carried out: the switch
    /// to the new identity, sent as any switch is, then the result on its
    /// page (identity-key §5.4) -- `KeyReplaced` focused, and Remove's
    /// unfinished snackbar after it where step 5 stopped after the rows'
    /// delete. The identities' shown state goes in front with the switch,
    /// as a choice in the switcher carries it
    /// (`a_replacement_done_switches_to_the_new_identity_with_its_line`).
    ///
    /// While the share sheet shows its Share running, the switch waits:
    /// until the Share answers, and after a Share that sent nothing until
    /// the sheet closes, however it closes; after a Share that made the
    /// row, until the sheet has closed on it (contact-cards design 5.3, "A
    /// replacement that finishes while Share runs";
    /// `a_replacement_waits_behind_a_share_the_sheet_shows`). Answers true
    /// while it waits. A switch carried out drops a notification's opening
    /// due at the same moment, the one held behind the same Share: the
    /// person can reach that conversation again from Chats, and
    /// `KeyReplaced` they could not (design 5.3, "An opening held with the
    /// switch"; `an_opening_due_with_the_switch_is_dropped_and_the_switch_carried_out`).
    fn replaced_now(&mut self, send: &mut impl FnMut(Crossing)) -> bool {
        use interweave_human_ui_model::ShareState;
        let Some(owed) = self.replaced_owed.as_mut() else {
            return false;
        };
        let share = self.model.share_state();
        if share.shown_running() {
            owed.behind_share = true;
            return true;
        }
        // The sheet that showed it is still up: its ending is drawn, and
        // the model lets go of it once the sheet has closed.
        if owed.behind_share
            && !owed.carried
            && owed.released.is_none()
            && matches!(
                share,
                ShareState::Made { .. } | ShareState::NotSent { .. } | ShareState::Lost { .. }
            )
        {
            return true;
        }
        let Some(mut owed) = self.replaced_owed.take() else {
            return false;
        };
        // The opening due with the switch: the one that released it, or
        // the one held behind the same Share.
        let dropped = owed
            .released
            .take()
            .or_else(|| self.model.take_opening_after_share());
        let not_carried = |side: &mut Self, dropped: Option<NotificationOpened>| {
            if let Some(opened) = dropped {
                side.model.owe_opening(opened);
            }
            false
        };
        if self
            .held_endpoint(&IdentityKey::new(owed.new.as_str()))
            .is_none()
        {
            return not_carried(self, dropped);
        }
        let carried = self.model.identities().clone();
        let old_front = self.identity.clone();
        if old_front.as_ref() != Some(&owed.new) && !self.switch(&owed.new, &mut *send) {
            return not_carried(self, dropped);
        }
        *self.model.identities_mut() = carried;
        self.show_replaced(&owed);
        // Carried over a stop, at whose start the identity the window had
        // in front was gone and the start put the new identity in front
        // itself (the condition of design 5.3's sub-bullet on the identity
        // in front leaving): `ConfirmIdentityRemoved` names it after
        // `KeyReplaced`. Where the start put another identity in front,
        // the switch was a switch as any other, and no snackbar names the
        // identity that left
        // (`a_switch_carried_over_a_stop_whose_front_left_names_it_only_where_the_start_met_the_condition`).
        if let Some((left, name)) = &owed.left_front
            && old_front.as_ref() == Some(&owed.new)
            && *left != owed.new
            && self
                .held_endpoint(&IdentityKey::new(left.as_str()))
                .is_none()
        {
            self.model
                .identities_mut()
                .removed_beside_replaced(&IdentityKey::new(left.as_str()), name);
        }
        // The model left behind names its own identity again, as after a
        // choice in the switcher.
        if let Some(old) = old_front.filter(|o| *o != owed.new)
            && let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| *e == old)
        {
            behind
                .model
                .identities_mut()
                .start(Some(IdentityKey::new(old.as_str())));
        }
        false
    }

    /// Identity-key §5.4's result on the front's identities, the new
    /// identity in front: `KeyReplaced` focused on its page, and Remove's
    /// unfinished snackbar after it where step 5 stopped after the rows'
    /// delete.
    fn show_replaced(&mut self, owed: &ReplacedOwed) {
        let ids = self.model.identities_mut();
        ids.replaced(
            &IdentityKey::new(owed.new.as_str()),
            &IdentityKey::new(owed.old.as_str()),
            owed.name.clone(),
        );
        if owed.rows_left {
            ids.replace_remove_unfinished(&IdentityKey::new(owed.old.as_str()), &owed.name);
        }
    }

    /// The replacement's switch that waits, taken by a root that puts
    /// this model side away -- a stop of the service, a window made
    /// again -- to hand it to the model side it shows next
    /// ([`Self::owe_replaced`]): never lost by the wait (contact-cards
    /// design 5.3, "A replacement that finishes while Share runs"). Taken
    /// with the identity in front now and the name it is shown by, and
    /// with the opening held behind the same Share, which the switch
    /// drops once carried out ("An opening held with the switch";
    /// `a_switch_carried_over_a_stop_is_carried_out_once_the_identities_are_known`).
    pub fn take_replaced_owed(&mut self) -> Option<ReplacedOwed> {
        let mut owed = self.replaced_owed.take()?;
        owed.carried = true;
        if owed.left_front.is_none()
            && let Some(front) = self.identity.clone()
        {
            let name = self
                .model
                .identities()
                .shown_name(&IdentityKey::new(front.as_str()))
                .unwrap_or_default();
            owed.left_front = Some((front, name));
        }
        if owed.released.is_none() {
            owed.released = self.model.take_opening_after_share();
        }
        Some(owed)
    }

    /// A replacement's switch carried from a model side put away
    /// ([`Self::take_replaced_owed`]), owed to this one: carried out at
    /// the next [`Self::take_identity_acts`], where its new identity is
    /// held, unless a share sheet here shows a Share running. A root
    /// hands it over once this side knows the identities held, or the
    /// switch would find its identity not held and be dropped.
    pub fn owe_replaced(&mut self, owed: ReplacedOwed) {
        self.replaced_owed = Some(owed);
    }

    /// The replacement's switch that waits, if one does.
    #[must_use]
    pub const fn replaced_waiting(&self) -> Option<&ReplacedOwed> {
        self.replaced_owed.as_ref()
    }

    /// `identity`'s model made new, told what every model is told, its
    /// identities' shown state kept.
    fn made_new(&mut self, identity: &EndpointId) {
        let fresh = |old: &UiModel, facts: RootFacts, add: &AddSide| {
            let mut model = UiModel::new();
            facts.tell(&mut model);
            add.tell(&mut model);
            *model.identities_mut() = old.identities().clone();
            model
        };
        if self.identity.as_ref() == Some(identity) {
            let model = fresh(&self.model, self.facts, &self.add);
            let mut made = Behind::new();
            made.model = model;
            self.exchange(&mut made);
            self.surface.model_made();
            return;
        }
        if let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| e == identity) {
            let model = fresh(&behind.model, self.facts, &self.add);
            *behind = Behind::new();
            behind.model = model;
        }
    }

    /// Whether this root carries the pages of identities behind the front
    /// by calling [`Self::page_turn`]. Until it says so, a row of Your
    /// identities opens a page only for the identity in front: one behind
    /// would be drawn from no model of its own, and what the person did
    /// on it would wait for a page turn that never comes
    /// (`a_root_that_carries_no_pages_opens_none_behind_the_front`).
    pub const fn carries_pages(&mut self, pages: bool) {
        self.pages = pages;
    }

    /// Whether the network service runs, as this root's platform sees it:
    /// a Create chosen while it does not stops before its add, and Try
    /// again asks and is not answered
    /// (`a_create_chosen_asks_no_seed_and_ends_as_the_desktop_ends_it`,
    /// `a_start_asks_the_seed_once_for_a_form_with_no_key`). A root
    /// that never says is the desktop's, whose daemon is a connection of
    /// each call and not a service.
    pub fn add_service(&mut self, runs: bool) {
        self.add.stopped = !runs;
    }

    /// A Create the hub handed back was never sent: the form goes back to
    /// not running, as `ui_model::AddForm::create_unsent` says. A root
    /// whose facade did not take the act calls this, and a stop that
    /// follows ends no add unknown
    /// (`add_unsent_puts_the_form_back_to_not_running`).
    pub fn add_unsent(&mut self) {
        if let Some(form) = self.add.form.as_mut() {
            form.create_unsent();
            self.tell_add();
        }
    }

    /// Whether the open form's photo is the choice numbered `seq`, still
    /// being prepared (`ui_model::AddForm::photo_waits`).
    #[must_use]
    pub fn add_photo_waits(&self, seq: u64) -> bool {
        self.add.form.as_ref().is_some_and(|f| f.photo_waits(seq))
    }

    /// The open add form, taken to carry into the model side made next
    /// over the same view ([`Self::carry_add`]); `None` when none is
    /// open. The acts not yet taken go with this side.
    pub fn take_add_carry(&mut self) -> Option<AddCarry> {
        let form = self.add.form.take()?;
        self.tell_add();
        Some(AddCarry {
            form,
            photo_seq: self.add.photo_seq,
        })
    }

    /// Carry an open form from the model side before this one, the
    /// network service now running or not (`runs`): the form stays as it
    /// was -- fields, photo, line, focus -- and is told what changed under
    /// it (`ui_model::AddForm::service_stopped`, `service_started`). At a
    /// start a form that asks the seed asks it once, as Try again does
    /// (`a_start_asks_the_seed_once_for_a_form_with_no_key`). A root that
    /// cannot add drops it.
    pub fn carry_add(&mut self, carry: AddCarry, runs: bool) {
        if !self.add.adds {
            return;
        }
        let AddCarry {
            mut form,
            photo_seq,
        } = carry;
        self.add.photo_seq = self.add.photo_seq.max(photo_seq);
        self.add.stopped = !runs;
        // A Create running when a start replaces the facade has no
        // facade to answer it either.
        if runs && form.running() {
            form.service_stopped();
        }
        if runs {
            // Every carried form tells the roster it is open, whether or
            // not it asks the seed: the roster made at this start adopts
            // a form for a key it can read or a photo, and a form it did
            // not adopt, a keyed one whose Create ended before its add
            // included, would be told `NotStarted` at each Create
            // (`a_parked_form_whose_key_is_gone_is_not_adopted`,
            // `a_start_tells_the_roster_every_carried_form_is_open`).
            let _ = form.service_started();
            if !form.closed() {
                self.add.out.push(AddAct::Opened);
            }
        } else {
            form.service_stopped();
        }
        self.add.form = Some(form);
        self.tell_add();
    }

    /// What the person did on the add form since the last call, and what
    /// the list's acts asked: the acts for the facade side
    /// ([`crate::Roster::add`]), in the person's order
    /// (`the_forms_acts_reach_the_facade_in_the_persons_order`). Create
    /// goes once the form's own rules let it, carrying the form's card;
    /// Try again is the form opened again, which asks the seed once more;
    /// a leaving goes once it no longer asks. A root that cannot add takes
    /// nothing.
    pub fn take_add_acts(&mut self) -> Vec<AddAct> {
        let intents = self.surface.take_add_intents();
        if !self.add.adds {
            return Vec::new();
        }
        let mut changed = false;
        for intent in intents {
            let Some(form) = self.add.form.as_mut() else {
                break;
            };
            changed = true;
            let mut left = false;
            match intent {
                AddIntent::Edited { name, surname } => {
                    let photo = form.values().photo;
                    form.edit(AddValues {
                        name,
                        surname,
                        photo,
                    });
                }
                AddIntent::Focused(at) => form.focused(at),
                AddIntent::ChoosePhoto(chosen) => {
                    if let Some(seq) = form.photo_chosen() {
                        self.add.photo_seq = seq;
                        self.add.out.push(AddAct::PreparePhoto { chosen, seq });
                    }
                }
                AddIntent::RemovePhoto => {
                    form.photo_removed();
                }
                AddIntent::Create if self.add.stopped => {
                    form.create_unreached();
                }
                AddIntent::Create => {
                    if form.create_checked() {
                        let (name, surname, photo) = form.card();
                        self.add.out.push(AddAct::Create {
                            name,
                            surname,
                            photo,
                        });
                    }
                }
                AddIntent::TryAgain => {
                    if form.try_again() {
                        if self.add.stopped {
                            // Asked, and no connection opens: not
                            // answered, the line stays and focus with it
                            // (F27).
                            form.seed_told(false);
                        } else {
                            self.add.out.push(AddAct::Opened);
                        }
                    }
                }
                AddIntent::Leave => left = form.ask_leave() == Leave::Go,
                AddIntent::Discard(close) => left = form.discard_answered(close),
            }
            if left {
                self.add.form = None;
                self.add.out.push(AddAct::Left);
            }
        }
        if changed {
            self.tell_add();
        }
        std::mem::take(&mut self.add.out)
    }

    /// What became of an add act or a settle, for the form and the list
    /// to show. A told for a form already left, or closed at
    /// Done, changes nothing (`a_told_for_a_form_already_left_changes_nothing`);
    /// Done closes the form, and Your identities opens on the new row
    /// once the held list names it
    /// (`done_opens_the_list_and_focuses_the_new_row_once_the_held_list_names_it`),
    /// or at once when its identity could not be held yet (Q-U5).
    pub fn add_told(&mut self, told: AddTold) {
        if told == AddTold::Offered {
            self.add.seeded = true;
        }
        // Done's identity could not be held yet: the list opens now, its
        // title focused, and the row comes when it is held (Q-U5).
        if let AddTold::NotHeld(id) | AddTold::NotHeldUntilRestart(id) = &told
            && let Some(done) = self
                .add
                .done
                .take_if(|done| done.key.as_str() == id.as_str())
        {
            self.apply_done(&done);
            return;
        }
        let Some(form) = self.add.form.as_mut() else {
            return;
        };
        let mut done = None;
        match told {
            AddTold::Offered => form.seed_told(true),
            // A Create refused for the seed began no add: the form stops
            // running and its seed follows the roster's
            // (`a_create_told_the_seed_is_not_answered_is_not_running`).
            // Of the seed's answers only these two end a running Create:
            // `WaitsSeed`/`NoSeed` also answer an `Opened` or a poll, and
            // one of those landing after the Create was sent must not end
            // the add the roster then starts
            // (`a_stale_seed_told_does_not_end_a_running_create`).
            AddTold::CreateNoSeed => form.create_refused_for_seed(false),
            AddTold::CreateWaitsSeed => form.create_refused_for_seed(true),
            AddTold::NoSeed => form.seed_told(false),
            // Nothing was made, written or sent.
            AddTold::OutOfBounds | AddTold::NotStarted => {
                form.ended(AddEnding::Failed);
            }
            AddTold::Ended { outcome, card } => done = form.ended(ending(outcome, card)),
            AddTold::PhotoPrepared { seq, photo } => {
                form.photo_prepared(seq, photo.map(|p| (p.bytes, p.shown)));
            }
            AddTold::WaitsSeed
            | AddTold::Held(_)
            | AddTold::NotHeld(_)
            | AddTold::NotHeldUntilRestart(_) => {}
        }
        if let Some(done) = done {
            self.add.form = None;
            self.add.done = Some(done);
            self.done_if_held();
        }
        self.tell_add();
    }

    /// Done's identity is named by the held list: Your identities opens
    /// on its row in every model.
    fn done_if_held(&mut self) {
        let held = self.add.done.as_ref().is_some_and(|done| {
            self.model
                .identities()
                .held()
                .iter()
                .any(|h| h.key == done.key)
        });
        if held && let Some(done) = self.add.done.take() {
            self.apply_done(&done);
        }
    }

    /// Done, shown: in every model, so a switch shows the list's state as
    /// it was.
    fn apply_done(&mut self, done: &AddDone) {
        let models = std::iter::once(&mut self.model)
            .chain(self.behind.iter_mut().map(|(_, b)| &mut b.model));
        for model in models {
            let identities = model.identities_mut();
            identities.added(&done.key, done.kept.clone());
            if let Some(said) = &done.snackbar {
                identities.confirm_added(said.clone());
            }
        }
    }

    /// The identity in front, once named ([`Self::hold`]).
    #[must_use]
    pub const fn front(&self) -> Option<&EndpointId> {
        self.identity.as_ref()
    }

    /// An identity's model: the one in front, or one behind it.
    #[must_use]
    pub fn model_of(&self, identity: &EndpointId) -> Option<&UiModel> {
        if self.identity.as_ref() == Some(identity) {
            return Some(&self.model);
        }
        self.behind
            .iter()
            .find(|(e, _)| e == identity)
            .map(|(_, b)| &b.model)
    }

    /// Exchange the front's model with `behind`'s, every per-identity
    /// field of it. The destructuring is whole, so a field added to
    /// [`Behind`] does not build until it is exchanged here.
    fn exchange(&mut self, behind: &mut Behind) {
        let Behind {
            model,
            in_flight,
            hidden_unread,
            hidden_other,
            set_aside,
            kept,
            reads_owed,
        } = behind;
        std::mem::swap(&mut self.model, model);
        std::mem::swap(&mut self.in_flight, in_flight);
        std::mem::swap(&mut self.hidden_unread, hidden_unread);
        std::mem::swap(&mut self.hidden_other, hidden_other);
        std::mem::swap(&mut self.set_aside, set_aside);
        std::mem::swap(&mut self.kept, kept);
        std::mem::swap(&mut self.reads_owed, reads_owed);
    }

    /// Apply what the facade side did as `identity`: to the front's model
    /// as [`Self::apply`] does, or to the model of an identity behind it,
    /// which draws nothing until that identity is in front. False when
    /// `identity` is not held, or the model side was never named: nothing
    /// was applied.
    pub fn apply_as(&mut self, identity: &EndpointId, update: Update) -> bool {
        if self.identity.as_ref() == Some(identity) {
            self.apply(update);
            return true;
        }
        let Some(i) = self.behind.iter().position(|(e, _)| e == identity) else {
            return false;
        };
        let (named, mut behind) = self.behind.remove(i);
        let started = matches!(update, Update::Started(_));
        // The update is applied as the front's would be, then the models
        // go back: applying touches neither the surface nor the opener.
        self.exchange(&mut behind);
        self.apply(update);
        self.exchange(&mut behind);
        self.behind.insert(i, (named, behind));
        // A start folds the migration notice into the facts and tells
        // every model; the front's model was out of the list while it
        // applied, so it is told now.
        if started {
            self.tell_all();
        }
        true
    }

    /// Bring `to` in front, the model side's half of a switch, in its
    /// order (ruling of 2026-11-25): what the person did under the old
    /// front that its model has not yet asked is drained into commands
    /// and sent as the old front's; the old front's switch snackbar
    /// closes; the surface is told, and what it closes for the switch is
    /// closed in the old front's model, sent as the old front's; the
    /// models change places; and the
    /// switch is sent, naming `to`. Everything goes through `send`, in
    /// that order, so a facade that carries out what it is sent in order
    /// runs the old front's commands before its own swap
    /// (`a_switch_drains_sends_closes_tells_then_names_the_new_front`).
    /// False, and nothing done, when `to` is in front, is not held, or
    /// the model side was never named.
    pub fn switch(&mut self, to: &EndpointId, mut send: impl FnMut(Crossing)) -> bool {
        let Some(old) = self.identity.clone() else {
            return false;
        };
        let Some(i) = self.behind.iter().position(|(e, _)| e == to) else {
            return false;
        };
        for command in self.turn() {
            send(Crossing::Command {
                identity: old.clone(),
                command,
            });
        }
        if let Some(id) = self.model.identities().switch_snackbar().map(|s| s.id) {
            self.model
                .identities_mut()
                .act(IdentityIntent::SnackbarClosed(id), false);
        }
        // The pages the surface closes for the switch close in the old
        // front's model too, as any other way off them closes them, and
        // what that asks is sent as the old front's
        // (`a_switch_applies_what_the_surface_hands_back_to_the_old_model`).
        let mut leaving = Vec::new();
        for event in self.surface.front_changed(&old, to, &self.model) {
            let _ = self.take_event(event, &mut leaving);
        }
        for command in leaving {
            send(Crossing::Command {
                identity: old.clone(),
                command,
            });
        }
        let (_, mut behind) = self.behind.remove(i);
        self.exchange(&mut behind);
        self.behind.insert(i, (old, behind));
        self.identity = Some(to.clone());
        send(Crossing::Front(to.clone()));
        true
    }

    /// A notification was opened after the unlock, at `now` (ms)
    /// (identities §9): the model decides what it is
    /// ([`interweave_human_ui_model::Identities::open_notification`]) on
    /// a copy of the front's identities, as an act on the switch is
    /// decided, and this carries it out. Over an unsaved card edit every
    /// notification is held and asked first, so none of what follows is
    /// carried out until Close without saving answers it
    /// (`a_notification_that_switches_nothing_is_held_over_an_unsaved_edit`).
    /// While the share sheet's Share runs every notification is held too,
    /// with nothing asked, until the Share ends: carried out then if its
    /// row was made or the sheet closed before it answered, dropped if
    /// nothing was sent (contact-cards design 5.3).
    /// The notification of another
    /// identity brings that identity in front through [`Self::switch`]
    /// with the transition under way, so the old front's drain, the
    /// surface's call and the crossing are the switch's own; one with no
    /// one identity and news in two or more opens the switcher over the
    /// identity in front, switching nothing, through
    /// [`Surface::show_chats`]; the rest show the identity in front's
    /// Chats through [`Surface::show_front_chats`]: a page the person was
    /// on closes, and a conversation beside the list stays. False, and
    /// nothing done, while the model side has no identity named (the
    /// caller keeps the open until it has).
    ///
    /// The transition ends in [`Self::opening_turn`].
    pub fn open_notification(
        &mut self,
        opened: NotificationOpened,
        now: u64,
        mut send: impl FnMut(Crossing),
    ) -> bool {
        let Some(old) = self.identity.clone() else {
            return false;
        };
        // While the share sheet's Share runs the opening waits for its
        // ending, with nothing asked and nothing changed: carried out by
        // `take_identity_acts` once the row is made or the answer lost,
        // dropped once nothing was sent (contact-cards design 5.3, "A
        // notification opened while Share runs";
        // `a_notification_opened_while_a_share_runs_waits_for_its_ending`).
        let opened = match self.model.hold_opening_while_sharing(opened) {
            Ok(()) => return true,
            Err(opened) => opened,
        };
        // A replacement's switch that waits for the sheet of a Share that
        // sent nothing to close: this opening would close the sheet, and
        // the close releases the switch at the same moment, so the opening
        // is dropped and the switch carried out at the next take, which
        // closes the sheet (design 5.3, "An opening held with the switch";
        // `an_opening_while_the_switch_waits_for_the_sheet_is_dropped_for_it`).
        // One carried over a stop or from a window before this one waited
        // behind a Share too, or it would not have waited to be carried,
        // and it waits now for the service or for this side to know its
        // identities: an opening made meanwhile is dropped for it in the
        // same way
        // (`a_switch_carried_over_a_stop_is_carried_out_once_the_identities_are_known`).
        if let Some(owed) = self.replaced_owed.as_mut().filter(|o| o.behind_share) {
            owed.released = Some(opened);
            return true;
        }
        let mut decided = self.model.identities().clone();
        let outcome = decided.open_notification(opened, self.surface.unsaved_edit(), now);
        self.carry_opening(outcome, decided, &old, &mut send);
        true
    }

    /// Carry out what the model decided of a notification's opening, on
    /// `decided`, the copy it was decided on, and `old`, the identity in
    /// front when it was asked: at the open itself
    /// ([`Self::open_notification`]) or, held behind
    /// `CardDiscardChanges`, when Close without saving answers it
    /// ([`Self::identity_act`]).
    fn carry_opening(
        &mut self,
        outcome: FrontOutcome,
        mut decided: Identities,
        old: &EndpointId,
        send: &mut impl FnMut(Crossing),
    ) {
        match outcome {
            FrontOutcome::Opening(transition) => {
                self.model.identities_mut().discard_cancelled();
                let switched_in = self
                    .held_endpoint(&transition.to)
                    .is_some_and(|to| self.switch(&to, &mut *send));
                if !switched_in {
                    // Held by the list and with no model here: as a
                    // choice of such a row, nothing switches.
                    return;
                }
                *self.model.identities_mut() = decided;
                if let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| e == old) {
                    behind
                        .model
                        .identities_mut()
                        .start(Some(IdentityKey::new(old.as_str())));
                }
            }
            FrontOutcome::OpenSwitcher => {
                decided.act(IdentityIntent::OpenSwitcher, false);
                *self.model.identities_mut() = decided;
                // The switcher is over Chats, whatever page was up.
                self.surface.show_chats();
            }
            FrontOutcome::ShowChats => {
                *self.model.identities_mut() = decided;
                self.surface.show_front_chats();
            }
            _ => *self.model.identities_mut() = decided,
        }
    }

    /// Time passed to `now` (ms) for a notification's transition: the
    /// new front's Chats is its model, ready as the switch is made, so
    /// the transition leaves once it has been held its time. Answers when
    /// it next ends, for the root's timer, or `None` with no transition
    /// ([`interweave_human_ui_model::Identities::next_change`]).
    pub fn opening_turn(&mut self, now: u64) -> Option<u64> {
        let ids = self.model.identities_mut();
        if !ids.is_opening() {
            return None;
        }
        // The switch is complete in `ids` once it leaves; what it says
        // of it (`Switched`) the switch itself already did here.
        let _ = ids.opening_ready(now);
        ids.next_change(now)
    }

    /// Onboarding's Connect is owed (add-a-peer §5.1): a new or restored
    /// identity's first start, or a later one whose earlier start left it
    /// undecided. Said before the session's first reads answer; the root
    /// opens it, or settles it through [`Opener::connect_settled`], or
    /// leaves it owed for the next start when a read failed.
    pub fn connect_owed(&mut self) {
        self.model.connect_owed();
    }

    /// This start gives an owed Connect up -- the 10 s bound passed, or
    /// at a launch the person opened something from Chats first
    /// (add-a-peer §5.1) -- and the surface draws it at once: the trace
    /// says `connect=deferred` and a driver waits on it, and no turn may
    /// follow to draw it. True when Connect was still owed.
    pub fn connect_defer(&mut self) -> bool {
        let deferred = self.model.connect_defer();
        if deferred {
            self.surface.render(&self.model);
        }
        deferred
    }

    /// Whether a transport daemon serves the profile, as the root sees
    /// it: the facade cannot tell a missing daemon from any other failed
    /// open, the root can.
    pub fn daemon_seen(&mut self, present: Option<bool>) {
        self.facts.daemon = present;
        self.tell_all();
    }

    /// The service stopped under the models, which a root keeps showing
    /// -- their rows, their open conversation, their drafts -- while the
    /// start that follows is refused for the person (unlock note §11).
    /// What a kept model must not do is what review F3 found in one: read
    /// Ready, and hold a command in flight no facade will answer. So in
    /// every identity held, in front or behind (the service is the
    /// profile's, not one identity's), every command in flight fails as
    /// [`Self::fail_in_flight`] fails it -- a Share as
    /// [`Failure::AnswerLost`], any other as [`Failure::ServiceStopped`]
    /// -- and the session reads as a fresh
    /// model's with no service: not running. Counts and kept state are
    /// left as they are, as the front's always were
    /// (`a_stop_reaches_the_identity_behind_as_it_does_the_front`).
    pub fn stopped(&mut self) {
        self.fail_in_flight();
        self.sessions_not_running();
        self.daemon_seen(Some(false));
    }

    /// What [`Self::stopped`] does to commands alone: in every identity
    /// held, in front or behind, each command in flight fails -- a Share
    /// as [`Failure::AnswerLost`], since a facade took it and its row may
    /// be made (`stop_front`), any other as
    /// [`Failure::ServiceStopped`] -- and each Leave sent and not told ends
    /// failed. No session notice and no daemon flag changes: a root whose
    /// facade is gone for a reason that says nothing of the daemon (the
    /// desktop's thread ended) frees what waits, and claims nothing about
    /// the daemon (`fail_in_flight_ends_commands_and_leaves_the_session_as_it_was`).
    pub fn fail_in_flight(&mut self) {
        self.stop_front();
        // Each identity behind is brought in front of its own fields for
        // the stop, as `apply_as` does, so one routine serves both.
        let mut behind = std::mem::take(&mut self.behind);
        for (_, held) in &mut behind {
            self.exchange(held);
            self.stop_front();
            self.exchange(held);
        }
        self.behind = behind;
        self.leaves_failed();
    }

    /// Draw the model now. For a root that changed it after its turn's
    /// render (a command it failed) and has no further turn to draw it.
    pub fn redraw(&mut self) {
        self.surface.render(&self.model);
    }

    /// Every identity's session read as a fresh model's with no service:
    /// re-opening, said as "not running" while nothing serves the profile.
    fn sessions_not_running(&mut self) {
        self.model
            .client_event(ClientEvent::Session(SessionState::Reconnecting {
                attempt: 0,
                next_at: 0,
            }));
        let mut behind = std::mem::take(&mut self.behind);
        for (_, held) in &mut behind {
            held.model
                .client_event(ClientEvent::Session(SessionState::Reconnecting {
                    attempt: 0,
                    next_at: 0,
                }));
        }
        self.behind = behind;
    }

    /// The failing of [`Self::fail_in_flight`] for the model held in the
    /// front's fields: its commands in flight failed. A command in flight
    /// was handed to the root, which fails one no facade took before this
    /// runs (desktop's `end_what_waits`, Android's `ViewSide::refused`), so
    /// what is left was taken and its answer lost: a Share among them may
    /// have made its row, which is written in one transaction, and is told
    /// [`Failure::AnswerLost`], never as a Share that sent nothing
    /// (`a_share_in_flight_at_a_stop_closes_the_sheet_and_says_nothing`).
    fn stop_front(&mut self) {
        let in_flight: Vec<InFlight> = self.in_flight.drain().collect();
        for waiting in in_flight {
            match waiting {
                InFlight::Other(
                    command @ (Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_)),
                ) => self.apply(Update::Failed {
                    command,
                    why: Failure::AnswerLost,
                }),
                InFlight::Other(command) => self.apply(Update::Failed {
                    command,
                    why: Failure::ServiceStopped,
                }),
                // Its text is the store's or the composer's already: only
                // the claim that one send waits goes.
                InFlight::Send(key) => self.problem(Problem::Command {
                    command: Command::Send {
                        key,
                        draft: String::new(),
                    },
                    why: Failure::ServiceStopped,
                }),
            }
        }
    }

    /// Every draft holding text ([`UiModel::drafts`]) of every identity
    /// held, in front or behind, each named by its identity, for the side
    /// a new runtime's start makes. The front's come first. Before the
    /// held identities are named ([`Self::hold`]) the front has no
    /// identity to name its drafts by, and there are none to give.
    #[must_use]
    pub fn held_drafts(&self) -> Vec<(EndpointId, ConversationKey, String)> {
        let front = self.identity.iter().map(|e| (e, &self.model));
        let behind = self.behind.iter().map(|(e, b)| (e, &b.model));
        front
            .chain(behind)
            .flat_map(|(identity, model)| {
                model
                    .drafts()
                    .into_iter()
                    .map(|(key, draft)| (identity.clone(), key, draft))
            })
            .collect()
    }

    /// Carry `drafts` over from the side before this one, each into the
    /// model of the identity it was written as: what is written waits
    /// across a restart (unlock note §11, A17). A draft of an identity
    /// this side does not hold is dropped, there being no model to hold
    /// it; later drafts of one conversation win.
    pub fn carry_held_drafts(&mut self, drafts: Vec<(EndpointId, ConversationKey, String)>) {
        for (identity, key, draft) in drafts {
            if self.identity.as_ref() == Some(&identity) {
                self.model.draft_changed(key, draft);
            } else if let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| *e == identity) {
                behind.model.draft_changed(key, draft);
            }
        }
    }

    /// Every channel each identity held, in front or behind, still tells
    /// as left ([`UiModel::channels_left`]), each named by its identity,
    /// the oldest Leave of each first, for the side made in this one's
    /// place in the same process: a stop and a start of the service end
    /// nothing of the telling (STATE.md, "An identity's joined channels",
    /// A 2026-12-07). Before the held identities are named there are none
    /// to give, as for [`Self::held_drafts`].
    #[must_use]
    pub fn held_left(&self) -> Vec<(EndpointId, ChannelId)> {
        let front = self.identity.iter().map(|e| (e, &self.model));
        let behind = self.behind.iter().map(|(e, b)| (e, &b.model));
        front
            .chain(behind)
            .flat_map(|(identity, model)| {
                model
                    .channels_left()
                    .into_iter()
                    .map(|channel| (identity.clone(), channel))
            })
            .collect()
    }

    /// Carry `left` over from the side before this one, each channel into
    /// the model of the identity that left it, in the order given: what
    /// one identity left is never told as another's. A channel of an
    /// identity this side does not hold is dropped
    /// (`left_channels_carry_over_into_the_model_of_each_identity`).
    pub fn carry_held_left(&mut self, left: Vec<(EndpointId, ChannelId)>) {
        let mut by_identity: Vec<(EndpointId, Vec<ChannelId>)> = Vec::new();
        for (identity, channel) in left {
            match by_identity.iter_mut().find(|(e, _)| *e == identity) {
                Some((_, channels)) => channels.push(channel),
                None => by_identity.push((identity, vec![channel])),
            }
        }
        for (identity, channels) in by_identity {
            if self.identity.as_ref() == Some(&identity) {
                self.model.carry_channels_left(channels);
            } else if let Some((_, behind)) = self.behind.iter_mut().find(|(e, _)| *e == identity) {
                behind.model.carry_channels_left(channels);
            }
        }
    }

    /// The notification's opening held behind a Share whose sheet has gone
    /// -- its row made, its answer lost at a stop, or the identity in
    /// front leaving the held list before it answered -- once, to be
    /// carried out as if opened now. A root that puts this model side
    /// away at a stop takes it here, so the opening waits where every
    /// opening of a stopped window waits (android-platform's `ViewSide`).
    pub fn take_opening_owed(&mut self) -> Option<NotificationOpened> {
        self.model.take_opening_after_share()
    }

    /// `identity`'s Share, `command`, runs in a facade that took it from
    /// a window before this one: told to that identity's model, in front
    /// or behind, which runs it unshown until a sheet over its
    /// conversation shows it (`UiModel::share_carried`; contact-cards
    /// design 5.3, "One Share at a time in an identity": the model of the
    /// new window knows each identity's running Share). It is counted in
    /// flight as a Share this model sent is, so its answer ends it and a
    /// stop ends it as one whose answer was lost. False, and nothing
    /// changed, for a command that is no Share, or an identity not held
    /// (`a_share_told_running_is_the_models_one_share_and_its_answer_ends_it`).
    pub fn share_running_told(&mut self, identity: &EndpointId, command: &Command) -> bool {
        let (Command::ShareCard(key) | Command::ShareCardWithoutPhoto(key)) = command else {
            return false;
        };
        let without_photo = matches!(command, Command::ShareCardWithoutPhoto(_));
        let tell = |side: &mut Self| {
            side.model.share_carried(key, without_photo);
            if side.model.share_state().running_in(key) {
                side.in_flight.insert(InFlight::of(command));
            }
        };
        if self.identity.as_ref() == Some(identity) {
            tell(self);
            return true;
        }
        let Some(i) = self.behind.iter().position(|(e, _)| e == identity) else {
            return false;
        };
        let (named, mut behind) = self.behind.remove(i);
        self.exchange(&mut behind);
        tell(self);
        self.exchange(&mut behind);
        self.behind.insert(i, (named, behind));
        true
    }

    /// This model is shown again over its surface, after another was:
    /// what the surface reported to that one is reported again, as to a
    /// model made new ([`Surface::model_made`]).
    pub fn remade(&mut self) {
        self.surface.model_made();
    }

    /// Replies name what was sent to a peer with no endpoint named, for a
    /// root that prints ids rather than drawing the line
    /// ([`UiModel::name_replies_to_default_sends`]).
    pub fn name_replies_to_default_sends(&mut self) {
        self.model.name_replies_to_default_sends();
    }

    /// Whether the platform gives this app network access, as the root
    /// sees it ([`UiModel::network_access`]).
    pub fn network_access(&mut self, allowed: bool) {
        self.facts.network_allowed = allowed;
        self.tell_all();
    }

    /// Whether nothing can run until the person authenticates, as the
    /// root learns it from the platform.
    pub fn authentication_needed(&mut self, needed: bool) {
        self.facts.authentication_needed = needed;
        self.tell_all();
    }

    /// Whether the last start was refused with the profile in use after
    /// the bound, and whether a start for its notice runs, as the root
    /// learns it from the platform.
    pub fn start_busy(&mut self, busy: Option<StartBusy>) {
        self.facts.start_busy = busy;
        self.tell_all();
    }

    /// Whether the last start compared with C4's `PeerId` and was refused
    /// after the bound, or before it from a held R2, R3 or R4 that opened
    /// Chats in its place, and whether a start for its notice runs, as the
    /// root learns it from the platform ([`UiModel::start_refused`]).
    pub fn start_refused(&mut self, refused: Option<StartBusy>) {
        self.facts.start_refused = refused;
        self.tell_all();
    }

    /// The person pressed the migration notice's OK earlier in this
    /// process, through a model side made before this one: a root that
    /// makes its model side again (Android's, at an Activity made again
    /// or a link reattached) tells it so, and no later start brings the
    /// notice back, though the facade that carries OK's command out may
    /// still read the row (design 2026-11-19-stage22-migration-notice.md
    /// section 5; `a_model_told_of_an_earlier_ok_shows_no_notice_from_a_later_start`).
    /// Sends no command: the earlier OK's model sent it.
    pub fn migrated_acknowledged(&mut self) {
        self.facts.migrated = self.facts.migrated.acknowledged();
        self.tell_all();
    }

    /// The unlock note's facts as the platform says them, the count of
    /// the start they are from, and whether its P-up line was seen.
    pub fn unlock_facts(&mut self, facts: Option<UnlockFacts>, start: u64, seen: bool) {
        self.facts.unlock = facts;
        self.facts.unlock_start = start;
        self.facts.unlock_seen = seen;
        self.tell_all();
    }

    /// What did not happen since the last call, oldest first.
    pub fn take_problems(&mut self) -> Vec<Problem> {
        self.problems.drain(..).collect()
    }

    /// How many problems were dropped past [`PROBLEM_CAP`].
    #[must_use]
    pub const fn problems_dropped(&self) -> u64 {
        self.problems_dropped
    }

    /// How many stored rows are held in the store and never shown: those
    /// the last listings could not decode for display, and the unread cards
    /// a page set aside as corrupt this process
    /// (`a_card_set_aside_moves_once_out_of_the_count_and_into_the_hidden_rows`,
    /// `tests/window.rs`). The root says so.
    #[must_use]
    pub const fn hidden_rows(&self) -> usize {
        self.hidden_unread + self.hidden_other + self.set_aside.len()
    }

    /// How many kept rows of a kind this build shows the store held at
    /// the windowed start or the last relist, whichever came last: a Keep
    /// or an Unkeep since is not in it; 0 before a windowed start.
    #[must_use]
    pub const fn kept_rows(&self) -> usize {
        self.kept
    }

    /// The store at a windowed start, applied.
    fn started(&mut self, start: crate::protocol::Start) {
        let crate::protocol::Start {
            pending,
            summaries,
            counted_through,
            undecodable_unread,
            undecodable_other,
            set_aside,
            kept,
            contacts,
            identity,
            migrated,
            migrated_unread,
            channels,
            cards_shared,
        } = start;
        if let Some(why) = migrated_unread
            && !self.migrated_unread_said
        {
            self.migrated_unread_said = true;
            self.problem(Problem::MigratedNotRead(why));
        }
        self.facts.migrated = self.facts.migrated.found(migrated);
        self.tell_all();
        self.model.started(pending, summaries, counted_through);
        self.model
            .channels_listed(channels.joined, channels.configured);
        self.model.channels_refused(channels.refused);
        self.hidden_unread = undecodable_unread;
        self.hidden_other = undecodable_other;
        // What the facade holds as set aside is the session's, however
        // many models were made over it.
        self.set_aside = set_aside;
        self.set_aside.truncate(crate::facade::TOLD_SET_ASIDE_CAP);
        self.reapply_set_aside();
        self.kept = kept;
        self.model.contacts_directory(contacts.map_err(|_| ()));
        if let Some(identity) = identity {
            self.model.identity_shown(identity);
        }
        for (key, at) in cards_shared {
            self.model.card_shared(key, at);
        }
    }

    fn problem(&mut self, problem: Problem) {
        self.problems.push_back(problem);
        while self.problems.len() > PROBLEM_CAP {
            self.problems.pop_front();
            self.problems_dropped += 1;
        }
    }

    /// The model.
    #[must_use]
    pub const fn model(&self) -> &UiModel {
        &self.model
    }

    /// The surface.
    #[must_use]
    pub const fn surface(&self) -> &S {
        &self.surface
    }

    /// The surface, to drive the platform's half of it (window focus).
    pub const fn surface_mut(&mut self) -> &mut S {
        &mut self.surface
    }

    /// Take the session's set-aside cards off the counts again: a start or
    /// a relist has just replaced the counts with the store's, which holds
    /// each of them as a card, and `hidden_unread` with the store's
    /// undecodable rows. A conversation not listed has no count to lower
    /// ([`UiModel::card_set_aside`]); the row is counted among the rows not
    /// shown through [`Self::hidden_rows`] either way.
    fn reapply_set_aside(&mut self) {
        for (conversation, row) in &self.set_aside {
            self.model.card_set_aside(conversation, *row);
        }
    }

    /// Apply what the facade side did.
    pub fn apply(&mut self, update: Update) {
        self.apply_update(update);
        // Chats ends with the count of rows the app cannot show (design
        // section 6.1), in either mode.
        self.model.set_rows_not_shown(self.hidden_rows());
    }

    /// A contact's change, its Undo and what became of it: the snackbar
    /// and focus of the card pages.
    fn contact_update(&mut self, update: Update) {
        match update {
            Update::ContactChanged {
                contact_id,
                change,
                hold,
            } => self.model.contact_changed(contact_id, change, hold),
            Update::RouteRemoved {
                contact_id,
                peer,
                endpoint,
                hold,
            } => self.model.route_removed(contact_id, peer, endpoint, hold),
            Update::RouteMoved {
                source,
                target,
                peer,
                endpoint,
                hold,
                ..
            } => self
                .model
                .route_moved(source, &target, peer, endpoint, hold),
            Update::RouteNotMoved {
                source,
                peer,
                endpoint,
            } => self.model.route_not_moved(&source, &peer, &endpoint),
            Update::ContactRestored { contact_id, change } => {
                self.model.contact_restored(&contact_id, change);
            }
            Update::ContactUndoWithdrawn(hold) => self.model.contact_undo_withdrawn(hold),
            _ => {}
        }
    }

    /// The store's answer to one of the model's own reads
    /// ([`WindowCommand`]): a page, a reply's target, a conversation's
    /// newest row, the contacts or a photo.
    fn window_answer(&mut self, update: Update) {
        match update {
            Update::Page(rows) => self.model.page_arrived(*rows),
            Update::ReplyTarget { ask, stored } => self.model.reply_target_answered(&ask, stored),
            Update::Newest { ask, newest } => self.model.newest_read(&ask, newest),
            Update::ContactDirectory(answer) => {
                self.model.contacts_directory(answer.map_err(|_| ()));
            }
            Update::ContactPhoto {
                contact_id,
                photo_at,
                photo,
            } => self.model.photo_arrived(&contact_id, photo_at, photo),
            _ => {}
        }
    }

    /// A Save of the own card ended: `Done` (`why` `None`) only once the
    /// store wrote it (`FacadeSide`'s `own_saves_due`), what the editor
    /// closes on; `Failed`, the editor keeps what it held and the line
    /// above Save says why (contact-cards design 5.2). Any other command
    /// changes nothing here.
    fn own_save_told(&mut self, command: &Command, why: Option<Failure>) {
        if !matches!(command, Command::SetOwnCard { .. }) {
            return;
        }
        self.model.own_save_ended(match why {
            None => OwnSaveEnd::Written,
            Some(Failure::PhotoUnusable) => OwnSaveEnd::PhotoUnusable,
            Some(Failure::PhotoNotReady) => OwnSaveEnd::PhotoNotReady,
            Some(_) => OwnSaveEnd::NotWritten,
        });
    }

    /// A Share ended: `Done` (`why` `None`) only once its row is made
    /// (`FacadeSide`'s `share_asks_due`), what the sheet closes on;
    /// [`Failure::AnswerLost`], a stop took its answer and the store says
    /// whether its row was made, so the sheet says neither; any other
    /// `Failed`, nothing was sent -- [`Failure::ServiceStopped`] included,
    /// which a root tells of a Share no facade ever took -- and the sheet
    /// says so (contact-cards design 5.3). Any other command changes
    /// nothing here, and neither does the answer to a Share of a
    /// conversation other than the one whose Share runs: the identity's
    /// one Share is ended only by its own answer (design 5.3, "the running
    /// Share ends as it would have ended without this sheet";
    /// `an_answer_ends_only_the_share_of_its_own_conversation`).
    fn share_told(&mut self, command: &Command, why: Option<Failure>) {
        let (Command::ShareCard(key) | Command::ShareCardWithoutPhoto(key)) = command else {
            return;
        };
        if !self.model.share_state().running_in(key) {
            return;
        }
        match why {
            None => self.model.share_ended(true),
            Some(Failure::AnswerLost) => self.model.share_lost(),
            Some(_) => self.model.share_ended(false),
        }
    }

    fn apply_update(&mut self, update: Update) {
        match update {
            Update::Started(start) => self.started(*start),
            update @ (Update::Page(_)
            | Update::ReplyTarget { .. }
            | Update::Newest { .. }
            | Update::ContactDirectory(_)
            | Update::ContactPhoto { .. }) => self.window_answer(update),
            Update::SummariesListed {
                summaries,
                counted_through,
                undecodable,
                kept,
            } => {
                self.model.summaries_listed(summaries, counted_through);
                self.reapply_set_aside();
                // A relist counts the unread rows it cannot show: their
                // count is replaced, the start's count of the others stands.
                self.hidden_unread = undecodable;
                self.kept = kept;
            }
            Update::UnreadNotListed(why) => self.problem(Problem::UnreadNotListed(why)),
            Update::CardSetAside { conversation, row } => {
                let held = self.set_aside.iter().any(|(_, r)| *r == row);
                if !held && self.set_aside.len() < crate::facade::TOLD_SET_ASIDE_CAP {
                    self.model.card_set_aside(&conversation, row);
                    self.set_aside.push((conversation, row));
                }
            }
            Update::Received(received) => self.model.received(received),
            // Committed by the drain: new to the counts unless they hold
            // it already.
            Update::ReceivedCard(proposal) => self.model.card_arrived(*proposal),
            Update::ProposalJudged(proposal) => self.model.card_judged(*proposal),
            Update::CardResolved { row, outcome } => self.model.card_resolved(row, outcome),
            Update::ProposalRestored(proposal) => self.model.card_restored(*proposal),
            Update::ProposalNotRestored(row) => self.model.card_not_restored(row),
            Update::CardsNotRead(why) => self.problem(Problem::CardsNotRead(why)),
            Update::ShareNotRecorded(why) => self.problem(Problem::ShareNotRecorded(why)),
            update @ (Update::ContactChanged { .. }
            | Update::RouteRemoved { .. }
            | Update::RouteMoved { .. }
            | Update::RouteNotMoved { .. }
            | Update::ContactRestored { .. }
            | Update::ContactUndoWithdrawn(_)) => self.contact_update(update),
            Update::CardUndosWithdrawn => self.model.card_undos_withdrawn(),
            Update::IdentityShown(identity) => self.model.identity_shown(identity),
            Update::CardFit(fit) => self.model.card_fit_told(fit),
            Update::OwnPhotoPrepared { seq, photo } => self.model.own_photo_prepared(seq, photo),
            Update::KeyRetried(identity) => self.model.key_retried(identity),
            Update::CardShared { key, at } => self.model.card_shared(key, at),
            // Its own card row (contact-cards section 5.5); a queued card
            // is no share until its Accepted.
            Update::CardQueued {
                key,
                row,
                app_message_id,
                card,
                at,
            } => self.model.card_queued(row, key, app_message_id, card, at),
            Update::Client(event) => {
                // Every session that becomes ready reads both lists: the
                // no-reach notice needs both, a runtime that was not up at
                // start answered neither, and one restarted may hold others
                // (its configuration reloaded). The facade raises Ready
                // only on a change, and a read already on its way asks no
                // second, so a flapping session stacks no reads. The lists
                // as last read stand until the answers come.
                if matches!(event, ClientEvent::Session(SessionState::Ready { .. })) {
                    self.reads_owed = true;
                }
                self.model.client_event(event);
            }
            Update::ChannelsRefused(refused) => self.model.channels_refused(refused),
            Update::Diagnostics(diagnostics) => self.model.diagnostics_updated(diagnostics),
            Update::ThisDevice(peer) => self.model.this_device(peer),
            Update::Sent {
                row,
                destination,
                envelope,
                at,
                ..
            } => self.model.sent(row, &destination, envelope, at),
            Update::SendRefused { key, draft, error } => {
                self.model.send_refused(key, draft, &error);
            }
            Update::Read(row) => self.model.read(row),
            Update::Kept { item, row } => self.model.kept(item, row),
            Update::Unkept(row) => self.model.unkept(row),
            Update::Cancelled { row, restorable } => self.model.cancelled(row, restorable),
            Update::Restored { cancelled, row } => self.model.restored(cancelled, row),
            // An admin command is freed by its answer, not only by its
            // `Done`: the model holds its own mark of what is on its way
            // and offers the retry once it is answered, and each platform
            // may deliver the answer and the `Done` in separate turns. A
            // retry taken between them would be dropped as still on its
            // way while the model waits for its answer, and Peers would
            // stay busy for good (`an_admin_retry_answered_before_its_done_is_sent`).
            // The late `Done` frees the retry's entry in its turn, which
            // the model's own mark still guards.
            Update::TrustRead(answer) => {
                self.in_flight.remove(&InFlight::Other(Command::ReadTrust));
                self.model.trust_settings_mut().read(answer);
            }
            Update::TrustSet { change, answer } => {
                self.in_flight
                    .remove(&InFlight::Other(Command::SetTrust(change.clone())));
                self.model.trust_settings_mut().set(change, answer);
            }
            Update::AddressesRead(answer) => {
                self.in_flight
                    .remove(&InFlight::Other(Command::ReadAddresses));
                self.model.addresses_read(answer);
            }
            Update::OwnAddressesRead(answer) => {
                self.in_flight
                    .remove(&InFlight::Other(Command::ReadOwnAddresses));
                self.model.own_addresses_read(answer);
            }
            Update::AddressesAdded { lines, answer } => {
                self.in_flight
                    .remove(&InFlight::Other(Command::AddAddresses(lines.clone())));
                self.model.addresses_added(&lines, answer);
            }
            Update::AddressRemoved { address, answer } => {
                self.in_flight
                    .remove(&InFlight::Other(Command::RemoveAddress(address.clone())));
                self.model.address_removed(&address, answer);
            }
            Update::JoinEnded { channel, outcome } => {
                self.in_flight
                    .remove(&InFlight::Other(Command::JoinChannel(channel.clone())));
                self.in_flight
                    .remove(&InFlight::Other(Command::JoinAgain(channel.clone())));
                self.model.join_ended(&channel, outcome);
            }
            // A Join's `Done` comes before the session's answer: its
            // `JoinEnded` frees it.
            Update::Done(Command::JoinChannel(_) | Command::JoinAgain(_)) => {}
            Update::Done(command) => {
                self.in_flight.remove(&InFlight::of(&command));
                self.own_save_told(&command, None);
                self.share_told(&command, None);
            }
            Update::Failed { command, why } => {
                self.in_flight.remove(&InFlight::of(&command));
                self.own_save_told(&command, Some(why));
                self.share_told(&command, Some(why));
                // A Join that ends failed -- the store unread, or no
                // service to carry it -- ends on the Join page too; one
                // already ended is not running, and this changes nothing.
                if let Command::JoinChannel(channel) | Command::JoinAgain(channel) = &command {
                    self.model.join_ended(channel, JoinOutcome::Failed);
                }
                if let (Command::Keep { item, .. }, Failure::CopyGone) = (&command, why) {
                    // The content is gone: stop offering what cannot work.
                    self.model.copy_gone(*item);
                }
                if let (
                    Command::AcceptCard { row, .. } | Command::DeclineCard(row),
                    Failure::CopyGone,
                ) = (&command, why)
                {
                    // The card's copy is gone: so is its proposal.
                    self.model.card_gone(*row);
                }
                // A refused Undo closes nothing more, but focus goes where
                // the action itself sent it; a refused Cancel's row, slid
                // out by its swipe, springs back.
                let undone = match &command {
                    Command::Keep { item, from } => Some(Intent::Keep {
                        item: *item,
                        from: *from,
                    }),
                    Command::Unkeep(row) => Some(Intent::Unkeep(*row)),
                    Command::Restore(row) => Some(Intent::Restore(*row)),
                    Command::Cancel(row) => Some(Intent::Cancel(*row)),
                    Command::UndoCard(row) => Some(Intent::UndoCard(*row)),
                    Command::UndoContact {
                        contact_id,
                        change,
                        hold,
                    } => Some(Intent::UndoContact {
                        contact_id: contact_id.clone(),
                        change: *change,
                        hold: *hold,
                    }),
                    // A Remove from this contact the store refused: no
                    // snackbar, focus as F33 (identities design section
                    // 10, ux-designer's 0c787f2d4).
                    Command::DeleteRoute {
                        contact_id,
                        peer,
                        endpoint,
                    } => Some(Intent::DeleteRoute {
                        contact_id: contact_id.clone(),
                        peer: peer.clone(),
                        endpoint: endpoint.clone(),
                    }),
                    // A Move the store refused, the same (section 10).
                    Command::MoveRoute(mv) => Some(Intent::MoveRoute {
                        source: mv.source.clone(),
                        peer: mv.peer.clone(),
                        endpoint: mv.endpoint.clone(),
                        target: mv.target.clone(),
                        said_last: mv.said_last,
                    }),
                    _ => None,
                };
                if let Some(intent) = undone {
                    self.model.intent_refused(&intent);
                }
                // A read the window waits on ends here too: the edge shows
                // its failure row, a photo its initials -- but a page no
                // service took was never read, and a Try again could not
                // succeed while none runs (unlock note §11).
                match &command {
                    Command::Window(WindowCommand::FetchPage(ask))
                        if why == Failure::ServiceStopped =>
                    {
                        self.model.page_not_read(ask);
                    }
                    Command::Window(WindowCommand::FetchPage(ask)) => self.model.page_failed(ask),
                    Command::Window(WindowCommand::ReadReplyTarget(ask)) => {
                        self.model.reply_target_failed(ask);
                    }
                    Command::Window(WindowCommand::ReadNewest(ask)) => {
                        self.model.newest_failed(ask);
                    }
                    Command::Window(WindowCommand::ReadPhoto(ask)) => {
                        self.model
                            .photo_arrived(&ask.contact_id, ask.photo_at, None);
                    }
                    _ => {}
                }
                self.problem(Problem::Command { command, why });
            }
        }
    }

    /// Render the model, take what the person did, and return the commands
    /// it asks of the facade side. The view's queue is drained before this
    /// returns -- `ui-slint`'s queue bound holds only for a root that does.
    pub fn turn(&mut self) -> Vec<Command> {
        // One render, then takes until one comes back empty. The render
        // comes first because it is what lets the view resolve a
        // conversation shown with unread items in it; a draft edit taken
        // here reaches the screen at the next turn's render, and the view
        // never writes over text it is still holding.
        self.surface.render(&self.model);
        // What closed snackbars no longer need goes first, ahead of any
        // cancel this turn issues.
        let mut commands = Vec::new();
        if std::mem::take(&mut self.reads_owed) {
            let reads = [
                self.model.trust_settings_mut().opened(),
                self.model.read_addresses(),
            ];
            for intent in reads.into_iter().flatten() {
                commands.extend(self.command_for(intent));
            }
        }
        let released = self.model.take_released();
        commands.extend(released.copies.into_iter().map(Command::ForgetCopy));
        commands.extend(released.cancelled.into_iter().map(Command::ForgetCancelled));
        commands.extend(released.cards.into_iter().map(Command::ForgetCard));
        commands.extend(released.contacts.into_iter().map(Command::ForgetContact));
        // A trust input changes what the settings show -- a proposal to
        // confirm, why a typed value was not proposed -- and may ask the
        // facade nothing, so no update would bring another turn: the
        // view would sit on its press. One more render once the takes
        // drain, then takes until empty again (the shipped client over
        // AT-SPI showed a removal never reaching its confirmation). The
        // same holds for what the model does alone: a Hide, an Undo, a
        // snackbar closing (seen on the phone: a hidden row held slid out,
        // no snackbar, until something else turned the root).
        let mut unrendered = false;
        loop {
            let events = self.surface.take_events(&self.model);
            if events.is_empty() {
                // The view's window reports. One that changes what is drawn
                // -- a reach at the session bound shows the limit row, and
                // asks nothing -- is drawn again; the person's place, which
                // a scroll reports on every move, is not
                // (`a_report_that_changes_what_is_drawn_draws_and_a_place_never_does`).
                for event in self.surface.take_window() {
                    if self.model.window_event(event) {
                        unrendered = true;
                    }
                }
                // What a closed or replaced snackbar's Undo no longer needs.
                let released = self.model.take_released();
                commands.extend(released.copies.into_iter().map(Command::ForgetCopy));
                commands.extend(released.cancelled.into_iter().map(Command::ForgetCancelled));
                commands.extend(released.cards.into_iter().map(Command::ForgetCard));
                commands.extend(released.contacts.into_iter().map(Command::ForgetContact));
                // A change's answer may have left the list to read again.
                if let Some(intent) = self.model.trust_settings_mut().take_reread()
                    && let Some(command) = self.command_for(intent)
                {
                    commands.push(command);
                }
                // The same for the addresses, and step two's blocks once
                // trust answered them. A trust answer reaches Peers only
                // here, after this turn's render, and may ask the facade
                // nothing -- a block's problem, a decided page closing,
                // focus moving -- so a Peers that changed is drawn again.
                let before = self.model.peers().clone();
                if let Some(intent) = self.model.peers_turn()
                    && let Some(command) = self.command_for(intent)
                {
                    commands.push(command);
                }
                if *self.model.peers() != before {
                    unrendered = true;
                }
                // Once both start reads answered: Connect opens, is
                // settled, or waits for the next start. While it is open
                // its line follows a trust answer this turn took after
                // its render, which may ask the facade nothing -- its
                // `Done` came in the same batch -- so a Connect that
                // changed is drawn again, as Peers is
                // (`a_late_trust_answer_is_drawn_on_connect_by_the_turn_that_takes_it`).
                // A settle or a defer changes nothing Connect draws, but
                // the phase is drawn too -- the debug trace says it and a
                // driver waits on it -- so a phase that moved is drawn by
                // this turn
                // (`a_connect_settled_or_deferred_is_drawn_by_the_turn_that_decides_it`).
                let before = self.model.connect().cloned();
                let phase = self.model.connect_phase();
                if self.model.connect_turn() == Some(ConnectGate::Settled) {
                    self.opener.connect_settled();
                }
                if self.model.connect() != before.as_ref() || self.model.connect_phase() != phase {
                    unrendered = true;
                }
                if std::mem::take(&mut unrendered) {
                    self.surface.render(&self.model);
                    continue;
                }
                self.window_reads(&mut commands);
                return commands;
            }
            for event in events {
                unrendered |= self.take_event(event, &mut commands);
            }
        }
    }

    /// One thing the person did, applied to the front's model, the
    /// commands it asks pushed to `commands`. True when it changes what
    /// is drawn with no answer to come, so the turn draws again.
    fn take_event(&mut self, event: ViewEvent, commands: &mut Vec<Command>) -> bool {
        let mut unrendered = false;
        match event {
            ViewEvent::DraftChanged { key, draft } => {
                self.model.draft_changed(key, draft);
            }
            ViewEvent::Peers(input) => {
                unrendered = true;
                for intent in self.model.peers_input(input) {
                    if let Some(command) = self.command_for(intent) {
                        commands.push(command);
                    }
                }
            }
            ViewEvent::Connect(input) => {
                unrendered = true;
                for intent in self.model.connect_input(input) {
                    if let Some(command) = self.command_for(intent) {
                        commands.push(command);
                    }
                }
            }
            ViewEvent::Trust(input) => {
                unrendered = true;
                if input == TrustInput::Opened
                    && let Some(start) = self.model.unlock_line_seen()
                {
                    // Seen for every identity held: a switch does
                    // not offer the line again in this start.
                    self.facts.unlock_seen = true;
                    self.tell_all();
                    self.opener.unlock_line_seen(start);
                }
                if let Some(intent) = self.model.trust_settings_mut().input(input)
                    && let Some(command) = self.command_for(intent)
                {
                    commands.push(command);
                }
            }
            // Trust reaches the daemon only through the settings'
            // inputs, which confirm the change shown: a trust
            // intent handed over bare, by any surface, is dropped
            // (`a_trust_intent_handed_over_bare_reaches_nothing`).
            // The addresses likewise reach the runtime only through
            // Peers' inputs, after the client's own rules
            // (`a_bare_address_intent_reaches_nothing`).
            ViewEvent::Intent(
                Intent::ReadTrust
                | Intent::SetTrust(_)
                | Intent::ReadAddresses
                | Intent::AddAddresses(_)
                | Intent::RemoveAddress(_)
                | Intent::ReadOwnAddresses,
            ) => {}
            // The Join page, a channel's line and its snackbars: what the
            // model decides is carried out as the identity in front.
            ViewEvent::Channels(input) => {
                unrendered = true;
                for act in self.model.channels_input(input) {
                    self.channel_act(act, commands);
                }
            }
            ViewEvent::Intent(intent) => {
                unrendered |= matches!(intent, Intent::Hide(_) | Intent::HideConversation(_));
                // A Cancel the model refuses answers in this turn, with no
                // update to bring another: the outcome that says so is
                // drawn now, which is what springs a swiped row back at
                // once rather than at the view's commit bound.
                let outcome_before = self.model.outcome().map(|o| o.id);
                if let Some(command) = self.command_for(intent) {
                    commands.push(command);
                }
                unrendered |= self.model.outcome().map(|o| o.id) != outcome_before;
            }
            ViewEvent::Undo(id) => {
                unrendered = true;
                if let Some(intent) = self.model.undo(id)
                    && let Some(command) = self.command_for(intent)
                {
                    commands.push(command);
                }
            }
            ViewEvent::SnackbarClosed(id) => {
                unrendered = true;
                self.model.snackbar_closed(id);
            }
            ViewEvent::IdentifierCopied(key) => {
                unrendered = true;
                self.model.identifier_copied(key);
            }
            ViewEvent::MessageCopied(key) => {
                unrendered = true;
                self.model.message_copied(key);
            }
            // Move's picker and confirmation: the model holds them, and
            // raises Move's intent once, as it is pressed.
            ViewEvent::Move(input) => {
                unrendered = true;
                for intent in self.model.move_input(input) {
                    if let Some(command) = self.command_for(intent) {
                        commands.push(command);
                    }
                }
            }
        }
        unrendered
    }

    /// One act the front's model decided on a channel. A Join and a Try
    /// again are commands of the identity in front, held in flight until
    /// their [`Update::JoinEnded`] -- not their `Done`, which comes before
    /// the session's answer -- so a stop ends them as failed
    /// (`a_join_in_flight_at_a_stop_ends_failed`).
    fn channel_act(&mut self, act: ChannelAct, commands: &mut Vec<Command>) {
        let command = match act {
            ChannelAct::Join(channel) => Command::JoinChannel(channel),
            ChannelAct::JoinAgain(channel) => Command::JoinAgain(channel),
            ChannelAct::CountLeave(channel) => {
                self.leave_act(channel, None);
                return;
            }
            ChannelAct::Leave { channel, told } => {
                self.leave_act(channel, Some(told));
                return;
            }
        };
        self.in_flight.insert(InFlight::of(&command));
        commands.push(command);
    }

    /// A Leave's counts (`told` `None`) or its Leave, as an act of
    /// the identity in front: sent with the identity acts
    /// ([`Self::take_identity_change_acts`]), which the root stamps with
    /// the press's moment, the facade bounding the Leave from it. On a
    /// root that changes no identity, or before the identities are named,
    /// nothing is carried out: no dialog opens, and `LeaveFailed` says
    /// nothing changed (`a_leave_on_a_root_that_changes_nothing_ends_failed`).
    fn leave_act(
        &mut self,
        channel: ChannelId,
        told: Option<interweave_human_ui_model::LeaveTold>,
    ) {
        let Some(identity) = self.identity.clone().filter(|_| self.add.changes) else {
            match told {
                None => self.model.leave_counted(&channel, None),
                Some(_) => self.model.leave_ended(&channel, &LeaveEnding::Failed),
            }
            return;
        };
        self.leaves
            .push((identity.clone(), channel.clone(), told.is_none()));
        self.add.change_out.push(match told {
            None => IdentityAct::LeaveAsked { identity, channel },
            Some(told) => IdentityAct::LeaveChannel {
                identity,
                channel,
                told,
            },
        });
    }

    /// A Leave act told: no longer waited on.
    fn leave_told(&mut self, identity: &EndpointId, channel: &ChannelId, counting: bool) {
        if let Some(at) = self
            .leaves
            .iter()
            .position(|(e, c, n)| e == identity && c == channel && *n == counting)
        {
            self.leaves.remove(at);
        }
    }

    /// The model of `identity`, in front or behind.
    fn model_of_mut(&mut self, identity: &EndpointId) -> Option<&mut UiModel> {
        if self.identity.as_ref() == Some(identity) {
            return Some(&mut self.model);
        }
        self.behind
            .iter_mut()
            .find(|(e, _)| e == identity)
            .map(|(_, b)| &mut b.model)
    }

    /// The Leaves sent and not told, each told failed: no facade will
    /// answer them (a stop), so no dialog waits on one.
    fn leaves_failed(&mut self) {
        for (identity, channel, counting) in std::mem::take(&mut self.leaves) {
            if let Some(model) = self.model_of_mut(&identity) {
                if counting {
                    model.leave_counted(&channel, None);
                } else {
                    model.leave_ended(&channel, &LeaveEnding::Failed);
                }
            }
        }
    }

    /// What the windowed mode asks to read, since the last turn: its
    /// pages, the contacts, the photos a view shows, and replies' targets
    /// not held (start-window §5.2).
    fn window_reads(&mut self, commands: &mut Vec<Command>) {
        for ask in self.model.take_page_asks() {
            commands.push(Command::Window(WindowCommand::FetchPage(Box::new(ask))));
        }
        if self.model.take_contacts_ask() {
            commands.push(Command::Window(WindowCommand::ReadContacts));
        }
        for ask in self.model.take_photo_asks() {
            commands.push(Command::Window(WindowCommand::ReadPhoto(ask)));
        }
        for ask in self.model.take_reply_asks() {
            commands.push(Command::Window(WindowCommand::ReadReplyTarget(ask)));
        }
        for ask in self.model.take_newest_asks() {
            commands.push(Command::Window(WindowCommand::ReadNewest(ask)));
        }
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): hold
    /// the model to bounds below the published caps (ui-model's
    /// `set_bounds_for_test`).
    #[cfg(feature = "test-hooks")]
    pub fn set_bounds_for_test(
        &mut self,
        session_items: usize,
        held_rows: usize,
        read_proposals: usize,
    ) {
        self.model
            .set_bounds_for_test(session_items, held_rows, read_proposals);
    }

    /// The person moved in the open conversation's window, or opened or
    /// closed one: what it asks of the store goes at the next turn.
    pub fn window(&mut self, input: WindowInput) {
        self.model.window_input(input);
    }

    /// A view shows `contact_id`'s avatar: its photo is read, once.
    pub fn photo_shown(&mut self, contact_id: &str) {
        self.model.photo_shown(contact_id);
    }

    /// The avatar left the view.
    pub fn photo_hidden(&mut self, contact_id: &str) {
        self.model.photo_hidden(contact_id);
    }

    /// The Contacts list's Try again: the contacts are read once more.
    pub fn contacts_try_again(&mut self) {
        self.model.contacts_try_again();
    }

    /// The command for `intent`, or `None` when it needs none -- a link is
    /// opened here -- or the same action is still in flight.
    fn command_for(&mut self, intent: Intent) -> Option<Command> {
        // Only what the model offers now: an earlier input of the same take
        // may have changed it (a Dismiss before a Keep of the same message).
        if !self.model.offers(&intent) {
            // What an earlier input of the same take makes no longer
            // offered: a Keep after a Dismiss of the same
            // message, reported, since the person asked for it and nothing
            // else will say so (`a_keep_taken_after_its_dismiss_is_not_issued`);
            // and a Dismiss or a conversation hide after a Keep of a message
            // in it, which the Keep's own confirmation answers
            // (`hides_after_a_keep_in_one_take_leave_the_keep_and_report_nothing`).
            if let Intent::Keep { item, from } = intent {
                self.problem(Problem::Command {
                    command: Command::Keep { item, from },
                    why: Failure::NoSuchRow,
                });
            }
            return None;
        }
        let command = match intent {
            Intent::OpenLink(destination) => {
                // The model raises it only for an allowlisted link a person
                // activated; checked again here, at the edge where the
                // link leaves the client.
                if is_allowed_link_scheme(&destination) {
                    self.opener.open(&destination);
                }
                return None;
            }
            Intent::AllowNetwork => {
                // The platform's to carry out, as a link is: the facade
                // has no part in it.
                self.opener.ask_network_access();
                return None;
            }
            Intent::Authenticate => {
                self.opener.authenticate();
                return None;
            }
            // Disabled from here until the platform says the start
            // answered: the model offers no second one meanwhile.
            Intent::RetryStart => {
                self.facts.retry_start_asked();
                self.tell_all();
                self.opener.retry_start();
                return None;
            }
            Intent::Send { key, draft } => Command::Send { key, draft },
            Intent::MarkRead(row) => Command::MarkRead(row),
            Intent::Keep { item, from } => {
                // A Keep on its way: Hide is not offered until it is
                // answered.
                self.model.keep_requested(&Intent::Keep { item, from });
                Command::Keep { item, from }
            }
            Intent::Unkeep(row) => Command::Unkeep(row),
            Intent::Retry(row) => Command::Retry(row),
            Intent::Cancel(row) => {
                // Each cancel's record is held for its Undo until its
                // snackbar goes, and the facade side evicts the oldest past
                // CANCELLED_CAP. The open snackbar's record is the newest
                // answer applied, so only cancels still in flight come
                // after it; keeping at most CANCELLED_CAP - 2 of them in
                // flight keeps it, however late the answers come. A cancel
                // past that is refused, logged, and told to the person by
                // the model's snackbar (design §8), which ends a swipe's
                // hold at once (review F2 on #289, rounds 3 to 5).
                //
                // A row whose own Cancel waits is the same Cancel, and is
                // dropped first, so it never shows "Not canceled": its
                // Cancel really is still waiting
                // (`a_second_cancel_at_the_limit_sends_nothing_and_shows_nothing`).
                if self
                    .in_flight
                    .contains(&InFlight::Other(Command::Cancel(row)))
                {
                    return None;
                }
                let in_flight = self
                    .in_flight
                    .iter()
                    .filter(|f| matches!(f, InFlight::Other(Command::Cancel(_))))
                    .count();
                if in_flight >= CANCELLED_CAP - 2 {
                    self.problem(Problem::Command {
                        command: Command::Cancel(row),
                        why: Failure::TooMany,
                    });
                    self.model.cancel_refused_too_many(row);
                    return None;
                }
                Command::Cancel(row)
            }
            Intent::Restore(row) => Command::Restore(row),
            // Hiding writes nothing: the model's alone.
            Intent::Hide(item) => {
                self.model.hide(item);
                return None;
            }
            Intent::HideConversation(key) => {
                self.model.hide_conversation(&key);
                return None;
            }
            // Gone for the session, in every identity's model, before the
            // delete is answered: a refused delete changes nothing the
            // person sees (design section 5).
            Intent::AcknowledgeMigrated => {
                self.facts.migrated = self.facts.migrated.acknowledged();
                self.tell_all();
                Command::ForgetMigrated
            }
            Intent::Reopen => Command::Reopen,
            Intent::RecheckStorage => Command::RecheckStorage,
            Intent::ReadTrust => Command::ReadTrust,
            Intent::SetTrust(change) => Command::SetTrust(change),
            Intent::ReadAddresses => Command::ReadAddresses,
            Intent::ReadOwnAddresses => Command::ReadOwnAddresses,
            Intent::AddAddresses(lines) => Command::AddAddresses(lines),
            Intent::RemoveAddress(address) => Command::RemoveAddress(address),
            // Accept carries the context the person was shown; a proposal
            // already gone has nothing to accept.
            Intent::AcceptCard(row) => Command::AcceptCard {
                row,
                shown: Box::new(self.model.proposal_context(row)?.clone()),
            },
            Intent::DeclineCard(row) => Command::DeclineCard(row),
            Intent::UndoCard(row) => Command::UndoCard(row),
            // Each is the model's step before it is the facade's: a press
            // the model does not offer now asks nothing.
            Intent::RetryKey => {
                self.model.retry_key()?;
                Command::RetryKey
            }
            Intent::CloseKeyStep => {
                self.model.key_step_closed();
                return None;
            }
            // The sheet is held until the Share's ending says how it went
            // (`share_told`); a second Share while one runs asks nothing,
            // in its conversation or another of the identity's, where it
            // ends at once with its line (contact-cards design 5.3, "While
            // Share runs", "One Share at a time in an identity").
            Intent::ShareCard(key) => {
                if !self.model.share_started(&key, false) {
                    return None;
                }
                Command::ShareCard(key)
            }
            Intent::ShareCardWithoutPhoto(key) => {
                if !self.model.share_started(&key, true) {
                    return None;
                }
                Command::ShareCardWithoutPhoto(key)
            }
            Intent::ShareSheetLeft => {
                self.model.share_sheet_left();
                return None;
            }
            Intent::ShareSheetOpened(key) => {
                self.model.share_sheet_opened(&key);
                return None;
            }
            // While a Save runs the photo's buttons are not operable, so
            // what is written is what the person saw when they chose Save
            // (contact-cards design 5.2, "While Save runs").
            Intent::ChooseOwnPhoto(_) | Intent::RemoveOwnPhoto
                if self.model.own_save() == OwnSaveState::Saving =>
            {
                return None;
            }
            Intent::ChooseOwnPhoto(chosen) => {
                let seq = self.model.own_photo_chosen();
                let basis = self.model.own_photo_basis();
                Command::PrepareOwnPhoto { chosen, seq, basis }
            }
            Intent::ForgetOwnPhoto => {
                self.model.own_photo_forgotten();
                Command::ForgetOwnPhoto
            }
            // The facade side lets go of a photo it holds or prepares, and
            // holds the removal for a Save to write.
            Intent::RemoveOwnPhoto => {
                self.model.own_photo_removed();
                Command::RemoveOwnPhoto
            }
            Intent::SetOwnCard {
                name,
                surname,
                photo,
            } => {
                // The editor keeps its photo until the Save's ending says
                // it was written (`own_save_ended`); a second Save while
                // one runs asks nothing (design 5.2, "While Save runs").
                if !self.model.own_save_started() {
                    return None;
                }
                Command::SetOwnCard {
                    name,
                    surname,
                    photo,
                }
            }
            Intent::RenameContact { contact_id, name } => {
                Command::RenameContact { contact_id, name }
            }
            Intent::SetContactPhoto { contact_id, photo } => {
                Command::SetContactPhoto { contact_id, photo }
            }
            Intent::DeleteContact { contact_id } => Command::DeleteContact(contact_id),
            Intent::UndoContact {
                contact_id,
                change,
                hold,
            } => Command::UndoContact {
                contact_id,
                change,
                hold,
            },
            Intent::DeleteRoute {
                contact_id,
                peer,
                endpoint,
            } => Command::DeleteRoute {
                contact_id,
                peer,
                endpoint,
            },
            Intent::MoveRoute {
                source,
                peer,
                endpoint,
                target,
                said_last,
            } => Command::MoveRoute(Box::new(RouteMove {
                source,
                peer,
                endpoint,
                target,
                said_last,
            })),
        };
        if !self.in_flight.insert(InFlight::of(&command)) {
            return None;
        }
        if let Command::Send { key, .. } = &command {
            // The answer may touch the composer only if it is not edited
            // after this press.
            self.model.send_pressed(key);
        }
        if let Command::Cancel(row) = &command {
            // Until it is answered, the snackbar up now stays; one opened
            // after it is never taken away by its answer (§6).
            self.model.cancel_requested(*row);
        }
        Some(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use interweave_test_support::endpoint_keys::endpoint_id;

    struct Nothing;

    impl Surface for Nothing {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }
    }

    impl Opener for Nothing {
        fn open(&mut self, _destination: &str) {}
        fn ask_network_access(&mut self) {}
        fn authenticate(&mut self) {}
    }

    /// A direct conversation with a fixed peer on the `human` route.
    fn shared_with() -> ConversationKey {
        ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(
                "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
            )
            .expect("a PeerId"),
            endpoint: Some(endpoint_id("human")),
        }
    }

    /// Contact-cards design 5.3: a Share's command starts it in the model,
    /// a second asks nothing while it runs, and its `Done` or `Failed` ends
    /// it. Mutations (as run): `command_for` not asking `share_started`
    /// -- fails on "a second Share asks nothing"; `share_told` dropped from
    /// `Failed` -- fails on "not sent".
    #[test]
    fn a_shares_command_starts_it_and_its_ending_ends_it() {
        let mut side = ModelSide::new(Nothing, Nothing);
        let key = shared_with();
        let share = side
            .command_for(Intent::ShareCard(key.clone()))
            .expect("issued");
        assert!(side.model().share_state().running_in(&key));
        assert!(
            side.command_for(Intent::ShareCardWithoutPhoto(key.clone()))
                .is_none(),
            "a second Share asks nothing"
        );
        side.apply(Update::Failed {
            command: share,
            why: Failure::CardNotSent,
        });
        assert!(
            matches!(
                side.model().share_state(),
                interweave_human_ui_model::ShareState::NotSent { .. }
            ),
            "not sent"
        );
        let share = side
            .command_for(Intent::ShareCard(key.clone()))
            .expect("again");
        side.apply(Update::Done(share));
        assert_eq!(
            side.model().share_state(),
            &interweave_human_ui_model::ShareState::Made { key }
        );
    }

    /// The coordinator's correction to j343: a Share a facade took and
    /// whose answer a stop took away may have made its row, so it is told
    /// `AnswerLost` and the sheet says neither (`Lost`); a Share no facade
    /// ever took, which a root fails as `ServiceStopped` before the sweep
    /// (desktop's `end_what_waits`, Android's `ViewSide::refused`), sent
    /// nothing and leaves `ShareCardNotSent`. Mutations (as run): the share
    /// arm dropped from `stop_front` -- fails on "lost at the stop: no
    /// line"; `share_told` taking `ServiceStopped` as lost -- fails on
    /// "never taken: not sent".
    #[test]
    fn a_share_in_flight_at_a_stop_closes_the_sheet_and_says_nothing() {
        let key = shared_with();
        let mut side = ModelSide::new(Nothing, Nothing);
        let _ = side
            .command_for(Intent::ShareCard(key.clone()))
            .expect("issued");
        side.stopped();
        assert_eq!(
            side.model().share_state(),
            &interweave_human_ui_model::ShareState::Lost { key: key.clone() },
            "lost at the stop: no line"
        );
        assert!(side.take_problems().contains(&Problem::Command {
            command: Command::ShareCard(key.clone()),
            why: Failure::AnswerLost,
        }));

        let mut side = ModelSide::new(Nothing, Nothing);
        let share = side
            .command_for(Intent::ShareCard(key.clone()))
            .expect("issued");
        // As a root fails one it could not hand over, then the sweep.
        side.apply(Update::Failed {
            command: share,
            why: Failure::ServiceStopped,
        });
        side.fail_in_flight();
        assert!(
            matches!(
                side.model().share_state(),
                interweave_human_ui_model::ShareState::NotSent { .. }
            ),
            "never taken: not sent"
        );
    }

    /// Each model side made tells its surface, once, that a fresh model
    /// reads it (#517 review F1). Mutation: `new` not telling it.
    #[test]
    fn a_model_side_made_tells_its_surface_once() {
        struct Counting(std::rc::Rc<std::cell::Cell<u32>>);
        impl Surface for Counting {
            fn render(&mut self, _model: &UiModel) {}
            fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
                Vec::new()
            }
            fn model_made(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let made = std::rc::Rc::new(std::cell::Cell::new(0));
        let mut side = ModelSide::new(Counting(std::rc::Rc::clone(&made)), Nothing);
        let _ = side.turn();
        assert_eq!(made.get(), 1);
        let _second = ModelSide::new(Counting(std::rc::Rc::clone(&made)), Nothing);
        assert_eq!(made.get(), 2, "one per model");
        side.remade();
        assert_eq!(made.get(), 3, "and once more when one is shown again");
    }

    /// A model kept after its service stopped holds nothing in flight no
    /// facade will answer, and reads no Ready session (review F3, kept
    /// for unlock note §11). Mutations: `stopped` failing nothing; leaving
    /// the session Ready.
    #[test]
    fn a_stopped_model_fails_what_is_in_flight_and_reads_no_ready_session() {
        use interweave_human_ui_model::SessionNotice;
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(Update::Client(ClientEvent::Session(SessionState::Ready {
            endpoint: None,
        })));
        assert_eq!(side.model().session_notice(), None, "control: Ready");
        let row = RowId::from_stored(7);
        let read = side.command_for(Intent::MarkRead(row)).expect("issued");
        assert!(
            side.command_for(Intent::MarkRead(row)).is_none(),
            "control: held in flight"
        );

        side.stopped();
        assert_eq!(
            side.take_problems(),
            vec![Problem::Command {
                command: read,
                why: Failure::ServiceStopped
            }]
        );
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::NoDaemon),
            "the service reads as not running"
        );
        assert!(
            side.command_for(Intent::MarkRead(row)).is_some(),
            "nothing held in flight"
        );
    }

    /// A surface that hands over `events` once.
    struct Scripted(Vec<ViewEvent>);

    impl Surface for Scripted {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.0)
        }
    }

    /// The Join page's Join, `x` typed: the side's command for it.
    fn joined_x() -> (ModelSide<Scripted, Nothing>, Vec<Command>) {
        use interweave_human_ui_model::ChannelsInput;
        let mut side = ModelSide::new(
            Scripted(vec![
                ViewEvent::Channels(ChannelsInput::OpenJoin),
                ViewEvent::Channels(ChannelsInput::Field("x".to_owned())),
                ViewEvent::Channels(ChannelsInput::Join),
            ]),
            Nothing,
        );
        side.model.channels_listed(Vec::new(), Vec::new());
        let commands = side.turn();
        (side, commands)
    }

    fn x() -> interweave_transport_api::ChannelId {
        interweave_transport_api::ChannelId::parse("x").expect("valid")
    }

    /// The Join page's Join reaches the facade as the front's command, and
    /// stays in flight past its `Done`, which comes before the session's
    /// answer: a stop then ends it failed on the page, `JoinFailed`, as a
    /// lost answer does. Mutations: the `Done` freeing it -- the stop finds
    /// nothing and the page still runs; the failure not ending the Join --
    /// the page still runs.
    #[test]
    fn a_join_in_flight_at_a_stop_ends_failed() {
        use interweave_human_ui_model::{JoinControl, UiText};
        let (mut side, commands) = joined_x();
        assert_eq!(commands, vec![Command::JoinChannel(x())]);
        side.apply(Update::Done(Command::JoinChannel(x())));
        assert!(
            matches!(
                side.model().join_page().expect("open").join,
                JoinControl::Running { .. }
            ),
            "control: running past its Done"
        );
        side.stopped();
        let page = side.model().join_page().expect("still open");
        assert_eq!(
            page.refusal.expect("a refusal").reason.text,
            UiText::JoinFailed
        );
        assert_eq!(page.join, JoinControl::Enabled);
    }

    /// What the facade tells of a Join reaches the model: the page closes
    /// on `Joined` and the channel is the front's stored join; nothing is
    /// left in flight for a stop to fail. Mutation: `JoinEnded` not
    /// applied -- the page still runs.
    #[test]
    fn a_join_ended_reaches_the_model_and_frees_the_command() {
        use interweave_human_ui_model::ChannelStanding;
        let (mut side, _) = joined_x();
        side.apply(Update::Done(Command::JoinChannel(x())));
        side.apply(Update::JoinEnded {
            channel: x(),
            outcome: JoinOutcome::Joined { at: 5 },
        });
        assert!(side.model().join_page().is_none(), "the page closed");
        assert_eq!(
            side.model().channel_standing(&x()),
            Some(ChannelStanding::Joined)
        );
        side.stopped();
        assert!(side.take_problems().is_empty(), "nothing was in flight");
    }

    /// A side whose model joined `x`, with Leave channel pressed on it.
    fn leave_pressed(changes: bool) -> ModelSide<Scripted, Nothing> {
        use interweave_human_ui_model::ChannelsInput;
        let mut side = ModelSide::new(
            Scripted(vec![ViewEvent::Channels(ChannelsInput::OpenLeave(x()))]),
            Nothing,
        );
        let me = endpoint_id("human");
        side.hold(std::slice::from_ref(&me), &me);
        side.can_change(changes);
        side.model.channels_listed(vec![(x(), 1)], Vec::new());
        assert!(side.turn().is_empty(), "no command: an identity act");
        side
    }

    fn leave_failed_shown(side: &ModelSide<Scripted, Nothing>) -> bool {
        use interweave_human_ui_model::UiText;
        side.model()
            .channel_snackbar()
            .is_some_and(|s| s.said.text == UiText::LeaveFailed && s.try_again)
    }

    /// A root that changes no identity carries out no Leave: no act is
    /// sent, no dialog opens, and `LeaveFailed` says nothing changed, so
    /// nothing waits on an answer. Mutation: the act sent whatever the
    /// root -- no snackbar, the model counting for good.
    #[test]
    fn a_leave_on_a_root_that_changes_nothing_ends_failed() {
        let mut side = leave_pressed(false);
        assert!(side.take_identity_change_acts().is_empty());
        assert!(side.model().leave_dialog().is_none());
        assert!(leave_failed_shown(&side));
    }

    /// Swipe spec section 8, "Another snackbar already shown", acceptance
    /// item 25: with a channel's "Leave failed" snackbar up, a first Cancel
    /// refused because too many wait leaves it, with its Try again, and
    /// the refusal is only announced -- as a "Dismissed" snackbar's Undo
    /// stays (`tests/root.rs`,
    /// `a_cancel_refused_for_too_many_leaves_a_snackbar_with_an_undo`).
    /// Mutation: `channel_action_up` ignored in `cancel_refused_too_many`
    /// (the refusal's snackbar opens, and Try again goes).
    #[test]
    fn a_cancel_refused_for_too_many_leaves_leave_failed_its_try_again() {
        use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
        use interweave_human_client_api::Destination;
        use interweave_human_ui_model::{Announce, Confirmation};
        use interweave_transport_api::TransportIdentity;
        let mut side = leave_pressed(false);
        let peer = TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
            .expect("a PeerId");
        // Pending rows, each still pending: a Cancel is offered for them.
        let rows: Vec<RowId> = (1..CANCELLED_CAP)
            .map(|i| RowId::from_stored(i64::try_from(i).expect("small")))
            .collect();
        for (n, row) in rows.iter().enumerate() {
            let destination = Destination::Direct {
                peer: peer.clone(),
                endpoint: None,
            };
            side.apply(Update::Sent {
                key: ConversationKey::Direct {
                    peer: peer.clone(),
                    endpoint: None,
                },
                row: *row,
                destination,
                envelope: HumanChatV2 {
                    v: 2,
                    kind: MessageKind::Text,
                    app_message_id: format!("{n:032x}"),
                    text: format!("pending {n}"),
                    reply_to: None,
                    sent_at_ms: None,
                    from_endpoint: None,
                },
                at: 1,
            });
        }
        let waiting = CANCELLED_CAP - 2;
        side.surface_mut().0 = rows[..waiting]
            .iter()
            .map(|row| ViewEvent::Intent(Intent::Cancel(*row)))
            .collect();
        assert_eq!(
            side.turn().len(),
            waiting,
            "control: all sent, none answered"
        );
        assert!(side.take_problems().is_empty(), "control: none refused yet");
        assert!(leave_failed_shown(&side), "control: Try again is up");
        let before = side.model().outcome().map(|o| o.id);

        side.surface_mut().0 = vec![ViewEvent::Intent(Intent::Cancel(rows[waiting]))];
        assert_eq!(side.turn(), [], "nothing is sent");
        assert!(leave_failed_shown(&side), "it stays, Try again and all");
        assert!(
            side.model().snackbar().is_none(),
            "no refusal's snackbar: {:?}",
            side.model().snackbar()
        );
        let outcome = side.model().outcome().expect("an outcome");
        assert_ne!(
            Some(outcome.id),
            before,
            "announced as an outcome of its own"
        );
        assert_eq!(
            outcome.announce,
            Some(Announce::Confirmed(Confirmation::CancelRefusedTooMany))
        );
        assert_eq!(
            side.take_problems(),
            [Problem::Command {
                command: Command::Cancel(rows[waiting]),
                why: Failure::TooMany,
            }],
            "still logged"
        );
    }

    /// Leave channel is an act of the identity in front, its counts asked
    /// first and the dialog's Leave carrying the two pending counts it showed;
    /// what is told lands on that identity's model; a stop tells a Leave
    /// still waiting failed. Mutations: the counts told not applied -- no
    /// dialog; a stop leaving the Leave waiting -- no snackbar.
    #[test]
    fn a_leave_is_an_act_of_the_front_and_a_stop_ends_it_failed() {
        use interweave_human_ui_model::{ChannelsInput, LeaveCounts};
        let me = endpoint_id("human");
        let mut side = leave_pressed(true);
        assert_eq!(
            side.take_identity_change_acts(),
            vec![IdentityAct::LeaveAsked {
                identity: me.clone(),
                channel: x(),
            }]
        );
        side.change_told(IdentityTold::LeaveCount {
            identity: me.clone(),
            channel: x(),
            counts: Some(LeaveCounts {
                pending: 2,
                may_have_reached: 1,
                ..LeaveCounts::default()
            }),
        });
        assert!(side.model().leave_dialog().is_some(), "the dialog opened");
        side.surface_mut().0 = vec![ViewEvent::Channels(ChannelsInput::ConfirmLeave)];
        let _ = side.turn();
        assert_eq!(
            side.take_identity_change_acts(),
            vec![IdentityAct::LeaveChannel {
                identity: me,
                channel: x(),
                told: interweave_human_ui_model::LeaveTold {
                    pending: 2,
                    may_have_reached: 1,
                },
            }]
        );
        assert!(!leave_failed_shown(&side), "control: waiting");
        side.stopped();
        assert!(leave_failed_shown(&side));
    }

    /// The service is the profile's: a stop reaches the identity behind
    /// as it does the front -- its commands and its send in flight fail,
    /// its session reads not running -- and a switch brings that, not the
    /// state before the stop, to the front. Mutation: `stopped` stopping
    /// only the front.
    #[test]
    fn a_stop_reaches_the_identity_behind_as_it_does_the_front() {
        use interweave_human_ui_model::SessionNotice;
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        let ready = || Update::Client(ClientEvent::Session(SessionState::Ready { endpoint: None }));
        side.apply_as(&first(), ready());
        side.apply_as(&second(), ready());
        let row = RowId::from_stored(7);

        // The second's in flight, put there while it is in front.
        assert!(side.switch(&second(), |_| {}));
        let read = side.command_for(Intent::MarkRead(row)).expect("issued");
        let sent = Intent::Send {
            key: general(),
            draft: "hi".to_owned(),
        };
        side.command_for(sent.clone()).expect("send issued");
        assert!(side.command_for(sent.clone()).is_none(), "control: waits");
        // The first's, with it behind.
        assert!(side.switch(&first(), |_| {}));
        let first_row = RowId::from_stored(8);
        let first_read = side
            .command_for(Intent::MarkRead(first_row))
            .expect("issued");
        assert_eq!(side.model().session_notice(), None, "control: Ready");

        side.stopped();
        let problems = side.take_problems();
        let failed = |command| Problem::Command {
            command,
            why: Failure::ServiceStopped,
        };
        // The reads a switch asks of a model are in flight too, so the
        // three named are among the failures, not all of them.
        assert!(problems.contains(&failed(first_read)), "the front's");
        assert!(problems.contains(&failed(read)), "the one behind's command");
        assert!(
            problems.contains(&failed(Command::Send {
                key: general(),
                draft: String::new()
            })),
            "the one behind's send"
        );
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::NoDaemon),
            "control: the front"
        );
        assert!(
            side.command_for(Intent::MarkRead(first_row)).is_some(),
            "control: the front's freed"
        );

        assert!(side.switch(&second(), |_| {}));
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::NoDaemon),
            "the one behind reads not running"
        );
        assert!(side.command_for(Intent::MarkRead(row)).is_some(), "freed");
        assert!(side.command_for(sent).is_some(), "its send no longer waits");
    }

    /// `fail_in_flight` ends the commands in flight of the front and of the
    /// identity behind as failed, and leaves what the person is told of the
    /// session -- the notice and the daemon flag -- as it was. Mutations
    /// run: it calling `stopped` -- the notice reads `NoDaemon`; it
    /// stopping only the front -- the one behind's command stays in
    /// flight.
    #[test]
    fn fail_in_flight_ends_commands_and_leaves_the_session_as_it_was() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        let ready = || Update::Client(ClientEvent::Session(SessionState::Ready { endpoint: None }));
        side.apply_as(&first(), ready());
        side.apply_as(&second(), ready());
        side.daemon_seen(Some(true));
        assert!(side.switch(&second(), |_| {}));
        let read = side
            .command_for(Intent::MarkRead(RowId::from_stored(7)))
            .expect("issued");
        assert!(side.switch(&first(), |_| {}));
        let first_read = side
            .command_for(Intent::MarkRead(RowId::from_stored(8)))
            .expect("issued");
        let notice = side.model().session_notice();
        assert_eq!(notice, None, "control: Ready");
        side.take_problems();

        side.fail_in_flight();

        let problems = side.take_problems();
        let failed = |command| Problem::Command {
            command,
            why: Failure::ServiceStopped,
        };
        assert!(
            problems.contains(&failed(first_read.clone())),
            "the front's"
        );
        assert!(problems.contains(&failed(read.clone())), "the one behind's");
        assert!(
            side.command_for(Intent::MarkRead(RowId::from_stored(8)))
                .is_some(),
            "the front's is freed"
        );
        assert_eq!(side.model().session_notice(), notice, "the front's notice");
        assert!(side.switch(&second(), |_| {}));
        assert_eq!(side.model().session_notice(), None, "the one behind's");
        assert!(
            side.command_for(Intent::MarkRead(RowId::from_stored(7)))
                .is_some(),
            "the one behind's is freed"
        );
    }

    /// The drafts of every held identity, the front's and the one behind
    /// it, carry into a new side made with the same held list, each into
    /// its own identity's model; a draft of an identity the new side does
    /// not hold is dropped. Mutations run: `held_drafts` listing only the
    /// front's model -- the second identity's draft is gone; the carry
    /// writing every draft into the front's model -- the front reads the
    /// last draft carried, the unheld identity's.
    #[test]
    fn drafts_carry_over_into_the_model_of_each_identity() {
        let mut old = ModelSide::new(Nothing, Nothing);
        old.hold(&[first(), second()], &first());
        old.model.draft_changed(general(), "of first".to_owned());
        let (_, behind) = old.behind.first_mut().expect("second behind");
        behind
            .model
            .draft_changed(general(), "of second".to_owned());
        let mut drafts = old.held_drafts();
        drafts.push((endpoint_id("gone"), general(), "of nobody".to_owned()));

        let mut new = ModelSide::new(Nothing, Nothing);
        new.hold(&[first(), second()], &first());
        new.carry_held_drafts(drafts);
        let draft = |e: &EndpointId| new.model_of(e).expect("held").composer(&general()).draft;
        assert_eq!(draft(&first()), "of first");
        assert_eq!(draft(&second()), "of second");
    }

    /// `model` left `c`, a stored join standing for it before.
    fn left_in(model: &mut UiModel, c: &str) {
        use interweave_human_ui_model::{ChannelsInput, LeaveCounts};
        let channel = ChannelId::parse(c).expect("valid");
        model.channels_listed(vec![(channel.clone(), 1)], Vec::new());
        model.channels_input(ChannelsInput::OpenLeave(channel.clone()));
        model.leave_counted(&channel, Some(LeaveCounts::default()));
        model.channels_input(ChannelsInput::ConfirmLeave);
        model.leave_ended(
            &channel,
            &LeaveEnding::Done {
                cancelled: Vec::new(),
            },
        );
    }

    /// STATE.md, A 2026-12-07: the channels each held identity left carry
    /// into a new side made with the same held list, each into its own
    /// identity's model, the oldest Leave first; one of an identity the
    /// new side does not hold is dropped. Mutations run, each failing it:
    /// `held_left` listing only the front's model -- the second's `y` is
    /// gone; `carry_held_left` writing every channel into the front's
    /// model -- the front tells `y` left.
    #[test]
    fn left_channels_carry_over_into_the_model_of_each_identity() {
        use interweave_human_ui_model::ChannelStanding;
        let ch = |c: &str| ChannelId::parse(c).expect("valid");
        let mut old = ModelSide::new(Nothing, Nothing);
        old.hold(&[first(), second()], &first());
        left_in(&mut old.model, "zz");
        left_in(&mut old.model, "aa");
        let (_, behind) = old.behind.first_mut().expect("second behind");
        left_in(&mut behind.model, "y");
        let mut left = old.held_left();
        left.push((endpoint_id("gone"), ch("w")));

        let mut new = ModelSide::new(Nothing, Nothing);
        new.hold(&[first(), second()], &first());
        new.carry_held_left(left);
        let front = new.model_of(&first()).expect("held");
        assert_eq!(front.channels_left(), vec![ch("zz"), ch("aa")]);
        let other = new.model_of(&second()).expect("held");
        assert_eq!(other.channels_left(), vec![ch("y")]);
        new.model.channels_listed(Vec::new(), Vec::new());
        assert_eq!(
            new.model.channel_standing(&ch("y")),
            Some(ChannelStanding::NotHeld),
            "the second's Leave is not the front's"
        );
    }

    fn started(undecodable_unread: usize, undecodable_other: usize) -> Update {
        Update::Started(Box::new(crate::protocol::Start {
            pending: Vec::new(),
            summaries: Vec::new(),
            counted_through: None,
            undecodable_unread,
            undecodable_other,
            set_aside: Vec::new(),
            kept: 0,
            contacts: Ok(Vec::new()),
            identity: None,
            migrated: None,
            cards_shared: Vec::new(),
            migrated_unread: None,
            channels: crate::protocol::ChannelsStart::default(),
        }))
    }

    /// Every start whose read of the migration row failed, a relist's
    /// included, carries the class; the model side says it once, as a
    /// problem the root logs, and shows no notice. Mutation: `started`
    /// not keeping `migrated_unread_said` says it twice and fails the
    /// count.
    #[test]
    fn a_row_read_that_fails_is_one_problem_by_class() {
        let unread = || {
            let Update::Started(mut start) = started(0, 0) else {
                unreachable!("a start")
            };
            start.migrated_unread = Some(Failure::Corrupt);
            Update::Started(start)
        };
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        side.apply_as(&first(), unread());
        side.apply_as(&second(), unread());
        side.apply_as(&first(), unread());
        let said: Vec<Problem> = side
            .take_problems()
            .into_iter()
            .filter(|p| matches!(p, Problem::MigratedNotRead(_)))
            .collect();
        assert_eq!(said, [Problem::MigratedNotRead(Failure::Corrupt)]);
        assert!(!side.model().migrated_banner());
    }

    /// A start carrying the store's migration row, `None` for none.
    fn started_with(migrated: Option<interweave_human_ui_model::MigratedCounts>) -> Update {
        let Update::Started(mut start) = started(0, 0) else {
            unreachable!("a start")
        };
        start.migrated = migrated;
        Update::Started(start)
    }

    /// The migration notice is the session's, not an identity's (design
    /// 2026-11-19-stage22-migration-notice.md section 3): a start applied
    /// to the identity behind shows the banner on the front's Chats, a
    /// switch keeps it, OK takes it from every model and issues the delete
    /// once, and neither a later start carrying the row again -- the
    /// delete may have been refused -- nor a switch brings it back.
    /// Mutations: `apply_as` not telling every model after a start behind
    /// fails "the front shows it"; OK not folded into the facts fails the
    /// assertion right after OK; the facts' notice replaced by a fresh
    /// one's `found` at each start fails the one after the start that
    /// carries no row.
    #[test]
    fn the_migration_notice_is_the_sessions_across_switches_and_starts() {
        let counts = interweave_human_ui_model::MigratedCounts {
            not_sent: 1,
            ..interweave_human_ui_model::MigratedCounts::default()
        };
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        side.apply_as(&first(), started_with(None));
        assert!(
            !side.model().migrated_banner(),
            "control: no row, no banner"
        );

        side.apply_as(&second(), started_with(Some(counts)));
        assert!(side.model().migrated_banner(), "the front shows it");
        assert!(side.model_of(&second()).expect("held").migrated_banner());
        // A start carrying no row (its read failed) takes nothing away.
        side.apply_as(&first(), started_with(None));
        assert!(side.model().migrated_banner());

        assert!(side.switch(&second(), |_| {}));
        assert!(side.model().migrated_banner(), "a switch keeps it");
        assert_eq!(
            side.command_for(Intent::AcknowledgeMigrated),
            Some(Command::ForgetMigrated)
        );
        assert!(!side.model().migrated_banner());
        assert!(side.switch(&first(), |_| {}));
        assert!(
            !side.model().migrated_banner(),
            "gone for the identity behind too"
        );

        side.apply_as(&first(), started_with(Some(counts)));
        side.apply_as(&second(), started_with(Some(counts)));
        assert!(!side.model().migrated_banner(), "a later start: still gone");
        assert!(side.switch(&second(), |_| {}));
        assert!(!side.model().migrated_banner(), "and after a switch");
        assert_eq!(
            side.command_for(Intent::AcknowledgeMigrated),
            None,
            "a second OK deletes nothing"
        );
    }

    /// A model side made again after OK, told so, shows no notice from a
    /// later start of any identity it holds, sends no second delete, and a
    /// switch does not bring the notice back. Mutation:
    /// `migrated_acknowledged` not folding into the facts fails the first
    /// assertion after the starts.
    #[test]
    fn a_model_told_of_an_earlier_ok_shows_no_notice_from_a_later_start() {
        let counts = interweave_human_ui_model::MigratedCounts {
            not_sent: 1,
            ..interweave_human_ui_model::MigratedCounts::default()
        };
        let mut control = ModelSide::new(Nothing, Nothing);
        control.hold(&[first(), second()], &first());
        control.apply_as(&second(), started_with(Some(counts)));
        assert!(control.model().migrated_banner(), "control: not told");

        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        side.migrated_acknowledged();
        side.apply_as(&first(), started_with(Some(counts)));
        side.apply_as(&second(), started_with(Some(counts)));
        assert!(!side.model().migrated_banner());
        assert!(side.switch(&second(), |_| {}));
        assert!(!side.model().migrated_banner(), "nor behind");
        assert_eq!(side.command_for(Intent::AcknowledgeMigrated), None);
    }

    fn relisted(undecodable: usize) -> Update {
        Update::SummariesListed {
            summaries: Vec::new(),
            counted_through: None,
            undecodable,
            kept: 0,
        }
    }

    /// A relist counts the unread rows it cannot show again; the start's
    /// count of the pending and kept ones stands. Mutations: the relist's
    /// count added; the others' count replaced too.
    #[test]
    fn a_relist_replaces_the_unread_count_and_keeps_the_others() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(started(2, 1));
        assert_eq!(side.hidden_rows(), 3);
        side.apply(relisted(0));
        assert_eq!(side.hidden_rows(), 1, "the pending and kept count stands");
        side.apply(relisted(4));
        assert_eq!(side.hidden_rows(), 5, "replaced, not added");
    }

    /// A card set aside is moved once and the move survives a relist, which
    /// counts it as a card again: the conversation's count is the store's
    /// less the moved rows, the rows not shown the store's and the moved
    /// ones. The move announces nothing, a card above the mark the counts
    /// were read at takes nothing off them, and past the cap a new row is
    /// not moved. Mutations: the re-apply after a relist removed -- the
    /// count returns; the held-row check removed -- a row is moved twice;
    /// the mark ignored -- the card above it lowers the count; the cap
    /// check removed -- the rows grow past it.
    #[test]
    fn a_set_aside_card_is_moved_once_and_a_relist_keeps_the_move() {
        let listing = |unread, mark| Update::SummariesListed {
            summaries: vec![interweave_human_ui_model::StoredSummary {
                conversation: general(),
                unread,
                kept: 0,
                newest: Some(interweave_human_ui_model::NewestRow::message(
                    interweave_human_ui_model::Table::Unread,
                    RowId::from_stored(9),
                    5,
                    "hello",
                )),
            }],
            counted_through: Some(RowId::from_stored(mark)),
            undecodable: 0,
            kept: 0,
        };
        let count = |side: &ModelSide<Nothing, Nothing>| {
            side.model()
                .conversations()
                .into_iter()
                .find(|c| c.key == general())
                .map(|c| c.unread)
        };
        let moves = |row| Update::CardSetAside {
            conversation: general(),
            row: RowId::from_stored(row),
        };
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(started(0, 0));
        side.apply(listing(3, 9));
        side.apply(moves(1));
        side.apply(moves(1));
        assert_eq!(count(&side), Some(2), "moved once");
        assert_eq!(side.hidden_rows(), 1);
        assert!(side.take_problems().is_empty(), "announces nothing");
        side.apply(listing(3, 9));
        assert_eq!(count(&side), Some(2), "the relist kept the move");
        assert_eq!(side.hidden_rows(), 1);
        // A damaged card committed after the counts were read was never in
        // them: it is a row not shown, and the count stands.
        side.apply(moves(50));
        assert_eq!(count(&side), Some(2), "above the mark: nothing to move");
        assert_eq!(side.hidden_rows(), 2);
        // A relist read after it counts it, as a card: moved off again.
        side.apply(listing(4, 50));
        assert_eq!(count(&side), Some(2), "the relist that counts it moves it");

        let cap = i64::try_from(crate::facade::TOLD_SET_ASIDE_CAP).unwrap();
        for row in 2..=cap + 5 {
            side.apply(moves(row));
        }
        assert_eq!(side.hidden_rows(), crate::facade::TOLD_SET_ASIDE_CAP);
    }

    /// The kept count is the start's, then each relist's, replaced.
    /// Mutation: the relist's count not applied.
    #[test]
    fn the_kept_count_is_the_starts_then_each_relists() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(Update::Started(Box::new(crate::protocol::Start {
            pending: Vec::new(),
            summaries: Vec::new(),
            counted_through: None,
            undecodable_unread: 0,
            undecodable_other: 0,
            set_aside: Vec::new(),
            kept: 3,
            contacts: Ok(Vec::new()),
            identity: None,
            migrated: None,
            cards_shared: Vec::new(),
            migrated_unread: None,
            channels: crate::protocol::ChannelsStart::default(),
        })));
        assert_eq!(side.kept_rows(), 3);
        side.apply(Update::SummariesListed {
            summaries: Vec::new(),
            counted_through: None,
            undecodable: 0,
            kept: 2,
        });
        assert_eq!(side.kept_rows(), 2, "replaced, not added");
    }

    #[test]
    fn a_relist_that_could_not_be_read_is_a_problem() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(Update::UnreadNotListed(Failure::StorageUnavailable));
        assert_eq!(
            side.take_problems(),
            [Problem::UnreadNotListed(Failure::StorageUnavailable)]
        );
    }

    /// #414 F2, F9, F10: an Undo whose card could not be judged again
    /// drops its confirmation row through `apply`, and a failed read after
    /// a card's answer is its own problem, not an unread listing.
    #[test]
    fn an_undo_not_restored_drops_its_row_and_a_failed_read_back_is_its_own_problem() {
        use interweave_human_chat_protocol::Card;
        use interweave_human_store::RowId;
        use interweave_human_ui_model::{
            CardOutcome, ContactView, KeyView, Proposal, ProposalContext,
        };
        use interweave_transport_api::TransportIdentity;
        let peer = TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
            .expect("a PeerId");
        let endpoint = endpoint_id("human");
        let row = RowId::from_stored(3);
        let key = ConversationKey::Direct {
            peer: peer.clone(),
            endpoint: Some(endpoint.clone()),
        };
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(Update::ReceivedCard(Box::new(Proposal {
            row,
            peer: peer.clone(),
            endpoint,
            card: Card {
                app_message_id: "0".repeat(32),
                name: "Ada".to_owned(),
                surname: None,
                photo: None,
                identity_key: [1; 32],
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: 1,
            context: ProposalContext {
                updates: None,
                shares_node: Vec::new(),
                same_name: Vec::new(),
                key_matches: Vec::new(),
                key: KeyView::New,
                fingerprint: "0123456789abcdef".to_owned(),
                changes_nothing: false,
                values: interweave_human_ui_model::ValueChanges::default(),
            },
        })));
        side.apply(Update::CardResolved {
            row,
            outcome: CardOutcome::Accepted {
                contact_id: "c1".to_owned(),
                name: "Ada".to_owned(),
                created: false,
                photo_dropped: false,
                photo_removed: false,
            },
        });
        side.apply(Update::ContactDirectory(Ok(vec![
            interweave_human_ui_model::DirectoryContact {
                view: ContactView {
                    contact_id: "c1".to_owned(),
                    name: "Ada".to_owned(),
                    name_from_card: true,
                    name_at: None,
                    photo_from_card: None,
                    photo_at: None,
                    photo: None,
                    routes: Vec::new(),
                },
                has_photo: false,
            },
        ])));
        assert_eq!(side.model().card_answers(&key).len(), 1);
        side.apply(Update::CardsNotRead(Failure::Corrupt));
        side.apply(Update::ProposalNotRestored(row));
        assert!(side.model().card_answers(&key).is_empty(), "the row goes");
        assert_eq!(
            side.take_problems(),
            [Problem::CardsNotRead(Failure::Corrupt)]
        );
    }

    #[test]
    fn the_daemon_seen_reaches_the_model() {
        use interweave_human_client_api::{ClientEvent, SessionState};
        use interweave_human_ui_model::SessionNotice;
        let mut side = ModelSide::new(Nothing, Nothing);
        side.apply(Update::Client(ClientEvent::Session(
            SessionState::Reconnecting {
                attempt: 1,
                next_at: 0,
            },
        )));
        side.daemon_seen(Some(false));
        assert_eq!(side.model().session_notice(), Some(SessionNotice::NoDaemon));
        side.daemon_seen(Some(true));
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::Reconnecting)
        );
    }

    /// The daemon's presence is told to every identity held, not only the
    /// one in front (#769 r1 F1): reported absent while the first is in
    /// front, the second reads no daemon when it comes forward; returned
    /// while the second is behind, the first reads no stale no-daemon
    /// when it comes back. Mutation: `tell_all` telling the front alone.
    #[test]
    fn the_daemon_seen_reaches_every_identity_held() {
        use interweave_human_client_api::{ClientEvent, SessionState};
        use interweave_human_ui_model::SessionNotice;
        let reconnecting = || {
            Update::Client(ClientEvent::Session(SessionState::Reconnecting {
                attempt: 1,
                next_at: 0,
            }))
        };
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        side.apply(reconnecting());
        assert!(side.apply_as(&second(), reconnecting()));
        side.daemon_seen(Some(false));
        assert!(side.switch(&second(), |_| {}));
        assert_eq!(side.model().session_notice(), Some(SessionNotice::NoDaemon));

        side.daemon_seen(Some(true));
        assert!(side.switch(&first(), |_| {}));
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::Reconnecting),
            "no stale no-daemon"
        );
        assert_eq!(
            side.model_of(&second()).unwrap().session_notice(),
            Some(SessionNotice::Reconnecting)
        );
    }

    /// A model made in `hold` after the daemon was reported reads it.
    /// Mutation: `hold` not telling the model it makes.
    #[test]
    fn a_model_made_in_hold_reads_the_daemon_already_seen() {
        use interweave_human_client_api::{ClientEvent, SessionState};
        use interweave_human_ui_model::SessionNotice;
        let mut side = ModelSide::new(Nothing, Nothing);
        side.daemon_seen(Some(false));
        side.hold(&[first(), second()], &first());
        side.apply_as(
            &second(),
            Update::Client(ClientEvent::Session(SessionState::Reconnecting {
                attempt: 1,
                next_at: 0,
            })),
        );
        assert_eq!(
            side.model_of(&second()).unwrap().session_notice(),
            Some(SessionNotice::NoDaemon)
        );
    }

    #[test]
    fn problems_never_pass_the_cap_and_the_oldest_are_counted() {
        let mut side = ModelSide::new(Nothing, Nothing);
        let failed = |n: usize| Update::Failed {
            command: Command::MarkRead(RowId::from_stored(i64::try_from(n).expect("small"))),
            why: Failure::StorageUnavailable,
        };
        for n in 0..PROBLEM_CAP + 3 {
            side.apply(failed(n));
        }
        assert_eq!(side.problems_dropped(), 3);
        let problems = side.take_problems();
        assert_eq!(problems.len(), PROBLEM_CAP);
        assert_eq!(
            problems[0],
            Problem::Command {
                command: Command::MarkRead(RowId::from_stored(3)),
                why: Failure::StorageUnavailable
            },
            "the oldest three went"
        );
        assert!(side.take_problems().is_empty(), "taken means gone");
    }

    fn first() -> EndpointId {
        endpoint_id("human")
    }

    fn second() -> EndpointId {
        endpoint_id("second")
    }

    fn general() -> ConversationKey {
        ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("general").expect("a channel"),
        )
    }

    /// A surface that hands over `events` at the next take.
    struct Events(Vec<ViewEvent>);

    impl Surface for Events {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.0)
        }
    }

    /// The start's facts are the Service's, told to every identity held
    /// (rust-ui-dev-02's REPLY 01a2190d): a busy start told while the
    /// first is in front shows when the second comes forward; Try again
    /// in front leaves every model Starting, and a fact told after it
    /// (any `tell_all`) does not put Shown back; the P-up line seen on the
    /// first's Trust page is seen on the second's too, past the next
    /// tell. Mutations: `start_busy` telling the front alone -- the
    /// second reads no notice; `RetryStart` changing the front's model
    /// alone -- the next fact puts Shown back; the seen line not written
    /// to the facts -- the second offers the P-up notice again.
    #[test]
    fn a_retry_and_a_seen_line_outlive_the_next_fact_and_a_switch() {
        use interweave_human_ui_model::{KeyUnlock, SessionNotice};
        let mut side = ModelSide::new(Events(Vec::new()), Nothing);
        side.hold(&[first(), second()], &first());
        side.start_busy(Some(StartBusy::Shown));
        assert_eq!(
            side.model_of(&second()).unwrap().session_notice(),
            Some(SessionNotice::StartBusy(StartBusy::Shown)),
            "told to the identity behind"
        );
        side.unlock_facts(
            Some(UnlockFacts {
                in_force: KeyUnlock::BackgroundCompatible,
                configured: Some(KeyUnlock::UserPresence),
                pending: None,
                restart_needs_unlock: Some(false),
            }),
            7,
            false,
        );
        assert!(side.model_of(&second()).unwrap().unlock_notice(), "control");

        side.surface.0 = vec![
            ViewEvent::Intent(Intent::RetryStart),
            ViewEvent::Trust(TrustInput::Opened),
        ];
        let _ = side.turn();
        side.network_access(true);
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::StartBusy(StartBusy::Starting)),
            "the next tell keeps the retry"
        );
        assert!(!side.model().unlock_notice(), "the next tell keeps it seen");

        assert!(side.switch(&second(), |_| {}));
        assert_eq!(
            side.model().session_notice(),
            Some(SessionNotice::StartBusy(StartBusy::Starting))
        );
        assert!(!side.model().unlock_notice(), "seen for this start");
    }

    /// Named, the model shown so far is the front's, drafts and all, and
    /// every other identity held has a model of its own, empty; a second
    /// naming changes nothing. Mutations: `hold` giving the front a fresh
    /// model -- the draft is gone; `hold` naming again -- the front moves.
    #[test]
    fn naming_the_held_identities_keeps_the_model_shown_as_the_fronts() {
        let mut side = ModelSide::new(Nothing, Nothing);
        assert_eq!(side.front(), None);
        side.model.draft_changed(general(), "written".to_owned());
        assert!(side.hold(&[first(), second()], &first()));
        assert_eq!(side.front(), Some(&first()));
        let shown = side.model_of(&first()).expect("the front's");
        assert_eq!(shown.composer(&general()).draft, "written");
        let behind = side.model_of(&second()).expect("its own");
        assert!(behind.drafts().is_empty(), "a model of its own");
        assert!(side.model_of(&endpoint_id("gone")).is_none());

        assert!(!side.hold(&[first(), second()], &second()));
        assert_eq!(side.front(), Some(&first()), "named once");
    }

    /// A surface counting its renders.
    #[derive(Default)]
    struct Counting {
        renders: usize,
    }

    impl Surface for Counting {
        fn render(&mut self, _model: &UiModel) {
            self.renders += 1;
        }
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }
    }

    /// An update for an identity behind the front applies to that
    /// identity's model, and draws nothing: the front's model is as it
    /// was, the surface is not drawn, and the identity's model holds it
    /// when it comes in front; a session of it that became ready owes its
    /// lists' reads to that identity, asked once it is in front. An
    /// update for an identity not held, or to a model side never named,
    /// applies to nothing. Mutations: `apply_as` applying to the front's
    /// model -- the front counts the rows; `exchange` leaving
    /// `reads_owed` out -- the reads are asked as the front.
    #[test]
    fn an_update_for_an_identity_behind_applies_to_its_model_and_draws_nothing() {
        let mut unnamed = ModelSide::new(Counting::default(), Nothing);
        assert!(!unnamed.apply_as(&first(), relisted(3)), "never named");
        assert_eq!(unnamed.model().rows_not_shown(), 0);

        let mut side = ModelSide::new(Counting::default(), Nothing);
        side.hold(&[first(), second()], &first());
        assert!(side.apply_as(&second(), relisted(3)));
        assert!(side.apply_as(
            &second(),
            Update::Client(ClientEvent::Session(SessionState::Ready { endpoint: None }))
        ));
        assert!(!side.apply_as(&endpoint_id("gone"), relisted(5)));
        assert_eq!(side.surface().renders, 0, "nothing drawn");
        assert_eq!(side.model().rows_not_shown(), 0, "the front's is as it was");
        assert_eq!(side.hidden_rows(), 0);
        assert_eq!(
            side.model_of(&second()).expect("held").rows_not_shown(),
            3,
            "its own model holds it"
        );
        assert!(side.turn().is_empty(), "the front owes no reads");

        let mut sent = Vec::new();
        assert!(side.switch(&second(), |c| sent.push(c)));
        assert_eq!(side.hidden_rows(), 3, "shown at once in front");
        assert_eq!(side.model().rows_not_shown(), 3);
        let reads = side.turn();
        assert!(
            reads.contains(&Command::ReadTrust) && reads.contains(&Command::ReadAddresses),
            "its reads, asked in front: {reads:?}"
        );
    }

    /// What a recording surface and the crossing saw, in one order.
    type Log = std::rc::Rc<std::cell::RefCell<Vec<String>>>;

    #[derive(Default)]
    struct Recording {
        log: Log,
        events: Vec<ViewEvent>,
        /// Handed back by the next `front_changed`.
        leaving: Vec<ViewEvent>,
    }

    impl Surface for Recording {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.events)
        }
        fn front_changed(
            &mut self,
            old: &EndpointId,
            new: &EndpointId,
            left: &UiModel,
        ) -> Vec<ViewEvent> {
            self.log.borrow_mut().push(format!(
                "told {} {} snackbar={} drafts={}",
                name(old),
                name(new),
                left.identities().switch_snackbar().is_some(),
                left.drafts().len()
            ));
            std::mem::take(&mut self.leaving)
        }
    }

    fn name(e: &EndpointId) -> &'static str {
        [("human", first()), ("second", second())]
            .into_iter()
            .find(|(_, id)| id == e)
            .map_or("?", |(n, _)| n)
    }

    /// A surface whose person pressed `intents`, handed over at the
    /// first take.
    struct Pressed(Vec<IdentityIntent>);

    impl Surface for Pressed {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }
        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut self.0)
        }
    }

    fn key_of(endpoint: &EndpointId) -> IdentityKey {
        IdentityKey::new(endpoint.as_str())
    }

    /// Try again names its identity, and that identity's re-open is sent
    /// as its own whichever is in front: one behind the front is
    /// reopened as itself; one not held sends nothing; the other acts
    /// send nothing. Mutations: the crossing naming the front -- the
    /// identity behind is reopened as the first; `take_identity_acts`
    /// not draining the surface -- nothing is sent.
    #[test]
    fn try_again_reopens_the_identity_it_names_and_no_other() {
        let mut side = ModelSide::new(
            Pressed(vec![
                IdentityIntent::OpenSwitcher,
                IdentityIntent::TryAgain(key_of(&second())),
                IdentityIntent::TryAgain(key_of(&endpoint_id("gone"))),
            ]),
            Nothing,
        );
        side.hold(&[first(), second()], &first());
        let mut sent = Vec::new();
        side.take_identity_acts(0, |c| sent.push(c));
        assert_eq!(
            sent,
            [Crossing::Command {
                identity: second(),
                command: Command::Reopen,
            }]
        );
        side.take_identity_acts(0, |c| sent.push(c));
        assert_eq!(sent.len(), 1, "taken once");
    }

    /// The held identities reach every model, the front's and each
    /// behind, and each model is in front of its own identity; a refused
    /// list changes no model. Mutations: `held_changed` telling the
    /// front's model alone -- the model behind holds none; not starting
    /// each model on its own -- the model behind has the first in front.
    #[test]
    fn the_held_identities_reach_every_model_each_in_front_of_its_own() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first(), second()], &first());
        let list = vec![held(first().as_str(), true), held(second().as_str(), false)];
        side.held_changed(&list).expect("taken");
        for identity in [first(), second()] {
            let identities = side.model_of(&identity).expect("held").identities();
            assert_eq!(identities.held(), list.as_slice(), "{identity:?}");
            assert_eq!(identities.front(), Some(&key_of(&identity)));
        }
        let twice = vec![list[0].clone(), list[0].clone()];
        assert!(side.held_changed(&twice).is_err());
        assert_eq!(
            side.model_of(&second()).expect("held").identities().held(),
            list.as_slice(),
            "kept"
        );
    }

    fn held(key: &str, is_first: bool) -> interweave_human_ui_model::HeldIdentity {
        interweave_human_ui_model::HeldIdentity {
            key: interweave_human_ui_model::IdentityKey::new(key),
            card_name: None,
            card_saved: false,
            alias: key.to_owned(),
            state: interweave_human_ui_model::IdentityState::Ready,
            is_first,
            is_default: is_first,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }
    }

    /// A switch, on the model side: the old front's pending acts are
    /// drained into commands and sent as the old front, its switch
    /// snackbar closes, the surface is told with the old front's model
    /// still shown, and only then do the models change places and the
    /// switch go, naming the new front -- the last thing sent, so a facade
    /// carrying out what it is sent in order runs the old front's
    /// commands before its swap. A switch to the identity in front, to
    /// one not held, or on a side never named, does nothing at all.
    /// Mutations: the switch sent before the drained commands; the
    /// commands sent as the new front; the drain skipped; the snackbar
    /// closed after the surface is told (`snackbar=true`); the surface
    /// told after the models change places (`drafts=0`); the snackbar
    /// closed after the exchange (the new front's closes, the old's
    /// stays).
    #[test]
    fn a_switch_drains_sends_closes_tells_then_names_the_new_front() {
        let log: Log = std::rc::Rc::default();
        let mut never = ModelSide::new(
            Recording {
                log: log.clone(),
                events: vec![ViewEvent::Intent(Intent::Reopen)],
                leaving: Vec::new(),
            },
            Nothing,
        );
        assert!(!never.switch(&second(), |_| log.borrow_mut().push("sent".into())));
        let mut side = ModelSide::new(
            Recording {
                log: log.clone(),
                events: vec![ViewEvent::Intent(Intent::Reopen)],
                leaving: Vec::new(),
            },
            Nothing,
        );
        side.hold(&[first(), second()], &first());
        let send = |c: Crossing| {
            let line = match c {
                Crossing::Command { identity, command } => {
                    format!("command {} {command:?}", name(&identity))
                }
                Crossing::Front(to) => format!("front {}", name(&to)),
            };
            log.borrow_mut().push(line);
        };
        assert!(!side.switch(&first(), send));
        assert!(!side.switch(&endpoint_id("gone"), send));
        assert!(log.borrow().is_empty(), "nothing done: {:?}", log.borrow());

        // The old front shows a switch's snackbar and holds a draft.
        side.model.draft_changed(general(), "written".to_owned());
        let identities = side.model.identities_mut();
        identities
            .held_changed(vec![held("a", true), held("b", false)])
            .expect("two held");
        identities.start(None);
        identities.switch(&interweave_human_ui_model::IdentityKey::new("b"), false);
        assert!(side.model().identities().switch_snackbar().is_some());

        assert!(side.switch(&second(), send));
        assert_eq!(
            *log.borrow(),
            [
                "command human Reopen",
                "told human second snackbar=false drafts=1",
                "front second",
            ]
        );
        assert_eq!(side.front(), Some(&second()));
        let left = side.model_of(&first()).expect("still held");
        assert!(left.identities().switch_snackbar().is_none(), "closed");
        assert_eq!(left.drafts().len(), 1, "kept behind");
        assert!(side.model().drafts().is_empty(), "the new front's shown");
    }

    /// What the surface hands back as it is told of a switch -- the
    /// closing of the pages it closes for it -- is applied to the old
    /// front's model before it goes behind, and what that asks is sent
    /// as the old front's, ahead of the switch. Mutations: what is handed
    /// back dropped -- nothing is sent ahead of the switch; applied after
    /// the models change places -- the old model's add page stays open.
    #[test]
    fn a_switch_applies_what_the_surface_hands_back_to_the_old_model() {
        use interweave_human_ui_model::PeersInput;
        let log: Log = std::rc::Rc::default();
        let mut side = ModelSide::new(
            Recording {
                log: log.clone(),
                ..Recording::default()
            },
            Nothing,
        );
        side.hold(&[first(), second()], &first());
        let _ = side.model.peers_input(PeersInput::OpenAdd);
        assert!(side.model().peers().add_open(), "control: open");
        side.surface_mut().leaving = vec![
            ViewEvent::Peers(PeersInput::Close),
            ViewEvent::Intent(Intent::ForgetOwnPhoto),
        ];
        let mut sent = Vec::new();
        assert!(side.switch(&second(), |c| sent.push(c)));
        assert_eq!(
            sent,
            [
                Crossing::Command {
                    identity: first(),
                    command: Command::ForgetOwnPhoto,
                },
                Crossing::Front(second()),
            ]
        );
        let left = side.model_of(&first()).expect("held");
        assert!(!left.peers().add_open(), "closed in the old model");
    }

    /// What one identity has in flight is its own: a command its model
    /// sent and that is not answered holds back the same command of that
    /// identity, never another's, across switches. Mutation: `exchange`
    /// leaving `in_flight` out -- the second identity's Reopen is held
    /// back as the first's.
    #[test]
    fn a_command_in_flight_is_its_identitys_own() {
        let log: Log = std::rc::Rc::default();
        let mut side = ModelSide::new(
            Recording {
                log,
                events: vec![ViewEvent::Intent(Intent::Reopen)],
                leaving: Vec::new(),
            },
            Nothing,
        );
        side.hold(&[first(), second()], &first());
        assert_eq!(side.turn(), [Command::Reopen], "the first's, in flight");
        assert!(side.switch(&second(), |_| {}));
        side.surface_mut().events = vec![ViewEvent::Intent(Intent::Reopen)];
        assert_eq!(side.turn(), [Command::Reopen], "the second's own");
        assert!(side.switch(&first(), |_| {}));
        side.surface_mut().events = vec![ViewEvent::Intent(Intent::Reopen)];
        assert!(side.turn().is_empty(), "the first's still in flight");
        side.apply_as(&first(), Update::Done(Command::Reopen));
        side.surface_mut().events = vec![ViewEvent::Intent(Intent::Reopen)];
        assert_eq!(side.turn(), [Command::Reopen], "answered: free again");
    }

    /// A person's surface: the identity acts and the view events it hands
    /// over at the next take, and a log of what it drew and was told,
    /// in the order the crossings were sent.
    struct Person {
        log: Log,
        events: Vec<ViewEvent>,
        intents: Vec<IdentityIntent>,
        add_intents: Vec<AddIntent>,
        /// The editor shows an unsaved change.
        unsaved: bool,
    }

    impl Surface for Person {
        fn unsaved_edit(&self) -> bool {
            self.unsaved
        }
        fn render(&mut self, model: &UiModel) {
            let ids = model.identities();
            self.log.borrow_mut().push(format!(
                "drawn {} switcher={}",
                ids.front().map_or("none", key_name),
                ids.switcher_open()
            ));
        }
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.events)
        }
        fn front_changed(
            &mut self,
            old: &EndpointId,
            new: &EndpointId,
            _left: &UiModel,
        ) -> Vec<ViewEvent> {
            self.log
                .borrow_mut()
                .push(format!("told {} {}", name(old), name(new)));
            Vec::new()
        }
        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut self.intents)
        }
        fn take_add_intents(&mut self) -> Vec<AddIntent> {
            std::mem::take(&mut self.add_intents)
        }
        fn show_chats(&mut self) {
            self.log.borrow_mut().push("show chats".to_owned());
        }
        fn show_front_chats(&mut self) {
            self.log.borrow_mut().push("show front chats".to_owned());
        }
    }

    fn key_name(k: &IdentityKey) -> &'static str {
        [("human", first()), ("second", second()), ("third", third())]
            .into_iter()
            .find(|(_, id)| id.as_str() == k.as_str())
            .map_or("?", |(n, _)| n)
    }

    fn third() -> EndpointId {
        endpoint_id("third")
    }

    /// A side holding the first and the second, the first in front, each
    /// model told both, and the person's acts logged with every crossing.
    fn person_side(log: &Log) -> ModelSide<Person, Nothing> {
        let mut side = ModelSide::new(
            Person {
                log: log.clone(),
                events: Vec::new(),
                intents: Vec::new(),
                add_intents: Vec::new(),
                unsaved: false,
            },
            Nothing,
        );
        side.hold(&[first(), second()], &first());
        side.held_changed(&[held(first().as_str(), true), held(second().as_str(), false)])
            .expect("two held");
        side
    }

    /// Open `opened` at `now`, every crossing into the log.
    fn open(side: &mut ModelSide<Person, Nothing>, opened: NotificationOpened, now: u64) -> bool {
        let log = side.surface().log.clone();
        side.open_notification(opened, now, |c| {
            let line = match c {
                Crossing::Command { identity, command } => {
                    format!("command {} {command:?}", name(&identity))
                }
                Crossing::Front(to) => format!("front {}", name(&to)),
            };
            log.borrow_mut().push(line);
        })
    }

    /// Identities §9: the notification of another identity switches to
    /// it as a switch is made -- the same order of crossings -- with the
    /// transition under way, which leaves once held its time; the
    /// notification of the identity in front switches and shows nothing
    /// more. Mutations: `Opening` not switching the model side -- the
    /// log has no `front second`; `opening_turn` not marking the
    /// Chats ready -- the transition never leaves; the front's own
    /// notification starting a transition.
    #[test]
    fn opening_another_identitys_notification_switches_with_the_transition() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&first())),
            0
        ));
        assert_eq!(
            *log.borrow(),
            ["show front chats"],
            "the front's own: its Chats, nothing crossed"
        );
        assert!(!side.model().identities().is_opening(), "no transition");
        log.borrow_mut().clear();

        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&second())),
            10
        ));
        assert_eq!(
            *log.borrow(),
            [
                "drawn human switcher=false",
                "told human second",
                "front second"
            ],
            "a switch's own order"
        );
        assert_eq!(side.front(), Some(&second()));
        assert!(side.model().identities().is_opening(), "the transition");
        assert_eq!(side.model().identities().front(), Some(&key_of(&second())));
        let ends = side.opening_turn(20).expect("held for its time");
        assert!(ends > 20);
        assert_eq!(side.opening_turn(ends), None, "left once held its time");
        assert!(!side.model().identities().is_opening());
    }

    /// A notification of no one identity: with news in one identity it is
    /// that identity's; in two or more it opens the switcher over the
    /// identity in front and switches nothing (§16 Q7 a). Mutation: the
    /// `OpenSwitcher` arm leaving the switcher closed fails the second
    /// half.
    #[test]
    fn a_notification_of_no_one_identity_follows_the_news() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        assert!(open(
            &mut side,
            NotificationOpened::NoOneIdentity(vec![key_of(&first()), key_of(&second())]),
            0
        ));
        assert!(side.model().identities().switcher_open(), "opened");
        assert_eq!(
            *log.borrow(),
            ["show chats"],
            "nothing switched; Chats under the switcher"
        );
        assert_eq!(side.front(), Some(&first()));

        assert!(open(
            &mut side,
            NotificationOpened::NoOneIdentity(vec![key_of(&second())]),
            5
        ));
        assert_eq!(side.front(), Some(&second()), "the one with news");
        assert!(side.model().identities().is_opening());
    }

    /// A notification that switches nothing -- the front's own, one of an
    /// identity not held, one of no one identity with news in none --
    /// asks the surface for Chats, which closes the page the person was
    /// on; one that begins a transition does not, its Chats being what
    /// the transition ends in. Mutations: the `ShowChats` arm dropping
    /// `show_front_chats`, or calling `show_chats` in its place -- the
    /// first two asserts fail; the `Opening` arm calling it -- the last
    /// fails.
    #[test]
    fn a_notification_that_switches_nothing_shows_chats() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        for opened in [
            NotificationOpened::Identity(key_of(&first())),
            NotificationOpened::Identity(IdentityKey::new("not-held")),
            NotificationOpened::NoOneIdentity(Vec::new()),
        ] {
            assert!(open(&mut side, opened, 0));
            assert_eq!(*log.borrow(), ["show front chats"]);
            log.borrow_mut().clear();
        }
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&second())),
            1
        ));
        assert!(
            !log.borrow()
                .iter()
                .any(|l| l == "show chats" || l == "show front chats")
        );
    }

    /// Nothing is opened before the identities are named: the caller
    /// keeps the open. Mutation: dropping the `identity` guard fails it.
    #[test]
    fn a_notification_opened_before_the_identities_are_named_is_not_taken() {
        let mut side = ModelSide::new(Nothing, Nothing);
        assert!(!side.open_notification(
            NotificationOpened::Identity(key_of(&second())),
            0,
            |_| panic!("nothing crosses")
        ));
    }

    /// Act `intents` as the person, every crossing into the log.
    fn act(side: &mut ModelSide<Person, Nothing>, intents: Vec<IdentityIntent>) {
        act_at(side, 0, intents);
    }

    /// As [`act`], at `now` (ms).
    fn act_at(side: &mut ModelSide<Person, Nothing>, now: u64, intents: Vec<IdentityIntent>) {
        side.surface_mut().intents = intents;
        let log = side.surface().log.clone();
        side.take_identity_acts(now, |c| {
            let line = match c {
                Crossing::Command { identity, command } => {
                    format!("command {} {command:?}", name(&identity))
                }
                Crossing::Front(to) => format!("front {}", name(&to)),
            };
            log.borrow_mut().push(line);
        });
    }

    /// A row chosen in the open switcher brings its identity in front in
    /// the switch's order: the old front's pending acts drained and sent
    /// as its own, with the old front's model drawn naming the old
    /// identity, the surface told, then the switch sent. The new front's
    /// model shows the switcher closed, the switch's snackbar and the
    /// switch asked for focus (F3), with Switch back to the old front;
    /// the model left behind is in front of its own with its switcher
    /// closed. Mutations: the act decided on the front's model itself --
    /// the drain draws `second` over the first's rows; the decided state
    /// not given to the new front -- no snackbar; the model left not
    /// started on its own -- its switcher stays open; `take_identity_acts`
    /// routing nothing but Try again -- nothing is sent.
    #[test]
    fn a_choice_in_the_switcher_brings_the_identity_in_front_in_the_switchs_order() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        act(&mut side, vec![IdentityIntent::OpenSwitcher]);
        assert!(side.model().identities().switcher_open(), "opened");
        assert!(log.borrow().is_empty(), "opening sends nothing");
        let opened = side.model().identities().focus_request();
        assert_eq!(
            opened.map(|(_, f)| f),
            Some(interweave_human_ui_model::IdentityFocus::SwitcherTitle)
        );

        side.surface_mut().events = vec![ViewEvent::Intent(Intent::Reopen)];
        act(&mut side, vec![IdentityIntent::Choose(key_of(&second()))]);
        assert_eq!(
            *log.borrow(),
            [
                "drawn human switcher=true",
                "command human Reopen",
                "told human second",
                "front second",
            ]
        );
        assert_eq!(side.front(), Some(&second()));
        let ids = side.model().identities();
        assert_eq!(ids.front(), Some(&key_of(&second())));
        assert_eq!(ids.previous(), Some(&key_of(&first())));
        assert!(!ids.switcher_open(), "closed by the choice");
        assert!(ids.switch_snackbar().is_some(), "the switch's snackbar");
        let (seq, focus) = ids.focus_request().expect("asked");
        assert_eq!(focus, interweave_human_ui_model::IdentityFocus::Switch);
        assert!(Some(seq) > opened.map(|(s, _)| s), "a new request");
        let left = side.model_of(&first()).expect("kept").identities();
        assert_eq!(left.front(), Some(&key_of(&first())), "its own");
        assert!(!left.switcher_open(), "closed behind");
        assert!(left.switch_snackbar().is_none());
    }

    /// Switch back on the switch's snackbar brings the previous identity
    /// in front again, through the same switch, its snackbar a new one;
    /// a Switch back naming a snackbar no longer up does nothing.
    /// Mutation: Switch back left unrouted -- the second stays in front.
    #[test]
    fn switch_back_on_the_snackbar_brings_the_previous_identity_in_front() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        act(&mut side, vec![IdentityIntent::OpenSwitcher]);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&second()))]);
        let shown = side.model().identities().switch_snackbar().expect("up").id;
        log.borrow_mut().clear();

        act(&mut side, vec![IdentityIntent::SwitchBack(shown + 7)]);
        assert!(log.borrow().is_empty(), "not the one up");
        assert_eq!(side.front(), Some(&second()));

        act(&mut side, vec![IdentityIntent::SwitchBack(shown)]);
        assert_eq!(
            *log.borrow(),
            [
                "drawn second switcher=false",
                "told second human",
                "front human"
            ]
        );
        assert_eq!(side.front(), Some(&first()));
        let ids = side.model().identities();
        assert_eq!(ids.front(), Some(&key_of(&first())));
        assert_eq!(ids.previous(), Some(&key_of(&second())));
        let back = ids.switch_snackbar().expect("its own snackbar").id;
        assert!(back > shown, "a new snackbar, announced");
    }

    /// A choice or a Switch back while the surface's editor holds an
    /// unsaved change is held by the front's model, asked, and nothing
    /// sent or told; Continue editing drops it, the first still in front;
    /// Close without saving carries it on through the switch, in the
    /// switch's order. Mutation: `identity_act` deciding with no unsaved
    /// edit -- the second comes in front unasked.
    #[test]
    fn an_unsaved_edit_holds_the_switch_until_the_answer() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        side.surface_mut().unsaved = true;
        act(&mut side, vec![IdentityIntent::OpenSwitcher]);
        log.borrow_mut().clear();
        act(&mut side, vec![IdentityIntent::Choose(key_of(&second()))]);
        assert!(log.borrow().is_empty(), "nothing sent: {:?}", log.borrow());
        assert_eq!(side.front(), Some(&first()));
        assert!(side.model().identities().discard_asked(), "asked");

        act(&mut side, vec![IdentityIntent::KeepEditing]);
        assert!(!side.model().identities().discard_asked());
        assert_eq!(side.front(), Some(&first()), "the switch not made");
        assert!(log.borrow().is_empty());

        act(&mut side, vec![IdentityIntent::OpenSwitcher]);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&second()))]);
        log.borrow_mut().clear();
        act(&mut side, vec![IdentityIntent::DiscardChanges]);
        assert_eq!(
            *log.borrow(),
            [
                "drawn human switcher=false",
                "told human second",
                "front second"
            ]
        );
        assert_eq!(side.front(), Some(&second()));
        assert!(!side.model().identities().discard_asked());
        assert!(
            side.model_of(&first())
                .is_some_and(|m| !m.identities().discard_asked()),
            "nothing held behind"
        );

        // Switch back on the snackbar is held alike.
        let shown = side.model().identities().switch_snackbar().expect("up").id;
        log.borrow_mut().clear();
        act(&mut side, vec![IdentityIntent::SwitchBack(shown)]);
        assert!(log.borrow().is_empty());
        assert_eq!(side.front(), Some(&second()));
        assert!(side.model().identities().discard_asked());
    }

    /// Close without saving toward an identity the list holds and this
    /// side has no model for switches nothing, and the model in front
    /// holds nothing after: the answer was taken, so no later switch is
    /// held for a dialog no one opens. Mutation: the front's model kept
    /// as it was when the decided copy is dropped -- still asked.
    #[test]
    fn close_without_saving_toward_no_model_leaves_nothing_held() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        side.surface_mut().unsaved = true;
        act(&mut side, vec![IdentityIntent::OpenSwitcher]);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&third()))]);
        assert!(side.model().identities().discard_asked(), "asked");
        act(&mut side, vec![IdentityIntent::DiscardChanges]);
        assert_eq!(side.front(), Some(&first()), "no model: nothing switched");
        assert!(!side.model().identities().discard_asked(), "nothing held");
    }

    /// A notification of another identity opened over an unsaved card
    /// edit is held behind the discard dialog; Close without saving, as
    /// the surface answers it, carries the opening on as the open itself
    /// does -- the switch in the switch's order, the transition under way
    /// from the answer's moment -- and the dialog is gone; Keep editing
    /// switches nothing and drops it. Mutations: `identity_act` taking
    /// Close without saving as `act` -- no `front second`, the dialog
    /// held; `carry_opening` not switching -- the same; the answer's `now`
    /// replaced by 0 -- the transition's end is wrong.
    #[test]
    fn close_without_saving_carries_on_a_held_notification_opening() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        side.surface_mut().unsaved = true;
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&second())),
            5
        ));
        assert!(side.model().identities().discard_asked(), "asked");
        assert!(log.borrow().iter().all(|l| !l.starts_with("front")));
        assert_eq!(side.front(), Some(&first()), "held");

        act_at(&mut side, 1_000, vec![IdentityIntent::DiscardChanges]);
        assert_eq!(side.front(), Some(&second()), "carried on");
        assert!(
            log.borrow().iter().any(|l| l == "front second"),
            "crossed: {:?}",
            log.borrow()
        );
        assert!(!side.model().identities().discard_asked(), "dialog gone");
        assert!(side.model().identities().is_opening(), "transition begun");
        let ends = side.opening_turn(1_000).expect("it ends");
        assert!(ends > 1_000, "begun at the answer's moment, not before");

        let log2: Log = std::rc::Rc::default();
        let mut kept = person_side(&log2);
        kept.surface_mut().unsaved = true;
        assert!(open(
            &mut kept,
            NotificationOpened::Identity(key_of(&second())),
            5
        ));
        act_at(&mut kept, 1_000, vec![IdentityIntent::KeepEditing]);
        assert_eq!(kept.front(), Some(&first()), "no switch");
        assert!(!kept.model().identities().discard_asked(), "dialog gone");
        assert!(log2.borrow().iter().all(|l| !l.starts_with("front")));
    }

    /// A notification that would switch nothing -- the front's own, one
    /// of no one identity with news in two -- opened over an unsaved card
    /// edit is held and asked first: the surface is not told to close
    /// anything. Close without saving then shows what the notification
    /// decides, once; Keep editing shows nothing. Mutations: the early
    /// hold in `open_notification` dropped -- the first assert fails
    /// (`show front chats` logged at once); `discard_confirmed` not
    /// re-deciding the held notification -- the answer's log is empty.
    #[test]
    fn a_notification_that_switches_nothing_is_held_over_an_unsaved_edit() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        side.surface_mut().unsaved = true;
        for (opened, shown) in [
            (
                NotificationOpened::Identity(key_of(&first())),
                "show front chats",
            ),
            (
                NotificationOpened::NoOneIdentity(vec![key_of(&second()), key_of(&third())]),
                "show chats",
            ),
        ] {
            assert!(open(&mut side, opened.clone(), 5));
            assert!(side.model().identities().discard_asked(), "asked");
            assert!(log.borrow().is_empty(), "nothing shown: {:?}", log.borrow());

            act_at(&mut side, 9, vec![IdentityIntent::KeepEditing]);
            assert!(!side.model().identities().discard_asked(), "dropped");
            assert!(log.borrow().is_empty(), "kept: {:?}", log.borrow());

            assert!(open(&mut side, opened, 5));
            act_at(&mut side, 9, vec![IdentityIntent::DiscardChanges]);
            assert!(!side.model().identities().discard_asked(), "dialog gone");
            assert_eq!(*log.borrow(), [shown]);
            log.borrow_mut().clear();
        }
    }

    /// Contact-cards design 5.3, "A notification opened while Share runs",
    /// and section 9 item 31 (g): a notification of another identity, or
    /// of the identity in front, opened while the share sheet's Share runs
    /// waits with nothing asked, nothing shown and nothing crossed; once
    /// the row is made it is carried out at the next take, as if opened
    /// at that moment (the transition timed from then); once nothing was
    /// sent it is dropped, the identity in front staying. Opened while the
    /// line shows, it goes at once. Mutations (as run): the hold dropped
    /// from `open_notification` -- fails on "held: nothing crossed";
    /// `share_ended` keeping the opening whatever the ending -- fails on
    /// "not sent: dropped"; the take not carrying it -- fails on "made:
    /// carried".
    #[test]
    fn a_notification_opened_while_a_share_runs_waits_for_its_ending() {
        let shared = || ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(
                "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
            )
            .expect("a PeerId"),
            endpoint: Some(first()),
        };
        for (notice, carried) in [(second(), "front second"), (first(), "show front chats")] {
            for made in [true, false] {
                let log: Log = std::rc::Rc::default();
                let mut side = person_side(&log);
                let share = side
                    .command_for(Intent::ShareCard(shared()))
                    .expect("issued");
                assert!(open(
                    &mut side,
                    NotificationOpened::Identity(key_of(&notice)),
                    5
                ));
                act_at(&mut side, 9, Vec::new());
                assert!(log.borrow().is_empty(), "held: nothing crossed");
                assert!(!side.model().identities().discard_asked(), "nothing asked");
                assert!(!side.model().identities().is_opening(), "no transition");
                side.apply(if made {
                    Update::Done(share)
                } else {
                    Update::Failed {
                        command: share,
                        why: Failure::CardNotSent,
                    }
                });
                act_at(&mut side, 1_000, Vec::new());
                if made {
                    assert!(
                        log.borrow().iter().any(|l| l == carried),
                        "made: carried: {:?}",
                        log.borrow()
                    );
                    if notice == second() {
                        assert_eq!(side.front(), Some(&second()));
                        assert_eq!(
                            side.opening_turn(1_000),
                            Some(1_000 + interweave_human_ui_model::SWITCHING_HOLD_MS),
                            "timed from the moment it was carried"
                        );
                    }
                } else {
                    assert!(
                        log.borrow().is_empty(),
                        "not sent: dropped: {:?}",
                        log.borrow()
                    );
                    assert_eq!(side.front(), Some(&first()), "the front stays");
                    assert!(!side.model().identities().is_opening());
                }
                act_at(&mut side, 2_000, Vec::new());
                let crossed = log.borrow().iter().filter(|l| *l == carried).count();
                assert_eq!(crossed, usize::from(made), "once");
            }
        }

        // The line shows: an opening goes at once.
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        let share = side
            .command_for(Intent::ShareCard(shared()))
            .expect("issued");
        side.apply(Update::Failed {
            command: share,
            why: Failure::CardNotSent,
        });
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&second())),
            5
        ));
        assert!(
            log.borrow().iter().any(|l| l == "front second"),
            "at once: {:?}",
            log.borrow()
        );
    }

    /// Contact-cards design 5.3, "When something other than the person's
    /// action on the sheet closes the sheet": an opening held behind a
    /// Share is not dropped when the sheet closes before Share answers --
    /// its answer lost at a stop (`AnswerLost`) or the identity in front
    /// leaving the held list, its model dropped -- but carried out at the
    /// next take as if opened then, once. Mutations (as run):
    /// `UiModel::share_lost` dropping the opening -- fails on "carried"
    /// for both; `drop_departed` not keeping it -- fails on "carried" for
    /// the leaving front alone.
    #[test]
    fn an_opening_held_behind_a_share_outlives_its_front_leaving() {
        let shared = || ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(
                "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
            )
            .expect("a PeerId"),
            endpoint: Some(first()),
        };
        for leaving in [false, true] {
            let log: Log = std::rc::Rc::default();
            let mut side = person_side(&log);
            let share = side
                .command_for(Intent::ShareCard(shared()))
                .expect("issued");
            assert!(open(
                &mut side,
                NotificationOpened::Identity(key_of(&second())),
                5
            ));
            act_at(&mut side, 9, Vec::new());
            assert!(log.borrow().is_empty(), "held: {:?}", log.borrow());
            let carried = if leaving {
                side.held_changed(&[held(second().as_str(), true)])
                    .expect("one held");
                assert_eq!(side.front(), Some(&second()), "control: it left");
                // The identity in front now is the notification's.
                "show front chats"
            } else {
                side.apply(Update::Failed {
                    command: share,
                    why: Failure::AnswerLost,
                });
                "front second"
            };
            log.borrow_mut().clear();
            act_at(&mut side, 1_000, Vec::new());
            assert!(
                log.borrow().iter().any(|l| l == carried),
                "leaving {leaving}: carried: {:?}",
                log.borrow()
            );
            act_at(&mut side, 2_000, Vec::new());
            let crossed = log.borrow().iter().filter(|l| *l == carried).count();
            assert_eq!(crossed, 1, "leaving {leaving}: once");
        }
    }

    /// The acts that switch nothing change what the front's model shows
    /// and send nothing: the switcher closing, Your identities, the row
    /// in front chosen, a row of an identity held by the list with no
    /// model on this side (which closes the switcher as the row in front
    /// does), and a snackbar closing. Mutations: the non-switching acts
    /// not given to the front's model -- the switcher stays open; the
    /// no-model fallback left out -- the switcher stays open.
    #[test]
    fn acts_that_switch_nothing_change_the_front_and_send_nothing() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        let open = |side: &mut ModelSide<Person, Nothing>| {
            act(side, vec![IdentityIntent::OpenSwitcher]);
            assert!(side.model().identities().switcher_open());
        };
        open(&mut side);
        act(&mut side, vec![IdentityIntent::CloseSwitcher]);
        assert!(!side.model().identities().switcher_open(), "closed");

        open(&mut side);
        act(&mut side, vec![IdentityIntent::OpenIdentities]);
        assert!(
            !side.model().identities().switcher_open(),
            "Your identities"
        );

        open(&mut side);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&first()))]);
        assert!(
            !side.model().identities().switcher_open(),
            "the row in front"
        );

        // A third identity the list holds and this side has no model of.
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        open(&mut side);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&third()))]);
        let ids = side.model().identities();
        assert!(!ids.switcher_open(), "closed");
        assert_eq!(ids.front(), Some(&key_of(&first())), "nothing switched");
        assert_eq!(
            ids.focus_request().map(|(_, f)| f),
            Some(interweave_human_ui_model::IdentityFocus::Switch)
        );
        assert!(log.borrow().is_empty(), "nothing sent: {:?}", log.borrow());
        assert_eq!(side.front(), Some(&first()));

        // A switch, then its snackbar closed by its time.
        open(&mut side);
        act(&mut side, vec![IdentityIntent::Choose(key_of(&second()))]);
        let id = side.model().identities().switch_snackbar().expect("up").id;
        log.borrow_mut().clear();
        act(&mut side, vec![IdentityIntent::SnackbarClosed(id)]);
        assert!(side.model().identities().switch_snackbar().is_none());
        assert!(log.borrow().is_empty(), "nothing sent");
    }

    /// The person's acts on the add form, then the add acts they asked.
    fn form_acts(side: &mut ModelSide<Person, Nothing>, intents: Vec<AddIntent>) -> Vec<AddAct> {
        side.surface_mut().add_intents = intents;
        side.take_add_acts()
    }

    /// A side of two identities that can add, with Your identities open
    /// and its Add chosen: the form open, its seed unanswered.
    fn adding_side(log: &Log) -> (ModelSide<Person, Nothing>, Vec<AddAct>) {
        let mut side = person_side(log);
        side.can_add(true);
        act(
            &mut side,
            vec![IdentityIntent::OpenIdentities, IdentityIntent::Add],
        );
        let acts = side.take_add_acts();
        (side, acts)
    }

    fn created(endpoint: &EndpointId, card: CardSaved) -> AddTold {
        AddTold::Ended {
            outcome: AddOutcome::Created {
                endpoint: endpoint.clone(),
                alias: Some("anna".to_owned()),
            },
            card: Some(card),
        }
    }

    fn anna() -> AddIntent {
        AddIntent::Edited {
            name: "Anna".to_owned(),
            surname: String::new(),
        }
    }

    /// Your identities' opening is a settle moment (identities §6.2, the
    /// settle): one `ListOpened` per opening, none for an act on a list
    /// already open, another after it closed and opened again.
    /// Mutation: every act on the open list sent as an opening.
    #[test]
    fn opening_the_list_sends_one_settle_moment_per_opening() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        side.can_add(true);
        act(&mut side, vec![IdentityIntent::OpenIdentities]);
        assert_eq!(side.take_add_acts(), [AddAct::ListOpened]);
        act(&mut side, vec![IdentityIntent::OpenIdentities]);
        act(&mut side, vec![IdentityIntent::OpenRow(key_of(&second()))]);
        assert!(side.take_add_acts().is_empty(), "already open");
        act(
            &mut side,
            vec![IdentityIntent::ClosePage, IdentityIntent::CloseIdentities],
        );
        act(&mut side, vec![IdentityIntent::OpenIdentities]);
        assert_eq!(side.take_add_acts(), [AddAct::ListOpened], "opened again");
        assert!(log.borrow().is_empty(), "no crossing: {:?}", log.borrow());
    }

    /// The form's acts reach the facade side in the person's order (the
    /// roster's `add`): Add opens the form, `Opened`; Try again under
    /// `IdentityAddWaitsSeed` is `Opened` again; Create, once offered,
    /// carries the form's card; a leaving with changes asks first and goes
    /// as `Left` at Close without saving. Mutations: Try again sent as
    /// nothing; Create sent with no card's name.
    #[test]
    fn the_forms_acts_reach_the_facade_in_the_persons_order() {
        let log: Log = std::rc::Rc::default();
        let (mut side, mut acts) = adding_side(&log);
        side.add_told(AddTold::WaitsSeed);
        side.add_told(AddTold::NoSeed);
        acts.extend(form_acts(&mut side, vec![AddIntent::TryAgain]));
        side.add_told(AddTold::Offered);
        acts.extend(form_acts(&mut side, vec![anna(), AddIntent::Create]));
        side.add_told(AddTold::Ended {
            outcome: AddOutcome::Failed,
            card: None,
        });
        acts.extend(form_acts(&mut side, vec![AddIntent::Leave]));
        assert!(
            side.model()
                .identities()
                .add_form()
                .is_some_and(|f| f.view().discard.is_some()),
            "asked first"
        );
        acts.extend(form_acts(&mut side, vec![AddIntent::Discard(true)]));
        assert_eq!(
            acts,
            [
                AddAct::ListOpened,
                AddAct::Opened,
                AddAct::Opened,
                AddAct::Create {
                    name: "Anna".to_owned(),
                    surname: None,
                    photo: None,
                },
                AddAct::Left,
            ]
        );
        assert!(side.model().identities().add_form().is_none(), "left");
    }

    /// The form in the front's model, as drawn.
    fn form_view(side: &ModelSide<Person, Nothing>) -> interweave_human_ui_model::AddFormView {
        side.model()
            .identities()
            .add_form()
            .expect("a form is open")
            .view()
    }

    /// A model side made again over the same view, that can add.
    fn made_again(log: &Log) -> ModelSide<Person, Nothing> {
        let mut side = person_side(log);
        side.can_add(true);
        side
    }

    /// The form open on a side that offers Create, the card typed.
    fn offered_side(log: &Log) -> ModelSide<Person, Nothing> {
        let (mut side, _) = adding_side(log);
        side.add_told(AddTold::Offered);
        form_acts(&mut side, vec![anna()]);
        side
    }

    /// The network service stopping and starting under a form with no
    /// Create chosen (identities §6.2): the stop is a seed not answered,
    /// its line in Create's place with the fields kept and no act sent;
    /// Try again while stopped asks nothing and leaves the line; the start
    /// asks the seed once, as an `Opened`, and a second take asks no
    /// more; the seed answered puts Create back. Mutations run, each
    /// failing it: `carry_add` not applying the stop -- Create stays;
    /// Try again sent while stopped -- the acts assert fails; `carry_add`
    /// asking at the start whatever the form -- the second take is not
    /// empty; `take_add_carry` leaving the form in the old model -- the
    /// carried assert fails.
    #[test]
    fn a_start_asks_the_seed_once_for_a_form_with_no_key() {
        let log: Log = std::rc::Rc::default();
        let mut old = offered_side(&log);
        let carry = old.take_add_carry().expect("a form is open");
        assert!(old.model().identities().add_form().is_none(), "carried");

        let mut stopped = made_again(&log);
        stopped.add_service(false);
        stopped.carry_add(carry, false);
        let view = form_view(&stopped);
        assert_eq!(view.create, None);
        assert_eq!(
            view.in_place.map(|p| p.said.text),
            Some(interweave_human_ui_model::UiText::IdentityAddWaitsSeed)
        );
        assert_eq!(
            stopped
                .model()
                .identities()
                .add_form()
                .map(|f| f.values().name.clone()),
            Some("Anna".to_owned()),
            "the fields stay"
        );
        assert!(
            stopped.take_add_acts().is_empty(),
            "nothing asked at a stop"
        );

        assert!(
            form_acts(&mut stopped, vec![AddIntent::TryAgain]).is_empty(),
            "Try again while stopped reaches no daemon"
        );
        assert!(
            form_view(&stopped)
                .in_place
                .is_some_and(|p| p.try_again.is_some_and(|t| t.enabled)),
            "the line stays, Try again enabled again"
        );

        let carry = stopped.take_add_carry().expect("still open");
        let mut started = made_again(&log);
        started.add_service(true);
        started.carry_add(carry, true);
        assert_eq!(started.take_add_acts(), [AddAct::Opened], "one ask");
        assert!(started.take_add_acts().is_empty(), "once per start");
        assert!(
            form_view(&started)
                .in_place
                .is_some_and(|p| p.try_again.is_some_and(|t| !t.enabled && t.progress)),
            "Try again inert with its progress"
        );
        started.add_told(AddTold::Offered);
        assert!(form_view(&started).create.is_some_and(|c| !c.inert));
    }

    /// A seed not answered at the start leaves the line and asks no more
    /// until another start. Mutation: `NoSeed` re-asking -- the acts
    /// assert fails.
    #[test]
    fn a_seed_not_answered_at_the_start_leaves_the_line() {
        let log: Log = std::rc::Rc::default();
        let mut old = offered_side(&log);
        let carry = old.take_add_carry().expect("a form is open");
        let mut stopped = made_again(&log);
        stopped.carry_add(carry, false);
        let carry = stopped.take_add_carry().expect("still open");
        let mut started = made_again(&log);
        started.add_service(true);
        started.carry_add(carry, true);
        assert_eq!(started.take_add_acts(), [AddAct::Opened]);
        started.add_told(AddTold::NoSeed);
        assert!(started.take_add_acts().is_empty());
        assert!(
            form_view(&started)
                .in_place
                .is_some_and(|p| p.try_again.is_some_and(|t| t.enabled))
        );
    }

    /// A Create chosen (the form holds a key): the start shows no seed
    /// line and the line shown stays, and its `Opened` tells the
    /// roster the form is open; a Create running at the stop ends unknown; a
    /// Create chosen while stopped sends no act and ends refused with
    /// nothing created, or unknown again after an unknown. Mutations run,
    /// each failing it: `carry_add` sending no `Opened` for a keyed form
    /// -- the acts assert fails; `Create` sent while stopped -- the acts
    /// assert fails; the unknown not remembered -- the last line is
    /// `IdentityAddFailed`.
    #[test]
    fn a_create_chosen_asks_no_seed_and_ends_as_the_desktop_ends_it() {
        use interweave_human_ui_model::UiText;
        let log: Log = std::rc::Rc::default();
        let mut old = offered_side(&log);
        assert!(
            matches!(
                form_acts(&mut old, vec![AddIntent::Create]).as_slice(),
                [AddAct::Create { .. }]
            ),
            "a Create runs"
        );
        let carry = old.take_add_carry().expect("a form is open");
        let mut stopped = made_again(&log);
        stopped.add_service(false);
        stopped.carry_add(carry, false);
        assert_eq!(
            form_view(&stopped).line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown),
            "the Create running at the stop ends unknown"
        );
        assert_eq!(form_view(&stopped).in_place, None, "no line of the seed");
        assert!(
            form_acts(&mut stopped, vec![AddIntent::Create]).is_empty(),
            "no connection opens"
        );
        assert_eq!(
            form_view(&stopped).line_above.map(|s| s.text),
            Some(UiText::IdentityAddUnknown),
            "unknown again"
        );

        let carry = stopped.take_add_carry().expect("still open");
        let mut started = made_again(&log);
        started.add_service(true);
        started.carry_add(carry, true);
        assert_eq!(
            started.take_add_acts(),
            [AddAct::Opened],
            "the start tells the roster the form is open, its key or not"
        );
        assert!(
            matches!(
                form_acts(&mut started, vec![AddIntent::Create]).as_slice(),
                [AddAct::Create { .. }]
            ),
            "Create runs again once the service does"
        );

        // A Create chosen while stopped, nothing earlier unknown.
        let mut fresh = offered_side(&log);
        fresh.add_service(false);
        assert!(form_acts(&mut fresh, vec![AddIntent::Create]).is_empty());
        assert_eq!(
            form_view(&fresh).line_above.map(|s| s.text),
            Some(UiText::IdentityAddFailed)
        );
    }

    /// A start tells the roster every carried form is open, one that
    /// holds a key and one that asks no seed included: the roster made at
    /// the start adopted a form for a key it could read or a photo, and
    /// a Create at a form it did not adopt would end `NotStarted`.
    /// Mutation: `carry_add` sending `Opened` for a form that asks its
    /// seed alone -- the keyed assert fails.
    #[test]
    fn a_start_tells_the_roster_every_carried_form_is_open() {
        let log: Log = std::rc::Rc::default();
        let mut old = offered_side(&log);
        assert!(
            matches!(
                form_acts(&mut old, vec![AddIntent::Create]).as_slice(),
                [AddAct::Create { .. }]
            ),
            "a Create runs"
        );
        old.add_told(AddTold::NotStarted);
        let carry = old.take_add_carry().expect("a form is open");
        let mut started = made_again(&log);
        started.add_service(true);
        started.carry_add(carry, true);
        assert_eq!(
            started.take_add_acts(),
            [AddAct::Opened],
            "keyed, told open"
        );
    }

    /// A Create the facade did not take puts the form back to not running,
    /// Create offered again, and a stop that follows ends nothing
    /// unknown. Mutation: `add_unsent` doing nothing -- the first assert
    /// fails.
    #[test]
    fn add_unsent_puts_the_form_back_to_not_running() {
        let log: Log = std::rc::Rc::default();
        let mut side = offered_side(&log);
        assert!(
            matches!(
                form_acts(&mut side, vec![AddIntent::Create]).as_slice(),
                [AddAct::Create { .. }]
            ),
            "a Create runs"
        );
        assert!(form_view(&side).create.is_some_and(|c| c.inert));
        side.add_unsent();
        assert!(form_view(&side).create.is_some_and(|c| !c.inert));
        let carry = side.take_add_carry().expect("a form is open");
        let mut stopped = made_again(&log);
        stopped.add_service(false);
        stopped.carry_add(carry, false);
        assert_eq!(form_view(&stopped).line_above, None, "no add ended unknown");
    }

    /// A Create the roster refused for the seed began no add whatever the
    /// form held: it is not running, so Create waits for `Offered` (or
    /// Try again takes its place), leaving is not inert and a stop that
    /// follows ends nothing unknown. Mutations, run: `add_told` ignoring
    /// `CreateWaitsSeed` while running -- the `IdentityAddChecking`
    /// assert fails first; `CreateNoSeed` going to `seed_told` alone --
    /// the `create.is_none` assert fails first.
    #[test]
    fn a_create_told_the_seed_is_not_answered_is_not_running() {
        let log: Log = std::rc::Rc::default();
        for told in [AddTold::CreateWaitsSeed, AddTold::CreateNoSeed] {
            let mut side = offered_side(&log);
            assert!(
                matches!(
                    form_acts(&mut side, vec![AddIntent::Create]).as_slice(),
                    [AddAct::Create { .. }]
                ),
                "a Create runs"
            );
            side.add_told(told.clone());
            let view = form_view(&side);
            if told == AddTold::CreateWaitsSeed {
                assert_eq!(
                    view.create.and_then(|c| c.name).map(|n| n.text),
                    Some(interweave_human_ui_model::UiText::IdentityAddChecking),
                    "Create waits for the seed, none runs, for {told:?}"
                );
            } else {
                assert!(view.create.is_none(), "no Create offered for {told:?}");
                assert!(
                    view.in_place.is_some_and(|p| p.try_again.is_some()),
                    "Try again takes its place for {told:?}"
                );
            }
            assert!(
                form_acts(&mut side, vec![AddIntent::Create]).is_empty(),
                "inert for {told:?}"
            );
            let leave = side
                .model()
                .identities()
                .add_form()
                .map(interweave_human_ui_model::AddForm::leave);
            assert_ne!(
                leave,
                Some(interweave_human_ui_model::Leave::Inert),
                "not running for {told:?}"
            );
            let carry = side.take_add_carry().expect("a form is open");
            let mut stopped = made_again(&log);
            stopped.add_service(false);
            stopped.carry_add(carry, false);
            assert_eq!(
                form_view(&stopped).line_above,
                None,
                "nothing ended unknown"
            );
        }
    }

    /// A `WaitsSeed` or `NoSeed` is the seed's state and ends no Create:
    /// the start's `Opened` is answered one while a Create the view sent
    /// after it already runs, the roster then starts that add, and its
    /// end must still show Done. Mutation: `add_told` ending a running
    /// Create on `WaitsSeed` / `NoSeed` -- the form is left open and the
    /// Ended dropped, so the `add_form().is_none()` assert fails.
    #[test]
    fn a_stale_seed_told_does_not_end_a_running_create() {
        for stale in [AddTold::WaitsSeed, AddTold::NoSeed] {
            let log: Log = std::rc::Rc::default();
            let (mut side, _) = adding_side(&log);
            side.add_told(AddTold::Offered);
            form_acts(&mut side, vec![anna(), AddIntent::Create]);
            side.add_told(stale.clone());
            side.add_told(AddTold::Offered);
            side.add_told(created(&third(), CardSaved::Saved));
            assert!(
                side.model().identities().add_form().is_none(),
                "the form ends Done after {stale:?}"
            );
        }
    }

    /// A form opened while the service does not run waits for the start,
    /// and the number of the last photo choice is carried, so an answer
    /// for a choice made before the change still matches. Mutations run,
    /// each failing it: the open sending `Opened` while stopped; the
    /// photo number not carried -- the second choice is numbered 1.
    #[test]
    fn a_form_opened_while_stopped_waits_for_the_start_and_photo_numbers_go_on() {
        let log: Log = std::rc::Rc::default();
        let mut side = made_again(&log);
        side.add_service(false);
        act(
            &mut side,
            vec![IdentityIntent::OpenIdentities, IdentityIntent::Add],
        );
        assert_eq!(side.take_add_acts(), [AddAct::ListOpened], "no Opened");
        assert!(form_view(&side).in_place.is_some());

        let mut old = offered_side(&log);
        let first = form_acts(&mut old, vec![AddIntent::ChoosePhoto(vec![1])]);
        let [AddAct::PreparePhoto { seq, .. }] = first.as_slice() else {
            panic!("{first:?}");
        };
        let seq = *seq;
        let carry = old.take_add_carry().expect("open");
        let mut next = made_again(&log);
        next.carry_add(carry, true);
        // The form left and another opened: its choices are numbered
        // after the carried form's, so an answer for the first never
        // matches the second.
        form_acts(&mut next, vec![AddIntent::Leave]);
        let left = form_acts(&mut next, vec![AddIntent::Discard(true)]);
        assert_eq!(left, [AddAct::Left]);
        act(
            &mut next,
            vec![IdentityIntent::OpenIdentities, IdentityIntent::Add],
        );
        next.add_service(true);
        let opened = next.take_add_acts();
        assert!(opened.contains(&AddAct::Opened), "{opened:?}");
        next.add_told(AddTold::Offered);
        let second = form_acts(&mut next, vec![AddIntent::ChoosePhoto(vec![2])]);
        assert!(
            matches!(second.as_slice(), [AddAct::PreparePhoto { seq: s, .. }] if *s == seq + 1),
            "{second:?}"
        );
    }

    /// F6: Done closes the form and opens Your identities on the new row
    /// -- once the held list names it, the facade side sending the
    /// identity held, then the list (`HeldMore`, then `Held`) -- with
    /// `ConfirmIdentityAdded`; a Done whose identity could not be held yet
    /// opens the list on its title at once (Q-U5). Mutation: Done applied
    /// before the held list names the row -- focus stays on the title.
    #[test]
    fn done_opens_the_list_and_focuses_the_new_row_once_the_held_list_names_it() {
        use interweave_human_ui_model::IdentityFocus;
        let log: Log = std::rc::Rc::default();
        let (mut side, _) = adding_side(&log);
        side.add_told(AddTold::Offered);
        form_acts(&mut side, vec![anna(), AddIntent::Create]);
        side.add_told(created(&third(), CardSaved::Saved));
        side.add_told(AddTold::Held(third()));
        assert!(side.model().identities().add_form().is_none(), "closed");
        assert_eq!(side.model().identities().added_snackbar(), None, "not yet");

        assert!(side.hold_more(&[third()]));
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        let ids = side.model().identities();
        assert!(ids.identities_open());
        assert_eq!(
            ids.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::Row)
        );
        assert_eq!(ids.focus_row(), Some(&key_of(&third())));
        let (_, said) = ids.added_snackbar().expect("announced");
        assert_eq!(
            said.text,
            interweave_human_ui_model::UiText::ConfirmIdentityAdded
        );

        // Done with its identity not held yet: the list's title.
        act(&mut side, vec![IdentityIntent::Add]);
        side.take_add_acts();
        form_acts(&mut side, vec![anna(), AddIntent::Create]);
        let gone = endpoint_id("not-held");
        side.add_told(created(&gone, CardSaved::NotSaved));
        side.add_told(AddTold::NotHeld(gone));
        assert_eq!(
            side.model().identities().focus_request().map(|(_, f)| f),
            Some(IdentityFocus::IdentitiesTitle)
        );
    }

    /// A told that comes after its form was left changes nothing: no
    /// form comes back, no list opens, no row is focused when a held list
    /// later names the identity. Mutation: Done applied with no form open.
    #[test]
    fn a_told_for_a_form_already_left_changes_nothing() {
        let log: Log = std::rc::Rc::default();
        let (mut side, _) = adding_side(&log);
        act(&mut side, vec![IdentityIntent::CloseIdentities]);
        assert_eq!(form_acts(&mut side, vec![AddIntent::Leave]), [AddAct::Left]);
        let before = side.model().identities().focus_request();
        side.add_told(AddTold::Offered);
        side.add_told(created(&third(), CardSaved::NotSaved));
        side.add_told(AddTold::PhotoPrepared {
            seq: 1,
            photo: None,
        });
        assert!(side.hold_more(&[third()]));
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        let ids = side.model().identities();
        assert!(ids.add_form().is_none());
        assert!(!ids.identities_open(), "no list opened");
        assert_eq!(ids.focus_request(), before);
        assert_eq!(ids.added_snackbar(), None);
    }

    /// Photo choices are numbered across the forms of a run: form A's
    /// choice is answered only after A was left and form B chose its own,
    /// and that answer, numbered for A's choice, changes nothing on B.
    /// Mutation: each form numbering its choices from one.
    #[test]
    fn a_photo_answer_for_a_form_left_changes_nothing_on_the_next() {
        let log: Log = std::rc::Rc::default();
        let (mut side, _) = adding_side(&log);
        side.add_told(AddTold::Offered);
        let prepared = |acts: Vec<AddAct>| {
            acts.into_iter()
                .find_map(|act| match act {
                    AddAct::PreparePhoto { seq, .. } => Some(seq),
                    _ => None,
                })
                .expect("a photo to prepare")
        };
        let a = prepared(form_acts(&mut side, vec![AddIntent::ChoosePhoto(vec![1])]));
        let left = form_acts(&mut side, vec![AddIntent::Leave, AddIntent::Discard(true)]);
        assert_eq!(left, [AddAct::Left], "a photo is a change: asked, left");
        act(&mut side, vec![IdentityIntent::Add]);
        let b = prepared(form_acts(&mut side, vec![AddIntent::ChoosePhoto(vec![2])]));
        assert_ne!(a, b, "numbered across forms");
        side.add_told(AddTold::PhotoPrepared {
            seq: a,
            photo: Some(crate::protocol::FormPhoto {
                bytes: vec![1],
                shown: interweave_human_ui_model::Photo {
                    width: 1,
                    height: 1,
                    rgba: vec![0; 4],
                },
            }),
        });
        let view = side.model().identities().add_form().expect("B open").view();
        assert_eq!(view.photo, None, "A's photo not on B");
        assert_eq!(
            view.photo_line,
            Some(interweave_human_ui_model::UiText::CardPhotoPreparing),
            "B's own still prepared"
        );
    }

    /// Android composes its roster with no add (plan §1.1): a root that
    /// never said it can add draws no Add, opens no form and sends no
    /// act, the list's opening included; one that stops being able to
    /// lets its form go. Mutation: a root that can add by default.
    #[test]
    fn a_root_that_cannot_add_sends_no_act() {
        let log: Log = std::rc::Rc::default();
        let mut side = person_side(&log);
        act(
            &mut side,
            vec![IdentityIntent::OpenIdentities, IdentityIntent::Add],
        );
        assert!(form_acts(&mut side, vec![anna(), AddIntent::Create]).is_empty());
        let ids = side.model().identities();
        assert!(ids.add_form().is_none());
        assert_eq!(ids.your_identities().and_then(|p| p.add), None);

        let (mut side, _) = adding_side(&log);
        assert!(side.model().identities().add_form().is_some());
        side.can_add(false);
        assert!(side.model().identities().add_form().is_none());
        assert!(form_acts(&mut side, vec![AddIntent::Leave]).is_empty());
    }

    /// F28 (identities §6.2, the settle): with one identity held the card
    /// editor's overflow offers Add another identity; a second identity
    /// found while it shows takes the item away -- in this build the
    /// first identity's overflow then holds nothing, so the menu closes
    /// with its button gone -- in every model held. Mutation: the root's
    /// `can_add` not told to the models -- no item to begin with. The
    /// item's going is the identities' own
    /// (`the_editors_overflow_offers_add_another_with_one_held_alone`).
    #[test]
    fn a_second_identity_found_while_the_editor_shows_closes_its_overflow_menu() {
        let mut side = ModelSide::new(Nothing, Nothing);
        side.hold(&[first()], &first());
        side.can_add(true);
        side.held_changed(&[held(first().as_str(), true)])
            .expect("one held");
        assert_eq!(
            side.model().identities().editor_overflow(),
            Some(interweave_human_ui_model::UiText::AddAnotherIdentity)
        );
        assert!(side.hold_more(&[second()]));
        side.held_changed(&[held(first().as_str(), true), held(second().as_str(), false)])
            .expect("two held");
        assert_eq!(side.model().identities().editor_overflow(), None);
        assert_eq!(
            side.model_of(&second())
                .expect("held")
                .identities()
                .editor_overflow(),
            None
        );
    }

    /// The form is the profile's, not one identity's: every model held is
    /// told it, so a switch shows it still, and a model made later is
    /// told it too. Mutation: the form told to the front's model alone.
    #[test]
    fn the_form_reaches_every_model_and_a_switch_keeps_it() {
        let log: Log = std::rc::Rc::default();
        let (mut side, _) = adding_side(&log);
        form_acts(&mut side, vec![anna()]);
        let held_form = |side: &ModelSide<Person, Nothing>, identity: &EndpointId| {
            side.model_of(identity)
                .and_then(|m| m.identities().add_form())
                .map(|f| f.values().name.clone())
        };
        assert_eq!(held_form(&side, &second()).as_deref(), Some("Anna"));
        assert!(side.switch(&second(), |_| {}));
        assert_eq!(
            side.model()
                .identities()
                .add_form()
                .map(|f| f.values().name.clone()),
            Some("Anna".to_owned())
        );
        assert!(side.hold_more(&[third()]));
        assert_eq!(held_form(&side, &third()).as_deref(), Some("Anna"));
    }

    /// A surface with a page of an identity behind the front: what it
    /// drew the page from, and the person's acts on the page and the
    /// identities.
    #[derive(Default)]
    struct Paged {
        drawn: Vec<Option<EndpointId>>,
        page_events: Vec<ViewEvent>,
        intents: Vec<IdentityIntent>,
    }

    impl Surface for Paged {
        fn render(&mut self, _model: &UiModel) {}
        fn take_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            Vec::new()
        }
        fn take_identity_intents(&mut self) -> Vec<IdentityIntent> {
            std::mem::take(&mut self.intents)
        }
        fn render_page(&mut self, model: &UiModel) {
            self.drawn
                .push(model.identity().map(|view| view.endpoint.clone()));
        }
        fn take_page_events(&mut self, _model: &UiModel) -> Vec<ViewEvent> {
            std::mem::take(&mut self.page_events)
        }
    }

    fn view_of(endpoint: &EndpointId, name: &str) -> interweave_human_ui_model::IdentityView {
        interweave_human_ui_model::IdentityView {
            endpoint: endpoint.clone(),
            name: name.to_owned(),
            given: name.to_owned(),
            surname: None,
            has_photo: false,
            photo: None,
            key: interweave_human_ui_model::OwnKey::Ready {
                fingerprint: "0123456789abcdef".to_owned(),
            },
            peer: None,
            person_saved: true,
        }
    }

    /// Three held, the first in front, each model shown its own card, and
    /// the page of `page` opened from Your identities.
    fn paged_side(page: &EndpointId) -> ModelSide<Paged, Nothing> {
        let mut side = ModelSide::new(Paged::default(), Nothing);
        side.carries_pages(true);
        side.hold(&[first(), second(), third()], &first());
        side.held_changed(&[
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ])
        .expect("three held");
        for (identity, name) in [(first(), "First"), (second(), "Second"), (third(), "Third")] {
            assert!(side.apply_as(&identity, Update::IdentityShown(view_of(&identity, name))));
        }
        side.surface_mut().intents = vec![
            IdentityIntent::OpenIdentities,
            IdentityIntent::OpenRow(key_of(page)),
        ];
        side.take_identity_acts(0, |_| {});
        side
    }

    /// A root that does not carry pages -- Android's activity, which
    /// calls no `page_turn` -- opens no page of an identity behind the
    /// front, so nothing on such a page waits for a turn that never
    /// comes; the front's own row still opens its page, and a root that
    /// says it carries pages opens either. Mutation: the gate removed.
    #[test]
    fn a_root_that_carries_no_pages_opens_none_behind_the_front() {
        let mut side = ModelSide::new(Paged::default(), Nothing);
        side.hold(&[first(), second()], &first());
        side.held_changed(&[held(first().as_str(), true), held(second().as_str(), false)])
            .expect("two held");
        let open = |side: &mut ModelSide<Paged, Nothing>, key: &EndpointId| {
            side.surface_mut().intents = vec![
                IdentityIntent::OpenIdentities,
                IdentityIntent::OpenRow(key_of(key)),
            ];
            side.take_identity_acts(0, |_| {});
            side.model().identities().identity_page().map(|p| p.key)
        };
        assert_eq!(open(&mut side, &second()), None, "none behind");
        side.page_turn(|_| panic!("nothing to carry"));
        assert!(side.surface().drawn.is_empty(), "no page drawn");
        assert_eq!(open(&mut side, &first()), Some(key_of(&first())), "its own");
        side.surface_mut().intents = vec![IdentityIntent::ClosePage];
        side.take_identity_acts(0, |_| {});
        side.carries_pages(true);
        assert_eq!(open(&mut side, &second()), Some(key_of(&second())));
    }

    fn save(name: &str) -> ViewEvent {
        ViewEvent::Intent(Intent::SetOwnCard {
            name: name.to_owned(),
            surname: None,
            photo: interweave_human_ui_model::PhotoEdit::Keep,
        })
    }

    /// Identities §6.2 step 4 and cards §5.2: the page of an identity
    /// behind the front is drawn from THAT identity's model, its card the
    /// one shown; the front's own page is its editor and draws nothing
    /// here; with no page open nothing is drawn. Mutation: the page drawn
    /// from the front's model.
    #[test]
    fn a_page_of_an_identity_behind_draws_that_identitys_card() {
        let mut side = paged_side(&third());
        side.page_turn(|_| {});
        assert_eq!(side.surface().drawn, [Some(third())]);
        assert_eq!(side.front(), Some(&first()), "nothing switched");
        assert_eq!(
            side.model().identity().map(|v| v.name.as_str()),
            Some("First"),
            "the front's model is back in front"
        );

        let mut own = paged_side(&first());
        own.page_turn(|_| {});
        assert!(own.surface().drawn.is_empty(), "the front's own editor");
    }

    /// Save on the page of an identity behind the front is sent as THAT
    /// identity's command, a crossing naming it, while the identity in
    /// front sends nothing; a second Save before the first is answered is
    /// held back as that identity's own, never the front's. Mutation:
    /// the Save sent as the front.
    #[test]
    fn save_on_that_page_writes_that_identitys_card_and_no_other() {
        let mut side = paged_side(&second());
        side.surface_mut().page_events = vec![save("Anna")];
        let mut sent = Vec::new();
        side.page_turn(|c| sent.push(c));
        assert_eq!(
            sent,
            [Crossing::Command {
                identity: second(),
                command: Command::SetOwnCard {
                    name: "Anna".to_owned(),
                    surname: None,
                    photo: interweave_human_ui_model::PhotoEdit::Keep,
                },
            }]
        );
        assert!(side.turn().is_empty(), "the front sends nothing");
        side.surface_mut().page_events = vec![save("Anna")];
        side.page_turn(|c| sent.push(c));
        assert_eq!(sent.len(), 1, "in flight as the second's");
    }

    /// A photo chosen on that page is that identity's own photo edit:
    /// prepared as its command, its number that model's. Mutation: the
    /// choice sent as the front.
    #[test]
    fn a_photo_chosen_on_that_page_is_that_identitys_edit() {
        let mut side = paged_side(&third());
        side.surface_mut().page_events =
            vec![ViewEvent::Intent(Intent::ChooseOwnPhoto(vec![1, 2, 3]))];
        let mut sent = Vec::new();
        side.page_turn(|c| sent.push(c));
        match sent.as_slice() {
            [
                Crossing::Command {
                    identity,
                    command: Command::PrepareOwnPhoto { chosen, .. },
                },
            ] => {
                assert_eq!(identity, &third());
                assert_eq!(chosen, &[1, 2, 3]);
            }
            other => panic!("{other:?}"),
        }
    }

    /// Only the card's acts leave a page of an identity behind: a send,
    /// a trust act or a reopen made there is dropped, so nothing is done
    /// as an identity the person is not using. Mutation: every intent on
    /// the page carried out.
    #[test]
    fn only_the_cards_acts_leave_a_page_of_an_identity_behind() {
        let mut side = paged_side(&second());
        side.surface_mut().page_events = vec![
            ViewEvent::Intent(Intent::Reopen),
            ViewEvent::Intent(Intent::RecheckStorage),
            ViewEvent::Intent(Intent::RetryKey),
        ];
        let mut sent = Vec::new();
        side.page_turn(|c| sent.push(c));
        assert!(
            sent.iter().all(|c| matches!(
                c,
                Crossing::Command {
                    command: Command::RetryKey,
                    ..
                }
            )),
            "{sent:?}"
        );
    }

    /// F9: a row whose card Done did not write says so until a Save on
    /// its page lands -- the held list then gives it a card's name -- and
    /// its page then holds the form's values no longer. Mutation: a held
    /// list after Done's not told to the front's model -- the line stays.
    #[test]
    fn a_save_that_lands_clears_the_rows_not_saved_line() {
        let log: Log = std::rc::Rc::default();
        let (mut side, _) = adding_side(&log);
        side.add_told(AddTold::Offered);
        form_acts(&mut side, vec![anna(), AddIntent::Create]);
        side.add_told(created(&third(), CardSaved::NotSaved));
        assert!(side.hold_more(&[third()]));
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        side.held_changed(&list).expect("three held");
        let row = |side: &ModelSide<Person, Nothing>| {
            side.model()
                .identities()
                .your_identities()
                .and_then(|p| p.rows.into_iter().find(|r| r.key == key_of(&third())))
                .expect("its row")
        };
        assert!(row(&side).card_not_saved.is_some());
        side.carries_pages(true);
        act(&mut side, vec![IdentityIntent::OpenRow(key_of(&third()))]);
        assert!(
            side.model()
                .identities()
                .identity_page()
                .is_some_and(|p| p.unsaved.is_some())
        );

        // Its Save landed: the facade side reads the card's name.
        list[2].card_name = Some("Anna".to_owned());
        list[2].card_saved = true;
        side.held_changed(&list).expect("three held");
        assert_eq!(row(&side).card_not_saved, None);
        assert!(
            side.model()
                .identities()
                .identity_page()
                .is_some_and(|p| p.unsaved.is_none())
        );
    }

    /// A text message from a peer, as the facade hands it over.
    fn message(n: i64) -> Update {
        use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
        use interweave_human_client_api::{Origin, Received};
        use interweave_transport_api::TransportIdentity;
        Update::Received(Received {
            row: RowId::from_stored(n),
            origin: Origin::Direct {
                peer: TransportIdentity::parse(
                    "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN",
                )
                .expect("a PeerId"),
                endpoint: endpoint_id("peer"),
            },
            envelope: HumanChatV2 {
                v: 2,
                kind: MessageKind::Text,
                app_message_id: format!("{n:032x}"),
                text: "hi".to_owned(),
                reply_to: None,
                sent_at_ms: None,
                from_endpoint: None,
            },
            received_at: 1,
        })
    }

    /// Remove chosen and pressed on an identity's overflow is two identity
    /// acts for the facade side -- the dialog's opening, then Remove --
    /// each naming that identity, and no crossing; on a root that has not
    /// said it changes identities, nothing is offered and none is taken.
    /// Mutation: Remove's outcome taken as no act -- the second is
    /// missing.
    #[test]
    fn a_remove_sends_one_act_naming_its_identity_and_no_crossing() {
        let log = Log::default();
        let mut side = person_side(&log);
        let remove = || {
            vec![
                IdentityIntent::Remove(key_of(&second())),
                IdentityIntent::RemoveConfirm,
            ]
        };
        act(&mut side, remove());
        assert!(side.take_identity_change_acts().is_empty(), "none offered");
        side.can_change(true);
        side.can_replace_first(true);
        log.borrow_mut().clear();
        act(&mut side, remove());
        assert_eq!(
            side.take_identity_change_acts(),
            [
                IdentityAct::RemoveAsked(second()),
                IdentityAct::Remove(second())
            ]
        );
        assert!(
            log.borrow()
                .iter()
                .all(|l| !l.starts_with("command") && !l.starts_with("front")),
            "{:?}",
            log.borrow()
        );
    }

    /// A Remove that ended with its identity's rows deleted makes that
    /// identity's model new, behind the front or in it: the conversation
    /// it showed is gone. Mutation: the model kept -- the conversation is
    /// still shown.
    #[test]
    fn the_model_of_a_partly_removed_identity_holds_no_conversation() {
        let log = Log::default();
        let mut side = person_side(&log);
        assert!(side.apply_as(&second(), message(1)));
        let shown = |side: &ModelSide<Person, Nothing>| {
            side.model_of(&second())
                .expect("held")
                .conversations()
                .len()
        };
        assert_eq!(shown(&side), 1, "the premise: one conversation");
        side.change_told(IdentityTold::RemoveEnded {
            identity: second(),
            ending: RemoveEnding::UnfinishedRows,
        });
        assert_eq!(shown(&side), 0, "behind: made new");

        // In front.
        assert!(side.switch(&second(), |_| {}));
        assert!(side.apply_as(&second(), message(2)));
        assert_eq!(shown(&side), 1);
        side.change_told(IdentityTold::RemoveEnded {
            identity: second(),
            ending: RemoveEnding::UnfinishedRows,
        });
        assert_eq!(shown(&side), 0, "in front: made new");
        assert_eq!(side.front(), Some(&second()), "still in front");
    }

    /// An identity the held list no longer names has no model, and an
    /// update for it is applied nowhere. Mutation: the models behind not
    /// dropped -- its model is still there.
    #[test]
    fn an_identity_that_left_has_no_model_and_its_updates_are_dropped() {
        let log = Log::default();
        let mut side = person_side(&log);
        side.held_changed(&[held(first().as_str(), true)])
            .expect("one held");
        assert!(side.model_of(&second()).is_none());
        assert!(!side.apply_as(&second(), message(1)));
        assert_eq!(side.front(), Some(&first()));
    }

    /// The identity in front leaving brings the one that came in front
    /// -- the default -- with its own model, the surface told, and drains
    /// nothing of the old front: what the person did under it is still
    /// unread, and its model is gone. Mutation: a switch made in its
    /// place -- the old front's acts are drained and its model kept.
    #[test]
    fn the_front_removed_brings_the_next_fronts_model_and_sends_nothing_as_the_old() {
        let log = Log::default();
        let mut side = person_side(&log);
        assert!(side.switch(&second(), |_| {}));
        assert!(side.apply_as(&first(), message(1)));
        log.borrow_mut().clear();
        side.surface_mut().events = vec![ViewEvent::Intent(Intent::Reopen)];
        side.held_changed(&[held(first().as_str(), true)])
            .expect("one held");
        assert_eq!(side.front(), Some(&first()));
        assert!(side.model_of(&second()).is_none(), "the old front's model");
        assert_eq!(
            side.model_of(&first())
                .expect("in front")
                .conversations()
                .len(),
            1,
            "the first's own model came in front"
        );
        assert_eq!(side.surface().events.len(), 1, "nothing drained");
        assert_eq!(log.borrow().as_slice(), ["told second human"]);
    }

    /// The profile's facts reach every model, in front and behind: with
    /// the second identity turned off, neither model offers Make default
    /// on it. Mutation: the facts told to the front's model alone -- the
    /// model behind still offers it.
    #[test]
    fn the_profiles_facts_reach_every_model() {
        use interweave_human_ui_model::{ProfileEndpoint, ProfileFacts};
        let log = Log::default();
        let mut side = person_side(&log);
        side.can_change(true);
        side.can_replace_first(true);
        let offered = |side: &ModelSide<Person, Nothing>, e: &EndpointId| {
            side.model_of(e)
                .expect("held")
                .identities()
                .can_make_default(&key_of(&second()))
        };
        assert!(offered(&side, &first()) && offered(&side, &second()));
        side.change_told(IdentityTold::Profile(ProfileFacts {
            endpoints: vec![
                ProfileEndpoint {
                    key: key_of(&first()),
                    on: true,
                },
                ProfileEndpoint {
                    key: key_of(&second()),
                    on: false,
                },
            ],
            default: Some(key_of(&first())),
        }));
        assert!(!offered(&side, &first()), "in front");
        assert!(!offered(&side, &second()), "behind");
    }

    /// The first in front; `second`, added, named "Bea", its key lost;
    /// `third` added, named "Cy"; a root that changes identities.
    fn replacing_side(log: &Log) -> ModelSide<Person, Nothing> {
        let mut side = person_side(log);
        side.can_change(true);
        side.can_replace_first(true);
        assert!(side.hold_more(&[third()]));
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        list[1].card_name = Some("Bea".to_owned());
        list[1].card_saved = true;
        list[1].key_problem = Some(interweave_human_ui_model::KeyProblem::Missing);
        list[2].card_name = Some("Cy".to_owned());
        list[2].card_saved = true;
        side.held_changed(&list).expect("three held");
        side
    }

    fn model_of_key<'a>(side: &'a ModelSide<Person, Nothing>, e: &EndpointId) -> &'a UiModel {
        side.model_of(e).expect("held")
    }

    /// Identity-key §5.2 and §5.3 through the model side: Replace pressed
    /// asks the dialog's counts, the counts open the dialog in the front's
    /// model -- an unread count as at the bound, its confirm telling 0 --
    /// and where the replacement stands and the share-again list reach
    /// every model, the page of an identity behind the front being drawn
    /// from its own. Mutations: the standing told the front's model alone;
    /// the dialog's confirm not taken as an act.
    #[test]
    fn a_replacement_reaches_every_model_and_its_dialog_the_fronts() {
        use crate::protocol::{ReplaceState, ShareAgainRow};
        let log = Log::default();
        let mut side = replacing_side(&log);
        act(
            &mut side,
            vec![IdentityIntent::ReplaceAction(key_of(&second()))],
        );
        assert_eq!(
            side.take_identity_change_acts(),
            [IdentityAct::ReplaceAsked(second())]
        );
        side.change_told(IdentityTold::RemoveCount {
            identity: second(),
            count: 0,
        });
        side.change_told(IdentityTold::ReplaceCount {
            identity: second(),
            matching: None,
            pending: None,
            joined: None,
        });
        assert!(side.model().identities().replace_dialog().is_some());
        act(&mut side, vec![IdentityIntent::ReplaceConfirm]);
        assert_eq!(
            side.take_identity_change_acts(),
            [IdentityAct::Replace {
                identity: second(),
                told: 0
            }]
        );
        side.change_told(IdentityTold::Replace {
            identity: second(),
            state: ReplaceState::Running,
        });
        for e in [first(), second(), third()] {
            let block = model_of_key(&side, &e)
                .identities()
                .replace_block(&key_of(&second()))
                .expect("its key lost");
            assert!(block.progress.is_some(), "{e:?}: running");
        }
        let peer = interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer");
        side.change_told(IdentityTold::ShareAgain {
            new: third(),
            rows: vec![ShareAgainRow {
                peer,
                endpoint: endpoint_id("route"),
                title: None,
            }],
        });
        for e in [first(), second(), third()] {
            let list = model_of_key(&side, &e)
                .identities()
                .share_again(&key_of(&third()));
            assert_eq!(list.map(|l| l.rows.len()), Some(1), "{e:?}");
        }
        act(
            &mut side,
            vec![IdentityIntent::ShareAgainDone(key_of(&third()))],
        );
        assert_eq!(
            side.take_identity_change_acts(),
            [IdentityAct::ShareAgainDone(third())]
        );
    }

    /// Identity-key §5.4: the first identity replaced -- `Replaced`, then
    /// `ReplacedBy` as the roster tells them -- stands replaced in every
    /// model: its block reads its line and offers no Replace, though the
    /// result lets go of the run's standing; a later settle that keeps the
    /// record reads `KeyReplacedByUnknown`. Mutations: `ReplacedBy` mapped
    /// to `Offered` -- the block offers Replace again;
    /// `ReplacedByUnknown` mapped to `ReplacedBy` -- no line under it.
    #[test]
    fn the_first_replaced_stands_replaced_by_after_the_result() {
        use crate::protocol::ReplaceState;
        use interweave_human_ui_model::KeyProblem;
        let log = Log::default();
        let mut side = person_side(&log);
        side.can_change(true);
        side.can_replace_first(true);
        assert!(side.hold_more(&[third()]));
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        list[0].key_problem = Some(KeyProblem::Missing);
        list[0].card_name = Some("Ann".to_owned());
        list[0].card_saved = true;
        side.held_changed(&list).expect("three held");
        let offered = model_of_key(&side, &first())
            .identities()
            .replace_block(&key_of(&first()))
            .expect("its key lost");
        assert!(offered.action.is_some(), "the premise: Replace offered");
        side.change_told(IdentityTold::Replace {
            identity: first(),
            state: ReplaceState::Running,
        });
        side.change_told(IdentityTold::Replaced {
            new: third(),
            old: first(),
        });
        side.change_told(IdentityTold::Replace {
            identity: first(),
            state: ReplaceState::ReplacedBy { new: third() },
        });
        for e in [first(), second(), third()] {
            let block = model_of_key(&side, &e)
                .identities()
                .replace_block(&key_of(&first()))
                .expect("its key lost");
            assert!(block.action.is_none(), "{e:?}: no Replace");
            assert!(block.progress.is_none(), "{e:?}: not running");
            assert_eq!(block.before.len(), 1, "{e:?}: its line");
        }
        // A settle of the marked record kept it, the new identity not
        // known (§5.4): `KeyReplacedByUnknown` under Replace.
        side.change_told(IdentityTold::Replace {
            identity: first(),
            state: ReplaceState::Running,
        });
        side.change_told(IdentityTold::Replace {
            identity: first(),
            state: ReplaceState::ReplacedByUnknown { new: third() },
        });
        let block = model_of_key(&side, &first())
            .identities()
            .replace_block(&key_of(&first()))
            .expect("its key lost");
        assert!(block.action.is_some(), "Replace, which settles");
        assert_eq!(
            block.after.map(|l| l.said.text),
            Some(interweave_human_ui_model::UiText::KeyReplacedByUnknown)
        );
    }

    /// Identity-key §5.2: the profile's desired channels, told by the
    /// roster, reach every model, one held after the telling included, so
    /// the first identity's Replace dialog says `KeyReplaceDesired`
    /// whichever identity is in front. Mutations: the telling not passed
    /// on to the models -- the front's dialog lacks the line; a model made
    /// later not told -- the third's dialog lacks it.
    #[test]
    fn the_desired_channels_reach_every_model_one_held_later_included() {
        use interweave_human_ui_model::{KeyProblem, Said, UiText};
        let log = Log::default();
        let mut side = person_side(&log);
        side.can_change(true);
        side.can_replace_first(true);
        side.change_told(IdentityTold::DesiredChannels);
        assert!(side.hold_more(&[third()]));
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        list[0].key_problem = Some(KeyProblem::Missing);
        list[0].card_name = Some("Ann".to_owned());
        list[0].card_saved = true;
        side.held_changed(&list).expect("three held");
        for front in [first(), third()] {
            if front != first() {
                assert!(side.switch(&front, |_| {}));
            }
            act(
                &mut side,
                vec![IdentityIntent::ReplaceAction(key_of(&first()))],
            );
            assert_eq!(
                side.take_identity_change_acts(),
                [IdentityAct::ReplaceAsked(first())],
                "{front:?}"
            );
            side.change_told(IdentityTold::RemoveCount {
                identity: first(),
                count: 0,
            });
            side.change_told(IdentityTold::ReplaceCount {
                identity: first(),
                matching: Some(0),
                pending: Some(false),
                joined: Some(false),
            });
            let dialog = side
                .model()
                .identities()
                .replace_dialog()
                .expect("the dialog open");
            assert!(
                dialog
                    .lines
                    .iter()
                    .any(|l: &Said| l.text == UiText::KeyReplaceDesired),
                "{front:?}: {:?}",
                dialog.lines
            );
            act(&mut side, vec![IdentityIntent::ReplaceCancel]);
        }
    }

    /// Identity-key §5.4 and §8 through the model side: a replacement told
    /// done switches to the new identity at the next take -- the surface
    /// told, the switch sent last as any switch is -- and its page shows
    /// `KeyReplaced` naming the old identity by the name it had when it
    /// ran, focused; where step 5 stopped after the rows' delete, Remove's
    /// unfinished snackbar names it after (acceptance 31's run with the
    /// device's remove refused after the rows' delete). Where the new
    /// identity's card name is that name too, both lines name the old
    /// identity as `IdentityNameTwin` with the short `EndpointId` its row
    /// shows, and `KeyReplaced` the new one so (identities §6.1 and §13,
    /// j267), though the old row's alias differs. Mutations: the switch
    /// not owed; the old name read after its card went (its alias) -- no
    /// twin.
    #[test]
    fn a_replacement_done_switches_to_the_new_identity_with_its_line() {
        a_replacement_done_names(Some("Cy"));
        a_replacement_done_names(None);
    }

    /// The run of `a_replacement_done_switches_to_the_new_identity_with_its_line`,
    /// the new identity named `new_name`, else as the old card was.
    fn a_replacement_done_names(new_name: Option<&str>) {
        use crate::protocol::ReplaceState;
        use interweave_human_ui_model::{IdentityFocus, isolated};
        let log = Log::default();
        let mut side = replacing_side(&log);
        side.change_told(IdentityTold::Replace {
            identity: second(),
            state: ReplaceState::Running,
        });
        // Step 5 deleted its rows: the card's name is gone.
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        list[1].state = interweave_human_ui_model::IdentityState::PartlyRemoved;
        list[2].card_name = Some(new_name.unwrap_or("Bea").to_owned());
        list[2].card_saved = true;
        side.held_changed(&list).expect("three held");
        side.change_told(IdentityTold::Replaced {
            new: third(),
            old: second(),
        });
        side.change_told(IdentityTold::RemoveEnded {
            identity: second(),
            ending: RemoveEnding::UnfinishedRows,
        });
        log.borrow_mut().clear();
        act(&mut side, Vec::new());
        assert_eq!(side.front(), Some(&third()));
        assert_eq!(
            log.borrow().last().map(String::as_str),
            Some("front ?"),
            "{:?}",
            log.borrow()
        );
        let ids = side.model().identities();
        assert_eq!(ids.front(), Some(&key_of(&third())));
        assert_eq!(ids.identity_page().map(|p| p.key), Some(key_of(&third())));
        assert_eq!(
            ids.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::KeyReplaced)
        );
        let line = ids.replaced_line(&key_of(&third())).expect("KeyReplaced");
        let snack = ids.change_snackbar().map(|(_, s)| s.values.clone());
        let twin = |e: &EndpointId| {
            format!(
                "{} (\u{2066}{}\u{2069})",
                isolated("Bea"),
                key_of(e).short()
            )
        };
        if let Some(new_name) = new_name {
            assert_eq!(
                line.values,
                vec![("new", isolated(new_name)), ("old", isolated("Bea"))]
            );
            assert_eq!(snack, Some(vec![("identity", isolated("Bea"))]));
        } else {
            assert_eq!(
                line.values,
                vec![("new", twin(&third())), ("old", twin(&second()))]
            );
            assert_eq!(snack, Some(vec![("identity", twin(&second()))]));
        }
        // Nothing owed is carried out twice.
        log.borrow_mut().clear();
        act(&mut side, Vec::new());
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    }

    /// A direct conversation of the identity in front (`first`) with the
    /// peer `peer`.
    fn conversation_with(peer: &str) -> ConversationKey {
        ConversationKey::Direct {
            peer: interweave_transport_api::TransportIdentity::parse(peer).expect("a PeerId"),
            endpoint: Some(first()),
        }
    }

    /// The conversations of j326's cases: P's and Q's.
    fn p_q() -> (ConversationKey, ConversationKey) {
        (
            conversation_with("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN"),
            conversation_with("12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e"),
        )
    }

    /// `replacing_side` with `second`'s replacement by `third` told done,
    /// as `a_replacement_done_names` tells it.
    fn replaced(side: &mut ModelSide<Person, Nothing>) {
        side.change_told(IdentityTold::Replaced {
            new: third(),
            old: second(),
        });
    }

    /// Whether the switch to `third` with `KeyReplaced` was carried out.
    fn key_replaced(side: &ModelSide<Person, Nothing>) -> bool {
        side.front() == Some(&third())
            && side.model().identities().focus_request().map(|(_, f)| f)
                == Some(interweave_human_ui_model::IdentityFocus::KeyReplaced)
    }

    /// Item 31 (m), the model side's part: contact-cards design 5.3, "A
    /// replacement that finishes while Share runs" (identity-key §5.4).
    /// A replacement told done while the sheet shows its Share running
    /// switches nothing while the Share runs. After a Share that made the
    /// row it waits until the sheet has closed on it, then switches to the
    /// new identity with `KeyReplaced`. After a Share that sent nothing
    /// the identity in front stays, with the line, until the sheet closes
    /// (here by Cancel, the model's `ShareSheetLeft`), and a later Share
    /// on that sheet holds it again until it is answered and the sheet
    /// closes. A Share that no sheet shows holds nothing: the switch is
    /// carried out at once.
    ///
    /// Mutations (as run): `replaced_now`'s wait while the Share runs
    /// removed -- fails on "no switch while the Share runs"; its wait for
    /// the sheet after the ending removed -- fails on "made: not before the
    /// sheet closed" and "not sent: the front stays with the line"; the
    /// wait held by any running Share, unshown included -- fails on "no
    /// sheet shows it: at once".
    #[test]
    fn a_replacement_waits_behind_a_share_the_sheet_shows() {
        let (p, _) = p_q();
        for made in [true, false] {
            let log = Log::default();
            let mut side = replacing_side(&log);
            let share = side
                .command_for(Intent::ShareCard(p.clone()))
                .expect("issued");
            replaced(&mut side);
            act(&mut side, Vec::new());
            assert_eq!(
                side.front(),
                Some(&first()),
                "no switch while the Share runs"
            );
            act(&mut side, Vec::new());
            assert_eq!(side.front(), Some(&first()), "nor at a later take");
            if made {
                side.apply(Update::Done(share));
                act(&mut side, Vec::new());
                assert_eq!(
                    side.front(),
                    Some(&first()),
                    "made: not before the sheet closed"
                );
            } else {
                side.apply(Update::Failed {
                    command: share,
                    why: Failure::CardNotSent,
                });
                act(&mut side, Vec::new());
                assert_eq!(
                    side.front(),
                    Some(&first()),
                    "not sent: the front stays with the line"
                );
                assert!(side.model().share_not_sent_line(&p).is_some());
                // Share again on the sheet: held again until it answers.
                let again = side
                    .command_for(Intent::ShareCard(p.clone()))
                    .expect("Share again");
                act(&mut side, Vec::new());
                assert_eq!(side.front(), Some(&first()), "held by the next Share");
                side.apply(Update::Done(again));
                act(&mut side, Vec::new());
                assert_eq!(side.front(), Some(&first()), "until its sheet closed");
            }
            assert_eq!(side.command_for(Intent::ShareSheetLeft), None);
            act(&mut side, Vec::new());
            assert!(
                key_replaced(&side),
                "made {made}: switched with KeyReplaced"
            );
        }

        // A Share that no sheet shows (a window made again) holds nothing.
        let log = Log::default();
        let mut side = replacing_side(&log);
        assert!(side.share_running_told(&first(), &Command::ShareCard(p)));
        replaced(&mut side);
        act(&mut side, Vec::new());
        assert!(key_replaced(&side), "no sheet shows it: at once");
    }

    /// Item 31 (m), the model side's part: design 5.3, "An opening held
    /// with the switch". A notification's opening held behind the Share
    /// the switch waits behind is due once the row is made, and is dropped
    /// when the switch is carried out at the sheet's close: `KeyReplaced`
    /// shows and no opening is carried out, then or later. Where the
    /// switch is not carried out, its new identity no longer held, the
    /// opening goes on as after any Share that made its row.
    ///
    /// Mutations (as run): `take_identity_acts` taking the opening while
    /// the switch waits -- fails on "the switch waits for the sheet's
    /// close" (the opening taken releases the switch before the sheet
    /// closed); `replaced_now` not dropping the opening -- fails on
    /// "dropped with the switch, not kept for later"; `replaced_now`
    /// dropping it when the switch is not carried out -- fails on "carried
    /// where the switch is not".
    #[test]
    fn an_opening_due_with_the_switch_is_dropped_and_the_switch_carried_out() {
        let (p, _) = p_q();
        let opened = || NotificationOpened::Identity(key_of(&first()));
        for kept in [true, false] {
            let log = Log::default();
            let mut side = replacing_side(&log);
            let share = side
                .command_for(Intent::ShareCard(p.clone()))
                .expect("issued");
            assert!(open(&mut side, opened(), 5));
            replaced(&mut side);
            side.apply(Update::Done(share));
            act_at(&mut side, 10, Vec::new());
            act_at(&mut side, 15, Vec::new());
            assert!(
                !log.borrow().iter().any(|l| l == "show front chats"),
                "the opening waits with the switch: {:?}",
                log.borrow()
            );
            assert_eq!(
                side.front(),
                Some(&first()),
                "the switch waits for the sheet's close"
            );
            if !kept {
                // The new identity is gone before the sheet closes.
                side.held_changed(&[held(first().as_str(), true), held(second().as_str(), false)])
                    .expect("two held");
            }
            assert_eq!(side.command_for(Intent::ShareSheetLeft), None);
            act_at(&mut side, 20, Vec::new());
            act_at(&mut side, 30, Vec::new());
            let carried = log
                .borrow()
                .iter()
                .filter(|l| *l == "show front chats")
                .count();
            if kept {
                assert!(key_replaced(&side), "switched");
                assert_eq!(carried, 0, "dropped with the switch: {:?}", log.borrow());
                // Nor later: the old front's model, back in front, owes
                // no opening.
                assert!(side.switch(&first(), |_| {}));
                act_at(&mut side, 40, Vec::new());
                assert!(
                    !log.borrow().iter().any(|l| l == "show front chats"),
                    "dropped with the switch, not kept for later: {:?}",
                    log.borrow()
                );
            } else {
                assert_eq!(side.front(), Some(&first()));
                assert_eq!(carried, 1, "carried where the switch is not");
            }
        }
    }

    /// Item 31 (m), the model side's part: design 5.3, "An opening held
    /// with the switch", an opening made while the line shows and the
    /// switch waits for the sheet to close. The opening would close the
    /// sheet, which releases the switch at the same moment: the opening is
    /// dropped, and the switch is carried out at the next take, the sheet
    /// still up. Without a waiting switch the same opening goes at once
    /// (`a_notification_opened_while_a_share_runs_waits_for_its_ending`).
    ///
    /// Mutations (as run): `open_notification`'s release removed -- fails
    /// on "dropped for the switch" (the opening shows `first`'s Chats);
    /// the release not marking the switch -- fails on "the switch carried
    /// out".
    #[test]
    fn an_opening_while_the_switch_waits_for_the_sheet_is_dropped_for_it() {
        let (p, _) = p_q();
        let log = Log::default();
        let mut side = replacing_side(&log);
        let share = side
            .command_for(Intent::ShareCard(p.clone()))
            .expect("issued");
        replaced(&mut side);
        act(&mut side, Vec::new());
        side.apply(Update::Failed {
            command: share,
            why: Failure::CardNotSent,
        });
        act(&mut side, Vec::new());
        assert_eq!(side.front(), Some(&first()), "control: the switch waits");
        log.borrow_mut().clear();
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&first())),
            5
        ));
        act_at(&mut side, 10, Vec::new());
        assert!(
            !log.borrow().iter().any(|l| l == "show front chats"),
            "dropped for the switch: {:?}",
            log.borrow()
        );
        assert!(key_replaced(&side), "the switch carried out");
        act_at(&mut side, 20, Vec::new());
        assert!(!log.borrow().iter().any(|l| l == "show front chats"));
    }

    /// Item 31 (l), the model side's part: design 5.3, "One Share at a
    /// time in an identity". A Share chosen on a sheet over Q while P's
    /// runs sends no command, and the answer to a Share of Q, which the
    /// model never started, does not end P's: the running Share ends only
    /// by its own answer.
    ///
    /// Mutations (as run): `share_told` not comparing the conversation --
    /// fails on "P's Share goes on"; `command_for` sending the Share on Q
    /// (its `share_started` refusal ignored) -- fails on "no second
    /// Share's command".
    #[test]
    fn an_answer_ends_only_the_share_of_its_own_conversation() {
        let (p, q) = p_q();
        let log = Log::default();
        let mut side = person_side(&log);
        let share = side
            .command_for(Intent::ShareCard(p.clone()))
            .expect("issued");
        assert_eq!(
            side.command_for(Intent::ShareCard(q.clone())),
            None,
            "no second Share's command"
        );
        assert!(side.model().share_not_sent_line(&q).is_some(), "Q's line");
        side.apply(Update::Failed {
            command: Command::ShareCard(q.clone()),
            why: Failure::CardNotSent,
        });
        assert!(
            side.model().share_state().running_in(&p),
            "P's Share goes on"
        );
        side.apply(Update::Done(share));
        assert!(
            !side.model().share_state().running_in(&p),
            "ended by its own"
        );
    }

    /// Item 31 (l), the model side's part: design 5.3, "One Share at a
    /// time in an identity" -- the model of a window made again knows each
    /// identity's running Share. A Share told running is its identity's
    /// model's one Share, in front or behind: no second Share of that
    /// identity is sent, in its own conversation or another; it holds no
    /// opening while no sheet shows it; its answer ends it; and a stop
    /// ends it as a Share whose answer was lost, so no kept model holds it
    /// running. What is no Share, or names no identity held, is refused.
    ///
    /// Mutations (as run): `share_running_told` not telling the model --
    /// fails on "the front's model knows it"; not counting it in flight --
    /// fails on "a stop ends it"; telling the front's model for an identity
    /// behind -- fails on "behind: its own model".
    #[test]
    fn a_share_told_running_is_the_models_one_share_and_its_answer_ends_it() {
        let (p, q) = p_q();
        let log = Log::default();
        let mut side = person_side(&log);
        let command = Command::ShareCardWithoutPhoto(p.clone());
        assert!(
            !side.share_running_told(&first(), &Command::Reopen),
            "no Share"
        );
        assert!(!side.share_running_told(&third(), &command), "not held");
        assert!(side.share_running_told(&first(), &command));
        assert!(
            side.model().share_state().running_in(&p),
            "the front's model knows it"
        );
        assert_eq!(side.command_for(Intent::ShareCard(p.clone())), None);
        assert_eq!(side.command_for(Intent::ShareCard(q.clone())), None);
        assert!(open(
            &mut side,
            NotificationOpened::Identity(key_of(&second())),
            5
        ));
        assert!(
            log.borrow().iter().any(|l| l == "front second"),
            "no sheet shows it: the opening goes at once: {:?}",
            log.borrow()
        );
        // `second` is in front now; `first`'s model is behind.
        side.apply_as(&first(), Update::Done(command.clone()));
        assert!(
            !side
                .model_of(&first())
                .expect("held")
                .share_state()
                .running_in(&p),
            "its answer ends it"
        );

        let log = Log::default();
        let mut side = person_side(&log);
        let behind = Command::ShareCard(conversation_with(
            "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e",
        ));
        assert!(side.share_running_told(&second(), &behind));
        assert!(
            side.model_of(&second())
                .expect("held")
                .share_state()
                .running_in(&conversation_with(
                    "12D3KooW9tHTtS3inCZiYykw4u5G4frbjVFqhkmJX12gSNCVeH3e"
                )),
            "behind: its own model"
        );
        assert!(
            !side.model().share_state().running_in(&p),
            "and not the front's"
        );
        side.stopped();
        assert_eq!(
            side.model_of(&second()).expect("held").share_state(),
            &interweave_human_ui_model::ShareState::Idle,
            "a stop ends it"
        );
    }

    /// The list of `replacing_side` without `first`, and without `third`
    /// as well when `new_gone`: `first` left the device's list.
    fn without_first(new_gone: bool) -> Vec<interweave_human_ui_model::HeldIdentity> {
        let mut list = vec![held(second().as_str(), false)];
        if !new_gone {
            let mut new = held(third().as_str(), false);
            new.card_name = Some("Cy".to_owned());
            new.card_saved = true;
            list.push(new);
        }
        list
    }

    /// The change snackbar shown, as its text and values.
    fn change_said(
        side: &ModelSide<Person, Nothing>,
    ) -> Option<(
        interweave_human_ui_model::UiText,
        Vec<(&'static str, String)>,
    )> {
        side.model()
            .identities()
            .change_snackbar()
            .map(|(_, said)| (said.text, said.values.clone()))
    }

    /// Item 31 (m)'s runs on the identity in front leaving while the
    /// switch waits, the model side's part: contact-cards design 5.3, the
    /// sub-bullet on that event, and STATE.md, A 2026-12-20. Whether the
    /// Share still runs or its line shows, the leaving brings the
    /// replacement's new identity in front in that one change -- the
    /// default (`second` here, the identity the leaving would otherwise
    /// bring) never in front, no switch crossing sent, which would write a
    /// row -- with `KeyReplaced` focused on its page and
    /// `ConfirmIdentityRemoved` naming the identity that left, taking no
    /// focus; the `Left` told after lands nothing more; the switch is
    /// spent, and an opening held behind the same Share is dropped with
    /// it. Where the new identity left too, the leaving is as identities
    /// §7 says: the default in front, no `KeyReplaced`.
    ///
    /// Mutations (as run): `held_changed` not finding the taking -- fails
    /// on "the new identity in front"; `drop_departed` keeping the opening --
    /// fails on "the opening dropped with it"; `removed_beside_replaced`
    /// not called -- fails on "`ConfirmIdentityRemoved` naming it";
    /// `removed_beside_replaced` leaving the departed record -- fails on
    /// "`Left` lands nothing more" (its `ConfirmIdentityRemovedSwitched`).
    /// The switch not spent (cloned, not taken) fails on "spent".
    #[test]
    fn the_front_leaving_while_the_switch_waits_brings_the_new_identity_in_front_at_once() {
        use interweave_human_ui_model::{IdentityFocus, isolated};
        let (p, _) = p_q();
        for line in [false, true] {
            let log = Log::default();
            let mut side = replacing_side(&log);
            let share = side
                .command_for(Intent::ShareCard(p.clone()))
                .expect("issued");
            assert!(open(
                &mut side,
                NotificationOpened::Identity(key_of(&second())),
                5
            ));
            replaced(&mut side);
            act(&mut side, Vec::new());
            if line {
                side.apply(Update::Failed {
                    command: share,
                    why: Failure::CardNotSent,
                });
                act(&mut side, Vec::new());
            }
            assert_eq!(
                side.front(),
                Some(&first()),
                "line {line}: control: it waits"
            );
            log.borrow_mut().clear();
            let change = side.held_changed(&without_first(false)).expect("two held");
            assert!(side.replaced_waiting().is_none(), "line {line}: spent");
            assert_eq!(
                change.came_in_front,
                Some(key_of(&third())),
                "line {line}: the new identity in front"
            );
            assert_eq!(side.front(), Some(&third()));
            assert!(
                !log.borrow().iter().any(|l| l.starts_with("front")),
                "line {line}: no switch crossing: {:?}",
                log.borrow()
            );
            let ids = side.model().identities();
            assert_eq!(
                ids.focus_request().map(|(_, f)| f),
                Some(IdentityFocus::KeyReplaced)
            );
            assert!(ids.replaced_line(&key_of(&third())).is_some());
            let said = Some((
                interweave_human_ui_model::UiText::ConfirmIdentityRemoved,
                vec![("identity", isolated(first().as_str()))],
            ));
            assert_eq!(
                change_said(&side),
                said,
                "line {line}: `ConfirmIdentityRemoved` naming it"
            );
            side.change_told(IdentityTold::Left(first()));
            assert_eq!(
                change_said(&side),
                said,
                "line {line}: `Left` lands nothing more"
            );
            assert_eq!(
                side.model().identities().focus_request().map(|(_, f)| f),
                Some(IdentityFocus::KeyReplaced),
                "line {line}: no focus taken"
            );
            log.borrow_mut().clear();
            act(&mut side, Vec::new());
            act(&mut side, Vec::new());
            assert!(
                !log.borrow()
                    .iter()
                    .any(|l| l == "front second" || l == "show front chats"),
                "line {line}: the opening dropped with it: {:?}",
                log.borrow()
            );
            assert!(
                !log.borrow().iter().any(|l| l.starts_with("front")),
                "line {line}: no later switch: {:?}",
                log.borrow()
            );
        }

        // The new identity left as well: identities §7's leaving.
        let log = Log::default();
        let mut side = replacing_side(&log);
        let _ = side.command_for(Intent::ShareCard(p)).expect("issued");
        replaced(&mut side);
        act(&mut side, Vec::new());
        side.held_changed(&without_first(true)).expect("one held");
        assert_eq!(side.front(), Some(&second()), "the default, else the first");
        assert!(
            side.model()
                .identities()
                .replaced_line(&key_of(&third()))
                .is_none()
        );
    }

    /// Item 31 (m)'s runs over a stop, the model side's part: contact-cards
    /// design 5.3, the sub-bullet on a stop while the switch waits. The
    /// switch taken from a model side put away
    /// (`ModelSide::take_replaced_owed`) and owed to the one shown next is
    /// carried out at its next take, with `KeyReplaced`, waiting for no
    /// sheet; a notification opened on that side before the take -- made
    /// while it waited for the service -- is dropped for it, and so is the
    /// opening held behind the Share it waited for, taken with it. Where
    /// its new identity is not held, the switch is not carried out and that
    /// opening goes on.
    ///
    /// Mutations (as run): `take_replaced_owed` not taking the held
    /// opening -- fails on "the held opening goes with the switch";
    /// `open_notification` releasing no switch at all -- fails on "an
    /// opening made while it waited is dropped". The wait for the sheet's
    /// ending kept for a carried switch (`!owed.carried` removed) passes
    /// here, the side shown holding no Share's ending: it fails
    /// android-platform's `a_switch_waiting_at_a_stop_is_carried_out_after_it`
    /// on "lock: carried over the stop, at once", whose set-aside model
    /// holds its Share lost.
    #[test]
    fn a_switch_carried_over_a_stop_is_carried_out_once_the_identities_are_known() {
        let (p, _) = p_q();
        for (held_new, opened_after) in [(true, false), (true, true), (false, false)] {
            let log = Log::default();
            let mut put_away = replacing_side(&log);
            let share = put_away
                .command_for(Intent::ShareCard(p.clone()))
                .expect("issued");
            assert!(open(
                &mut put_away,
                NotificationOpened::Identity(key_of(&first())),
                5
            ));
            replaced(&mut put_away);
            act(&mut put_away, Vec::new());
            // The stop: the Share's answer lost, the switch taken.
            put_away.apply(Update::Failed {
                command: share,
                why: Failure::AnswerLost,
            });
            let owed = put_away.take_replaced_owed().expect("it waits");
            assert!(put_away.replaced_waiting().is_none());
            assert_eq!(
                put_away.take_opening_owed(),
                None,
                "the held opening goes with the switch"
            );

            let log = Log::default();
            let mut shown = replacing_side(&log);
            if !held_new {
                shown
                    .held_changed(&[held(first().as_str(), true), held(second().as_str(), false)])
                    .expect("two held");
            }
            shown.owe_replaced(owed);
            if opened_after {
                assert!(open(
                    &mut shown,
                    NotificationOpened::Identity(key_of(&second())),
                    7
                ));
            }
            act_at(&mut shown, 10, Vec::new());
            act_at(&mut shown, 20, Vec::new());
            let openings: Vec<String> = log
                .borrow()
                .iter()
                .filter(|l| *l == "show front chats" || *l == "front second")
                .cloned()
                .collect();
            if held_new {
                assert!(key_replaced(&shown), "waits for no sheet");
                assert!(
                    openings.is_empty(),
                    "an opening made while it waited is dropped: {openings:?}"
                );
            } else {
                assert_eq!(shown.front(), Some(&first()), "not carried out");
                assert_eq!(openings, ["show front chats"], "the opening goes on");
            }
        }
    }

    /// Contact-cards design 5.3, the end of the sub-bullet on the identity
    /// in front leaving while the switch waits: a switch carried over a
    /// stop whose identity in front left meanwhile. Where the start put
    /// the new identity in front itself (it met the condition: the row
    /// named it, and it is held), the switch only shows its result, and
    /// `ConfirmIdentityRemoved` names the identity the window had in front
    /// before the stop. Where the start put another identity in front,
    /// the switch is carried out as any switch, and no snackbar names the
    /// identity that left.
    ///
    /// Mutations (as run): the snackbar dropped from `replaced_now` -- fails
    /// on "the condition met: named"; its `old_front == new` test removed
    /// -- fails on "the condition not met: no snackbar".
    #[test]
    fn a_switch_carried_over_a_stop_whose_front_left_names_it_only_where_the_start_met_the_condition()
     {
        use interweave_human_ui_model::isolated;
        for met in [true, false] {
            let log = Log::default();
            let mut put_away = replacing_side(&log);
            replaced(&mut put_away);
            // Nothing holds it: taken at once, as at a stop.
            let mut owed = put_away.take_replaced_owed().expect("owed");
            // `first` in front when put away, and gone at the start.
            owed.left_front = Some((first(), "Ada".to_owned()));
            let log = Log::default();
            let mut shown = ModelSide::new(
                Person {
                    log: log.clone(),
                    events: Vec::new(),
                    intents: Vec::new(),
                    add_intents: Vec::new(),
                    unsaved: false,
                },
                Nothing,
            );
            let front = if met { third() } else { second() };
            shown.hold(&[second(), third()], &front);
            shown.held_changed(&without_first(false)).expect("two held");
            shown.owe_replaced(owed);
            act(&mut shown, Vec::new());
            assert!(key_replaced(&shown), "met {met}: KeyReplaced");
            let said = change_said(&shown);
            if met {
                assert_eq!(
                    said,
                    Some((
                        interweave_human_ui_model::UiText::ConfirmIdentityRemoved,
                        vec![("identity", isolated("Ada"))]
                    )),
                    "the condition met: named"
                );
            } else {
                assert_eq!(said, None, "the condition not met: no snackbar");
            }
        }
    }

    /// Identity-key §5.4: a replacement of an identity that is not in
    /// front (`second`, with `first` in front) switches to its new
    /// identity all the same, with `KeyReplaced`; the identity that was in
    /// front is left behind naming itself, as after a choice in the
    /// switcher, and is still held.
    ///
    /// Mutation (as run): `replaced_now` carrying nothing out unless the
    /// old identity is in front (`old_front != Some(old)` in place of its
    /// switch) -- fails on "switched".
    #[test]
    fn a_replacement_of_an_identity_not_in_front_switches_to_its_new_identity() {
        let log = Log::default();
        let mut side = replacing_side(&log);
        assert_eq!(side.front(), Some(&first()), "control: not in front");
        replaced(&mut side);
        act(&mut side, Vec::new());
        assert!(key_replaced(&side), "switched");
        assert_eq!(
            side.model_of(&first())
                .expect("still held")
                .identities()
                .front(),
            Some(&key_of(&first())),
            "the old front names itself"
        );
    }

    /// ux's ruling REPLY 01a296e3 (2), written into cards 5.3 at
    /// 3bc58afee ("A line holds no change by itself"): a line beside a
    /// running Share holds nothing. With P's Share running and no sheet showing it, and Q's
    /// sheet showing the line of a Share chosen there, a replacement that
    /// finishes is carried out at once (contact-cards design 5.3: "A change waits only while
    /// the sheet that shows the running Share is up").
    ///
    /// Mutation (as run): `replaced_now` waiting while a sheet holds
    /// anything (`share_sheet_holds()` added to its first wait) -- fails
    /// on "carried out at once".
    #[test]
    fn a_line_beside_a_running_share_holds_no_switch() {
        let (p, q) = p_q();
        let log = Log::default();
        let mut side = replacing_side(&log);
        assert!(side.share_running_told(&first(), &Command::ShareCard(p)));
        assert_eq!(side.command_for(Intent::ShareCard(q.clone())), None);
        assert!(
            side.model().share_not_sent_line(&q).is_some(),
            "control: Q's line"
        );
        replaced(&mut side);
        act(&mut side, Vec::new());
        assert!(key_replaced(&side), "carried out at once");
    }

    /// Item 31 (l)'s runs of contact-cards design 5.3 at 32b71d390 ("A
    /// line holds no change by itself"), the model side's part: with P's
    /// Share running and no sheet showing it, and Q's sheet showing the
    /// line of a Share chosen there, a notification opened goes at once --
    /// of another identity, the switch to it, whose transition ui-slint
    /// draws and which closes Q's sheet with its line as any switch does
    /// (`the_sheet_closes_with_its_line_when_another_identity_or_chats_shows`);
    /// of the identity in front, its Chats, which close Q's sheet only
    /// where they take its conversation away (ui-slint's
    /// `a_beside_sheet_closes_at_an_opening_only_when_its_conversation_goes`).
    ///
    /// Mutation (as run): `hold_opening_while_sharing` holding behind any
    /// running Share -- fails on "the opening at once".
    #[test]
    fn a_notification_opened_while_a_beside_line_shows_goes_at_once() {
        for (notice, carried) in [(second(), "front second"), (first(), "show front chats")] {
            let (p, q) = p_q();
            let log = Log::default();
            let mut side = replacing_side(&log);
            assert!(side.share_running_told(&first(), &Command::ShareCard(p)));
            assert_eq!(side.command_for(Intent::ShareCard(q)), None);
            assert!(open(
                &mut side,
                NotificationOpened::Identity(key_of(&notice)),
                5
            ));
            assert!(
                log.borrow().iter().any(|l| l == carried),
                "the opening at once: {:?}",
                log.borrow()
            );
        }
    }

    /// Item 31 (m)'s run with the line of an ended Share and no switch
    /// waiting (both platforms), the model side's part: contact-cards
    /// design 5.3 at 32b71d390, "A line holds no change by itself". A
    /// Share that sent nothing shows its line; a replacement that finishes
    /// after that, no switch having waited behind the Share, is carried
    /// out at once, with `KeyReplaced` -- the switch closes the sheet with
    /// its line, as any switch does.
    ///
    /// Mutations (as run): `IdentityTold::Replaced` setting `behind_share`
    /// whatever the share state -- fails on "at once"; `replaced_now`
    /// waiting while a sheet holds anything (`share_sheet_holds()` added
    /// to its first wait) -- fails on "at once".
    #[test]
    fn a_replacement_after_a_shares_line_with_no_switch_waiting_is_carried_out_at_once() {
        let (p, _) = p_q();
        let log = Log::default();
        let mut side = replacing_side(&log);
        let share = side
            .command_for(Intent::ShareCard(p.clone()))
            .expect("issued");
        side.apply(Update::Failed {
            command: share,
            why: Failure::CardNotSent,
        });
        assert!(
            side.model().share_not_sent_line(&p).is_some(),
            "control: the line"
        );
        replaced(&mut side);
        act(&mut side, Vec::new());
        assert!(key_replaced(&side), "at once");
    }

    /// Identity-key §5.3 through the model side: step 5 stopped after the
    /// old identity's rows were deleted leaves it held, partly removed,
    /// and no replace state is told for it after the run's Running (ruling
    /// Q1). Once the replacement is told done, no model holds the old
    /// identity's standing: no replacement runs, Make default is enabled
    /// again, and the old identity's overflow offers Remove, enabled, so
    /// it is finished as any unfinished Remove is. Mutation: the old
    /// identity's standing dropped in the front's model alone, then in
    /// none.
    #[test]
    fn a_replacement_done_with_its_rows_left_lets_go_of_the_old_identity() {
        use crate::protocol::ReplaceState;
        use interweave_human_ui_model::PageItem;
        let log = Log::default();
        let mut side = replacing_side(&log);
        side.change_told(IdentityTold::Replace {
            identity: second(),
            state: ReplaceState::Running,
        });
        let mut list = vec![
            held(first().as_str(), true),
            held(second().as_str(), false),
            held(third().as_str(), false),
        ];
        list[1].state = interweave_human_ui_model::IdentityState::PartlyRemoved;
        list[2].card_name = Some("Cy".to_owned());
        list[2].card_saved = true;
        side.held_changed(&list).expect("three held");
        let items = |side: &ModelSide<Person, Nothing>, of: &EndpointId, e: &EndpointId| {
            model_of_key(side, of)
                .identities()
                .overflow(&key_of(e))
                .into_iter()
                .map(|i| (i.item, i.disabled))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            items(&side, &first(), &third()),
            [(PageItem::MakeDefault, true), (PageItem::Remove, true)],
            "control: held off while it runs"
        );
        side.change_told(IdentityTold::Replaced {
            new: third(),
            old: second(),
        });
        side.change_told(IdentityTold::RemoveEnded {
            identity: second(),
            ending: RemoveEnding::UnfinishedRows,
        });
        act(&mut side, Vec::new());
        assert_eq!(side.front(), Some(&third()));
        for of in [first(), second(), third()] {
            let ids = model_of_key(&side, &of).identities();
            assert_eq!(
                ids.replace_block(&key_of(&second()))
                    .and_then(|b| b.progress),
                None,
                "{of:?}: no run"
            );
            assert_eq!(
                items(&side, &of, &second()),
                [(PageItem::Remove, false)],
                "{of:?}: the old identity's Remove"
            );
            assert_eq!(
                items(&side, &of, &third()),
                [(PageItem::MakeDefault, false), (PageItem::Remove, false)],
                "{of:?}: the new identity's"
            );
        }
    }
}
