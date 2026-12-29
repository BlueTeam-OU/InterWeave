// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Several user identities held by one client (plan §30 step 1): which
//! one is in front, what changes it, and the words every acting screen
//! uses to name it (design/2026-10-21-contact-cards.md §5.7, as
//! design/2026-11-04-identities.md §4, §5, §5.2, §5.3, §6.1 and §9 amend
//! it). Presentation state, no I/O: the composition root hands it the held
//! identities and the person's acts, and renders what it returns.
//!
//! An identity is held here by an opaque [`IdentityKey`]: the text of the
//! identity's derived `EndpointId` (ADR-0067 decision 2), which the root
//! hands over. The model only compares keys and shows the last eight
//! characters of one (`ShortPeer`'s template, identities §6.1;
//! `a_key_is_shown_by_its_last_eight_characters`), so it holds the text
//! and not the transport type: presentation state has no use for parsing
//! an id and no way to refuse one.
//!
//! With one identity held nothing of the naming is shown (ADR-0061 d. 3,
//! identities §4): every text below answers `None`, or its `One` form
//! where the design gives one
//! (`with_one_held_nothing_names_an_identity`).

use unicode_segmentation::UnicodeSegmentation as _;

use crate::identity_add::{AddForm, AddFrom, AddValues};
use crate::identity_default::{
    ChangeKind, DefaultEnding, Previous, RunningChange, SnackbarUndo, UndoOffer, Undoes,
};
use crate::identity_profile::ProfileFacts;
use crate::identity_remove::{RemoveDialog, RemoveDialogView, RemoveEnding};
use crate::identity_replace::{
    FirstIs, ReplaceActionKind, ReplaceBlockView, ReplaceDialog, ReplaceDialogKind,
    ReplaceDialogView, ReplaceStanding, SHARE_AGAIN_LIMIT, ShareAgainEntry, ShareAgainView,
};
use crate::labels::{HostText, UiText, by_count, fill, isolated, placeholder_en};
use crate::model::cards::KeyProblem;

/// How many identities a profile holds at most: the profile's endpoint
/// bound (`interweave-profile-config`'s `MAX_ENDPOINTS`), which this crate
/// does not depend on; `interweave-human-app-core` asserts the two equal at
/// compile time. [`Identities::held_changed`] refuses a longer list
/// and Add is refused at it (`more_than_the_bound_is_refused_and_add_stops_at_it`).
pub const IDENTITY_CAP: usize = 64;

/// The least time the transition before another identity's notification
/// opens is held (contact-cards §5.7.5: one second, a hypothesis).
pub const SWITCHING_HOLD_MS: u64 = 1_000;

/// An identity as the composition root names it. Opaque: it is compared,
/// and its last eight characters are shown, and nothing else is done with
/// it (`a_key_is_shown_by_its_last_eight_characters`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdentityKey(String);

impl IdentityKey {
    /// The key the root hands over, taken as it is.
    #[must_use]
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key as it was handed over.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The short form a row shows (`ShortPeer`'s template, identities
    /// §6.1): "…" and the key's last eight characters, counted by
    /// character; a shorter key whole after the "…".
    #[must_use]
    pub fn short(&self) -> String {
        let count = self.0.chars().count();
        let tail: String = self.0.chars().skip(count.saturating_sub(8)).collect();
        fill(placeholder_en::text(UiText::ShortPeer), &[("tail", &tail)])
    }
}

/// Whether an identity can act now (contact-cards §5.7.6, identities
/// §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdentityState {
    /// It holds its lease: it sends and receives.
    Ready,
    /// Asserting its advertise setting or taking its lease.
    /// `after_try_again` while a Try again runs: Try again stays in its
    /// place, disabled, with a progress indicator (§5.2).
    Starting {
        /// Whether this start is a Try again's.
        after_try_again: bool,
    },
    /// The advertise assertion failed, so no lease was taken (§5.2,
    /// `IdentityNotHidden`), with Try again.
    NotHidden,
    /// No lease, or its endpoint is turned off (cards §5.7.6); never an
    /// identity in the span of a Remove that did not finish, which is
    /// [`Self::PartlyRemoved`].
    Unavailable,
    /// A Remove of it ended after its rows were deleted and before the
    /// device was known to have removed the endpoint (identities §7): its
    /// session is closed, it cannot send or receive, and its line is
    /// `IdentityPartlyRemoved` in place of every other state's, with no
    /// Try again, until it leaves or the process ends
    /// (`a_partly_removed_identity_reads_so_on_its_row_the_switcher_and_the_composer_and_cannot_send`).
    PartlyRemoved,
}

/// One identity as the root reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact of the row, told and read apart"
)]
pub struct HeldIdentity {
    /// The identity.
    pub key: IdentityKey,
    /// Its card's name to show, once it has a card: `None` where the card
    /// holds only the route label, so the alias is shown
    /// ([`Self::name`]).
    pub card_name: Option<String>,
    /// Whether the person has saved its card (the store's
    /// `own_cards.person_saved`), whatever the name: what Replace asks
    /// before it is offered, never what the row shows
    /// (`a_page_whose_card_has_no_name_says_a_saved_name_brings_replace`).
    pub card_saved: bool,
    /// Its alias, local, the name it takes with no card (identities §6.1);
    /// empty for an identity with none, a first identity authored without
    /// one, which is then named by its short key ([`Self::name`]).
    pub alias: String,
    /// Whether it can act now.
    pub state: IdentityState,
    /// The first identity (`human`), which Remove is not offered on.
    pub is_first: bool,
    /// The default identity, which Remove is not offered on.
    pub is_default: bool,
    /// Its unread items.
    pub unread: u32,
    /// Whether a message of it was not sent.
    pub not_sent: bool,
    /// Why its own key cannot be used, while it cannot: the kind its card
    /// page names (design/2026-10-24-identity-key.md section 3), `None`
    /// once the key opens.
    pub key_problem: Option<KeyProblem>,
}

impl HeldIdentity {
    /// The name it is shown by: its card's name, else its alias
    /// (identities §6.1), else its short key, `ShortEndpoint` as `ShortPeer`
    /// is built ([`IdentityKey::short`]): nothing is invented in an alias's
    /// place. An empty card name or alias is none.
    #[must_use]
    pub fn name(&self) -> std::borrow::Cow<'_, str> {
        match &self.card_name {
            Some(name) if !name.is_empty() => name.into(),
            _ if !self.alias.is_empty() => self.alias.as_str().into(),
            _ => self.key.short().into(),
        }
    }
}

/// `name`, isolated, as a line that names two of the person's identities
/// shows the identity `key` beside the other one's name `beside`
/// (identities §6.1, "Two of the person's identities with the same name
/// in one line"): `IdentityNameTwin`, the name with the identity's short
/// `EndpointId` -- the text its row's second line shows, isolated left to
/// right (`human-client-ui.md` §11) -- where the two are the same name by
/// cards §5.4.1's rule, and the name alone where they differ. The rule is
/// the one contacts' twin titles ask (`interweave_human_core::same_name`),
/// so a lookalike pair is told apart too
/// (`a_lookalike_pair_is_named_with_short_ids_and_a_differing_pair_alone`).
/// Each caller passes the names as held when its line is drawn, so a line
/// drawn again after a rename compares again.
pub(crate) fn named_beside(name: &str, key: &IdentityKey, beside: &str) -> String {
    if !beside.is_empty() && interweave_human_core::same_name(name, beside) {
        fill(
            placeholder_en::text(UiText::IdentityNameTwin),
            &[
                ("name", &isolated(name)),
                ("short", &format!("\u{2066}{}\u{2069}", key.short())),
            ],
        )
    } else {
        isolated(name)
    }
}

/// An interface text and the values it is filled with, so a view fills
/// its own translation of it. Names are already isolated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The template.
    pub text: UiText,
    /// Its placeholders' values, by name.
    pub values: Vec<(&'static str, String)>,
}

impl Said {
    pub(crate) const fn of(text: UiText) -> Self {
        Self {
            text,
            values: Vec::new(),
        }
    }

    pub(crate) fn with(mut self, name: &'static str, value: String) -> Self {
        self.values.push((name, value));
        self
    }

    fn naming(text: UiText, identity: &HeldIdentity) -> Self {
        Self::of(text).with("identity", isolated(&identity.name()))
    }

    /// The placeholder English, filled.
    #[must_use]
    pub fn english(&self) -> String {
        let values: Vec<(&str, &str)> = self.values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        fill(placeholder_en::text(self.text), &values)
    }
}

/// Why a held list was refused; the model keeps what it held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldProblem {
    /// More than [`IDENTITY_CAP`].
    OverBound,
    /// Two rows with one key: which one is in front would be ambiguous.
    DuplicateKey,
}

/// What a held list changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldChange {
    /// The identity that came in front because the one in front is no
    /// longer held (or none was): Remove's snackbar and focus name it,
    /// not a switch's (cards §5.7.3, "When the identities change").
    pub came_in_front: Option<IdentityKey>,
    /// The identity in front stopped being able to send: focus on the
    /// send control moves to the composer's field (identities §5.2).
    pub send_disabled: bool,
    /// A notification's transition was under way to an identity no
    /// longer held: it leaves, and nothing is revealed
    /// (`a_held_change_during_the_transition_ends_it_if_its_identity_is_gone`).
    pub transition_left: bool,
}

/// A page of the second pane on a wide layout, for what a switch closes
/// (cards §5.7.3, identities §5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pane {
    /// A conversation.
    Conversation,
    /// Contacts.
    Contacts,
    /// A contact's page.
    Contact,
    /// An identity's page.
    IdentityPage,
    /// Trust, the identity's since ADR-0067.
    Trust,
    /// Peers, whose trust is the identity's.
    Peers,
    /// Your identities, which belongs to no identity.
    YourIdentities,
}

impl Pane {
    /// Every pane, for the tests.
    pub const ALL: &'static [Self] = &[
        Self::Conversation,
        Self::Contacts,
        Self::Contact,
        Self::IdentityPage,
        Self::Trust,
        Self::Peers,
        Self::YourIdentities,
    ];

    /// Whether a change of the identity in front closes it: everything
    /// of one identity does, Your identities stays and its check mark
    /// moves (`a_switch_closes_every_pane_of_one_identity`).
    #[must_use]
    pub const fn closes_on_switch(self) -> bool {
        match self {
            Self::Conversation
            | Self::Contacts
            | Self::Contact
            | Self::IdentityPage
            | Self::Trust
            | Self::Peers => true,
            Self::YourIdentities => false,
        }
    }
}

/// The snackbar a switch shows (cards §5.7.3): which identity is now in
/// use, with Switch back; announced. It replaces any snackbar shown
/// before the switch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchSnackbar {
    /// `ConfirmIdentitySwitched`.
    pub said: Said,
    /// `SwitchBack`.
    pub action: UiText,
}

/// A change of the identity in front, done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switched {
    /// Now in front.
    pub to: IdentityKey,
    /// In front before, which Switch back returns to.
    pub previous: IdentityKey,
    /// Its snackbar.
    pub snackbar: SwitchSnackbar,
    /// Focus goes to the switch, which names the new identity: after the
    /// switcher or Switch back, not after a notification's transition,
    /// whose Chats takes focus as it opens.
    pub focus_switch: bool,
    /// Whether a notification opened it: its Switch back shows the
    /// previous identity's Chats.
    pub from_notification: bool,
}

/// The transition before another identity's notification opens (cards
/// §5.7.5): that identity's avatar and `SwitchingTo`, announced, held
/// [`SWITCHING_HOLD_MS`] and until its Chats is ready. The identity in
/// front has changed already, so the panes of the old one close.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    /// The identity it opens as.
    pub to: IdentityKey,
    /// `SwitchingTo`.
    pub said: Said,
}

/// What an act that may change the identity in front did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontOutcome {
    /// Nothing changed: the identity chosen is the one in front, or is
    /// not held (`choosing_the_row_in_front_changes_nothing`), or a
    /// transition shows (`nothing_switches_while_the_transition_shows`).
    /// A switcher closes.
    Unchanged,
    /// An unsaved card edit is open: `CardDiscardChanges` is asked first
    /// -- for a switch, and for every notification opened, of whichever
    /// identity -- and [`Identities::discard_confirmed`] or
    /// [`Identities::discard_cancelled`] answers it.
    AskDiscard,
    /// The identity in front changed.
    Switched(Switched),
    /// A notification of the identity in front, with nothing unsaved (or
    /// once Close without saving answered): its Chats shows, with no
    /// transition and no switch.
    ShowChats,
    /// A notification of another identity: the transition begins; the
    /// switch completes in [`Identities::opening_ready`] or
    /// [`Identities::tick`].
    Opening(Transition),
    /// A notification with no one identity, two or more of which have
    /// news: Chats of the identity in front with the switcher open over
    /// it, switching nothing (identities §9, §16 Q7 a;
    /// `a_notification_of_no_one_identity_switches_only_to_the_one_with_news`).
    OpenSwitcher,
    /// A row of Your identities was chosen: that identity's page opens
    /// ([`Identities::identity_page`]), switching nothing (cards §5.1).
    OpenPage(IdentityKey),
    /// Your identities' Add an identity, or the card editor's Add another
    /// identity: the root opens the add form, whose back arrow returns to
    /// where it was opened from (identities §6.2).
    OpenAdd(AddFrom),
    /// Remove was chosen in an identity's overflow and its dialog opened
    /// ([`Identities::remove_dialog`]): the root asks the count of its
    /// messages that may already have arrived
    /// ([`Identities::remove_count`]). Never [`Self::AskDiscard`], whatever
    /// the editor holds
    /// (`remove_opens_its_own_dialog_and_never_card_discard_changes`).
    RemoveAsked(IdentityKey),
    /// The dialog's Remove was pressed: the root runs Remove and tells
    /// how it ended ([`Identities::remove_ended`]).
    Removing(IdentityKey),
    /// Make default, or the Undo of one, was chosen: the root makes this
    /// endpoint the profile's default -- on an Undo, possibly a route
    /// that is no identity, by its `EndpointId` -- and tells how it ended
    /// ([`Identities::default_ended`]). Nothing switches.
    SettingDefault(IdentityKey),
    /// Turn off or Turn on, or the Undo of a Turn off, was chosen: the
    /// root turns this identity's endpoint on or off and tells how it
    /// ended ([`Identities::enabled_ended`]). Nothing switches.
    SettingEnabled {
        /// The identity turned on or off.
        key: IdentityKey,
        /// Whether it is turned on.
        on: bool,
    },
    /// Replace with a new identity was pressed on this identity and no
    /// record names it: the root asks the dialog's counts
    /// ([`Identities::replace_count`]), and the dialog is drawn once they
    /// are told (identity-key §5.2).
    ReplaceAsked(IdentityKey),
    /// The dialog's Replace, or Replace while a record names the identity
    /// (a settle, no dialog): the root runs it, `told` the count the
    /// dialog showed ([`crate::identity_replace::told_of`]), and tells each
    /// change ([`Identities::replace_told`]).
    Replacing {
        /// The old identity.
        key: IdentityKey,
        /// The count told.
        told: u64,
    },
    /// Finish replacing, or its dialog's: `told` the dialog's count,
    /// `None` where none was shown (§5.3).
    Finishing {
        /// The old identity.
        key: IdentityKey,
        /// The count told, if a dialog showed one.
        told: Option<u64>,
    },
    /// The new identity's card page shows: its share-again list is asked
    /// (§5.4, across leaving the page and a restart).
    ShareAgainAsked(IdentityKey),
    /// Done under the share-again list: every row goes.
    ShareAgainDone(IdentityKey),
}

/// Which notification was opened (identities §9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationOpened {
    /// One identity's notification.
    Identity(IdentityKey),
    /// A notification that names no one identity -- a group's summary,
    /// the lock screen's entry after the unlock, the desktop's redacted
    /// form -- with the identities that have news.
    NoOneIdentity(Vec<IdentityKey>),
}

/// A person's act on the identity switch, the switcher or the switch's
/// snackbar, as a view returns it (cards §5.7.1, §5.7.3; identities §11),
/// applied by [`Identities::act`].
///
/// A type of its own rather than [`crate::Intent`] variants: every root
/// matches `Intent` exhaustively, so a variant there would change each
/// of them, while these are carried out by app-core's model side alone
/// (`ModelSide::take_identity_acts`; plan §30 step 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityIntent {
    /// The switch was activated: the switcher opens.
    OpenSwitcher,
    /// Escape, Back or the scrim: the switcher closes with nothing
    /// changed.
    CloseSwitcher,
    /// A switcher row was chosen, by the identity it showed.
    Choose(IdentityKey),
    /// Switch back on the switch's snackbar, by the snackbar's id.
    SwitchBack(u64),
    /// The switch's snackbar closed without its action: its time, a
    /// swipe, or another snackbar taking its place. A going
    /// ([`Identities::switch_went`]).
    SnackbarClosed(u64),
    /// The switch's snackbar closed with its screen: Chats stopped being
    /// shown under it -- a conversation, a page or Contacts covering it
    /// on a narrow layout, or a wide window made narrow with its second
    /// pane holding something (cards §5.7.3, "Where the switch's snackbar
    /// shows, and when it closes") -- or a switch to another identity's
    /// model closed it in the old one. Returning to Chats shows it no
    /// more, and it is not a going ([`Identities::switch_went`]): the way
    /// of leaving, or the switch, puts focus
    /// (`chats_left_closes_the_switch_snackbar_and_is_not_a_going`).
    SnackbarLeft(u64),
    /// Your identities at the switcher's bottom, or in the app options:
    /// the switcher closes and, with two or more held, the list opens,
    /// switching nothing.
    OpenIdentities,
    /// Try again on a Could not start identity (identities §5.2): the
    /// root runs the assertion and the lease again; the model waits for
    /// the state the root reads back.
    TryAgain(IdentityKey),
    /// Your identities was left by its back arrow, Escape or Back; or
    /// the list, or an identity's page over it, was left by a way that
    /// goes on to another page (another page taking the pane, Close
    /// without saving onward, Chats), which closes the list under it too.
    CloseIdentities,
    /// A row of Your identities was chosen, by the identity it showed.
    OpenRow(IdentityKey),
    /// Your identities' Add an identity.
    Add,
    /// An identity's page was left by its back arrow, Escape, Back or a
    /// valid Save: Your identities shows again, on that identity's row.
    ClosePage,
    /// The card editor's Add another identity, with one identity held.
    AddAnother,
    /// Remove this identity, chosen in the overflow of that identity's
    /// page, or of the card editor while it is in front: its dialog opens.
    Remove(IdentityKey),
    /// The Remove dialog's Cancel, Enter on it, Escape, Back or a press
    /// outside the dialog: it closes with nothing changed, unless Remove
    /// runs, when nothing happens (F29).
    RemoveCancel,
    /// The Remove dialog's Remove: it runs, once.
    RemoveConfirm,
    /// Make default, chosen in the overflow of that identity's page, or
    /// of the card editor while it is in front: it runs at once.
    MakeDefault(IdentityKey),
    /// Turn off this identity, chosen in the overflow of the first
    /// identity's page, or of the card editor while it is in front: it
    /// runs at once (cards §5.2).
    TurnOff(IdentityKey),
    /// Turn on this identity, chosen in the overflow of the page of an
    /// identity that is off: it runs at once.
    TurnOn(IdentityKey),
    /// Undo on a change's snackbar, by the snackbar's id.
    UndoChange(u64),
    /// `CardDiscardChanges`, asked for a switch the model holds
    /// ([`Identities::discard_asked`]), answered Close without saving:
    /// the switch goes on, as [`Identities::discard_confirmed`] carries
    /// it on. A notification's opening held the same way is carried on by
    /// the model side, which has the time it starts at, not by
    /// [`Identities::act`].
    DiscardChanges,
    /// That dialog answered Continue editing -- its button, Enter, Escape,
    /// Back or a press outside it: the held act is dropped, as
    /// [`Identities::discard_cancelled`] drops it.
    KeepEditing,
    /// The replacement's action on this identity's key block (identity-key
    /// §5): Replace with a new identity, Finish replacing or Open {new},
    /// whichever the block offers as the model holds it now
    /// ([`Identities::replace_block`]).
    ReplaceAction(IdentityKey),
    /// The Replace or Finish dialog's Cancel, Enter on it, Escape, Back or
    /// the scrim: it closes with nothing changed, focus on the block's
    /// action.
    ReplaceCancel,
    /// The dialog's confirm: Replace, or Finish replacing.
    ReplaceConfirm,
    /// The card page of this identity shows: its share-again list is asked
    /// again (§5.4), once per opening and after a row's conversation.
    ShareAgainAsk(IdentityKey),
    /// Done under this new identity's share-again list.
    ShareAgainDone(IdentityKey),
    /// The front's own card page -- Your card, the card editor opened
    /// from the app options or a share sheet with no page of Your
    /// identities over it (cards §5.1) -- shows, as this identity's
    /// (`Some`), or no longer shows (`None`): the view tells each change
    /// of it, so that `KeyReplaceRefused` is that page's while it is open
    /// and not a moment after (identity-key §5.4;
    /// `a_refusal_on_your_card_goes_with_the_page_and_none_is_kept_for_it_closed`).
    OwnCard(Option<IdentityKey>),
}

/// Where an act asks focus to go (identities §11's focus table).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityFocus {
    /// The switch: the switcher closed with nothing changed (F2), or a
    /// switch by the switcher or Switch back (F3).
    Switch,
    /// The switcher's title: it opened (F1).
    SwitcherTitle,
    /// Your identities' title: it opened (F4), or Done named a row that
    /// is not held yet (the plan's answer to Q-U5).
    IdentitiesTitle,
    /// A row of Your identities, the one [`Identities::focus_row`]
    /// names: Create ended Done (F6), with its card not saved too (F9).
    Row,
    /// `IdentityLimit` under Add: Add was chosen at the bound (F8).
    Limit,
    /// The Remove dialog's Cancel: it opened (F10).
    RemoveCancel,
    /// The overflow button of the page the Remove dialog was opened from:
    /// the dialog was cancelled, or Remove ended refused or not finished
    /// (cards §9's focus table, F29); or of the page a change of the
    /// default runs on ([`Identities::changed_page`]): its Undo was
    /// chosen.
    OverflowButton,
    /// A change of an identity ended (done, refused or unknown) on
    /// [`Identities::changed_page`]; asked at every end whose identity is
    /// still held (cards §5.2 as d6e3be5ce writes it, "When its identity leaves while it runs"),
    /// the view deciding from where focus is (cards §5.2, "While a change runs";
    /// `identity_default::tests::a_change_ending_under_a_held_undo_asks_focus_from_it`).
    /// On the changed page's overflow button, or in its open menu, the
    /// menu closes even when the button stays, and focus goes to the
    /// button while it is drawn (`button_left`), else to the page's title
    /// (identities F31). On a held Undo whose snackbar the end's
    /// replaced, on whichever identity's page is in front, focus goes to
    /// the new snackbar's Undo when it has one (`undo`), else to the
    /// overflow button of the page shown while it is drawn, else to the
    /// page's title. Focus anywhere else stays.
    ChangeEnded {
        /// Whether the page's overflow button is still drawn.
        button_left: bool,
        /// Whether the end's snackbar offers an Undo.
        undo: bool,
    },
    /// Chats' title: a Remove left one identity (F11, F22).
    ChatsTitle,
    /// The Replace or Finish dialog's Cancel: it opened (identity-key §8).
    ReplaceCancel,
    /// The key block's replacement action, on the page of
    /// [`Identities::replace_focus_page`]: its dialog was cancelled, or
    /// Back came from the new identity's page Open {new} opened.
    ReplaceAction,
    /// The block's progress line: a replacement or a settle began.
    ReplaceProgress,
    /// The block's line at this place among those read before the action
    /// ([`ReplaceBlockView::before`]): a run ended unfinished, or with the
    /// new identity's key missing.
    ReplaceBefore(usize),
    /// The block's line under the actions: a run ended failed or not
    /// known.
    ReplaceAfter,
    /// `KeyReplaceRefused` ([`ReplaceBlockView::refused`]): a Replace or
    /// Finish replacing was refused before step 1 or a settle started,
    /// the line announced by being focused (identity-key §8).
    ReplaceRefused,
    /// `KeyReplacedBy`, the first line read before the block's actions
    /// ([`ReplaceBlockView::before`]), on the page of
    /// [`Identities::replace_focus_page`], when focus is on Replace, the
    /// line under the actions (`KeyReplacedByUnknown`) or
    /// `KeyReplaceRefused` of that page: a list held the new identity of a
    /// finished replacement kept `ReplacedByUnknown`, and those three
    /// went with it. Focus anywhere else, or on a page not shown, stays
    /// (identity-key §8, "a list holds the new identity while that page
    /// is open"; acceptance 47 (g)).
    ReplacedByIfOnBlock,
    /// The title of the page of [`Identities::replace_focus_page`]: a run
    /// the person asked for ended offered while its block draws no action
    /// (another change runs) and no line that takes focus (`KeyNoNewKey`
    /// is text, not a stop, §8), so focus goes where §4.1's page opens it.
    ReplaceTitle,
    /// `KeyReplaced` on the new identity's card page: the replacement is
    /// done (§5.4).
    KeyReplaced,
}

/// The switch's snackbar while it is up, by its id: a Switch back or a
/// close names this one, so an answer to one already replaced does
/// nothing (`switch_back_and_a_close_name_their_own_snackbar`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownSwitchSnackbar {
    /// Its id, new for every switch.
    pub id: u64,
    /// What it says.
    pub snackbar: SwitchSnackbar,
}

/// The switch's badge (cards §5.7.1), over the identities other than the
/// one in front. It counts and names nothing
/// (`the_badge_counts_the_others_and_names_nothing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    /// Their unread items together; 0 shows a dot with no count.
    pub unread: u32,
    /// Whether a message of any of them was not sent.
    pub not_sent: bool,
}

/// A name's first three graphemes, or the whole of a shorter name.
fn least(name: &str) -> String {
    name.graphemes(true).take(3).collect()
}

/// The identity switch on Chats' app bar (cards §5.7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchView {
    /// The identity in front's name, shown.
    pub name: String,
    /// The name's first three graphemes, or the whole of a shorter name:
    /// the switch ellipsises its name, never below the avatar and these
    /// (cards §5.7.1, identities §12;
    /// `the_switch_keeps_three_graphemes_of_the_name`, and drawn,
    /// `a_wide_name_never_ellipsises_the_switch_below_its_three_graphemes`
    /// in ui-slint's tests).
    pub least: String,
    /// Every held identity's `least`, in the held order, the one in front
    /// among them: the Chats bar decides between one row and two by the
    /// widest, so the row count never depends on the name in front and a
    /// switch never reflows the bar (identities §12 "The Chats bar when
    /// the switch does not fit";
    /// `every_held_identitys_least_is_offered_whoever_is_in_front`).
    pub leasts: Vec<String>,
    /// Its badge, if any.
    pub badge: Option<Badge>,
    /// Its accessible name, sentence by sentence: `IdentitySwitch`, then
    /// the badge's unread text, then `IdentityOthersNotSentInOther` or
    /// `IdentityOthersNotSentInOthers`, by the same one-other test.
    pub accessible: Vec<Said>,
}

/// Try again on a Could not start identity (identities §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TryAgainControl {
    /// `TryAgain`.
    pub text: UiText,
    /// Whether it can be chosen: not while its own retry runs.
    pub enabled: bool,
    /// The progress indicator in it, while its retry runs.
    pub progress: bool,
}

/// One row of the switcher (cards §5.7.1, identities §6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitcherRow {
    /// The identity it switches to.
    pub key: IdentityKey,
    /// Its name.
    pub name: String,
    /// Its second line, the short `EndpointId`.
    pub second_line: String,
    /// That line's accessible name, `IdentityIdLabel`.
    pub second_line_label: Said,
    /// Its unread items.
    pub unread: u32,
    /// Their count, spoken, when there are any.
    pub unread_said: Option<Said>,
    /// `IdentityNotSent`, when a message of it was not sent.
    pub not_sent: Option<UiText>,
    /// Its state's line, when it cannot act now.
    pub state: Option<Said>,
    /// Try again, on a Could not start identity.
    pub try_again: Option<TryAgainControl>,
    /// It is the identity in front.
    pub chosen: bool,
}

/// The switcher (cards §5.7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switcher {
    /// `IdentitySwitchTitle`.
    pub title: UiText,
    /// Every held identity, in the order held.
    pub rows: Vec<SwitcherRow>,
    /// The text button at the bottom, `IdentitiesTitle`.
    pub identities: UiText,
}

/// The send control (cards §5.7.2, identities §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendControl {
    /// It sends; `name` is its accessible name, `SendAs`, with two or
    /// more held.
    Enabled {
        /// `SendAs`, or `None` for the control's own name.
        name: Option<Said>,
    },
    /// It does not send; `reason` is the state's text, which the control
    /// carries as its accessible description.
    Disabled {
        /// `SendAs` with two or more held, as when enabled: the control's
        /// name does not change with its state
        /// (`the_composer_names_the_identity_or_its_state`).
        name: Option<Said>,
        /// Why, or `None` where the design gives no text (an unavailable
        /// identity with one held: the session's own refusal says why).
        reason: Option<Said>,
    },
}

/// A conversation's composer line (cards §5.7.2 N2, §5.7.6, identities
/// §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerLine {
    /// The line above the send control: `ComposerAs`, or the state's text
    /// in its place.
    pub line: Option<Said>,
    /// The send control.
    pub send: SendControl,
    /// Try again at the end of the line.
    pub try_again: Option<TryAgainControl>,
}

/// One row of Your identities (cards §5.1, identities §6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityRow {
    /// The identity whose page it opens.
    pub key: IdentityKey,
    /// Its name: its card's, else its alias.
    pub name: String,
    /// Its second line, the short `EndpointId`.
    pub second_line: String,
    /// That line's accessible name, `IdentityIdLabel`.
    pub second_line_label: Said,
    /// `IdentityDefault`, on the default identity's row alone.
    pub default: Option<UiText>,
    /// It is the identity in front: the check mark.
    pub in_front: bool,
    /// `IdentityInFront` in its accessible description, with the check
    /// mark.
    pub description: Option<UiText>,
    /// Its state's line, when it cannot act now, where the switcher's row
    /// shows it.
    pub state: Option<Said>,
    /// Try again, on a Could not start identity.
    pub try_again: Option<TryAgainControl>,
    /// `IdentityCardNotSaved`: Done made it and did not write its card.
    pub card_not_saved: Option<UiText>,
    /// `KeyStateRow` after the warning icon, in `error`: its own key
    /// cannot be used, of whatever kind (design/2026-10-24-identity-key.md
    /// section 4.2). Read after the second line (section 8).
    pub key_line: Option<UiText>,
}

/// Your identities' primary and what stands under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddControl {
    /// `AddIdentity`.
    pub text: UiText,
    /// `IdentityLimit` under it, at the bound: Add then opens nothing.
    pub limit: Option<UiText>,
    /// Why Add is disabled, when it is: `StorageDegraded`, the notice the
    /// app already shows above it while the store cannot write (cards
    /// §5.1, "Store degraded"). Add then opens nothing.
    pub disabled: Option<UiText>,
}

/// The alias line under an identity's card fields (identities §6.2,
/// "The alias" and "Its Copy").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasLine {
    /// `IdentityAlias`, the alias its last value, bare: the alias grammar
    /// is lowercase ASCII, and nothing touches it, so the line ends with
    /// the alias a person copies by hand
    /// (`the_alias_line_ends_with_the_alias_and_is_absent_without_one`).
    pub said: Said,
    /// The alias alone: what Copy puts on the clipboard, without the
    /// line's words.
    pub alias: String,
    /// Copy's visible label, `CopyAlias`.
    pub copy: UiText,
    /// Copy's accessible name, `CopyAliasName`.
    pub copy_name: UiText,
    /// The snackbar once copied, where the platform confirms nothing
    /// itself: `AliasCopied`.
    pub copied: UiText,
}

/// What an item of an identity's overflow does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageItem {
    /// `MakeDefault`: [`IdentityIntent::MakeDefault`].
    MakeDefault,
    /// `TurnOffIdentity`: [`IdentityIntent::TurnOff`].
    TurnOff,
    /// `TurnOnIdentity`: [`IdentityIntent::TurnOn`].
    TurnOn,
    /// `RemoveIdentity`: [`IdentityIntent::Remove`].
    Remove,
}

/// One item of an identity's overflow (cards §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverflowItem {
    /// What it does.
    pub item: PageItem,
    /// Its label.
    pub text: UiText,
    /// Drawn disabled, opening nothing: Remove while the store cannot
    /// write (identities acceptance 11d;
    /// `remove_is_disabled_while_the_store_is_degraded_and_opens_no_dialog`),
    /// and every item while a change of an identity runs (cards §5.2,
    /// "While a change runs";
    /// `while_a_change_runs_its_items_remove_everywhere_and_undo_are_disabled`).
    pub disabled: bool,
}

/// The page of an identity, opened from its row of Your identities
/// (cards §5.2; identities §6.2 step 4), apart from its card's fields,
/// which are that identity's own model's. Its overflow holds Make default
/// and Remove where each is offered, on a root that changes identities
/// ([`Identities::set_changes`]). A partly removed identity's page is the
/// app bar, `KeyMissing`, the alias line and an overflow of Remove alone
/// (identities §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityPageView {
    /// Whose page it is.
    pub key: IdentityKey,
    /// The app bar's subtitle: that identity's name (N10).
    pub subtitle: String,
    /// `IdentityNotInFront` under the app bar, when it is not the
    /// identity in front.
    pub not_in_front: Option<Said>,
    /// The alias line and its Copy, for an identity with an alias.
    pub alias: Option<AliasLine>,
    /// The back arrow's accessible name, `BackToIdentities`.
    pub back: UiText,
    /// The add form's values that Done did not write: the editor opens
    /// holding them as unsaved changes, for this session (F9); never on a
    /// partly removed identity's page, which has no card field.
    pub unsaved: Option<AddValues>,
    /// Its overflow's items, in their order; none draws no overflow
    /// button, unless a change runs on this page (`changing`).
    pub overflow: Vec<OverflowItem>,
    /// While a change of an identity chosen on this page runs: the
    /// overflow button's accessible name, `IdentityChanging`, the button
    /// drawn with a progress indicator in place of its icon (cards §5.2,
    /// "While a change runs").
    pub changing: Option<Said>,
    /// `IdentityIsDefault`, on the default identity's page.
    pub is_default: Option<UiText>,
    /// `IdentityDefaultHelp` under it.
    pub default_help: Option<UiText>,
    /// `IdentityRemoveDefault`, on an added identity that is the default:
    /// why it offers no Remove. Never on the first identity, which Remove
    /// is not offered on for another reason.
    pub remove_default: Option<UiText>,
    /// `IdentityDefaultNeedsOn`, on the page of an identity that is turned
    /// off: why it offers no Make default (cards §5.2).
    pub needs_on: Option<UiText>,
    /// `KeyMissing`, on a partly removed identity's page, which then draws
    /// no card field, photo control or Save (identities §7).
    pub key_missing: Option<UiText>,
}

/// Your identities (cards §5.1, identities §6.1), top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentitiesPage {
    /// `IdentitiesTitle`.
    pub title: UiText,
    /// The shared-device statement, in the root's host's words.
    pub statement: HostText,
    /// `IdentitiesUnlisted`.
    pub unlisted: UiText,
    /// `IdentityNoDefault` above the rows, on a root that changes
    /// identities, while no identity held is the default -- a default
    /// that is a route and no identity included (cards §5.2, "A default
    /// that is no identity").
    pub no_default: Option<UiText>,
    /// Every held identity, in the order held.
    pub rows: Vec<IdentityRow>,
    /// Add an identity, on a root that can add.
    pub add: Option<AddControl>,
}

/// The lock screen's one entry (identities §9): the app's name and
/// `MessagesChannel` ("New messages", the text `MessagesWaitingLocked`
/// asks for). It has no field for a name or a count, whatever the number
/// of identities and of those with news
/// (`the_lock_screen_entry_is_one_and_names_nothing`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockedEntry {
    /// Its text.
    pub text: UiText,
}

/// An act held while `CardDiscardChanges` is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pending {
    Switch(IdentityKey),
    /// A notification, whichever way it would be decided: held whole, and
    /// decided again by [`Identities::discard_confirmed`].
    Open(NotificationOpened),
}

impl Pending {
    /// The identity the held act would bring in front, when it names one.
    const fn to(&self) -> Option<&IdentityKey> {
        match self {
            Self::Switch(to) | Self::Open(NotificationOpened::Identity(to)) => Some(to),
            Self::Open(NotificationOpened::NoOneIdentity(_)) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Opening {
    to: IdentityKey,
    previous: IdentityKey,
    since: u64,
    ready: bool,
}

/// The identities held, the one in front, and the one before it.
#[derive(Debug, Clone, Default)]
pub struct Identities {
    held: Vec<HeldIdentity>,
    front: Option<IdentityKey>,
    previous: Option<IdentityKey>,
    pending: Option<Pending>,
    opening: Option<Opening>,
    /// The switcher is open over Chats.
    switcher_open: bool,
    /// The switch's snackbar, while up.
    snackbar: Option<ShownSwitchSnackbar>,
    /// The mark of the newest time the switch's snackbar went by anything
    /// but Switch back, a switch or its screen left:
    /// [`Identities::switch_went`].
    switch_went: Option<u64>,
    /// The last snackbar's id, a mark of the process-wide sequence
    /// ([`crate::mark::next_mark`]); `UndoOffer` keeps the one it was
    /// offered under.
    snackbar_seq: u64,
    /// The newest focus request, by its mark.
    focus: Option<(u64, IdentityFocus)>,
    /// The row the newest [`IdentityFocus::Row`] request names.
    focus_row: Option<IdentityKey>,
    /// Your identities is shown.
    list_open: bool,
    /// Whether Add is drawn and whether it opens the form.
    add_gate: AddGate,
    /// The identities whose card Done did not write, each with the form's
    /// values, until a held list says each card saved: kept for the
    /// session.
    cards_not_saved: Vec<(IdentityKey, AddValues)>,
    /// The identity whose page is shown, opened from its row.
    page: Option<IdentityKey>,
    /// The identity whose own card page the view last told shown
    /// ([`IdentityIntent::OwnCard`]): the front's card page while it is
    /// that identity in front and no row's page is over it.
    own_card: Option<IdentityKey>,
    /// The add form open, as the root holds it.
    form: Option<AddForm>,
    /// `ConfirmIdentityAdded` while it is up, by its snackbar id.
    confirm: Option<(u64, Said)>,
    /// The root changes identities (Remove): false until it says so, so
    /// a root that does not draws none of it.
    changes: bool,
    /// What Remove keeps, and the endpoint list. Boxed: every identity's
    /// `UiModel` holds an `Identities`, and a test that holds three models
    /// on its stack (`tests/desktop-e2e/tests/human_chat.rs`) is held
    /// under clippy's 16 KiB stack-array limit.
    change: Box<ChangeState>,
}

/// What Remove and a change of the default keep between the person's
/// acts and the root's answers, and what the endpoint list told.
#[derive(Debug, Clone, Default)]
struct ChangeState {
    /// The Remove dialog, while it is open.
    remove: Option<RemoveDialog>,
    /// The snackbar of an identity's change -- how a Remove ended, or an
    /// identity that left -- while it is up, by its snackbar id.
    snackbar: Option<(u64, Said)>,
    /// The identity's page that snackbar was shown on, `None` where it
    /// was shown on no identity's page: it closes once that page is left
    /// (cards §6.2; [`Identities::keep_change_snackbar_on_its_page`]).
    snackbar_page: Option<IdentityKey>,
    /// What the held lists dropped, until a Remove's end or a leaving by
    /// the rule asks: at most [`IDENTITY_CAP`], the oldest dropped first.
    departed: Vec<Departed>,
    /// The identity the newest [`Identities::row_left`] is about.
    focus_from: Option<IdentityKey>,
    /// The mark of the newest leaving by the rule with Your identities or
    /// the switcher shown: [`Identities::row_left`].
    row_left: Option<u64>,
    /// The newest endpoint list that answered; `None` before one has.
    profile: Option<ProfileFacts>,
    /// A change of the default, from its choice until its end.
    running: Option<RunningChange>,
    /// The Undo the change's snackbar offers, while it is up.
    undo: Option<UndoOffer>,
    /// The mark of the newest time that Undo went by anything but its
    /// press: [`Identities::undo_went`].
    undo_went: Option<u64>,
    /// The page the newest change of the default ran on, which a focus
    /// request of it names.
    changed_page: Option<IdentityKey>,
    /// Where each replacement stands, by its old identity, as last told:
    /// at most one entry an identity held ([`IDENTITY_CAP`]), an entry
    /// dropped once its identity is not held
    /// (`a_replacement_standing_goes_with_its_identity`).
    replace: Vec<(IdentityKey, ReplaceStanding)>,
    /// The Replace or Finish dialog, from its asking until it closes.
    replace_dialog: Option<ReplaceDialog>,
    /// The profile's `channels.desired` names at least one channel, as
    /// the root last told it: the first identity's Replace dialog then
    /// says `KeyReplaceDesired`.
    desired_channels: bool,
    /// The root carries out the first identity's replacement, its step 5
    /// a turning off (identity-key §5.1): false until it says so, so a
    /// root whose roster refuses it -- Android's, until Turn off and a
    /// start with the first identity off are built there -- offers none
    /// (`a_root_that_does_not_replace_the_first_offers_it_no_replace`).
    replaces_first: bool,
    /// The page a replacement's focus request is about.
    replace_page: Option<IdentityKey>,
    /// A Replace or Finish replacing asked of the root -- confirmed in its
    /// dialog, or pressed where none opens -- until the root tells where
    /// it stands, asks its count, or refuses it.
    replace_asked: Option<IdentityKey>,
    /// `KeyReplaceRefused` on the page of the identity it names, its
    /// Finish replacing form where the bool is set (identity-key §5.4,
    /// "Refused before step 1"): until the next press of Replace or Finish
    /// replacing, until that page is left, or until a told standing
    /// changes the block. Stored nowhere else, so a page opened again
    /// does not show it
    /// (`a_refusal_line_goes_with_the_next_press_a_standing_or_the_page`).
    replace_refused: Option<(IdentityKey, bool)>,
    /// The identity whose replacement or settle runs because the person
    /// asked for it ([`Self::replace_asked`] when the root told it
    /// running). Focus follows such a run alone: a settle at the app's
    /// open keeps focus where the page put it, and its progress line is
    /// read in order (identity-key §8, "the old identity's page opened
    /// while a settle at the app's open runs";
    /// `a_settle_at_the_open_moves_no_focus_as_it_starts_or_ends`).
    replace_pressed: Option<IdentityKey>,
    /// `KeyReplaced`, this session's, on the new identity's page until
    /// that page is left: the new identity and the old one's name.
    /// The old one's key, for its short `EndpointId` where the two names
    /// are the same, and its name as held, not isolated.
    replaced: Option<(IdentityKey, IdentityKey, String)>,
    /// The page Open {new} was chosen on, which Back from the new
    /// identity's page returns to.
    opened_new_from: Option<IdentityKey>,
    /// Each new identity's share-again list as last told, at most one an
    /// identity held, each at most [`SHARE_AGAIN_LIMIT`] rows.
    share_again: Vec<(IdentityKey, Vec<ShareAgainEntry>)>,
}

/// An identity a held list dropped, as things stood before it was.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact F11 and F22 read apart"
)]
struct Departed {
    key: IdentityKey,
    /// Its name as it was held, not isolated: a line naming it beside
    /// another identity compares it ([`named_beside`]).
    name: String,
    /// Its place in the list it left.
    index: usize,
    /// It was in front.
    was_front: bool,
    /// Its page was shown.
    page_shown: bool,
    /// Your identities was shown.
    list_shown: bool,
    /// The switcher was open.
    switcher_shown: bool,
}

/// Where an identity's leaving lands, and what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    /// A Remove of it ended done (F11): its snackbar always.
    RemoveDone,
    /// It left by the rule (F22): a snackbar only when it was in front.
    Rule,
}

/// What Your identities' Add depends on besides the bound.
#[derive(Debug, Clone, Copy, Default)]
struct AddGate {
    /// The root can add an identity: false until it says so.
    adds: bool,
    /// The store cannot write now: Add is disabled (cards §5.1, "Store
    /// degraded"), and the card editor's Add another identity (identities
    /// §6.2, "With the store degraded").
    store_degraded: bool,
}

impl Identities {
    /// None held yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The identities held, in the order the root handed them.
    #[must_use]
    pub fn held(&self) -> &[HeldIdentity] {
        &self.held
    }

    /// The identity in front.
    #[must_use]
    pub const fn front(&self) -> Option<&IdentityKey> {
        self.front.as_ref()
    }

    /// The identity Switch back returns to.
    #[must_use]
    pub const fn previous(&self) -> Option<&IdentityKey> {
        self.previous.as_ref()
    }

    /// Whether the identities are named at all: with two or more held
    /// (ADR-0061 d. 3, identities §4).
    #[must_use]
    pub const fn shows_identity(&self) -> bool {
        self.held.len() >= 2
    }

    fn get(&self, key: &IdentityKey) -> Option<&HeldIdentity> {
        self.held.iter().find(|h| &h.key == key)
    }

    fn front_held(&self) -> Option<&HeldIdentity> {
        self.front.as_ref().and_then(|k| self.get(k))
    }

    /// The identity that comes in front when none is: the default, else
    /// the first identity, else the first held.
    fn fallback(&self) -> Option<IdentityKey> {
        self.held
            .iter()
            .find(|h| h.is_default)
            .or_else(|| self.held.iter().find(|h| h.is_first))
            .or_else(|| self.held.first())
            .map(|h| h.key.clone())
    }

    /// The root read the held identities again. The one in front stays
    /// while it is held; when it is gone, the default comes in front
    /// (cards §5.7.3 item 4, `the_front_gone_brings_the_default_in_front`);
    /// an identity added switches nothing
    /// (`a_second_identity_added_switches_nothing`).
    ///
    /// # Errors
    ///
    /// A list longer than [`IDENTITY_CAP`], or with a key twice, is
    /// refused and the model keeps what it held.
    pub fn held_changed(&mut self, held: Vec<HeldIdentity>) -> Result<HeldChange, HeldProblem> {
        if held.len() > IDENTITY_CAP {
            return Err(HeldProblem::OverBound);
        }
        for (i, h) in held.iter().enumerate() {
            if held[..i].iter().any(|o| o.key == h.key) {
                return Err(HeldProblem::DuplicateKey);
            }
        }
        let was_sending = self
            .front_held()
            .map(|h| (h.key.clone(), h.state == IdentityState::Ready));
        let was_named = self.shows_identity();
        let had_page = self.page.is_some();
        self.record_departures(&held);
        self.held = held;
        // A card saved since: its row no longer says that it was not. The
        // saved mark, never the name's text: the route label saved as the
        // name is a saved card
        // (`a_card_not_saved_then_saved_with_the_label_as_its_name_drops_the_note`).
        let held = &self.held;
        self.cards_not_saved
            .retain(|(key, _)| !held.iter().any(|h| &h.key == key && h.card_saved));
        let mut change = HeldChange::default();
        if self.front_held().is_none() {
            self.front = self.fallback();
            change.came_in_front.clone_from(&self.front);
            // Not a switch: the identity the snackbar names is no longer
            // in front, and Switch back would find its target already
            // there or beside the point; Remove's own snackbar and focus
            // come with its end or its leaving, which the root tells
            // after this list ([`Self::remove_ended`], [`Self::left`];
            // cards §5.7.3, identities §7;
            // `the_front_gone_brings_the_default_in_front`).
            self.previous = None;
            self.snackbar = None;
        } else if let (Some((key, true)), Some(now)) = (was_sending, self.front_held()) {
            change.send_disabled = key == now.key && now.state != IdentityState::Ready;
        }
        if self
            .previous
            .as_ref()
            .is_some_and(|p| self.get(p).is_none())
        {
            self.previous = None;
        }
        if self
            .opening
            .as_ref()
            .is_some_and(|o| self.get(&o.to).is_none())
        {
            self.opening = None;
            change.transition_left = true;
        }
        // Back to one, nothing of the switch shows (ADR-0061 d. 3); with
        // the identity Switch back returns to gone, its snackbar would
        // offer an act that does nothing
        // (`going_back_to_one_closes_the_switcher_and_its_snackbar`).
        if !self.shows_identity() {
            self.switcher_open = false;
        }
        // Back to one, there is no list. Only on the way down: Done may
        // open it before the new identity is held, which then shows it
        // (`done_before_the_new_identity_is_held_shows_the_list_when_it_is`).
        if was_named && !self.shows_identity() {
            self.list_open = false;
        }
        // A page of an identity no longer held has nothing to show, and
        // with one held the card editor is that identity's page.
        if !self.shows_identity() || self.page.as_ref().is_some_and(|p| self.get(p).is_none()) {
            self.page = None;
        }
        // A held act outlives neither what it would bring in front nor
        // the change it was held for: with its identity gone, the
        // identity in front gone (the change was that front's), or the
        // page holding the change closed with its identity, nothing is
        // left to ask about, and a hold no dialog asks about would hold
        // every later switch (cards §5.2;
        // `a_held_switch_goes_with_its_target_its_page_its_front_or_a_switch`).
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.to().is_some_and(|to| self.get(to).is_none()))
            || change.came_in_front.is_some()
            || (had_page && self.page.is_none())
        {
            self.pending = None;
        }
        // The identity Switch back returns to gone with the front kept is
        // a going; the front gone is not, for Remove's end or the leaving
        // asks focus of its own (cards §5.2;
        // `the_switch_snackbar_going_by_anything_but_switch_back_says_it_went`).
        if (!self.shows_identity() || self.previous.is_none())
            && self.snackbar.take().is_some()
            && change.came_in_front.is_none()
        {
            self.switch_gone();
        }
        // A dialog not yet pressed on an identity no longer held has
        // nothing to remove; a running one waits for its end, which
        // handles the leaving (identities §7, "While Remove runs").
        if self
            .change
            .remove
            .as_ref()
            .is_some_and(|d| !d.is_running() && self.get(d.key()).is_none())
        {
            self.change.remove = None;
        }
        // What a replacement shows of an identity no longer held has no
        // page to show on.
        let held = &self.held;
        let kept = |k: &IdentityKey| held.iter().any(|h| &h.key == k);
        self.change.replace.retain(|(k, _)| kept(k));
        self.change.share_again.retain(|(k, _)| kept(k));
        if self
            .change
            .replace_dialog
            .as_ref()
            .is_some_and(|d| !kept(&d.key))
        {
            self.change.replace_dialog = None;
        }
        // An Undo that would make a removed identity the default again
        // is withdrawn (cards §5.2;
        // `undo_is_withdrawn_when_the_previous_default_is_removed`), and
        // so is one that would turn on an identity no longer held.
        if self.change.undo.as_ref().is_some_and(|u| match &u.undoes {
            Undoes::Default(p) => p.name.is_some() && self.get(&p.key).is_none(),
            Undoes::TurnOff => self.get(&u.page).is_none(),
        }) {
            self.withdraw_undo();
        }
        // A page the list closed, or a front it changed, leaves the line,
        // and the change's snackbar shown on it.
        self.keep_refused_on_its_page();
        self.keep_change_snackbar_on_its_page();
        Ok(change)
    }

    /// The Undo of the change's snackbar is withdrawn: its snackbar
    /// closes, and focus on the Undo moves (cards §5.2;
    /// [`Self::undo_went`]).
    fn withdraw_undo(&mut self) {
        if let Some(undo) = self.change.undo.take()
            && self.change.snackbar.as_ref().map(|(id, _)| *id) == Some(undo.snackbar)
        {
            self.change.snackbar = None;
            self.undo_gone();
        }
    }

    /// Keep what each identity `next` drops was, before it is dropped.
    fn record_departures(&mut self, next: &[HeldIdentity]) {
        self.change
            .departed
            .retain(|d| !next.iter().any(|h| h.key == d.key));
        let list_shown = self.identities_open();
        let switcher_shown = self.switcher_open();
        for (index, h) in self.held.iter().enumerate() {
            if next.iter().any(|n| n.key == h.key) {
                continue;
            }
            self.change.departed.retain(|d| d.key != h.key);
            if self.change.departed.len() >= IDENTITY_CAP {
                self.change.departed.remove(0);
            }
            self.change.departed.push(Departed {
                key: h.key.clone(),
                name: h.name().into_owned(),
                index,
                was_front: self.front.as_ref() == Some(&h.key),
                page_shown: self.page.as_ref() == Some(&h.key),
                list_shown,
                switcher_shown,
            });
        }
    }

    /// The app started (cards §5.7.3, "When the app starts"): the
    /// identity last in front comes in front if it is held, else the
    /// default. `last` is `None` when the setting cannot be read.
    pub fn start(&mut self, last: Option<IdentityKey>) -> Option<&IdentityKey> {
        self.front = match last {
            Some(key) if self.get(&key).is_some() => Some(key),
            _ => self.fallback(),
        };
        self.previous = None;
        self.pending = None;
        self.opening = None;
        self.switcher_open = false;
        self.snackbar = None;
        self.page = None;
        self.change.remove = None;
        self.change.running = None;
        self.change.undo = None;
        self.change.replace_dialog = None;
        self.change.replaced = None;
        // Not left to `keep_refused_on_its_page`: `own_card` outlives a
        // start, so the front's card would still count as shown
        // (`a_refusal_line_goes_with_the_page_left_outside_an_act`).
        self.change.replace_refused = None;
        self.change.opened_new_from = None;
        self.front.as_ref()
    }

    /// The person chose `to` in the switcher. `unsaved_edit` is whether an
    /// identity's page with changes is open.
    pub fn switch(&mut self, to: &IdentityKey, unsaved_edit: bool) -> FrontOutcome {
        if self.opening.is_some() || self.get(to).is_none() || self.front.as_ref() == Some(to) {
            return FrontOutcome::Unchanged;
        }
        if unsaved_edit {
            self.pending = Some(Pending::Switch(to.clone()));
            return FrontOutcome::AskDiscard;
        }
        self.switch_now(to.clone())
    }

    /// Switch back on a switch's snackbar: the same rule, to the previous
    /// identity.
    pub fn switch_back(&mut self, unsaved_edit: bool) -> FrontOutcome {
        match self.previous.clone() {
            Some(previous) => self.switch(&previous, unsaved_edit),
            None => FrontOutcome::Unchanged,
        }
    }

    fn switch_now(&mut self, to: IdentityKey) -> FrontOutcome {
        let Some(previous) = self.front.replace(to.clone()) else {
            return FrontOutcome::Unchanged;
        };
        self.previous = Some(previous.clone());
        // An identity's page is one identity's pane, which a switch
        // closes (`Pane::IdentityPage`; `a_switch_closes_an_identitys_page`),
        // and `KeyReplaced` with it: the line is shown until its page is
        // left (identity-key §5.4).
        self.page = None;
        self.change.replaced = None;
        self.change.replace_refused = None;
        self.change.opened_new_from = None;
        // Whatever was held is answered by the switch made: the change it
        // was held for was the old front's
        // (`a_held_switch_goes_with_its_target_its_page_its_front_or_a_switch`).
        self.pending = None;
        let switched = self.switched(to, previous, true, false);
        self.shown(&switched);
        FrontOutcome::Switched(switched)
    }

    /// A switch done: its snackbar replaces the one up, and focus goes
    /// to the switch unless a notification's Chats takes it.
    fn shown(&mut self, switched: &Switched) {
        self.snackbar_seq = crate::mark::next_mark();
        // One snackbar at a time: the switch's replaces Done's, and a
        // change's.
        self.confirm = None;
        self.change.snackbar = None;
        self.snackbar = Some(ShownSwitchSnackbar {
            id: self.snackbar_seq,
            snackbar: switched.snackbar.clone(),
        });
        if switched.focus_switch {
            self.ask_focus(IdentityFocus::Switch);
        }
    }

    fn ask_focus(&mut self, to: IdentityFocus) {
        self.focus = Some((crate::mark::next_mark(), to));
    }

    /// The person's act on the switch, the switcher or the switch's
    /// snackbar. `unsaved_edit` is whether an identity's page with
    /// changes is open, as [`Identities::switch`] takes it.
    ///
    /// The switcher opens with two or more held and no transition
    /// showing (`the_switcher_opens_with_two_held_and_closes_to_the_switch`);
    /// a choice is taken from the open switcher alone, and closes it
    /// (`a_choice_is_taken_from_the_open_switcher_alone`); choosing the
    /// row in front closes it with nothing changed
    /// (`choosing_the_chosen_row_closes_the_switcher_with_nothing_changed`).
    /// Your identities, its rows and Add, and Try again switch nothing:
    /// the list opens and closes here
    /// (`your_identities_opens_from_the_switcher_and_focuses_its_title`),
    /// and the root opens a row's page or the add form, or runs the
    /// retry.
    pub fn act(&mut self, intent: IdentityIntent, unsaved_edit: bool) -> FrontOutcome {
        let outcome = self.act_now(intent, unsaved_edit);
        self.keep_refused_on_its_page();
        self.keep_change_snackbar_on_its_page();
        outcome
    }

    fn act_now(&mut self, intent: IdentityIntent, unsaved_edit: bool) -> FrontOutcome {
        match intent {
            IdentityIntent::OpenSwitcher => {
                if self.shows_identity() && self.opening.is_none() && !self.switcher_open {
                    self.switcher_open = true;
                    self.ask_focus(IdentityFocus::SwitcherTitle);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::CloseSwitcher => {
                if self.switcher_open {
                    self.switcher_open = false;
                    self.ask_focus(IdentityFocus::Switch);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::Choose(to) => {
                if !self.switcher_open {
                    return FrontOutcome::Unchanged;
                }
                self.switcher_open = false;
                let outcome = self.switch(&to, unsaved_edit);
                // A switch asked its own focus; CardDiscardChanges takes
                // focus as it opens.
                if outcome == FrontOutcome::Unchanged {
                    self.ask_focus(IdentityFocus::Switch);
                }
                outcome
            }
            IdentityIntent::SwitchBack(id) => {
                if self.snackbar.as_ref().map(|s| s.id) != Some(id) {
                    return FrontOutcome::Unchanged;
                }
                self.snackbar = None;
                self.switch_back(unsaved_edit)
            }
            IdentityIntent::SnackbarClosed(id) => {
                if self.snackbar.as_ref().map(|s| s.id) == Some(id) {
                    self.snackbar = None;
                    self.switch_gone();
                }
                if self.confirm.as_ref().map(|(seq, _)| *seq) == Some(id) {
                    self.confirm = None;
                }
                if self.change.snackbar.as_ref().map(|(seq, _)| *seq) == Some(id) {
                    self.change.snackbar = None;
                    if self.change.undo.take().is_some() {
                        self.undo_gone();
                    }
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::SnackbarLeft(id) => {
                if self.snackbar.as_ref().map(|s| s.id) == Some(id) {
                    self.snackbar = None;
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::MakeDefault(key) => self.make_default(key),
            IdentityIntent::TurnOff(key) => self.turn(key, false),
            IdentityIntent::TurnOn(key) => self.turn(key, true),
            IdentityIntent::UndoChange(id) => self.undo_change(id),
            IdentityIntent::Remove(key) => self.open_remove(key),
            IdentityIntent::RemoveCancel => {
                // While Remove runs nothing closes the dialog: its first
                // step takes the key, so it cannot be stopped (F29;
                // `while_remove_runs_cancel_escape_back_and_a_second_press_change_nothing`).
                if self.change.remove.as_ref().is_some_and(|d| !d.is_running()) {
                    self.change.remove = None;
                    self.ask_focus(IdentityFocus::OverflowButton);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::RemoveConfirm => match &mut self.change.remove {
                Some(dialog) if !dialog.is_running() => {
                    dialog.run();
                    FrontOutcome::Removing(dialog.key().clone())
                }
                _ => FrontOutcome::Unchanged,
            },
            IdentityIntent::ReplaceAction(key) => self.replace_action(key),
            IdentityIntent::ReplaceCancel => {
                // A dialog still waiting for its count is not drawn, so
                // nothing cancels it but its answer or its refusal.
                if let Some(dialog) = self.change.replace_dialog.take_if(|d| d.shown()) {
                    self.change.replace_page = Some(dialog.key);
                    self.ask_focus(IdentityFocus::ReplaceAction);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::ReplaceConfirm => {
                let Some(dialog) = self.change.replace_dialog.take_if(|d| d.shown()) else {
                    return FrontOutcome::Unchanged;
                };
                let told = dialog.told();
                self.change.replace_asked = Some(dialog.key.clone());
                match dialog.kind {
                    ReplaceDialogKind::Replace => FrontOutcome::Replacing {
                        key: dialog.key,
                        told,
                    },
                    ReplaceDialogKind::Finish => FrontOutcome::Finishing {
                        key: dialog.key,
                        told: Some(told),
                    },
                }
            }
            IdentityIntent::ShareAgainAsk(key) => {
                if self.changes && self.get(&key).is_some() {
                    FrontOutcome::ShareAgainAsked(key)
                } else {
                    FrontOutcome::Unchanged
                }
            }
            IdentityIntent::ShareAgainDone(key) => {
                if self.share_again(&key).is_some() {
                    FrontOutcome::ShareAgainDone(key)
                } else {
                    FrontOutcome::Unchanged
                }
            }
            IdentityIntent::AddAnother => {
                // Disabled while the store cannot write: it opens nothing
                // (`add_another_is_disabled_while_the_store_is_degraded`).
                if self.editor_overflow().is_some() && !self.editor_overflow_disabled() {
                    FrontOutcome::OpenAdd(AddFrom::Card)
                } else {
                    FrontOutcome::Unchanged
                }
            }
            IdentityIntent::OpenIdentities => {
                self.switcher_open = false;
                // With one identity there is no list: the root opens that
                // identity's card (cards §5.1).
                if self.shows_identity() {
                    self.list_open = true;
                    self.ask_focus(IdentityFocus::IdentitiesTitle);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::TryAgain(_) => FrontOutcome::Unchanged,
            IdentityIntent::CloseIdentities => {
                self.list_open = false;
                self.page = None;
                self.change.replaced = None;
                self.change.opened_new_from = None;
                FrontOutcome::Unchanged
            }
            IdentityIntent::OwnCard(shown) => {
                self.own_card = shown;
                FrontOutcome::Unchanged
            }
            IdentityIntent::OpenRow(key) => {
                if self.identities_open() && self.get(&key).is_some() {
                    // The page opens over the list; the identity in front
                    // stays (`a_row_opens_that_identitys_page_and_switches_nothing`).
                    self.page = Some(key.clone());
                    FrontOutcome::OpenPage(key)
                } else {
                    FrontOutcome::Unchanged
                }
            }
            IdentityIntent::ClosePage => {
                // `KeyReplaced` is the page's until it is left (§5.4).
                // `KeyReplaceRefused` goes with it after the act
                // (`Self::keep_refused_on_its_page`).
                if self.page.is_some() {
                    self.change.replaced = None;
                }
                // Back from the page Open {new} opened: the old identity's
                // page again, focus on Open {new} (identity-key §8).
                if let Some(old) = self.change.opened_new_from.take()
                    && self.page.is_some()
                    && self.get(&old).is_some()
                {
                    self.page = Some(old.clone());
                    self.change.replace_page = Some(old.clone());
                    self.ask_focus(IdentityFocus::ReplaceAction);
                    return FrontOutcome::OpenPage(old);
                }
                // Back on the row it was opened from
                // (`back_from_a_rows_page_returns_to_the_list_on_that_row`).
                if let Some(key) = self.page.take()
                    && self.identities_open()
                {
                    self.focus_row = Some(key);
                    self.ask_focus(IdentityFocus::Row);
                }
                FrontOutcome::Unchanged
            }
            IdentityIntent::Add => {
                // Disabled while the store cannot write: it opens nothing
                // and moves no focus
                // (`add_is_disabled_while_the_store_is_degraded`).
                if !self.identities_open() || !self.add_gate.adds || self.add_gate.store_degraded {
                    return FrontOutcome::Unchanged;
                }
                // At the profile's bound, counted by the newest endpoint
                // list (cards §5.1, "At the bound"); an add refused
                // `bound` on a list gone stale shows `IdentityLimit` in
                // Create's place (identities §6.2).
                if self.can_add() {
                    FrontOutcome::OpenAdd(AddFrom::Identities)
                } else {
                    self.ask_focus(IdentityFocus::Limit);
                    FrontOutcome::Unchanged
                }
            }
            // A held switch goes on; a held notification opening is left
            // held, since it starts its transition at a time this act does
            // not carry: the model side answers it with
            // `discard_confirmed(now)` (app-core's `ModelSide::identity_act`;
            // `close_without_saving_carries_on_a_held_notification_opening`
            // there, and here
            // `close_without_saving_carries_on_a_held_switch_and_leaves_a_held_opening`).
            IdentityIntent::DiscardChanges => match self.pending.take() {
                Some(Pending::Switch(to)) => self.switch(&to, false),
                held => {
                    self.pending = held;
                    FrontOutcome::Unchanged
                }
            },
            IdentityIntent::KeepEditing => {
                self.discard_cancelled();
                FrontOutcome::Unchanged
            }
        }
    }

    /// Whether `CardDiscardChanges` is asked for an act the model holds --
    /// a switch, or a notification's opening -- until it is answered: the
    /// view opens the dialog as this becomes true.
    #[must_use]
    pub const fn discard_asked(&self) -> bool {
        self.pending.is_some()
    }

    /// Whether Your identities is shown: opened, and two or more held.
    #[must_use]
    pub const fn identities_open(&self) -> bool {
        self.list_open && self.shows_identity()
    }

    /// The root says whether it can add an identity: Add is drawn only
    /// where it can (`add_is_drawn_only_on_a_root_that_can_add`).
    pub const fn set_adds(&mut self, adds: bool) {
        self.add_gate.adds = adds;
    }

    /// The store can write, or cannot, as the session says: while it
    /// cannot, Add is disabled with the degraded notice as its reason
    /// (`add_is_disabled_while_the_store_is_degraded`), and so is the
    /// card editor's Add another identity
    /// (`add_another_is_disabled_while_the_store_is_degraded`).
    pub const fn set_store_degraded(&mut self, degraded: bool) {
        self.add_gate.store_degraded = degraded;
    }

    /// The add form as the root holds it now, which a view draws: the
    /// root tells every identity's model the same form, so a switch does
    /// not lose it.
    pub fn set_form(&mut self, form: Option<AddForm>) {
        self.form = form;
    }

    /// The add form open, if one is.
    #[must_use]
    pub const fn add_form(&self) -> Option<&AddForm> {
        self.form.as_ref()
    }

    /// Done's `ConfirmIdentityAdded` (identities §6.2 step 4): it
    /// replaces the switch's snackbar, and a view announces it once by
    /// its id ([`Self::added_snackbar`]); `SnackbarClosed` with that id
    /// closes it.
    pub fn confirm_added(&mut self, said: Said) {
        self.snackbar_seq = crate::mark::next_mark();
        if self.snackbar.take().is_some() {
            self.switch_gone();
        }
        self.change.snackbar = None;
        self.confirm = Some((self.snackbar_seq, said));
    }

    /// `ConfirmIdentityAdded`, while it is up, by its id.
    #[must_use]
    pub fn added_snackbar(&self) -> Option<(u64, &Said)> {
        self.confirm.as_ref().map(|(id, said)| (*id, said))
    }

    /// The card editor's overflow item while one identity is held on a
    /// root that can add: `AddAnotherIdentity` (cards §5.2). With two or
    /// more held the editor is the page of the identity in front, whose
    /// items are [`Self::editor_items`]; where it has none, no overflow is
    /// drawn (identities F28;
    /// `the_editors_overflow_offers_add_another_with_one_held_alone`).
    #[must_use]
    pub const fn editor_overflow(&self) -> Option<UiText> {
        if self.held.len() == 1 && self.add_gate.adds {
            Some(UiText::AddAnotherIdentity)
        } else {
            None
        }
    }

    /// Whether the card editor's `AddAnotherIdentity` is drawn disabled:
    /// while the store cannot write, as Your identities' Add (identities
    /// §6.2, "With the store degraded"), and while a change of an
    /// identity runs, as every item of the menu it shares (cards §5.2,
    /// "While a change runs"). It stays an item of
    /// [`Self::editor_overflow`], so the overflow button stays drawn
    /// (F28), and it gives no reason of its own: the app's
    /// `StorageDegraded` notice names it
    /// (`add_another_is_disabled_while_the_store_is_degraded`).
    #[must_use]
    pub fn editor_overflow_disabled(&self) -> bool {
        self.add_gate.store_degraded || self.change.running.is_some()
    }

    /// The root says whether it changes identities -- Remove, Make
    /// default, Turn off and Turn on here: until it does, no page offers
    /// an item of them and no act of them does anything
    /// (`a_root_that_changes_no_identity_draws_no_overflow_item`).
    pub const fn set_changes(&mut self, changes: bool) {
        self.changes = changes;
    }

    /// The root says whether it replaces the first identity (identity-key
    /// §5.1): until it does, the first identity's page offers no Replace
    /// and keeps part 1's interim, `KeyNoNewKey` with no action.
    pub const fn set_replaces_first(&mut self, replaces: bool) {
        self.change.replaces_first = replaces;
    }

    /// The items of `key`'s overflow on a root that changes identities,
    /// in cards §5.2's order: Make default where it is offered
    /// ([`Self::can_make_default`]), with one identity held as with two;
    /// Turn off or Turn on where each is offered ([`Self::can_turn_off`],
    /// [`Self::can_turn_on`]), with two or more held; Remove where it is
    /// offered ([`Self::can_remove`]), with two or more held, disabled
    /// while the store cannot write. Every item is disabled while a
    /// change of an identity runs. A partly removed identity's is Remove
    /// alone (identities §7).
    #[must_use]
    pub fn overflow(&self, key: &IdentityKey) -> Vec<OverflowItem> {
        if !self.changes {
            return Vec::new();
        }
        // While a replacement runs, its step 4 may change the default and
        // its step 5 removes: Make default is disabled, and Remove is not
        // offered on the identity being replaced (identity-key §5.3;
        // `while_a_replacement_runs_remove_is_not_offered`).
        let replacing = self.replacement_runs();
        let running = self.change.running.is_some() || replacing;
        let mut items = Vec::new();
        if self.can_make_default(key) {
            items.push(OverflowItem {
                item: PageItem::MakeDefault,
                text: UiText::MakeDefault,
                disabled: running,
            });
        }
        if self.can_turn_off(key) {
            items.push(OverflowItem {
                item: PageItem::TurnOff,
                text: UiText::TurnOffIdentity,
                disabled: running,
            });
        }
        if self.can_turn_on(key) {
            items.push(OverflowItem {
                item: PageItem::TurnOn,
                text: UiText::TurnOnIdentity,
                disabled: running,
            });
        }
        let replaced_now = self.standing(key).is_some_and(ReplaceStanding::runs);
        if self.shows_identity() && self.can_remove(key) && !replaced_now {
            items.push(OverflowItem {
                item: PageItem::Remove,
                text: UiText::RemoveIdentity,
                disabled: self.add_gate.store_degraded || running,
            });
        }
        items
    }

    /// Whether Make default is offered on `key`: an identity that is
    /// turned on and is not the default (cards §5.2); with one identity
    /// held, that is while the profile has no default.
    #[must_use]
    pub fn can_make_default(&self, key: &IdentityKey) -> bool {
        self.get(key)
            .is_some_and(|h| !h.is_default && self.is_on(h))
    }

    /// Whether Turn off is offered on `key` (cards §5.2; ADR-0061 d. 7):
    /// only on the first identity, which is never removed, with two or
    /// more held, while it is on, is not the default, and another identity
    /// held is on -- so no Turn off leaves a default that is off or no
    /// identity on
    /// (`turn_off_is_offered_on_the_first_alone_while_another_is_on_and_not_on_the_default`).
    #[must_use]
    pub fn can_turn_off(&self, key: &IdentityKey) -> bool {
        self.shows_identity()
            && self.get(key).is_some_and(|h| {
                h.is_first
                    && !h.is_default
                    && self.is_on(h)
                    && self.held.iter().any(|o| o.key != h.key && self.is_on(o))
            })
    }

    /// Whether Turn on is offered on `key`: on any identity held that the
    /// newest endpoint list names off, with two or more held, however it
    /// came to be off (cards §5.2); never on a partly removed one, whose
    /// page is Remove alone (`turn_on_is_offered_on_any_identity_that_is_off`),
    /// nor on a first identity whose replacement is unfinished, which
    /// Finish replacing would turn off again (identity-key §5.3;
    /// `an_unfinished_first_identity_is_offered_no_turn_on`).
    #[must_use]
    pub fn can_turn_on(&self, key: &IdentityKey) -> bool {
        self.shows_identity()
            && self.get(key).is_some_and(|h| {
                h.state != IdentityState::PartlyRemoved
                    && self.listed_off(h)
                    && !self.first_unfinished(h)
            })
    }

    /// Whether `h` is the first identity and a record names it as the old
    /// one with its second mark unset -- the step or a settle running,
    /// its add not known, unfinished, or its new key missing (identity-key
    /// §5.3, rust-ui-dev-02's Q8): no Turn on, no `IdentityDefaultNeedsOn`,
    /// and a Turn off with no Undo. Once the mark is set
    /// ([`ReplaceStanding::ReplacedBy`], or
    /// [`ReplaceStanding::ReplacedByUnknown`] after a settle that kept
    /// the record, or [`ReplaceStanding::ReplacedBySettling`] while a
    /// settle of it runs) or the record goes, none of this holds.
    fn first_unfinished(&self, h: &HeldIdentity) -> bool {
        h.is_first
            && matches!(
                self.standing(&h.key),
                Some(
                    ReplaceStanding::Running
                        | ReplaceStanding::Unknown { .. }
                        | ReplaceStanding::Unfinished { .. }
                        | ReplaceStanding::NewKeyMissing { .. }
                )
            )
    }

    /// Turn off or Turn on chosen on `key`: it runs at once, with no
    /// dialog, if it is offered and enabled. Focus stays on the overflow
    /// button.
    fn turn(&mut self, key: IdentityKey, on: bool) -> FrontOutcome {
        let item = if on {
            PageItem::TurnOn
        } else {
            PageItem::TurnOff
        };
        let offered = self
            .overflow(&key)
            .iter()
            .any(|i| i.item == item && !i.disabled);
        let Some(name) = self.get(&key).map(|h| isolated(&h.name())) else {
            return FrontOutcome::Unchanged;
        };
        if !offered {
            return FrontOutcome::Unchanged;
        }
        self.change.changed_page = Some(key.clone());
        self.change.running = Some(RunningChange {
            page: key.clone(),
            name,
            kind: if on {
                ChangeKind::TurnOn
            } else {
                ChangeKind::TurnOff
            },
        });
        FrontOutcome::SettingEnabled { key, on }
    }

    /// Make default chosen on `key`: it runs at once, with no dialog, if
    /// it is offered and enabled. Focus stays on the overflow button.
    fn make_default(&mut self, key: IdentityKey) -> FrontOutcome {
        let offered = self
            .overflow(&key)
            .iter()
            .any(|i| i.item == PageItem::MakeDefault && !i.disabled);
        let Some(name) = self.get(&key).map(|h| isolated(&h.name())) else {
            return FrontOutcome::Unchanged;
        };
        if !offered {
            return FrontOutcome::Unchanged;
        }
        // What the Undo gives back: the default identity, else the
        // profile's default endpoint, a route that is no identity (Q-B3),
        // which nothing names; from no default, nothing.
        let previous = self
            .held
            .iter()
            .find(|h| h.is_default)
            .map(|h| h.key.clone())
            .or_else(|| self.change.profile.as_ref().and_then(|p| p.default.clone()))
            .map(|k| Previous {
                name: self.get(&k).map(|h| isolated(&h.name())),
                key: k,
            });
        self.change.changed_page = Some(key.clone());
        self.change.running = Some(RunningChange {
            page: key.clone(),
            name,
            kind: ChangeKind::Make { previous },
        });
        FrontOutcome::SettingDefault(key)
    }

    /// Undo on the change's snackbar `id`: the default moves back, or the
    /// identity a Turn off turned off is turned on again; the snackbar
    /// closes, and focus goes to the page's overflow button (F31).
    /// Nothing while a change runs or once the Undo was withdrawn.
    fn undo_change(&mut self, id: u64) -> FrontOutcome {
        let shown = self.change.snackbar.as_ref().map(|(s, _)| *s) == Some(id);
        if !shown || self.change.running.is_some() {
            return FrontOutcome::Unchanged;
        }
        let Some(undo) = self.change.undo.take_if(|u| u.snackbar == id) else {
            return FrontOutcome::Unchanged;
        };
        self.change.snackbar = None;
        self.change.changed_page = Some(undo.page.clone());
        let (kind, outcome) = match undo.undoes {
            Undoes::Default(previous) => {
                let to = previous.key.clone();
                (
                    ChangeKind::Undo { previous },
                    FrontOutcome::SettingDefault(to),
                )
            }
            Undoes::TurnOff => (
                ChangeKind::UndoOff,
                FrontOutcome::SettingEnabled {
                    key: undo.page.clone(),
                    on: true,
                },
            ),
        };
        self.change.running = Some(RunningChange {
            page: undo.page,
            name: undo.name,
            kind,
        });
        self.ask_focus(IdentityFocus::OverflowButton);
        outcome
    }

    /// How the running change that makes `to` the default ended. Done is
    /// told after the held list that shows the new default. Its snackbar
    /// replaces whatever is up, naming the identity while two or more are
    /// held; a Make default done from a default offers Undo. Every end
    /// asks [`IdentityFocus::ChangeEnded`], from which the view moves
    /// focus (F31's title; the new Undo, the button or the title; the
    /// open menu closed), except an end whose identity is no longer held,
    /// which shows and asks nothing (cards §5.2 as d6e3be5ce writes it, "When its identity
    /// leaves while it runs"). An end of no change of the default
    /// running for `to` does nothing.
    pub fn default_ended(&mut self, to: &IdentityKey, ending: DefaultEnding) {
        let Some(change) = self.change.running.take_if(|r| r.to() == Some(to)) else {
            return;
        };
        self.change_ended(&change, ending);
    }

    /// How the running Turn off (`on` false) or Turn on (`on` true) of
    /// `key`, or a Turn off's Undo, ended. Done is told after the
    /// endpoint list that shows it made ([`Self::profile_told`]). Its
    /// snackbar replaces whatever is up, naming the identity; a Turn off
    /// done offers Undo, which turns it on again, and a Turn on, or an
    /// Undo, done offers none (cards §5.2). Every end asks
    /// [`IdentityFocus::ChangeEnded`], which the view moves focus from
    /// (the button or its open menu, a held Undo;
    /// `an_identity_that_is_off_is_listed_as_off_and_cannot_send`), except
    /// an end whose identity is no longer held, which shows and asks
    /// nothing (cards §5.2 as d6e3be5ce writes it, "When its identity leaves while it runs").
    /// An end of no such change running for `key` does nothing.
    pub fn enabled_ended(&mut self, key: &IdentityKey, on: bool, ending: DefaultEnding) {
        let Some(change) = self
            .change
            .running
            .take_if(|r| &r.page == key && r.turns_on() == Some(on))
        else {
            return;
        };
        self.change_ended(&change, ending);
    }

    /// What every change's end shows: its snackbar and its Undo, and
    /// [`IdentityFocus::ChangeEnded`] asked at every end -- unless the
    /// change's identity is not held when it ends (cards §5.2 as
    /// d6e3be5ce writes it, "When its identity leaves while it runs"):
    /// read here, once, after whatever
    /// list came while it ran, that end shows no snackbar, offers no Undo
    /// and asks no focus, which stays where F22's leaving put it. Taking
    /// the change out of `running` already released its holds: an Undo
    /// held is enabled again
    /// (`a_change_whose_identity_left_while_it_ran_ends_with_nothing_shown`).
    fn change_ended(&mut self, change: &RunningChange, ending: DefaultEnding) {
        if change.identity().is_some_and(|k| self.get(k).is_none()) {
            return;
        }
        let one_held = self.held.len() == 1;
        if let Some(said) = change.end_said(ending, one_held) {
            self.show_change(said);
            // A Turn off's Undo is a Turn on, which an unfinished first
            // identity is not offered (identity-key §5.3): its snackbar
            // carries none
            // (`a_turn_off_of_an_unfinished_first_identity_has_no_undo`).
            // Nor while a settle of a finished one's record runs, which
            // started at this Turn off's own end (§5.4, "Where the settle
            // starts at the end of that Turn off itself"): the snackbar
            // still says `ConfirmIdentityOff`
            // (`a_turn_off_ending_under_its_own_settle_has_no_undo`).
            let unfinished = self.get(&change.page).is_some_and(|h| {
                self.first_unfinished(h)
                    || matches!(
                        self.standing(&h.key),
                        Some(ReplaceStanding::ReplacedBySettling { .. })
                    )
            });
            let undoes = match (ending, &change.kind) {
                (DefaultEnding::Done, ChangeKind::Make { previous: Some(p) }) => {
                    Some(Undoes::Default(p.clone()))
                }
                (DefaultEnding::Done, ChangeKind::TurnOff) if !unfinished => Some(Undoes::TurnOff),
                _ => None,
            };
            if let Some(undoes) = undoes {
                self.change.undo = Some(UndoOffer {
                    snackbar: self.snackbar_seq,
                    page: change.page.clone(),
                    name: change.name.clone(),
                    undoes,
                });
            }
        }
        let button_left = if one_held {
            self.editor_overflow().is_some() || !self.overflow(&change.page).is_empty()
        } else {
            !self.overflow(&change.page).is_empty()
        };
        // Asked at every end, whatever the focus: the view decides from
        // where focus is, and an open overflow menu closes at every end
        // (cards §5.2) though its button stays, which the model cannot see.
        self.ask_focus(IdentityFocus::ChangeEnded {
            button_left,
            undo: self.change_undo().is_some(),
        });
    }

    /// The Undo of the change's snackbar, while it offers one: disabled
    /// while a change runs.
    #[must_use]
    pub fn change_undo(&self) -> Option<SnackbarUndo> {
        let undo = self.change.undo.as_ref()?;
        (self.change.snackbar.as_ref().map(|(id, _)| *id) == Some(undo.snackbar)).then(|| {
            SnackbarUndo {
                text: UiText::Undo,
                enabled: self.change.running.is_none(),
            }
        })
    }

    /// The page the newest change of the default ran on, which
    /// [`IdentityFocus::OverflowButton`] after an Undo and
    /// [`IdentityFocus::ChangeEnded`] name.
    #[must_use]
    pub fn changed_page(&self) -> Option<&IdentityKey> {
        self.change.changed_page.as_ref()
    }

    /// `IdentityChanging`, while a change runs on `key`'s page.
    fn changing_on(&self, key: &IdentityKey) -> Option<Said> {
        self.change
            .running
            .as_ref()
            .filter(|r| &r.page == key)
            .map(|r| r.changing(self.held.len() == 1))
    }

    /// The card editor's overflow button's accessible name while a change
    /// of the default runs on the identity in front: `IdentityChanging`,
    /// its one-identity form with one held.
    #[must_use]
    pub fn editor_changing(&self) -> Option<Said> {
        self.changing_on(self.front.as_ref()?)
    }

    /// The card editor's items: the overflow of the identity in front,
    /// whose page the editor is (cards §5.2); with one identity held,
    /// Make default while the profile has no default, after
    /// [`Self::editor_overflow`]'s Add another identity.
    #[must_use]
    pub fn editor_items(&self) -> Vec<OverflowItem> {
        self.front
            .as_ref()
            .map_or_else(Vec::new, |front| self.overflow(front))
    }

    /// `IdentityRemoveDefault` on the page of an added identity that is
    /// the default, on a root that changes identities.
    fn remove_default_line(&self, h: &HeldIdentity) -> Option<UiText> {
        (self.changes && self.shows_identity() && !h.is_first && h.is_default)
            .then_some(UiText::IdentityRemoveDefault)
    }

    /// Remove chosen on `key`: its dialog opens over the page, Cancel
    /// focused (F10), whether or not the editor holds unsaved changes,
    /// since Remove deletes the card they would be saved to.
    fn open_remove(&mut self, key: IdentityKey) -> FrontOutcome {
        let offered = self
            .overflow(&key)
            .iter()
            .any(|i| i.item == PageItem::Remove && !i.disabled);
        if !offered || self.change.remove.is_some() {
            return FrontOutcome::Unchanged;
        }
        let Some(name) = self.get(&key).map(|h| h.name().into_owned()) else {
            return FrontOutcome::Unchanged;
        };
        self.change.remove = Some(RemoveDialog::open(key.clone(), name));
        self.ask_focus(IdentityFocus::RemoveCancel);
        FrontOutcome::RemoveAsked(key)
    }

    /// The Remove dialog, while it is open.
    #[must_use]
    pub fn remove_dialog(&self) -> Option<RemoveDialogView> {
        self.change.remove.as_ref().map(RemoveDialog::view)
    }

    /// The count of `key`'s messages waiting to be sent that may already
    /// have arrived, as the root read it for the open dialog: its line
    /// shows while it is not zero.
    pub fn remove_count(&mut self, key: &IdentityKey, count: u64) {
        if let Some(dialog) = self.change.remove.as_mut().filter(|d| d.key() == key) {
            dialog.count(count);
        }
        // The Replace dialog's Remove list says what Remove's would
        // (identity-key §5.2), its count asked with it.
        if let Some(dialog) = self
            .change
            .replace_dialog
            .as_mut()
            .filter(|d| &d.key == key && d.kind == ReplaceDialogKind::Replace)
        {
            dialog.may_have_reached = count;
        }
    }

    /// How the running Remove of `key` ended. The dialog closes. Done is
    /// told after the held list without the identity, and lands by what
    /// is left (F11, [`Self::left`]'s rule for a Remove); every other end
    /// shows its own snackbar, naming the identity as the dialog did, and
    /// asks focus for the page's overflow button (F29;
    /// `each_end_has_its_own_snackbar_and_focus_on_the_overflow_button`).
    /// An end of no Remove running for `key` does nothing.
    pub fn remove_ended(&mut self, key: &IdentityKey, ending: RemoveEnding) {
        let Some(dialog) = self
            .change
            .remove
            .take_if(|d| d.key() == key && d.is_running())
        else {
            return;
        };
        if let Some(text) = ending.snackbar() {
            self.show_change(Said::of(text).with("identity", dialog.name().to_owned()));
            self.ask_focus(IdentityFocus::OverflowButton);
            return;
        }
        self.land(key, Some(dialog.held_name()), Landing::RemoveDone);
    }

    /// `key` left the list by the rule "An identity that cannot come back
    /// leaves with nothing of it left" (identities §7), told after the
    /// held list without it. No snackbar, but the front's change's, and
    /// focus as F22 says
    /// (`an_identity_that_leaves_by_the_rule_moves_focus_as_f22_says`). A
    /// Remove running for it handles its leaving and ends as done.
    pub fn left(&mut self, key: &IdentityKey) {
        if self
            .change
            .remove
            .as_ref()
            .is_some_and(|d| d.key() == key && d.is_running())
        {
            self.remove_ended(key, RemoveEnding::Done);
            return;
        }
        self.land(key, None, Landing::Rule);
    }

    /// Where `key`'s leaving lands (cards §5.2, "Where it lands"; F11,
    /// F22), from what the held list that dropped it recorded.
    fn land(&mut self, key: &IdentityKey, dialog_name: Option<&str>, how: Landing) {
        let Some(at) = self.change.departed.iter().position(|d| &d.key == key) else {
            return;
        };
        let gone = self.change.departed.remove(at);
        // Held names, not isolated: the dialog's as it opened, else the
        // one the list that dropped it held.
        let gone_name = dialog_name.unwrap_or(&gone.name);
        let one_left = self.held.len() == 1;
        let snackbar = match (how, gone.was_front) {
            // Both identities named, each in its twin form where the names
            // are the same (identities §6.1).
            (_, true) if !one_left => {
                let front = self.front_held();
                let front_name = front.map(|h| h.name().into_owned()).unwrap_or_default();
                Some(
                    Said::of(UiText::ConfirmIdentityRemovedSwitched)
                        .with("identity", named_beside(gone_name, &gone.key, &front_name))
                        .with(
                            "front",
                            front
                                .map(|h| named_beside(&front_name, &h.key, gone_name))
                                .unwrap_or_default(),
                        ),
                )
            }
            (Landing::RemoveDone, _) | (Landing::Rule, true) => {
                Some(Said::of(UiText::ConfirmIdentityRemoved).with("identity", isolated(gone_name)))
            }
            (Landing::Rule, false) => None,
        };
        let shows_snackbar = snackbar.is_some();
        if let Some(said) = snackbar {
            self.show_change(said);
        }
        // The row after the one that left, else the one before.
        let next = self
            .held
            .get(gone.index)
            .or_else(|| gone.index.checked_sub(1).and_then(|i| self.held.get(i)))
            .map(|h| h.key.clone());
        let as_removed = how == Landing::RemoveDone || gone.page_shown;
        if one_left && (as_removed || gone.list_shown || gone.switcher_shown) {
            // No list with one: Chats of the one left, no switch.
            self.list_open = false;
            self.switcher_open = false;
            self.page = None;
            self.ask_focus(IdentityFocus::ChatsTitle);
        } else if as_removed {
            self.list_open = true;
            self.switcher_open = false;
            self.page = None;
            self.focus_row = next;
            self.ask_focus(IdentityFocus::Row);
        } else if gone.list_shown || gone.switcher_shown {
            self.focus_row = next;
            // A mark of its own, not the one focus request: it moves
            // focus only from the leaving row, where no other request
            // acts, and a change's end told in the same update asks
            // `ChangeEnded`, which acts only on a card page; one slot
            // would lose either to the other
            // (`a_leaving_and_a_change_end_in_one_update_both_ask_in_either_order`).
            self.change.focus_from = Some(gone.key);
            self.change.row_left = Some(crate::mark::next_mark());
        }
        // The landing's snackbar is shown where it lands, not on the page
        // it was shown from before the person was moved
        // (`a_remove_done_on_its_page_still_says_so_where_it_lands`).
        if shows_snackbar {
            self.change.snackbar_page = self.shown_page().cloned();
        }
        self.keep_refused_on_its_page();
        self.keep_change_snackbar_on_its_page();
    }

    /// The card page shown, as far as this model knows it: the page
    /// opened over Your identities, else the front's own card page while
    /// the view tells it open ([`IdentityIntent::OwnCard`]) -- no page at
    /// all on Chats or any other screen
    /// (`a_refusal_on_your_card_goes_with_the_page_and_none_is_kept_for_it_closed`).
    fn shown_page(&self) -> Option<&IdentityKey> {
        self.page.as_ref().or_else(|| {
            self.own_card
                .as_ref()
                .filter(|k| self.front.as_ref() == Some(k))
        })
    }

    /// `KeyReplaceRefused` is its page's until the page is left
    /// (identity-key §5.4): dropped once another page shows, or none, so
    /// that the page opened again does not show it -- after every act, a
    /// held list told, and an identity's leaving
    /// (`a_refusal_line_goes_with_the_next_press_a_standing_or_the_page`,
    /// `a_refusal_on_your_card_goes_with_the_page_and_none_is_kept_for_it_closed`).
    fn keep_refused_on_its_page(&mut self) {
        let shown = self.shown_page().cloned();
        self.change
            .replace_refused
            .take_if(|(k, _)| shown.as_ref() != Some(k));
    }

    /// A change's snackbar shown on an identity's page lives while the
    /// person stays on it, and closes once they leave its page (cards
    /// §6.2): dropped with the Undo it offers once another page shows, or
    /// none, after every act, a held list told, and an identity's leaving
    /// (`leaving_the_page_closes_its_change_snackbar_and_its_undo`). Not
    /// as an Undo gone ([`Self::undo_went`]): the way of leaving asks its
    /// own focus, and that decides (cards §5.2, "When a snackbar goes
    /// while its Undo has focus"). One shown on no identity's page is
    /// not this rule's. A change still running when the page is left is
    /// not stopped: its end's snackbar is shown where the person then is
    /// ([`Self::show_change`]).
    fn keep_change_snackbar_on_its_page(&mut self) {
        let Some(page) = self.change.snackbar_page.as_ref() else {
            return;
        };
        if self.shown_page() == Some(page) {
            return;
        }
        self.change.snackbar_page = None;
        self.change.snackbar = None;
        self.change.undo = None;
    }

    /// Where a replacement of `key` stands, as last told; `None` for
    /// offered.
    fn standing(&self, key: &IdentityKey) -> Option<&ReplaceStanding> {
        self.change
            .replace
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| s)
    }

    /// Whether any replacement, or a settle of one, runs.
    fn replacement_runs(&self) -> bool {
        self.change.replace.iter().any(|(_, s)| s.runs())
    }

    /// Whether a Replace or Finish replacing pressed now would be refused
    /// for what else runs: a replacement or a settle of any identity, or a
    /// Remove, as the root refuses both (identity-key §5.3: one act at a
    /// time). While it holds, the block offers neither action on any
    /// identity
    /// (`while_another_replacement_or_a_remove_runs_no_replace_is_offered`).
    fn replace_held_off(&self) -> bool {
        self.replacement_runs()
            || self
                .change
                .remove
                .as_ref()
                .is_some_and(RemoveDialog::is_running)
    }

    /// Whether Replace with a new identity is offered on `h` by what it
    /// is (identity-key §5.1): on a root that changes identities, any
    /// identity -- the first among them where the root replaces it, also
    /// held alone, its page then the one Your card opens
    /// (`the_first_identity_is_offered_replace_alone_or_among_others`;
    /// `a_root_that_does_not_replace_the_first_offers_it_no_replace`) --
    /// whose key cannot be used, and is not partly removed (whose page
    /// allows no Save). Offered only once the person has saved the card --
    /// its saved mark, whatever the name, the route label kept as the
    /// name included -- which gives the new card its name; before that,
    /// [`crate::identity_replace::Offer::NeedsName`], whose line says a
    /// saved name brings Replace
    /// (`a_page_whose_card_has_no_name_says_a_saved_name_brings_replace`).
    fn offers_replace(&self, h: &HeldIdentity) -> crate::identity_replace::Offer {
        use crate::identity_replace::Offer;
        let replaceable = self.changes
            && (!h.is_first || self.change.replaces_first)
            && h.state != IdentityState::PartlyRemoved
            && h.key_problem.is_some();
        if !replaceable {
            Offer::No
        } else if h.card_saved {
            Offer::Yes
        } else {
            Offer::NeedsName
        }
    }

    /// A held identity's name, isolated, or its short key where it is not
    /// held.
    fn isolated_name(&self, key: &IdentityKey) -> String {
        self.get(key)
            .map_or_else(|| isolated(&key.short()), |h| isolated(&h.name()))
    }

    /// The old identity whose record names `key` as its new one, if any,
    /// with where that record stands.
    fn replaced_by_record(&self, key: &IdentityKey) -> Option<(&IdentityKey, &ReplaceStanding)> {
        self.change
            .replace
            .iter()
            .find(|(_, s)| s.new_identity() == Some(key))
            .map(|(old, s)| (old, s))
    }

    /// The key block's consequence line on `key`'s page
    /// (design/2026-10-24-identity-key.md §3): `KeyCannotShareOff` while
    /// the newest endpoint list names the identity off -- Turn off, a
    /// replacement's step 5 or the configuration -- since
    /// `KeyCannotShare`'s "You can still send and receive messages" is
    /// false there, else `KeyCannotShare`. Asked each time the block is
    /// drawn, so a Turn on or Turn off that ends while the page is open
    /// changes it, in the same place
    /// (`the_consequence_line_says_off_while_the_list_names_the_identity_off`).
    #[must_use]
    pub fn cannot_share_line(&self, key: &IdentityKey) -> UiText {
        if self.get(key).is_some_and(|h| self.listed_off(h)) {
            UiText::KeyCannotShareOff
        } else {
            UiText::KeyCannotShare
        }
    }

    /// What a replacement adds to `key`'s key block, while its key cannot
    /// be used (identity-key §4.1, §5): `None` for an identity not held or
    /// whose key opens.
    #[must_use]
    pub fn replace_block(&self, key: &IdentityKey) -> Option<ReplaceBlockView> {
        let h = self.get(key)?;
        let problem = h.key_problem.as_ref()?;
        // Every other identity a line of the block names -- the new one on
        // the old one's page, the old one on the new one's -- is named
        // beside the page's own identity, in its twin form where the two
        // names are the same (identities §6.1); the page's identity is
        // "this identity" or its title.
        let held_name = h.name();
        let beside = |k: &IdentityKey| {
            let other = self
                .get(k)
                .map_or_else(|| k.short(), |o| o.name().into_owned());
            named_beside(&other, k, &held_name)
        };
        let new_of = self
            .replaced_by_record(key)
            .map(|(old, s)| (beside(old), s.new_page_line()));
        let name = isolated(&held_name);
        let view = crate::identity_replace::block(
            problem,
            &name,
            self.offers_replace(h),
            self.replace_held_off(),
            self.standing(key),
            new_of.as_ref().map(|(old, line)| (old.as_str(), *line)),
            &beside,
        );
        Some(match self.refused_shown(key) {
            Some(finishing) => view.with_refused(&name, finishing),
            None => view,
        })
    }

    /// Whether `KeyReplaceRefused` shows on `key`'s page now, and in which
    /// form (`true` for Finish replacing's): as held, which
    /// [`Self::replace_refused`] stores for the page shown and
    /// [`Self::keep_refused_on_its_page`] drops once that page is left.
    /// Not checked against the page shown again here: the model of an
    /// identity behind the front draws that identity's page with the
    /// line the front's model holds, and shows no page itself
    /// ([`Self::set_replace_refused`]).
    fn refused_shown(&self, key: &IdentityKey) -> Option<bool> {
        self.change
            .replace_refused
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, finishing)| *finishing)
    }

    /// The identity whose own card page the view last told shown
    /// ([`IdentityIntent::OwnCard`]), as told: what the view compares
    /// with the page it draws.
    #[must_use]
    pub const fn own_card(&self) -> Option<&IdentityKey> {
        self.own_card.as_ref()
    }

    /// `KeyReplaceRefused` as this model holds it: the identity it is on
    /// and whether it is the Finish replacing form. A root that draws an
    /// identity's page from another model -- the desktop's, for an
    /// identity behind the front -- hands it on with
    /// [`Self::set_replace_refused`].
    #[must_use]
    pub fn replace_refused_line(&self) -> Option<(&IdentityKey, bool)> {
        self.change
            .replace_refused
            .as_ref()
            .map(|(k, finishing)| (k, *finishing))
    }

    /// Hold `KeyReplaceRefused` as another model holds it
    /// ([`Self::replace_refused_line`]), moving no focus: the model that
    /// was told the refusal asked focus already.
    pub fn set_replace_refused(&mut self, line: Option<(IdentityKey, bool)>) {
        self.change.replace_refused = line;
    }

    /// The block's action on `key`, as the block offers it now: Replace
    /// opens its dialog, or settles a record with none; Finish replacing
    /// runs, its dialog asked only by the count the root finds; Open {new}
    /// opens the new identity's page.
    fn replace_action(&mut self, key: IdentityKey) -> FrontOutcome {
        let Some(action) = self.replace_block(&key).and_then(|b| b.action) else {
            return FrontOutcome::Unchanged;
        };
        if self.change.replace_dialog.is_some() {
            return FrontOutcome::Unchanged;
        }
        self.change.replace_page = Some(key.clone());
        // The next press of Replace or Finish replacing removes
        // `KeyReplaceRefused` before it runs: gone as the dialog opens,
        // and never under `KeyReplacing` (identity-key §5.4;
        // `a_refusal_line_goes_with_the_next_press_a_standing_or_the_page`).
        if matches!(
            action.kind,
            ReplaceActionKind::Replace | ReplaceActionKind::Finish
        ) {
            self.change.replace_refused = None;
        }
        match action.kind {
            ReplaceActionKind::Replace => {
                if matches!(
                    self.standing(&key),
                    Some(
                        ReplaceStanding::Unknown { .. } | ReplaceStanding::ReplacedByUnknown { .. }
                    )
                ) {
                    // A record is kept: Replace settles it, no dialog and
                    // no second key (§5.3, §5.4).
                    self.change.replace_asked = Some(key.clone());
                    return FrontOutcome::Replacing { key, told: 0 };
                }
                let newer = self
                    .get(&key)
                    .is_some_and(|h| matches!(h.key_problem, Some(KeyProblem::NewerVersion)));
                // The first identity's line is taken from its state as
                // the dialog opens (§5.2): `KeyReplaceStaysOff` where it
                // is already off.
                let first = self.get(&key).filter(|h| h.is_first).map(|h| {
                    if self.listed_off(h) {
                        FirstIs::Off
                    } else {
                        FirstIs::On
                    }
                });
                let name = self.isolated_name(&key);
                self.change.replace_dialog =
                    Some(ReplaceDialog::replace(key.clone(), name, newer, first));
                FrontOutcome::ReplaceAsked(key)
            }
            ReplaceActionKind::Finish => {
                self.change.replace_asked = Some(key.clone());
                FrontOutcome::Finishing { key, told: None }
            }
            ReplaceActionKind::OpenNew(new) => {
                if self.get(&new).is_none() {
                    return FrontOutcome::Unchanged;
                }
                self.change.opened_new_from = Some(key);
                self.list_open = true;
                self.page = Some(new.clone());
                FrontOutcome::OpenPage(new)
            }
        }
    }

    /// The Replace or Finish dialog, once its count is told.
    #[must_use]
    pub fn replace_dialog(&self) -> Option<ReplaceDialogView> {
        self.change
            .replace_dialog
            .as_ref()?
            .view(self.change.desired_channels)
    }

    /// The Replace dialog's counts for `key`, as the root read them:
    /// `matching` `None` where they could not be read. The dialog is drawn
    /// now, focus on Cancel (§5.2, §8).
    pub fn replace_count(&mut self, key: &IdentityKey, matching: Option<u64>, pending: bool) {
        self.replace_count_joined(key, matching, pending, None);
    }

    /// [`Self::replace_count`] with whether the old identity holds a stored
    /// join of a channel: `Some(true)` says `KeyReplaceChannels`, and
    /// `Some(false)` or `None` -- none, or the read failed -- says nothing
    /// of channels and refuses nothing (identity-key §5.2; STATE.md, A
    /// 2026-12-03 (iv)).
    pub fn replace_count_joined(
        &mut self,
        key: &IdentityKey,
        matching: Option<u64>,
        pending: bool,
        joined: Option<bool>,
    ) {
        let Some(dialog) = self
            .change
            .replace_dialog
            .as_mut()
            .filter(|d| &d.key == key && d.kind == ReplaceDialogKind::Replace && !d.shown())
        else {
            return;
        };
        dialog.counted = crate::identity_replace::Counted::Told {
            matching,
            pending,
            joined: joined == Some(true),
        };
        self.ask_focus(IdentityFocus::ReplaceCancel);
    }

    /// A Finish replacing of `key` found more conversations matching than
    /// the list holds: its dialog opens with `matching`, focus on Cancel
    /// (§5.3, "Finish replacing over the list's bound").
    pub fn finish_count(&mut self, key: &IdentityKey, matching: u64) {
        if self.get(key).is_none() || self.change.replace_dialog.is_some() {
            return;
        }
        self.change.replace_asked.take_if(|k| k == key);
        let name = self.isolated_name(key);
        self.change.replace_dialog = Some(ReplaceDialog::finish(key.clone(), name, matching));
        self.change.replace_page = Some(key.clone());
        self.ask_focus(IdentityFocus::ReplaceCancel);
    }

    /// What a Replace, Finish replacing or a dialog's confirm leaves for
    /// the root's next telling: a run the person asked for. Tests that
    /// tell a run without driving its press use it.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn replace_pressed_for_test(&mut self, key: &IdentityKey) {
        self.change.replace_asked = Some(key.clone());
    }

    /// Where a replacement of `key` stands now, as the root tells it at
    /// each change. Focus moves as §8 says
    /// ([`crate::identity_replace::focus_on_change`]).
    pub fn replace_told(&mut self, key: &IdentityKey, standing: ReplaceStanding) {
        if self.get(key).is_none() {
            return;
        }
        let asked = self.change.replace_asked.take_if(|k| k == key).is_some();
        let at = self.change.replace.iter().position(|(k, _)| k == key);
        let was = at.map(|i| self.change.replace[i].1.clone());
        // The block shows another state: `KeyReplaceRefused` answered the
        // one before it (identity-key §5.4). The same standing told again
        // changes nothing the line stands beside.
        if was.as_ref().unwrap_or(&ReplaceStanding::Offered) != &standing {
            self.change.replace_refused.take_if(|(k, _)| k == key);
        }
        let runs = standing.runs();
        if runs && asked {
            self.change.replace_pressed = Some(key.clone());
        }
        let pressed = self.change.replace_pressed.as_ref() == Some(key);
        let to =
            crate::identity_replace::focus_on_change(was.as_ref(), &standing).filter(|_| pressed);
        // A list now holds the new identity of a finished replacement kept
        // `ReplacedByUnknown` (§5.4, STATE.md A 2026-12-05 (ii)): Replace,
        // `KeyReplacedByUnknown` and `KeyReplaceRefused` go, and focus on
        // one of them moves to `KeyReplacedBy`; anywhere else it stays
        // (§8; the view resolves where focus is;
        // `a_list_holding_the_new_identity_moves_focus_off_the_block_only_from_it`).
        let held_again = matches!(was, Some(ReplaceStanding::ReplacedByUnknown { .. }))
            && matches!(standing, ReplaceStanding::ReplacedBy { .. });
        if !runs {
            self.change.replace_pressed.take_if(|k| k == key);
        }
        // A dialog asked of a replacement that runs now -- a settle at
        // the app's open -- has nothing left to confirm.
        if runs
            && self
                .change
                .replace_dialog
                .as_ref()
                .is_some_and(|d| &d.key == key)
        {
            self.change.replace_dialog = None;
        }
        match (at, standing) {
            (Some(i), ReplaceStanding::Offered) => {
                self.change.replace.remove(i);
            }
            (Some(i), standing) => self.change.replace[i].1 = standing,
            (None, ReplaceStanding::Offered) => {}
            (None, standing) => self.change.replace.push((key.clone(), standing)),
        }
        // Asked once the standing is stored, so that Replace focused as a
        // run ends offered is a Replace the block draws: where it draws
        // none (another change runs), focus goes to the page's title.
        if let Some(to) = to {
            let to = self.drawn_or_title(key, to);
            self.change.replace_page = Some(key.clone());
            self.ask_focus(to);
        } else if held_again {
            self.change.replace_page = Some(key.clone());
            self.ask_focus(IdentityFocus::ReplacedByIfOnBlock);
        }
        // A Turn off's Undo still up is a Turn on, which the first
        // identity is not offered while a record names it with its mark
        // unset: it is withdrawn with its snackbar as the step starts and
        // the Turn off stands. Nothing in the snackbar takes focus, so
        // focus moves only from its Undo, as `withdraw_undo` says
        // (identity-key §5.3, §5.4, Q12;
        // `a_turn_offs_undo_is_withdrawn_when_the_replacement_starts`).
        // The same as a finished replacement's settle starts, during which
        // Turn on is disabled with the rest of the overflow (§5.4;
        // `a_marked_settle_keeps_turn_on_disabled_and_withdraws_the_undo`).
        let unfinished = self.get(key).is_some_and(|h| self.first_unfinished(h))
            || matches!(
                self.standing(key),
                Some(ReplaceStanding::ReplacedBySettling { .. })
            );
        if unfinished
            && self
                .change
                .undo
                .as_ref()
                .is_some_and(|u| &u.page == key && matches!(u.undoes, Undoes::TurnOff))
        {
            self.withdraw_undo();
        }
    }

    /// `to`, unless it is the block's action and `key`'s block draws
    /// none: then the page's title, the block holding no other stop.
    fn drawn_or_title(&self, key: &IdentityKey, to: IdentityFocus) -> IdentityFocus {
        let drawn = self.replace_block(key).is_some_and(|b| b.action.is_some());
        if to == IdentityFocus::ReplaceAction && !drawn {
            IdentityFocus::ReplaceTitle
        } else {
            to
        }
    }

    /// Whether the profile's `channels.desired` names at least one
    /// channel, as the root reads it: the first identity's Replace dialog
    /// then says `KeyReplaceDesired` (identity-key §5.2;
    /// `the_first_identitys_dialog_says_desired_only_with_channels`).
    pub const fn set_desired_channels(&mut self, any: bool) {
        self.change.desired_channels = any;
    }

    /// A Replace (`finishing` false) or Finish replacing pressed on `key`
    /// was refused before step 1 or a settle started: nothing changed,
    /// and a dialog still waiting for its count is dropped. Where `key`'s
    /// page is the one shown, its block shows `KeyReplaceRefused` in the
    /// action's form and focus moves to it, again on a press refused
    /// again, whether or not this model asked the press -- a press that
    /// reaches the root by another way is answered too, never with
    /// silence (identity-key §5.4, "Refused before step 1", and §8;
    /// `a_refusal_shows_its_line_and_focuses_it`). Where another page is
    /// shown it shows nothing: the line is its page's until that page is
    /// left, so it is not kept for a page that is not open
    /// (`a_refusal_for_a_page_not_shown_shows_nothing_there`).
    pub fn replace_refused(&mut self, key: &IdentityKey, finishing: bool) {
        if self
            .change
            .replace_dialog
            .as_ref()
            .is_some_and(|d| &d.key == key && !d.shown())
        {
            self.change.replace_dialog = None;
        }
        self.change.replace_asked.take_if(|k| k == key);
        if self.shown_page() != Some(key) || self.replace_block(key).is_none() {
            return;
        }
        self.change.replace_refused = Some((key.clone(), finishing));
        self.change.replace_page = Some(key.clone());
        self.ask_focus(IdentityFocus::ReplaceRefused);
    }

    /// The replacement of `old` by `new` is done (§5.4), told after the
    /// held list without `old` (or with it partly removed): `new` comes in
    /// front with no switch's snackbar -- there is nothing to switch back
    /// to -- its page opens over Your identities, and `KeyReplaced` is
    /// focused on it (§8). `old_name` is the name the old identity was
    /// shown by while it ran, as held ([`Self::shown_name`]), not
    /// isolated: `KeyReplaced` compares it with the new identity's.
    pub fn replaced(&mut self, new: &IdentityKey, old: &IdentityKey, old_name: String) {
        if self.get(new).is_none() {
            return;
        }
        self.front = Some(new.clone());
        self.previous = None;
        self.pending = None;
        self.opening = None;
        self.snackbar = None;
        self.switcher_open = false;
        self.list_open = true;
        self.page = Some(new.clone());
        self.change.replace_dialog = None;
        self.change.opened_new_from = None;
        self.change.replaced = Some((new.clone(), old.clone(), old_name));
        self.change.replace_refused = None;
        self.change.replace_page = Some(new.clone());
        self.ask_focus(IdentityFocus::KeyReplaced);
        // The new identity's page took the old one's place.
        self.keep_change_snackbar_on_its_page();
    }

    /// The name `key` is shown by now, as held and not isolated, for a
    /// replacement's later words about it, which compare it with the new
    /// identity's (identities §6.1): held, else as the held list that
    /// dropped it recorded it.
    #[must_use]
    pub fn shown_name(&self, key: &IdentityKey) -> Option<String> {
        self.get(key).map(|h| h.name().into_owned()).or_else(|| {
            self.change
                .departed
                .iter()
                .find(|d| &d.key == key)
                .map(|d| d.name.clone())
        })
    }

    /// Step 5 stopped after the old identity's rows were deleted (§5.3):
    /// after `KeyReplaced`, identities §7's `IdentityRemoveUnfinishedRows`
    /// naming it by `old_name`, with no Undo; focus stays on
    /// `KeyReplaced`. `old_name` is the name read from the old identity's
    /// card before step 5 deleted it, as held ([`Self::shown_name`] while
    /// it ran), never the alias its row shows once the card is gone: the
    /// line is on the new identity's page, so where that name and the new
    /// identity's card name at this moment are the same, the old identity
    /// is `IdentityNameTwin` with the short `EndpointId` its row shows
    /// (identities §6.1 and §13, j267;
    /// `an_unfinished_remove_after_a_replacement_names_the_old_identity_apart_only_from_a_twin`).
    /// A plain Remove's snackbar names the identity alone
    /// ([`Self::remove_ended`]).
    pub fn replace_remove_unfinished(&mut self, old: &IdentityKey, old_name: &str) {
        let new_name = self
            .change
            .replaced
            .as_ref()
            .and_then(|(new, ..)| self.get(new))
            .and_then(|h| h.card_name.clone())
            .unwrap_or_default();
        self.show_change(
            Said::of(UiText::IdentityRemoveUnfinishedRows)
                .with("identity", named_beside(old_name, old, &new_name)),
        );
    }

    /// `gone`, the identity that was in front, left the held list and a
    /// replacement's switch was carried out with its leaving (contact-cards
    /// §5.3, the sub-bullet on the identity in front leaving while the
    /// switch waits; STATE.md, A 2026-12-20): after `KeyReplaced`,
    /// `ConfirmIdentityRemoved` naming it, however many identities remain,
    /// taking no focus -- focus stays on `KeyReplaced` -- and never
    /// `ConfirmIdentityRemovedSwitched`, whose `{front}` would say again
    /// what `KeyReplaced` has said. It names `gone` as the list that
    /// dropped it recorded it, else as `name` says (the start after a
    /// stop, which never held it). Its leaving is landed here: the
    /// [`Self::left`] told for it after lands nothing
    /// (`an_identity_that_left_with_a_replacements_switch_is_named_once_after_key_replaced`).
    pub fn removed_beside_replaced(&mut self, gone: &IdentityKey, name: &str) {
        let recorded = self
            .change
            .departed
            .iter()
            .position(|d| &d.key == gone)
            .map(|at| self.change.departed.remove(at).name);
        let name = recorded.as_deref().unwrap_or(name);
        self.show_change(Said::of(UiText::ConfirmIdentityRemoved).with("identity", isolated(name)));
    }

    /// The replacement of `old` is done, told to every model whatever
    /// identity it shows: `old` holds no replacement standing from now
    /// on, and focus does not move. Step 5 stopped after the rows' delete
    /// leaves `old` held, partly removed, with no replace state told for
    /// it (ruling Q1): its standing as it ran is what is dropped here, or
    /// Make default and Remove would stay held off on every page until
    /// the next start
    /// (`a_replacement_done_with_its_old_identity_held_lets_go_of_it`).
    pub fn replace_done(&mut self, old: &IdentityKey) {
        self.change.replace.retain(|(k, _)| k != old);
        self.change.replace_pressed.take_if(|k| k == old);
    }

    /// `KeyReplaced` on `key`'s page, this session, until the page is
    /// left.
    #[must_use]
    pub fn replaced_line(&self, key: &IdentityKey) -> Option<Said> {
        let (new, old, old_name) = self.change.replaced.as_ref().filter(|(n, ..)| n == key)?;
        let new_name = self.get(new)?.name();
        // Both named, each in its twin form where the names are the same
        // (§5.4; identities §6.1): the new identity takes the old card's
        // name. The old one by the name it was shown by while it ran,
        // not the alias a partly removed row falls back to.
        Some(
            Said::of(UiText::KeyReplaced)
                .with("new", named_beside(&new_name, new, old_name))
                .with("old", named_beside(old_name, old, &new_name)),
        )
    }

    /// The share-again list of `new` as the root read it: at most
    /// [`SHARE_AGAIN_LIMIT`] rows kept, the first in its order.
    pub fn share_again_told(&mut self, new: &IdentityKey, mut rows: Vec<ShareAgainEntry>) {
        if self.get(new).is_none() {
            return;
        }
        rows.truncate(usize::try_from(SHARE_AGAIN_LIMIT).unwrap_or(usize::MAX));
        let lists = &mut self.change.share_again;
        lists.retain(|(k, _)| k != new);
        if !rows.is_empty() {
            lists.push((new.clone(), rows));
        }
    }

    /// The share-again list on `key`'s card page, while it holds a row.
    #[must_use]
    pub fn share_again(&self, key: &IdentityKey) -> Option<ShareAgainView> {
        let (_, rows) = self.change.share_again.iter().find(|(k, _)| k == key)?;
        Some(ShareAgainView {
            title: UiText::KeyShareAgainTitle,
            rows: rows.clone(),
            done: UiText::KeyShareAgainDone,
        })
    }

    /// The page a replacement's focus request is about.
    #[must_use]
    pub const fn replace_focus_page(&self) -> Option<&IdentityKey> {
        self.change.replace_page.as_ref()
    }

    /// A change's snackbar: it replaces whatever snackbar is up. An Undo
    /// it replaces went ([`Self::undo_went`]); a change's end also asks
    /// [`IdentityFocus::ChangeEnded`], which knows whether the new
    /// snackbar has an Undo, and that request decides. It is the page's
    /// shown now, if any, and closes when that page is left
    /// ([`Self::keep_change_snackbar_on_its_page`]).
    fn show_change(&mut self, said: Said) {
        if self.change_undo().is_some() {
            self.undo_gone();
        }
        self.snackbar_seq = crate::mark::next_mark();
        if self.snackbar.take().is_some() {
            self.switch_gone();
        }
        self.confirm = None;
        self.change.undo = None;
        self.change.snackbar = Some((self.snackbar_seq, said));
        self.change.snackbar_page = self.shown_page().cloned();
    }

    /// The snackbar of how a Remove or a change of an identity ended, or
    /// of the identity in front leaving, while it is up, by its id:
    /// `SnackbarClosed` with that id closes it. Only a Make default or a Turn off
    /// done has an action, [`Self::change_undo`]
    /// (`a_turn_offs_undo_turns_it_on_and_a_turn_on_offers_no_undo`,
    /// `a_remove_done_lands_by_what_is_left`).
    #[must_use]
    pub fn change_snackbar(&self) -> Option<(u64, &Said)> {
        self.change.snackbar.as_ref().map(|(id, said)| (*id, said))
    }

    /// The identity that left, which [`Self::row_left`] is about.
    #[must_use]
    pub const fn focus_from(&self) -> Option<&IdentityKey> {
        self.change.focus_from.as_ref()
    }

    /// The mark of the newest time an identity left the list by the rule
    /// (F22) while Your identities or the switcher was shown: focus goes
    /// to the row [`Self::focus_row`] names when it was on the row of the
    /// identity that left ([`Self::focus_from`]), in Your identities or
    /// the switcher, and otherwise stays where it was. Apart from
    /// [`Self::focus_request`], so a request asked in the same update --
    /// a change's end asks [`IdentityFocus::ChangeEnded`] -- neither
    /// replaces it nor is replaced by it
    /// (`a_leaving_and_a_change_end_in_one_update_both_ask_in_either_order`).
    #[must_use]
    pub const fn row_left(&self) -> Option<u64> {
        self.change.row_left
    }

    /// A Create ended Done with `key` (identities §6.2 step 4): Your
    /// identities opens on its row (F6). `kept` is the form's values when
    /// its card was not saved: the row then says so (F9) and its page
    /// opens holding them, until a held list says its card saved;
    /// `None` when the card was saved. A row not held yet is not waited
    /// for: the title takes focus.
    pub fn added(&mut self, key: &IdentityKey, kept: Option<AddValues>) {
        self.switcher_open = false;
        self.list_open = true;
        if let Some(values) = kept {
            if let Some((_, held)) = self.cards_not_saved.iter_mut().find(|(k, _)| k == key) {
                *held = values;
            } else {
                // As many as a profile holds; a mark past that is dropped,
                // the oldest first, so the list stays bounded.
                if self.cards_not_saved.len() >= IDENTITY_CAP {
                    self.cards_not_saved.remove(0);
                }
                self.cards_not_saved.push((key.clone(), values));
            }
        }
        if self.get(key).is_some() {
            self.focus_row = Some(key.clone());
            self.ask_focus(IdentityFocus::Row);
        } else {
            self.ask_focus(IdentityFocus::IdentitiesTitle);
        }
    }

    /// Your identities, while it is shown.
    #[must_use]
    pub fn your_identities(&self) -> Option<IdentitiesPage> {
        if !self.identities_open() {
            return None;
        }
        let rows = self
            .held
            .iter()
            .map(|h| {
                let in_front = self.front.as_ref() == Some(&h.key);
                IdentityRow {
                    key: h.key.clone(),
                    name: h.name().into_owned(),
                    second_line: h.key.short(),
                    second_line_label: Self::id_label_of(&h.key),
                    default: h.is_default.then_some(UiText::IdentityDefault),
                    in_front,
                    description: in_front.then_some(UiText::IdentityInFront),
                    state: self.state_line(h),
                    try_again: try_again(self.shown_state(h)),
                    card_not_saved: self
                        .kept_values(&h.key)
                        .map(|_| UiText::IdentityCardNotSaved),
                    key_line: key_line(h),
                }
            })
            .collect();
        Some(IdentitiesPage {
            title: UiText::IdentitiesTitle,
            statement: HostText::IdentitiesShareDevice,
            unlisted: UiText::IdentitiesUnlisted,
            no_default: (self.changes && self.no_default()).then_some(UiText::IdentityNoDefault),
            rows,
            add: self.add_gate.adds.then(|| AddControl {
                text: UiText::AddIdentity,
                limit: (!self.can_add()).then_some(UiText::IdentityLimit),
                disabled: self
                    .add_gate
                    .store_degraded
                    .then_some(UiText::StorageDegraded),
            }),
        })
    }

    /// The form's values Done kept for `key`, its card not saved.
    fn kept_values(&self, key: &IdentityKey) -> Option<&AddValues> {
        self.cards_not_saved
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, values)| values)
    }

    /// The page of the identity opened from its row, while it is shown:
    /// with two or more held, the identity held.
    #[must_use]
    pub fn identity_page(&self) -> Option<IdentityPageView> {
        self.page_view(self.page.as_ref()?)
    }

    /// The page of the identity in front, with two or more held: what the
    /// card editor shows besides its fields, since the editor is that
    /// identity's page (cards §5.2).
    #[must_use]
    pub fn editor_page(&self) -> Option<IdentityPageView> {
        self.page_view(self.front.as_ref()?)
    }

    fn page_view(&self, key: &IdentityKey) -> Option<IdentityPageView> {
        let h = self.named(key)?;
        let partly = h.state == IdentityState::PartlyRemoved;
        Some(IdentityPageView {
            key: h.key.clone(),
            subtitle: h.name().into_owned(),
            not_in_front: self.not_in_front_line(&h.key),
            alias: (!h.alias.is_empty()).then(|| AliasLine {
                // Bare, not isolated: an isolate's closing mark would be
                // the line's last character, after the alias.
                said: Said::of(UiText::IdentityAlias).with("alias", h.alias.clone()),
                alias: h.alias.clone(),
                copy: UiText::CopyAlias,
                copy_name: UiText::CopyAliasName,
                copied: UiText::AliasCopied,
            }),
            back: UiText::BackToIdentities,
            unsaved: (!partly)
                .then(|| self.kept_values(&h.key).cloned())
                .flatten(),
            overflow: self.overflow(&h.key),
            changing: self.changing_on(&h.key),
            is_default: (self.changes && h.is_default).then_some(UiText::IdentityIsDefault),
            default_help: (self.changes && h.is_default).then_some(UiText::IdentityDefaultHelp),
            remove_default: self.remove_default_line(h),
            needs_on: self.needs_on_line(h),
            key_missing: partly.then_some(UiText::KeyMissing),
        })
    }

    /// Whether the switcher is open: with two or more held alone.
    #[must_use]
    pub const fn switcher_open(&self) -> bool {
        self.switcher_open && self.shows_identity()
    }

    /// The switch's snackbar, while it is up.
    #[must_use]
    pub const fn switch_snackbar(&self) -> Option<&ShownSwitchSnackbar> {
        self.snackbar.as_ref()
    }

    /// The newest focus request, by its mark ([`crate::mark::next_mark`]):
    /// a view moves focus once per mark, for one above the last it carried
    /// out.
    #[must_use]
    pub const fn focus_request(&self) -> Option<(u64, IdentityFocus)> {
        self.focus
    }

    /// The mark of the newest time the Undo of a change's snackbar went,
    /// held or not, by anything but a press of it: its 2 minutes
    /// (message-swipe §6), a list or a settle withdrawing it, or a
    /// snackbar replacing it. Focus on that Undo goes to the overflow
    /// button of the page shown, else to the page's title (cards §5.2,
    /// "When a snackbar goes while its Undo has focus"); focus anywhere
    /// else stays. Apart from [`Self::focus_request`] because the act
    /// that withdraws it may move focus of its own from elsewhere -- an
    /// identity leaving marks [`Self::row_left`] for its row -- and the
    /// view acts on this only where that put focus nowhere; a change's
    /// end asks [`IdentityFocus::ChangeEnded`],
    /// which moves focus from the Undo itself
    /// (`an_undo_withdrawn_or_replaced_says_it_went`).
    #[must_use]
    pub const fn undo_went(&self) -> Option<u64> {
        self.change.undo_went
    }

    fn undo_gone(&mut self) {
        self.change.undo_went = Some(crate::mark::next_mark());
    }

    /// The mark of the newest time the switch's snackbar went by anything
    /// but a press of Switch back, a switch of identity or Chats left
    /// ([`IdentityIntent::SnackbarLeft`]): its 2 minutes or a swipe
    /// ([`IdentityIntent::SnackbarClosed`]), another snackbar taking its
    /// place -- a change's end, Done's, or the model's own, which the
    /// view closes it for -- or the identity Switch back returns to gone
    /// from the held list with the front kept. Focus on Switch back then
    /// goes to the switch, which is on every screen the snackbar shows on
    /// (cards §5.2, "When a snackbar goes while its Undo has focus");
    /// focus anywhere else stays, and a request of the act's own
    /// ([`Self::focus_request`]) decides first. A switch, Switch back and
    /// a leaving ask their own focus or none, so they mark nothing
    /// (`the_switch_snackbar_going_by_anything_but_switch_back_says_it_went`).
    #[must_use]
    pub const fn switch_went(&self) -> Option<u64> {
        self.switch_went
    }

    fn switch_gone(&mut self) {
        self.switch_went = Some(crate::mark::next_mark());
    }

    /// The row an [`IdentityFocus::Row`] request names, and the one
    /// [`Self::row_left`] moves focus to.
    #[must_use]
    pub const fn focus_row(&self) -> Option<&IdentityKey> {
        self.focus_row.as_ref()
    }

    fn switched(
        &self,
        to: IdentityKey,
        previous: IdentityKey,
        focus_switch: bool,
        from_notification: bool,
    ) -> Switched {
        let said = self.get(&to).map_or_else(
            || Said::of(UiText::ConfirmIdentitySwitched),
            |h| Said::naming(UiText::ConfirmIdentitySwitched, h),
        );
        Switched {
            to,
            previous,
            snackbar: SwitchSnackbar {
                said,
                action: UiText::SwitchBack,
            },
            focus_switch,
            from_notification,
        }
    }

    /// `CardDiscardChanges` answered Close without saving: the held act
    /// goes on, at `now` (ms).
    pub fn discard_confirmed(&mut self, now: u64) -> FrontOutcome {
        match self.pending.take() {
            Some(Pending::Switch(to)) => self.switch(&to, false),
            Some(Pending::Open(opened)) => self.open_notification(opened, false, now),
            None => FrontOutcome::Unchanged,
        }
    }

    /// `CardDiscardChanges` answered Continue editing: the held act is
    /// dropped and everything stays as it was.
    pub fn discard_cancelled(&mut self) {
        self.pending = None;
    }

    /// A notification was opened at `now` (ms), after the unlock
    /// (identities §9).
    pub fn open_notification(
        &mut self,
        opened: NotificationOpened,
        unsaved_edit: bool,
        now: u64,
    ) -> FrontOutcome {
        // Every notification over an unsaved edit is asked about first,
        // whichever outcome it would be: ShowChats and OpenSwitcher leave
        // the editor as surely as a switch does
        // (`a_notification_over_an_unsaved_edit_asks_before_whichever_it_would_be`).
        // A transition under way is not asked: nothing is open to lose.
        if unsaved_edit && self.opening.is_none() {
            self.pending = Some(Pending::Open(opened));
            return FrontOutcome::AskDiscard;
        }
        let to = match opened {
            NotificationOpened::Identity(key) => key,
            NotificationOpened::NoOneIdentity(with_news) => {
                let mut held: Vec<IdentityKey> = Vec::new();
                for key in with_news {
                    if self.get(&key).is_some() && !held.contains(&key) {
                        held.push(key);
                    }
                }
                match held.len() {
                    0 => return FrontOutcome::ShowChats,
                    1 => held.remove(0),
                    _ => return FrontOutcome::OpenSwitcher,
                }
            }
        };
        if self.opening.is_some() || self.get(&to).is_none() || self.front.as_ref() == Some(&to) {
            return FrontOutcome::ShowChats;
        }
        let Some(previous) = self.front.replace(to.clone()) else {
            return FrontOutcome::ShowChats;
        };
        self.previous = Some(previous.clone());
        self.switcher_open = false;
        self.page = None;
        self.change.replace_refused = None;
        self.opening = Some(Opening {
            to: to.clone(),
            previous,
            since: now,
            ready: false,
        });
        let said = self.transition_said(&to);
        FrontOutcome::Opening(Transition { to, said })
    }

    fn transition_said(&self, to: &IdentityKey) -> Said {
        self.get(to).map_or_else(
            || Said::of(UiText::SwitchingTo),
            |h| Said::naming(UiText::SwitchingTo, h),
        )
    }

    /// The opened identity's Chats is ready at `now` (ms): the transition
    /// leaves if it has been held long enough.
    pub fn opening_ready(&mut self, now: u64) -> Option<Switched> {
        if let Some(opening) = &mut self.opening {
            opening.ready = true;
        }
        self.tick(now)
    }

    /// Time passed to `now` (ms): the transition leaves once it has been
    /// held [`SWITCHING_HOLD_MS`] and its Chats is ready, and the switch's
    /// snackbar shows (`the_transition_holds_a_second_and_until_ready`).
    pub fn tick(&mut self, now: u64) -> Option<Switched> {
        let opening = self.opening.as_ref()?;
        if !opening.ready || now.saturating_sub(opening.since) < SWITCHING_HOLD_MS {
            return None;
        }
        let opening = self.opening.take()?;
        let switched = self.switched(opening.to, opening.previous, false, true);
        self.shown(&switched);
        // The transition's end: the new identity's Chats takes focus on its
        // title (identities §11, F18), not the switch, which a notification
        // never sends focus to
        // (`the_transitions_end_asks_focus_on_chats_title`).
        self.ask_focus(IdentityFocus::ChatsTitle);
        Some(switched)
    }

    /// The transition a notification's open shows, while it does: the
    /// identity it opens as and what is said as it appears. `None` before
    /// it begins and once it has left. Nothing of any identity's own
    /// content is drawn while this is `Some`
    /// (`the_transition_is_in_the_view_from_its_start_until_it_leaves`).
    #[must_use]
    pub fn transition(&self) -> Option<Transition> {
        let opening = self.opening.as_ref()?;
        Some(Transition {
            to: opening.to.clone(),
            said: self.transition_said(&opening.to),
        })
    }

    /// When the transition's hold next ends, for the root's timer: `None`
    /// while it waits on its Chats, or with no transition.
    #[must_use]
    pub fn next_change(&self, now: u64) -> Option<u64> {
        let opening = self.opening.as_ref()?;
        let end = opening.since.saturating_add(SWITCHING_HOLD_MS);
        (opening.ready && end > now).then_some(end)
    }

    /// Whether a notification's transition is under way.
    #[must_use]
    pub const fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// The lock screen's entry while any identity has news (identities
    /// §9).
    #[must_use]
    pub const fn locked_entry() -> LockedEntry {
        LockedEntry {
            text: UiText::MessagesChannel,
        }
    }

    /// An identity's notification sub-text, its name, with two or more
    /// held (cards §5.7.5); with one, a notification names no identity.
    #[must_use]
    pub fn notification_subtext(&self, key: &IdentityKey) -> Option<String> {
        self.named(key).map(|h| h.name().into_owned())
    }

    /// `key`'s identity, when identities are named at all.
    fn named(&self, key: &IdentityKey) -> Option<&HeldIdentity> {
        if self.shows_identity() {
            self.get(key)
        } else {
            None
        }
    }

    fn front_named(&self) -> Option<&HeldIdentity> {
        self.front.as_ref().and_then(|k| self.named(k))
    }

    /// `text`, an "As" form, naming the identity in front: only while two
    /// or more identities are held, when the caller's one-identity form
    /// would not say whose (identities design section 13).
    pub(crate) fn naming_front(&self, text: UiText) -> Option<Said> {
        self.front_named().map(|h| Said::naming(text, h))
    }

    /// The switch's badge, over every identity but the one in front.
    #[must_use]
    pub fn badge(&self) -> Option<Badge> {
        if !self.shows_identity() {
            return None;
        }
        let others = self
            .held
            .iter()
            .filter(|h| Some(&h.key) != self.front.as_ref());
        let badge = others.fold(
            Badge {
                unread: 0,
                not_sent: false,
            },
            |b, h| Badge {
                unread: b.unread.saturating_add(h.unread),
                not_sent: b.not_sent || h.not_sent,
            },
        );
        (badge.unread > 0 || badge.not_sent).then_some(badge)
    }

    /// The identity switch, with two or more held.
    #[must_use]
    pub fn switch_view(&self) -> Option<SwitchView> {
        let front = self.front_named()?;
        let badge = self.badge();
        let mut accessible = vec![Said::naming(UiText::IdentitySwitch, front)];
        if let Some(b) = badge {
            let one_other = self.held.len() == 2;
            if b.unread > 0 {
                let text = match (b.unread == 1, one_other) {
                    (true, true) => UiText::IdentityOthersUnreadOneInOther,
                    (false, true) => UiText::IdentityOthersUnreadInOther,
                    (true, false) => UiText::IdentityOthersUnreadOneInOthers,
                    (false, false) => UiText::IdentityOthersUnreadInOthers,
                };
                accessible.push(Said::of(text).with("n", b.unread.to_string()));
            }
            if b.not_sent {
                accessible.push(Said::of(if one_other {
                    UiText::IdentityOthersNotSentInOther
                } else {
                    UiText::IdentityOthersNotSentInOthers
                }));
            }
        }
        Some(SwitchView {
            name: front.name().into_owned(),
            least: least(&front.name()),
            leasts: self.held.iter().map(|h| least(&h.name())).collect(),
            badge,
            accessible,
        })
    }

    /// The switcher, with two or more held.
    #[must_use]
    pub fn switcher(&self) -> Option<Switcher> {
        if !self.shows_identity() {
            return None;
        }
        let rows = self
            .held
            .iter()
            .map(|h| SwitcherRow {
                key: h.key.clone(),
                name: h.name().into_owned(),
                second_line: h.key.short(),
                second_line_label: Self::id_label_of(&h.key),
                unread: h.unread,
                unread_said: (h.unread > 0).then(|| {
                    Said::of(by_count(
                        u64::from(h.unread),
                        UiText::IdentityRowUnreadOne,
                        UiText::IdentityRowUnread,
                    ))
                    .with("n", h.unread.to_string())
                }),
                not_sent: h.not_sent.then_some(UiText::IdentityNotSent),
                state: self.state_line(h),
                try_again: try_again(self.shown_state(h)),
                chosen: self.front.as_ref() == Some(&h.key),
            })
            .collect();
        Some(Switcher {
            title: UiText::IdentitySwitchTitle,
            rows,
            identities: UiText::IdentitiesTitle,
        })
    }

    fn id_label_of(key: &IdentityKey) -> Said {
        Said::of(UiText::IdentityIdLabel).with("short", key.short())
    }

    /// The accessible name of an identity's short `EndpointId` line, with
    /// two or more held.
    #[must_use]
    pub fn id_label(&self, key: &IdentityKey) -> Option<Said> {
        self.named(key).map(|h| Self::id_label_of(&h.key))
    }

    /// The state's line of an identity that cannot act now, in the form
    /// for the number held.
    fn state_line(&self, h: &HeldIdentity) -> Option<Said> {
        let named = self.shows_identity();
        match self.shown_state(h) {
            IdentityState::Starting { .. } if named => {
                Some(Said::naming(UiText::IdentityStarting, h))
            }
            IdentityState::Starting { .. } => Some(Said::of(UiText::IdentityStartingOne)),
            IdentityState::NotHidden if named => Some(Said::naming(UiText::IdentityNotHidden, h)),
            IdentityState::NotHidden => Some(Said::of(UiText::IdentityNotHiddenOne)),
            IdentityState::Unavailable if named => {
                Some(Said::naming(UiText::IdentityUnavailable, h))
            }
            IdentityState::PartlyRemoved if named => {
                Some(Said::naming(UiText::IdentityPartlyRemoved, h))
            }
            // The design gives no one-identity form: the session's own
            // refusal says why it cannot send. A partly removed identity
            // is never the one held alone: the first is never removed.
            IdentityState::Ready | IdentityState::Unavailable | IdentityState::PartlyRemoved => {
                None
            }
        }
    }

    /// The composer line of a conversation of `conversation`'s identity,
    /// or `None` when it is not held.
    #[must_use]
    pub fn composer(&self, conversation: &IdentityKey) -> Option<ComposerLine> {
        let h = self.get(conversation)?;
        let named = self.shows_identity();
        Some(if self.shown_state(h) == IdentityState::Ready {
            ComposerLine {
                line: named.then(|| Said::naming(UiText::ComposerAs, h)),
                send: SendControl::Enabled {
                    name: named.then(|| Said::naming(UiText::SendAs, h)),
                },
                try_again: None,
            }
        } else {
            let line = self.state_line(h);
            ComposerLine {
                send: SendControl::Disabled {
                    name: named.then(|| Said::naming(UiText::SendAs, h)),
                    reason: line.clone(),
                },
                line,
                try_again: try_again(self.shown_state(h)),
            }
        })
    }

    /// `NewConversationAs`, at the new-conversation flow's top.
    #[must_use]
    pub fn new_conversation_line(&self) -> Option<Said> {
        self.front_named()
            .map(|h| Said::naming(UiText::NewConversationAs, h))
    }

    /// `ShareCardAs`, under the share sheet's title.
    #[must_use]
    pub fn share_card_line(&self) -> Option<Said> {
        self.front_named()
            .map(|h| Said::naming(UiText::ShareCardAs, h))
    }

    /// `ProposalAs`, the last sentence of Accept's context; the caller
    /// leaves it out in case S, where Accept is not shown (N4).
    #[must_use]
    pub fn proposal_line(&self) -> Option<Said> {
        self.front_named()
            .map(|h| Said::naming(UiText::ProposalAs, h))
    }

    /// The app bar's subtitle of Contacts, a contact, Trust and Peers
    /// (N6-N8): the identity in front's name.
    #[must_use]
    pub fn subtitle(&self) -> Option<String> {
        self.front_named().map(|h| h.name().into_owned())
    }

    /// `IdentityNotInFront` under an identity's page's app bar, when
    /// `page` is not the identity in front.
    #[must_use]
    pub fn not_in_front_line(&self, page: &IdentityKey) -> Option<Said> {
        let front = self.front_named()?;
        let page = self.named(page)?;
        // Both identities named, each in its twin form where the names
        // are the same (identities §6.1): a replacement's new identity
        // takes the old one's name.
        (front.key != page.key).then(|| {
            Said::of(UiText::IdentityNotInFront)
                .with(
                    "front",
                    named_beside(&front.name(), &front.key, &page.name()),
                )
                .with(
                    "identity",
                    named_beside(&page.name(), &page.key, &front.name()),
                )
        })
    }

    /// Whether Add opens the form: below [`IDENTITY_CAP`] endpoints of the
    /// profile, identities and routes counted together, as the newest
    /// endpoint list counts them (cards §5.1, "At the bound";
    /// `add_opens_nothing_at_the_profiles_bound_whatever_the_number_held`);
    /// before a list answered, the identities held are the count
    /// (`before_a_list_answered_the_held_count_is_the_bound`).
    #[must_use]
    pub fn can_add(&self) -> bool {
        let count = self
            .change
            .profile
            .as_ref()
            .map_or(self.held.len(), |p| p.endpoints.len());
        count < IDENTITY_CAP
    }

    /// The endpoint list answered: the profile's endpoints, which of them
    /// are on, and its default. The identities held are told apart, by
    /// [`Self::held_changed`], from the same list.
    ///
    /// # Errors
    ///
    /// A list longer than [`IDENTITY_CAP`], or naming an endpoint twice,
    /// is refused and the newest one kept.
    pub fn profile_told(&mut self, facts: ProfileFacts) -> Result<(), HeldProblem> {
        if facts.endpoints.len() > IDENTITY_CAP {
            return Err(HeldProblem::OverBound);
        }
        let all = &facts.endpoints;
        if all
            .iter()
            .enumerate()
            .any(|(i, e)| all[..i].iter().any(|o| o.key == e.key))
        {
            return Err(HeldProblem::DuplicateKey);
        }
        // An Undo whose endpoint this list does not hold turned on is
        // withdrawn: it would make a default that is off or gone (cards
        // §5.2; `undo_is_withdrawn_when_the_previous_default_is_removed`).
        let withdrawn = self.change.undo.as_ref().is_some_and(|u| {
            u.previous()
                .is_some_and(|p| !facts.endpoints.iter().any(|e| e.key == p.key && e.on))
        });
        self.change.profile = Some(facts);
        if withdrawn {
            self.withdraw_undo();
        }
        Ok(())
    }

    /// Whether the newest endpoint list names `h` turned off: never before
    /// a list answered (`turn_on_is_offered_on_any_identity_that_is_off`),
    /// nor for an identity the list does not name
    /// (`an_identity_the_list_does_not_name_is_not_listed_off`).
    fn listed_off(&self, h: &HeldIdentity) -> bool {
        self.change
            .profile
            .as_ref()
            .is_some_and(|p| p.endpoints.iter().any(|e| e.key == h.key && !e.on))
    }

    /// What `h` is shown as: [`IdentityState::Unavailable`] while the
    /// newest endpoint list names it off, whatever its session says, so
    /// an identity turned off is listed as off and its composer says it
    /// cannot send from the list's answer on, not from its session's
    /// refusal later (cards §5.7.6;
    /// `an_identity_that_is_off_is_listed_as_off_and_cannot_send`); a
    /// partly removed one stays so.
    fn shown_state(&self, h: &HeldIdentity) -> IdentityState {
        if h.state != IdentityState::PartlyRemoved && self.listed_off(h) {
            IdentityState::Unavailable
        } else {
            h.state
        }
    }

    /// Whether the identity in front is the first, which the
    /// configuration's channels are joined for; with none named, the one
    /// identity a root that names none speaks as.
    pub(crate) fn front_is_first(&self) -> bool {
        self.front_held().is_none_or(|h| h.is_first)
    }

    /// The identity in front's name, isolated, with two or more held: what
    /// an `As` text names (identities §4).
    pub(crate) fn front_shown_name(&self) -> Option<String> {
        self.front_named().map(|h| isolated(&h.name()))
    }

    /// Whether the identity in front is one the newest endpoint list names
    /// off, with two or more held: its session's refusal is then no
    /// notice of its own, since its rows and its composer say it is off
    /// and Try again cannot lease it (cards §5.7.6;
    /// `an_identity_in_front_that_is_off_shows_no_session_refusal`). With
    /// one identity held, which the app's acts never turn off, the
    /// refusal is the start-up refusal ADR-0061 d. 7 asks for.
    #[must_use]
    pub fn front_is_off(&self) -> bool {
        self.shows_identity()
            && self
                .front_held()
                .is_some_and(|h| h.state != IdentityState::PartlyRemoved && self.listed_off(h))
    }

    /// Whether `h` is turned on: never a partly removed identity, which
    /// cannot send or receive; by the newest list, which must name it on;
    /// and every other identity before a list answered.
    fn is_on(&self, h: &HeldIdentity) -> bool {
        h.state != IdentityState::PartlyRemoved
            && self
                .change
                .profile
                .as_ref()
                .is_none_or(|p| p.endpoints.iter().any(|e| e.key == h.key && e.on))
    }

    /// Whether Remove is offered on `key` by what is held: absent on the
    /// first identity and on the default (plan §30's exit gate), and where
    /// removing it would leave no identity turned on (cards §5.2's second
    /// rule;
    /// `remove_is_not_offered_where_it_would_leave_no_identity_on`); a
    /// partly removed identity's own Remove is offered whatever else is
    /// on. What a page draws is [`Self::overflow`], which also asks that
    /// the root changes identities.
    #[must_use]
    pub fn can_remove(&self, key: &IdentityKey) -> bool {
        self.get(key).is_some_and(|h| {
            !h.is_first
                && !h.is_default
                && (h.state == IdentityState::PartlyRemoved
                    || self.held.iter().any(|o| o.key != h.key && self.is_on(o)))
        })
    }

    /// Whether no identity held is the profile's default: none is, or the
    /// default is a route that is no identity (cards §5.2, "A default
    /// that is no identity").
    fn no_default(&self) -> bool {
        !self.held.iter().any(|h| h.is_default)
    }

    /// `IdentityNoDefault`'s one-identity form under the card's fields,
    /// with one identity held on a root that changes identities, while it
    /// is not the default (cards §5.2;
    /// `the_no_default_line_shows_above_the_rows_and_in_its_one_identity_form`).
    /// With two or more held, Your identities says it
    /// ([`IdentitiesPage::no_default`]).
    #[must_use]
    pub fn editor_no_default(&self) -> Option<UiText> {
        (self.changes && self.held.len() == 1 && self.no_default())
            .then_some(UiText::IdentityNoDefaultOne)
    }

    /// `IdentityDefaultNeedsOn` on the page of an identity that is turned
    /// off, on a root that changes identities: never a partly removed
    /// one's, whose page is Remove alone, nor an unfinished first
    /// identity's, whose "turn it on first" would point to a Turn on the
    /// page does not offer (identity-key §5.3;
    /// `an_unfinished_first_identity_is_offered_no_turn_on`).
    fn needs_on_line(&self, h: &HeldIdentity) -> Option<UiText> {
        (self.changes
            && self.shows_identity()
            && h.state != IdentityState::PartlyRemoved
            && !h.is_default
            && !self.is_on(h)
            && !self.first_unfinished(h))
        .then_some(UiText::IdentityDefaultNeedsOn)
    }
}

/// A row's `KeyStateRow` line: on every identity whose own key cannot be
/// used, whatever its kind (design/2026-10-24-identity-key.md section
/// 4.2; `every_kind_of_unusable_key_reads_key_state_row_on_its_row_alone`),
/// except a partly removed one, whose `IdentityPartlyRemoved` takes its
/// place for the span design/2026-11-04-identities.md section 7 gives it:
/// its key is always gone, Remove's key step coming before its rows'
/// delete, so the line would be a second reason for the same outcome
/// (`a_partly_removed_row_reads_no_key_line`; identities acceptance 13).
/// Outside the span -- a Remove stopped before the rows' delete, or after
/// the process that held it ends -- the state is not `PartlyRemoved`, and
/// the missing key reads `KeyStateRow` like any other.
fn key_line(h: &HeldIdentity) -> Option<UiText> {
    (h.key_problem.is_some() && h.state != IdentityState::PartlyRemoved)
        .then_some(UiText::KeyStateRow)
}

const fn try_again(state: IdentityState) -> Option<TryAgainControl> {
    match state {
        IdentityState::NotHidden => Some(TryAgainControl {
            text: UiText::TryAgain,
            enabled: true,
            progress: false,
        }),
        IdentityState::Starting {
            after_try_again: true,
        } => Some(TryAgainControl {
            text: UiText::TryAgain,
            enabled: false,
            progress: true,
        }),
        IdentityState::Starting {
            after_try_again: false,
        }
        | IdentityState::Ready
        | IdentityState::Unavailable
        | IdentityState::PartlyRemoved => None,
    }
}

#[cfg(test)]
mod tests {
    use interweave_test_support::endpoint_keys::endpoint_id;

    use super::*;

    /// The one place a test key is made: the derived `EndpointId` the root
    /// would hand over, of the tag's deterministic test key.
    fn key(tag: &str) -> IdentityKey {
        IdentityKey::new(endpoint_id(tag).as_str())
    }

    fn ident(tag: &str) -> HeldIdentity {
        HeldIdentity {
            key: key(tag),
            card_name: Some(format!("Name {tag}")),
            card_saved: true,
            alias: format!("alias-{tag}"),
            state: IdentityState::Ready,
            is_first: false,
            is_default: false,
            unread: 0,
            not_sent: false,
            key_problem: None,
        }
    }

    /// `human` first and default, then the others as given.
    fn holding(tags: &[&str]) -> Vec<HeldIdentity> {
        tags.iter()
            .enumerate()
            .map(|(i, t)| HeldIdentity {
                is_first: i == 0,
                is_default: i == 0,
                ..ident(t)
            })
            .collect()
    }

    fn model(tags: &[&str]) -> Identities {
        let mut m = Identities::new();
        m.held_changed(holding(tags)).ok();
        m.start(None);
        m
    }

    fn switched(outcome: FrontOutcome) -> Switched {
        match outcome {
            FrontOutcome::Switched(s) => s,
            other => panic!("not switched: {other:?}"),
        }
    }

    fn name(tag: &str) -> String {
        isolated(&format!("Name {tag}"))
    }

    #[test]
    fn a_key_is_shown_by_its_last_eight_characters() {
        let id = endpoint_id("a").as_str().to_owned();
        assert_eq!(id.len(), 52, "the premise: a derived id");
        assert_eq!(
            key("a").short(),
            format!("…{}", &id[id.len() - 8..]),
            "a derived id, by its last eight characters"
        );
        assert_eq!(IdentityKey::new("abc").short(), "…abc");
        assert_eq!(IdentityKey::new("abcdefgh").short(), "…abcdefgh");
        // By character, so a key in any script cuts between characters.
        assert_eq!(IdentityKey::new("xxéééééééé").short(), "…éééééééé");
        assert_eq!(
            IdentityKey::new("x y").as_str(),
            "x y",
            "taken as handed over"
        );
    }

    /// Contact-cards §5.3, the sub-bullet on the identity in front leaving
    /// while a replacement's switch waits, the identities' part: after
    /// `KeyReplaced`, `ConfirmIdentityRemoved` names the identity that
    /// left -- as the list that dropped it recorded it, however many
    /// identities remain, never `ConfirmIdentityRemovedSwitched` -- and
    /// focus stays on `KeyReplaced`; the `left` told for it after lands
    /// nothing more. With no record of it (the start after a stop), the
    /// name given names it.
    ///
    /// Mutations (as run): the departed record kept -- fails on "left
    /// lands nothing more"; the given name over the recorded one -- fails
    /// on "as the list recorded it".
    #[test]
    fn an_identity_that_left_with_a_replacements_switch_is_named_once_after_key_replaced() {
        let mut m = model(&["human", "team", "new"]);
        m.start(Some(key("team")));
        m.held_changed(holding(&["human", "new"]))
            .expect("two held");
        m.replaced(&key("new"), &key("work"), "Work".to_owned());
        m.removed_beside_replaced(&key("team"), "given");
        let said = || {
            Some((
                UiText::ConfirmIdentityRemoved,
                vec![("identity", name("team"))],
            ))
        };
        let shown = |m: &Identities| m.change_snackbar().map(|(_, s)| (s.text, s.values.clone()));
        assert_eq!(shown(&m), said(), "as the list recorded it");
        assert_eq!(
            m.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::KeyReplaced)
        );
        m.left(&key("team"));
        assert_eq!(shown(&m), said(), "left lands nothing more");
        assert_eq!(
            m.focus_request().map(|(_, f)| f),
            Some(IdentityFocus::KeyReplaced),
            "no focus taken"
        );

        let mut m = model(&["human", "new"]);
        m.replaced(&key("new"), &key("work"), "Work".to_owned());
        m.removed_beside_replaced(&key("team"), "Team");
        assert_eq!(
            shown(&m),
            Some((
                UiText::ConfirmIdentityRemoved,
                vec![("identity", isolated("Team"))]
            ))
        );
    }

    #[test]
    fn a_name_is_the_cards_else_the_alias() {
        let mut h = ident("a");
        assert_eq!(h.name(), "Name a");
        h.card_name = None;
        assert_eq!(h.name(), "alias-a");
        h.card_name = Some(String::new());
        assert_eq!(h.name(), "alias-a");
    }

    /// Identities §6.1, "Two of the person's identities with the same
    /// name in one line": a name beside the same name by cards §5.4.1's
    /// rule -- equal, another case, a lookalike -- is `IdentityNameTwin`,
    /// the isolated name then the identity's short `EndpointId` isolated
    /// left to right, the text its row's second line shows; beside a
    /// different name, or none, the isolated name alone. Mutations:
    /// `named_beside` comparing names exactly -- no twin for "ian" or
    /// "Βob"; the `{short}` not isolated.
    #[test]
    fn a_lookalike_pair_is_named_with_short_ids_and_a_differing_pair_alone() {
        let k = key("a");
        for (name, beside) in [("Ada", "Ada"), ("Ian", "ian"), ("\u{392}ob", "Bob")] {
            assert_eq!(
                named_beside(name, &k, beside),
                format!("\u{2068}{name}\u{2069} (\u{2066}{}\u{2069})", k.short()),
                "{name:?} beside {beside:?}"
            );
        }
        assert_eq!(
            Said::of(UiText::IdentityNameTwin)
                .with("name", "N".to_owned())
                .with("short", "S".to_owned())
                .english(),
            "N (S)"
        );
        assert_eq!(named_beside("Ada", &k, "Bea"), isolated("Ada"));
        assert_eq!(
            named_beside("Ada", &k, ""),
            isolated("Ada"),
            "no other name"
        );
    }

    /// Cards §10's `IdentityNotInFront` and acceptance 48 (a): with the
    /// identity in front and the page's identity of one name, the line
    /// names each as `IdentityNameTwin` with its own short `EndpointId`;
    /// once one is renamed, the line drawn again names each alone.
    /// Mutation: `not_in_front_line` naming both by the name alone.
    #[test]
    fn not_in_front_names_two_identities_of_one_name_each_with_its_short_id() {
        let mut held = holding(&["a", "b"]);
        for h in &mut held {
            h.card_name = Some("Ada".to_owned());
        }
        let mut m = Identities::new();
        m.held_changed(held.clone()).unwrap();
        m.start(Some(key("b")));
        let twin = |t: &str| format!("\u{2068}Ada\u{2069} (\u{2066}{}\u{2069})", key(t).short());
        assert_eq!(
            m.not_in_front_line(&key("a")).map(|s| s.english()),
            Some(format!(
                "You are using {}. What you change on this page applies to {}.",
                twin("b"),
                twin("a")
            ))
        );
        held[1].card_name = Some("Bea".to_owned());
        m.held_changed(held).unwrap();
        assert_eq!(
            m.not_in_front_line(&key("a")).map(|s| s.values),
            Some(vec![
                ("front", isolated("Bea")),
                ("identity", isolated("Ada"))
            ])
        );
    }

    /// With neither a card name nor an alias -- a first identity authored
    /// without one -- the name is the short key, nothing invented.
    /// Mutation: `name` answering the empty alias -- the name is empty.
    #[test]
    fn with_no_card_name_and_no_alias_the_name_is_the_short_key() {
        let mut h = ident("a");
        h.card_name = None;
        h.alias = String::new();
        assert_eq!(h.name(), h.key.short());
        h.card_name = Some(String::new());
        assert_eq!(h.name(), h.key.short());
        h.card_name = Some("Name a".to_owned());
        assert_eq!(h.name(), "Name a", "a card name before the key");
    }

    #[test]
    fn with_one_held_nothing_names_an_identity() {
        let mut m = model(&["a"]);
        let a = key("a");
        assert!(!m.shows_identity());
        assert_eq!(m.switch_view(), None);
        assert_eq!(m.switcher(), None);
        assert_eq!(m.badge(), None);
        assert_eq!(m.new_conversation_line(), None);
        assert_eq!(m.share_card_line(), None);
        assert_eq!(m.proposal_line(), None);
        assert_eq!(m.subtitle(), None);
        assert_eq!(m.not_in_front_line(&a), None);
        assert_eq!(m.id_label(&a), None);
        assert_eq!(m.notification_subtext(&a), None);
        assert_eq!(
            m.composer(&a),
            Some(ComposerLine {
                line: None,
                send: SendControl::Enabled { name: None },
                try_again: None,
            })
        );
        let mut held = holding(&["a"]);
        held[0].state = IdentityState::Starting {
            after_try_again: false,
        };
        m.held_changed(held.clone()).ok();
        let line = m.composer(&a).and_then(|c| c.line);
        assert_eq!(line, Some(Said::of(UiText::IdentityStartingOne)));
        held[0].state = IdentityState::NotHidden;
        m.held_changed(held.clone()).ok();
        let c = m.composer(&a);
        assert_eq!(
            c.clone().and_then(|c| c.line),
            Some(Said::of(UiText::IdentityNotHiddenOne))
        );
        assert!(c.is_some_and(|c| c.try_again.is_some_and(|t| t.enabled)));
        held[0].state = IdentityState::Unavailable;
        m.held_changed(held).ok();
        assert_eq!(
            m.composer(&a),
            Some(ComposerLine {
                line: None,
                send: SendControl::Disabled {
                    name: None,
                    reason: None
                },
                try_again: None,
            })
        );
        // The control: the same with two held names it.
        let two = model(&["a", "b"]);
        assert!(two.shows_identity() && two.switch_view().is_some() && two.subtitle().is_some());
    }

    #[test]
    fn a_second_identity_added_switches_nothing() {
        let mut m = model(&["a"]);
        let change = m.held_changed(holding(&["a", "b"]));
        assert_eq!(change, Ok(HeldChange::default()));
        assert_eq!(m.front(), Some(&key("a")));
        assert!(m.shows_identity());
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn the_front_gone_brings_the_default_in_front() {
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("c"), false));
        let mut held = holding(&["a", "b"]);
        held[0].is_default = false;
        held[1].is_default = true;
        let change = m.held_changed(held);
        assert_eq!(change.map(|c| c.came_in_front), Ok(Some(key("b"))));
        assert_eq!(m.front(), Some(&key("b")));
        // Not a switch: no snackbar of the switch is up, and Switch back
        // has no target, though `a` is still held.
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn the_front_gone_to_the_old_previous_closes_the_switch_snackbar() {
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("c"), false));
        assert_eq!(m.previous(), Some(&key("a")));
        assert!(m.switch_snackbar().is_some());
        // `a`, the default and Switch back's target, comes in front.
        let change = m.held_changed(holding(&["a", "b"]));
        assert_eq!(change.map(|c| c.came_in_front), Ok(Some(key("a"))));
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn the_front_still_held_stays_whatever_the_default() {
        let mut m = model(&["a", "b"]);
        switched(m.switch(&key("b"), false));
        let change = m.held_changed(holding(&["a", "b", "c"]));
        assert_eq!(change, Ok(HeldChange::default()));
        assert_eq!(m.front(), Some(&key("b")));
    }

    #[test]
    fn with_no_default_the_first_identity_comes_in_front() {
        let mut m = Identities::new();
        let mut held = holding(&["a", "b"]);
        held[0].is_default = false;
        m.held_changed(held).ok();
        assert_eq!(m.start(None), Some(&key("a")));
    }

    #[test]
    fn the_app_starts_with_the_last_in_front_if_held_else_the_default() {
        let mut m = model(&["a", "b"]);
        assert_eq!(m.start(Some(key("b"))), Some(&key("b")));
        assert_eq!(m.start(Some(key("gone"))), Some(&key("a")));
        assert_eq!(m.start(None), Some(&key("a")));
    }

    #[test]
    fn more_than_the_bound_is_refused_and_add_stops_at_it() {
        let tags: Vec<String> = (0..=IDENTITY_CAP).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = tags.iter().map(String::as_str).collect();
        let mut m = model(&["a", "b"]);
        assert_eq!(m.held_changed(holding(&refs)), Err(HeldProblem::OverBound));
        assert_eq!(m.held().len(), 2, "what it held is kept");
        assert!(m.can_add());
        assert!(m.held_changed(holding(&refs[..IDENTITY_CAP])).is_ok());
        assert_eq!(m.held().len(), IDENTITY_CAP);
        assert!(!m.can_add());
        assert!(m.held_changed(holding(&refs[..IDENTITY_CAP - 1])).is_ok());
        assert!(m.can_add());
    }

    #[test]
    fn a_key_held_twice_is_refused() {
        let mut m = model(&["a", "b"]);
        assert_eq!(
            m.held_changed(holding(&["a", "c", "a"])),
            Err(HeldProblem::DuplicateKey)
        );
        assert_eq!(m.held().len(), 2);
    }

    #[test]
    fn choosing_the_row_in_front_changes_nothing() {
        let mut m = model(&["a", "b"]);
        assert_eq!(m.switch(&key("a"), false), FrontOutcome::Unchanged);
        assert_eq!(m.switch(&key("a"), true), FrontOutcome::Unchanged);
        assert_eq!(m.switch(&key("gone"), false), FrontOutcome::Unchanged);
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn a_switch_names_the_new_identity_and_focuses_the_switch() {
        let mut m = model(&["a", "b"]);
        let s = switched(m.switch(&key("b"), false));
        assert_eq!(s.to, key("b"));
        assert_eq!(s.previous, key("a"));
        assert!(s.focus_switch && !s.from_notification);
        assert_eq!(s.snackbar.action, UiText::SwitchBack);
        assert_eq!(
            s.snackbar.said.english(),
            format!("You are now using {}", name("b"))
        );
        assert_eq!(m.front(), Some(&key("b")));
        assert_eq!(m.previous(), Some(&key("a")));
    }

    #[test]
    fn switch_back_returns_by_the_same_rule() {
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("c"), false));
        let s = switched(m.switch_back(false));
        assert_eq!((s.to, s.previous), (key("a"), key("c")));
        let s = switched(m.switch_back(false));
        assert_eq!(s.to, key("c"));
        assert_eq!(m.switch_back(true), FrontOutcome::AskDiscard);
        assert_eq!(m.front(), Some(&key("c")));
        assert_eq!(
            Identities::new().switch_back(false),
            FrontOutcome::Unchanged
        );
    }

    #[test]
    fn an_unsaved_edit_asks_first_and_cancel_leaves_everything() {
        let mut m = model(&["a", "b"]);
        assert_eq!(m.switch(&key("b"), true), FrontOutcome::AskDiscard);
        assert_eq!(
            m.front(),
            Some(&key("a")),
            "nothing switched before the answer"
        );
        m.discard_cancelled();
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(m.previous(), None);
        assert_eq!(
            m.discard_confirmed(0),
            FrontOutcome::Unchanged,
            "nothing held"
        );
        assert_eq!(m.switch(&key("b"), true), FrontOutcome::AskDiscard);
        let s = switched(m.discard_confirmed(0));
        assert_eq!(s.to, key("b"));
        assert_eq!(m.front(), Some(&key("b")));
    }

    /// The dialog's answers as acts, for a view that asks through the
    /// identities' intents: a choice over an unsaved edit is held and
    /// asked (`discard_asked`); Continue editing drops it, nothing
    /// switched; Close without saving carries it on. Mutations: either
    /// arm a no-op -- the switch never comes, or stays asked.
    #[test]
    fn the_dialogs_answers_as_acts_carry_on_or_drop_a_held_switch() {
        let mut m = model(&["a", "b"]);
        assert!(!m.discard_asked());
        m.act(IdentityIntent::OpenSwitcher, true);
        assert_eq!(
            m.act(IdentityIntent::Choose(key("b")), true),
            FrontOutcome::AskDiscard
        );
        assert!(m.discard_asked(), "asked");
        assert!(!m.switcher_open(), "the switcher closed under the dialog");
        assert_eq!(
            m.act(IdentityIntent::KeepEditing, false),
            FrontOutcome::Unchanged
        );
        assert!(!m.discard_asked());
        assert_eq!(m.front(), Some(&key("a")), "nothing switched");
        assert_eq!(
            m.act(IdentityIntent::DiscardChanges, false),
            FrontOutcome::Unchanged,
            "nothing held"
        );

        m.act(IdentityIntent::OpenSwitcher, true);
        m.act(IdentityIntent::Choose(key("b")), true);
        let s = switched(m.act(IdentityIntent::DiscardChanges, false));
        assert_eq!((s.to, s.previous), (key("b"), key("a")));
        assert!(!m.discard_asked());
        assert_eq!(m.front(), Some(&key("b")));
    }

    /// Close without saving as an act carries on a held switch only: a
    /// held notification opening stays held, still asked, for
    /// `discard_confirmed(now)`, which carries it on at the time it is
    /// given. Mutation: the act carrying on whatever is held -- the
    /// opening starts with no time.
    #[test]
    fn close_without_saving_carries_on_a_held_switch_and_leaves_a_held_opening() {
        let mut m = model(&["a", "b"]);
        assert_eq!(
            m.open_notification(NotificationOpened::Identity(key("b")), true, 5),
            FrontOutcome::AskDiscard
        );
        assert_eq!(
            m.act(IdentityIntent::DiscardChanges, false),
            FrontOutcome::Unchanged
        );
        assert!(m.discard_asked(), "still held");
        assert_eq!(m.front(), Some(&key("a")));
        assert!(matches!(m.discard_confirmed(7), FrontOutcome::Opening(_)));
        assert!(!m.discard_asked());
    }

    /// A held switch outlives neither what it was held for nor the edit
    /// that held it: its target no longer held, the page holding the
    /// change closed with its identity, the identity in front gone, or a
    /// switch made meanwhile -- each drops it, so no later switch is held
    /// for a dialog no one opens. Mutations: `held_changed` keeping it in
    /// any of the three cases, or `switch_now` keeping it -- still asked.
    #[test]
    fn a_held_switch_goes_with_its_target_its_page_its_front_or_a_switch() {
        let ask = |m: &mut Identities, to: &str| {
            m.act(IdentityIntent::OpenSwitcher, true);
            assert_eq!(
                m.act(IdentityIntent::Choose(key(to)), true),
                FrontOutcome::AskDiscard
            );
        };
        let mut m = model(&["a", "b", "c"]);
        ask(&mut m, "b");
        m.held_changed(holding(&["a", "c"])).expect("b gone");
        assert!(!m.discard_asked(), "its target gone");

        let mut m = model(&["a", "b", "c"]);
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        ask(&mut m, "c");
        m.held_changed(holding(&["a", "c"])).expect("b gone");
        assert_eq!(m.identity_page(), None);
        assert!(!m.discard_asked(), "the page holding the change gone");

        let mut m = model(&["a", "b", "c"]);
        ask(&mut m, "c");
        m.held_changed(holding(&["b", "c"])).expect("a gone");
        assert_eq!(m.front(), Some(&key("b")));
        assert!(!m.discard_asked(), "the front gone");

        let mut m = model(&["a", "b", "c"]);
        ask(&mut m, "c");
        m.held_changed(holding(&["a", "b", "c", "d"]))
            .expect("one more");
        assert!(m.discard_asked(), "control: an arrival changes nothing");
        m.act(IdentityIntent::OpenSwitcher, false);
        switched(m.act(IdentityIntent::Choose(key("b")), false));
        assert!(!m.discard_asked(), "a switch made");
    }

    #[test]
    fn a_switch_closes_every_pane_of_one_identity() {
        let stays: Vec<Pane> = Pane::ALL
            .iter()
            .copied()
            .filter(|p| !p.closes_on_switch())
            .collect();
        assert_eq!(stays, [Pane::YourIdentities]);
        assert!(Pane::Trust.closes_on_switch() && Pane::Peers.closes_on_switch());
    }

    #[test]
    fn the_badge_counts_the_others_and_names_nothing() {
        let mut held = holding(&["a", "b", "c"]);
        held[0].unread = 100;
        held[0].not_sent = true;
        held[1].unread = 2;
        held[2].unread = 3;
        let mut m = Identities::new();
        m.held_changed(held.clone()).ok();
        m.start(None);
        assert_eq!(
            m.badge(),
            Some(Badge {
                unread: 5,
                not_sent: false
            }),
            "the one in front's are not counted"
        );
        let v = m.switch_view();
        let accessible: Vec<String> = v
            .iter()
            .flat_map(|v| v.accessible.iter().map(Said::english))
            .collect();
        assert_eq!(
            accessible,
            [
                format!("Identity: {}. Switch identity", name("a")),
                "5 unread messages in your other identities".to_owned(),
            ]
        );
        for said in v.iter().flat_map(|v| v.accessible.iter().skip(1)) {
            assert!(said.values.iter().all(|(n, _)| *n == "n"), "names nothing");
        }
        // Nothing unread there but a message not sent: a dot, no count.
        held[1].unread = 0;
        held[2].unread = 0;
        held[2].not_sent = true;
        m.held_changed(held.clone()).ok();
        let v = m.switch_view();
        assert_eq!(
            v.as_ref().and_then(|v| v.badge),
            Some(Badge {
                unread: 0,
                not_sent: true
            })
        );
        assert_eq!(
            v.map(|v| v
                .accessible
                .iter()
                .skip(1)
                .map(|s| s.text)
                .collect::<Vec<_>>()),
            Some(vec![UiText::IdentityOthersNotSentInOthers])
        );
        // Both: the count and both strings.
        held[1].unread = 1;
        m.held_changed(held.clone()).ok();
        assert_eq!(
            m.switch_view().map(|v| v
                .accessible
                .iter()
                .skip(1)
                .map(|s| s.text)
                .collect::<Vec<_>>()),
            Some(vec![
                UiText::IdentityOthersUnreadOneInOthers,
                UiText::IdentityOthersNotSentInOthers
            ])
        );
        // Nothing there: no badge.
        held[1].unread = 0;
        held[2].not_sent = false;
        m.held_changed(held).ok();
        assert_eq!(m.badge(), None);
        assert_eq!(m.switch_view().map(|v| v.accessible.len()), Some(1));
    }

    #[test]
    fn the_badge_text_takes_one_other_identitys_form_with_two_held() {
        let mut held = holding(&["a", "b"]);
        held[1].unread = 1;
        let mut m = Identities::new();
        m.held_changed(held.clone()).ok();
        m.start(None);
        let texts = |m: &Identities| m.switch_view().map(|v| v.accessible[1].text);
        assert_eq!(texts(&m), Some(UiText::IdentityOthersUnreadOneInOther));
        held[1].unread = 4;
        m.held_changed(held.clone()).ok();
        assert_eq!(texts(&m), Some(UiText::IdentityOthersUnreadInOther));
        assert_eq!(
            m.switch_view().map(|v| v.accessible[1].english()),
            Some("4 unread messages in your other identity".to_owned())
        );
        // A message of the one other identity not sent is said in the
        // same form, never as "another" identity.
        held[1].unread = 0;
        held[1].not_sent = true;
        m.held_changed(held).ok();
        assert_eq!(texts(&m), Some(UiText::IdentityOthersNotSentInOther));
    }

    #[test]
    fn the_badge_sum_saturates() {
        let mut held = holding(&["a", "b", "c"]);
        held[1].unread = u32::MAX;
        held[2].unread = 9;
        let mut m = Identities::new();
        m.held_changed(held).ok();
        m.start(None);
        assert_eq!(m.badge().map(|b| b.unread), Some(u32::MAX));
    }

    #[test]
    fn the_switcher_lists_every_identity_with_the_one_in_front_chosen() {
        let mut held = holding(&["a", "b"]);
        held[1].unread = 1;
        held[1].not_sent = true;
        held[1].card_name = None;
        held[1].state = IdentityState::NotHidden;
        let mut m = Identities::new();
        m.held_changed(held).ok();
        m.start(None);
        let s = m.switcher();
        assert_eq!(
            s.as_ref().map(|s| s.title),
            Some(UiText::IdentitySwitchTitle)
        );
        assert_eq!(
            s.as_ref().map(|s| s.identities),
            Some(UiText::IdentitiesTitle)
        );
        let rows = s.map(|s| s.rows).unwrap_or_default();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].chosen && !rows[1].chosen);
        assert_eq!(rows[0].unread_said, None);
        assert_eq!(rows[0].not_sent, None);
        assert_eq!(rows[0].state, None);
        let b = &rows[1];
        assert_eq!(b.name, "alias-b");
        assert_eq!(b.second_line, key("b").short());
        assert_eq!(
            b.second_line_label.english(),
            format!(
                "People who exchange messages with this identity see it as {}",
                key("b").short()
            )
        );
        assert_eq!(
            b.unread_said.as_ref().map(Said::english),
            Some("1 unread message".to_owned())
        );
        assert_eq!(b.not_sent, Some(UiText::IdentityNotSent));
        assert_eq!(
            b.state.as_ref().map(|s| s.text),
            Some(UiText::IdentityNotHidden)
        );
        assert!(b.try_again.is_some_and(|t| t.enabled && !t.progress));
        switched(m.switch(&key("b"), false));
        let rows = m.switcher().map(|s| s.rows).unwrap_or_default();
        assert!(!rows[0].chosen && rows[1].chosen, "the check mark moves");
    }

    #[test]
    fn the_composer_names_the_identity_or_its_state() {
        let mut held = holding(&["a", "b"]);
        let mut m = Identities::new();
        m.held_changed(held.clone()).ok();
        m.start(None);
        let a = key("a");
        let c = m.composer(&a);
        assert_eq!(
            c.as_ref().and_then(|c| c.line.as_ref()).map(Said::english),
            Some(format!("As {}", name("a")))
        );
        assert_eq!(
            c.map(|c| c.send),
            Some(SendControl::Enabled {
                name: Some(Said::naming(UiText::SendAs, &held[0]))
            })
        );
        for (state, text, retry) in [
            (
                IdentityState::Starting {
                    after_try_again: false,
                },
                UiText::IdentityStarting,
                None,
            ),
            (
                IdentityState::Starting {
                    after_try_again: true,
                },
                UiText::IdentityStarting,
                Some((false, true)),
            ),
            (
                IdentityState::NotHidden,
                UiText::IdentityNotHidden,
                Some((true, false)),
            ),
            (
                IdentityState::Unavailable,
                UiText::IdentityUnavailable,
                None,
            ),
        ] {
            held[0].state = state;
            m.held_changed(held.clone()).ok();
            let c = m.composer(&a);
            let line = c.as_ref().and_then(|c| c.line.clone());
            assert_eq!(line.as_ref().map(|l| l.text), Some(text), "{state:?}");
            assert_eq!(
                c.as_ref().map(|c| &c.send),
                Some(&SendControl::Disabled {
                    name: Some(Said::naming(UiText::SendAs, &held[0])),
                    reason: line
                }),
                "{state:?}: disabled, named as when enabled, with the line as its reason"
            );
            assert_eq!(
                c.and_then(|c| c.try_again).map(|t| (t.enabled, t.progress)),
                retry,
                "{state:?}"
            );
        }
        assert_eq!(m.composer(&key("gone")), None);
    }

    #[test]
    fn the_front_leaving_ready_disables_send() {
        let mut held = holding(&["a", "b"]);
        let mut m = Identities::new();
        m.held_changed(held.clone()).ok();
        m.start(None);
        held[1].state = IdentityState::NotHidden;
        assert_eq!(
            m.held_changed(held.clone()).map(|c| c.send_disabled),
            Ok(false),
            "another identity's state is not the front's"
        );
        held[0].state = IdentityState::Starting {
            after_try_again: false,
        };
        assert_eq!(
            m.held_changed(held.clone()).map(|c| c.send_disabled),
            Ok(true)
        );
        held[0].state = IdentityState::NotHidden;
        assert_eq!(
            m.held_changed(held).map(|c| c.send_disabled),
            Ok(false),
            "it could not send before either"
        );
    }

    #[test]
    fn each_acting_screen_names_the_identity_in_front() {
        let mut m = model(&["a", "b"]);
        switched(m.switch(&key("b"), false));
        let b = name("b");
        assert_eq!(
            m.new_conversation_line().map(|s| s.english()),
            Some(format!("You are starting this conversation as {b}."))
        );
        assert_eq!(
            m.share_card_line().map(|s| s.english()),
            Some(format!("as {b}"))
        );
        assert_eq!(
            m.proposal_line().map(|s| s.english()),
            Some(format!(
                "If you accept, the card is saved in the contacts of {b}."
            ))
        );
        assert_eq!(m.subtitle(), Some("Name b".to_owned()));
        assert_eq!(
            m.not_in_front_line(&key("a")).map(|s| s.english()),
            Some(format!(
                "You are using {b}. What you change on this page applies to {}.",
                name("a")
            ))
        );
        assert_eq!(m.not_in_front_line(&key("b")), None, "the page in front");
        assert_eq!(m.not_in_front_line(&key("gone")), None);
    }

    #[test]
    fn remove_is_absent_on_the_first_and_the_default() {
        let mut held = holding(&["a", "b", "c"]);
        held[0].is_default = false;
        held[1].is_default = true;
        let mut m = Identities::new();
        m.held_changed(held).ok();
        assert!(!m.can_remove(&key("a")), "the first");
        assert!(!m.can_remove(&key("b")), "the default");
        assert!(m.can_remove(&key("c")));
        assert!(!m.can_remove(&key("gone")));
    }

    #[test]
    fn a_notification_of_the_front_shows_its_chats_with_no_switch() {
        let mut m = model(&["a", "b"]);
        let out = m.open_notification(NotificationOpened::Identity(key("a")), false, 0);
        assert_eq!(out, FrontOutcome::ShowChats);
        assert!(!m.is_opening());
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn a_notification_over_an_unsaved_edit_asks_before_whichever_it_would_be() {
        // Of the identity in front: ShowChats once Close without saving.
        let mut m = model(&["a", "b"]);
        let front = NotificationOpened::Identity(key("a"));
        assert_eq!(
            m.open_notification(front.clone(), true, 0),
            FrontOutcome::AskDiscard
        );
        assert!(m.discard_asked());
        assert_eq!(m.discard_confirmed(7), FrontOutcome::ShowChats);
        assert!(!m.discard_asked());
        assert!(!m.is_opening());
        assert_eq!(m.previous(), None);
        // Continue editing drops it.
        m.open_notification(front, true, 0);
        m.discard_cancelled();
        assert!(!m.discard_asked());
        assert_eq!(m.discard_confirmed(8), FrontOutcome::Unchanged);
        // Of an identity not held: ShowChats once confirmed.
        let mut m = model(&["a", "b"]);
        let gone = NotificationOpened::Identity(key("gone"));
        assert_eq!(m.open_notification(gone, true, 0), FrontOutcome::AskDiscard);
        assert_eq!(m.discard_confirmed(1), FrontOutcome::ShowChats);
        // Of no one identity, with news in two held: OpenSwitcher.
        let mut m = model(&["a", "b", "c"]);
        let two = NotificationOpened::NoOneIdentity(vec![key("b"), key("c")]);
        assert_eq!(
            m.open_notification(two.clone(), true, 0),
            FrontOutcome::AskDiscard
        );
        assert!(m.discard_asked());
        assert_eq!(m.front(), Some(&key("a")), "nothing switched while asked");
        assert_eq!(m.discard_confirmed(2), FrontOutcome::OpenSwitcher);
        assert!(!m.discard_asked());
        // Of no one identity, with none held: ShowChats.
        let mut m = model(&["a", "b"]);
        let none = NotificationOpened::NoOneIdentity(vec![]);
        assert_eq!(m.open_notification(none, true, 0), FrontOutcome::AskDiscard);
        assert_eq!(m.discard_confirmed(2), FrontOutcome::ShowChats);
        // No change: none is asked (the two-with-news case, again).
        let mut m = model(&["a", "b", "c"]);
        assert_eq!(
            m.open_notification(two, false, 0),
            FrontOutcome::OpenSwitcher
        );
        assert!(!m.discard_asked());
    }

    #[test]
    fn the_transition_holds_a_second_and_until_ready() {
        let mut m = model(&["a", "b"]);
        let out = m.open_notification(NotificationOpened::Identity(key("b")), false, 1_000);
        let FrontOutcome::Opening(t) = out else {
            panic!("no transition: {out:?}");
        };
        assert_eq!(t.to, key("b"));
        assert_eq!(t.said.english(), format!("Switching to {}", name("b")));
        assert_eq!(m.front(), Some(&key("b")), "in front before anything shows");
        // Held a second, not yet ready.
        assert_eq!(m.tick(2_500), None);
        assert_eq!(m.next_change(2_500), None, "it waits on its Chats");
        // Ready, after the second: it leaves at once.
        let s = m.opening_ready(2_500);
        assert!(
            s.as_ref()
                .is_some_and(|s| s.from_notification && !s.focus_switch)
        );
        assert_eq!(s.map(|s| s.previous), Some(key("a")));
        assert!(!m.is_opening());
        // Ready before the second: held until it.
        m.open_notification(NotificationOpened::Identity(key("a")), false, 10_000);
        assert_eq!(m.opening_ready(10_200), None);
        assert_eq!(m.next_change(10_200), Some(11_000));
        assert_eq!(m.tick(10_999), None);
        let s = m.tick(11_000);
        assert_eq!(
            s.map(|s| (s.to, s.snackbar.action)),
            Some((key("a"), UiText::SwitchBack))
        );
        assert_eq!(m.tick(12_000), None, "once");
    }

    #[test]
    fn a_notification_switch_asks_about_an_unsaved_edit_first() {
        let mut m = model(&["a", "b"]);
        let out = m.open_notification(NotificationOpened::Identity(key("b")), true, 0);
        assert_eq!(out, FrontOutcome::AskDiscard);
        assert_eq!(m.front(), Some(&key("a")));
        m.discard_cancelled();
        assert!(!m.is_opening());
        assert_eq!(m.front(), Some(&key("a")));
        m.open_notification(NotificationOpened::Identity(key("b")), true, 0);
        assert!(matches!(m.discard_confirmed(5), FrontOutcome::Opening(_)));
        assert_eq!(m.front(), Some(&key("b")));
    }

    #[test]
    fn a_notification_of_no_one_identity_switches_only_to_the_one_with_news() {
        let mut m = model(&["a", "b", "c"]);
        let none = NotificationOpened::NoOneIdentity;
        assert_eq!(
            m.open_notification(none(vec![key("b"), key("c")]), false, 0),
            FrontOutcome::OpenSwitcher
        );
        assert_eq!(m.front(), Some(&key("a")), "switching nothing");
        assert_eq!(
            m.open_notification(none(vec![]), false, 0),
            FrontOutcome::ShowChats
        );
        assert_eq!(
            m.open_notification(none(vec![key("a")]), false, 0),
            FrontOutcome::ShowChats
        );
        assert!(matches!(
            m.open_notification(none(vec![key("c"), key("c"), key("gone")]), false, 0),
            FrontOutcome::Opening(t) if t.to == key("c")
        ));
    }

    #[test]
    fn a_held_change_during_the_transition_ends_it_if_its_identity_is_gone() {
        let mut m = model(&["a", "b"]);
        m.open_notification(NotificationOpened::Identity(key("b")), false, 0);
        let change = m.held_changed(holding(&["a"]));
        assert!(change.is_ok_and(|c| c.transition_left && c.came_in_front == Some(key("a"))));
        assert!(!m.is_opening());
        assert_eq!(m.opening_ready(5_000), None);
        assert_eq!(m.switch(&key("a"), false), FrontOutcome::Unchanged);
    }

    #[test]
    fn nothing_switches_while_the_transition_shows() {
        let mut m = model(&["a", "b", "c"]);
        m.open_notification(NotificationOpened::Identity(key("b")), false, 0);
        assert_eq!(m.switch(&key("c"), false), FrontOutcome::Unchanged);
        assert_eq!(m.switch_back(false), FrontOutcome::Unchanged);
        assert_eq!(m.front(), Some(&key("b")));
    }

    #[test]
    fn the_lock_screen_entry_is_one_and_names_nothing() {
        let entry = Identities::locked_entry();
        assert_eq!(entry.text, UiText::MessagesChannel);
        assert_eq!(placeholder_en::text(entry.text), "New messages");
        assert!(
            !placeholder_en::text(entry.text).contains('{'),
            "no name, no count"
        );
    }

    #[test]
    fn a_notification_names_its_identity_as_sub_text() {
        let m = model(&["a", "b"]);
        assert_eq!(m.notification_subtext(&key("b")), Some("Name b".to_owned()));
    }

    fn focus(m: &Identities) -> Option<IdentityFocus> {
        m.focus_request().map(|(_, f)| f)
    }

    #[test]
    fn the_switcher_opens_with_two_held_and_closes_to_the_switch() {
        let mut one = model(&["a"]);
        assert_eq!(
            one.act(IdentityIntent::OpenSwitcher, false),
            FrontOutcome::Unchanged
        );
        assert!(
            !one.switcher_open(),
            "one held: no switcher (ADR-0061 d. 3)"
        );
        assert_eq!(one.focus_request(), None);
        let mut none = Identities::new();
        none.act(IdentityIntent::OpenSwitcher, false);
        assert!(!none.switcher_open(), "none held");

        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        assert!(m.switcher_open());
        assert_eq!(focus(&m), Some(IdentityFocus::SwitcherTitle), "F1");
        let asked = m.focus_request().map(|(seq, _)| seq);
        m.act(IdentityIntent::CloseSwitcher, false);
        assert!(!m.switcher_open());
        assert_eq!(focus(&m), Some(IdentityFocus::Switch), "F2");
        assert_ne!(
            m.focus_request().map(|(seq, _)| seq),
            asked,
            "a new request"
        );
        assert_eq!(m.front(), Some(&key("a")), "nothing changed");
        assert_eq!(m.previous(), None);
        assert_eq!(m.switch_snackbar(), None);
        // Closing what is not open asks nothing.
        let asked = m.focus_request();
        m.act(IdentityIntent::CloseSwitcher, false);
        assert_eq!(m.focus_request(), asked);
    }

    #[test]
    fn choosing_another_row_switches_shows_its_snackbar_and_focuses_the_switch() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        let s = switched(m.act(IdentityIntent::Choose(key("b")), false));
        assert_eq!(s.to, key("b"));
        assert!(!m.switcher_open(), "closed by the choice");
        assert_eq!(focus(&m), Some(IdentityFocus::Switch), "F3");
        let shown = m.switch_snackbar().cloned();
        assert_eq!(shown.as_ref().map(|s| &s.snackbar), Some(&s.snackbar));
        assert_eq!(
            shown.map(|s| s.snackbar.said.english()),
            Some(format!("You are now using {}", name("b")))
        );
        // Switch back on it: back to a, a snackbar of its own.
        let id = m.switch_snackbar().map(|s| s.id).unwrap_or_default();
        let back = switched(m.act(IdentityIntent::SwitchBack(id), false));
        assert_eq!(back.to, key("a"));
        assert_eq!(focus(&m), Some(IdentityFocus::Switch), "F3");
        assert!(
            m.switch_snackbar().is_some_and(|s| s.id != id),
            "a new snackbar replaces the one acted on"
        );
    }

    #[test]
    fn choosing_the_chosen_row_closes_the_switcher_with_nothing_changed() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        assert_eq!(
            m.act(IdentityIntent::Choose(key("a")), false),
            FrontOutcome::Unchanged
        );
        assert!(!m.switcher_open());
        assert_eq!(focus(&m), Some(IdentityFocus::Switch), "F2");
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.previous(), None);
    }

    #[test]
    fn a_choice_is_taken_from_the_open_switcher_alone() {
        let mut m = model(&["a", "b"]);
        assert_eq!(
            m.act(IdentityIntent::Choose(key("b")), false),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(m.switch_snackbar(), None);
        // An unsaved edit asks first, and the switcher is closed meanwhile.
        m.act(IdentityIntent::OpenSwitcher, false);
        assert_eq!(
            m.act(IdentityIntent::Choose(key("b")), true),
            FrontOutcome::AskDiscard
        );
        assert!(!m.switcher_open());
        assert_eq!(m.switch_snackbar(), None, "nothing switched yet");
        switched(m.discard_confirmed(0));
        assert!(
            m.switch_snackbar().is_some(),
            "the switch's snackbar once done"
        );
    }

    #[test]
    fn switch_back_and_a_close_name_their_own_snackbar() {
        let mut m = model(&["a", "b", "c"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        switched(m.act(IdentityIntent::Choose(key("b")), false));
        let first = m.switch_snackbar().map(|s| s.id).unwrap_or_default();
        m.act(IdentityIntent::OpenSwitcher, false);
        switched(m.act(IdentityIntent::Choose(key("c")), false));
        let second = m.switch_snackbar().map(|s| s.id).unwrap_or_default();
        assert_ne!(first, second);
        assert_eq!(
            m.act(IdentityIntent::SwitchBack(first), false),
            FrontOutcome::Unchanged,
            "a replaced snackbar's Switch back"
        );
        assert_eq!(m.front(), Some(&key("c")));
        m.act(IdentityIntent::SnackbarClosed(first), false);
        assert_eq!(m.switch_snackbar().map(|s| s.id), Some(second));
        m.act(IdentityIntent::SnackbarClosed(second), false);
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(
            m.act(IdentityIntent::SwitchBack(second), false),
            FrontOutcome::Unchanged,
            "a closed snackbar's"
        );
        assert_eq!(m.front(), Some(&key("c")));
    }

    #[test]
    fn your_identities_and_try_again_switch_nothing() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        assert_eq!(
            m.act(IdentityIntent::OpenIdentities, false),
            FrontOutcome::Unchanged
        );
        assert!(!m.switcher_open());
        assert_eq!(
            m.act(IdentityIntent::TryAgain(key("b")), false),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.front(), Some(&key("a")));
        assert_eq!(m.switch_snackbar(), None);
    }

    /// Every kind of section 3's table, once each. The match has no
    /// wildcard, so a kind added to `KeyProblem` fails to compile here
    /// until it is listed.
    fn every_key_kind() -> Vec<KeyProblem> {
        let every = vec![
            KeyProblem::LostOnDevice,
            KeyProblem::BelowDevice,
            KeyProblem::OtherDevice,
            KeyProblem::NewerVersion,
            KeyProblem::Damaged,
            KeyProblem::Exposed,
            KeyProblem::DirUnsafe {
                folder: "/home/someone/.local/share/interweave/endpoint-keys".to_owned(),
            },
            KeyProblem::NotNow,
            KeyProblem::Missing,
        ];
        for kind in &every {
            match kind {
                KeyProblem::LostOnDevice
                | KeyProblem::BelowDevice
                | KeyProblem::OtherDevice
                | KeyProblem::NewerVersion
                | KeyProblem::Damaged
                | KeyProblem::Exposed
                | KeyProblem::DirUnsafe { .. }
                | KeyProblem::NotNow
                | KeyProblem::Missing => {}
            }
        }
        every
    }

    /// Identity-key section 4.2 and acceptance 3: with two identities, the
    /// row of the one whose key cannot be used reads `KeyStateRow`, of
    /// every kind, and only that row; the row of one whose key opens
    /// carries none. The row still opens the identity's page (section
    /// 4.1). Mutation: `key_line` returning `None` fails every kind; one
    /// that ignores `key_problem` fails the other row.
    #[test]
    fn every_kind_of_unusable_key_reads_key_state_row_on_its_row_alone() {
        for kind in every_key_kind() {
            let mut m = model(&["a", "b"]);
            let mut held = holding(&["a", "b"]);
            held[1].key_problem = Some(kind.clone());
            m.held_changed(held).ok();
            m.act(IdentityIntent::OpenSwitcher, false);
            m.act(IdentityIntent::OpenIdentities, false);
            let p = page(&m);
            assert_eq!(row(&p, "b").key_line, Some(UiText::KeyStateRow), "{kind:?}");
            assert_eq!(row(&p, "a").key_line, None, "{kind:?}: a key that opens");
            m.act(IdentityIntent::OpenRow(key("b")), false);
            assert!(
                m.identity_page().is_some_and(|v| v.key == key("b")),
                "{kind:?}: the row opens its page as before"
            );
        }
    }

    /// A key that opens again -- Try again, section 6 -- takes the line
    /// off the row at the list's next telling.
    #[test]
    fn a_key_that_opens_again_takes_its_line_off_the_row() {
        let mut m = model(&["a", "b"]);
        let mut held = holding(&["a", "b"]);
        held[1].key_problem = Some(KeyProblem::NotNow);
        m.held_changed(held).ok();
        m.act(IdentityIntent::OpenSwitcher, false);
        m.act(IdentityIntent::OpenIdentities, false);
        assert_eq!(row(&page(&m), "b").key_line, Some(UiText::KeyStateRow));
        m.held_changed(holding(&["a", "b"])).ok();
        assert_eq!(row(&page(&m), "b").key_line, None);
    }

    /// A partly removed identity's key is always gone (Remove's key step
    /// comes before its rows' delete), and its row reads
    /// `IdentityPartlyRemoved` alone, not `KeyStateRow` too (identities
    /// section 7, acceptance 13). Mutation:
    /// `key_line` without its `PartlyRemoved` clause fails.
    #[test]
    fn a_partly_removed_row_reads_no_key_line() {
        let mut m = model(&["a", "b"]);
        let mut held = holding(&["a", "b"]);
        held[1].key_problem = Some(KeyProblem::Missing);
        held[1].state = IdentityState::PartlyRemoved;
        m.held_changed(held).ok();
        m.act(IdentityIntent::OpenSwitcher, false);
        m.act(IdentityIntent::OpenIdentities, false);
        let p = page(&m);
        let b = row(&p, "b");
        assert_eq!(
            b.state.as_ref().map(|s| s.text),
            Some(UiText::IdentityPartlyRemoved)
        );
        assert_eq!(b.key_line, None);
    }

    #[test]
    fn going_back_to_one_closes_the_switcher_and_its_snackbar() {
        let mut m = model(&["a", "b", "c"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        switched(m.act(IdentityIntent::Choose(key("b")), false));
        m.act(IdentityIntent::OpenSwitcher, false);
        // The one Switch back returns to goes: so does its snackbar, and
        // Switch back has no target, while the front stays.
        assert_eq!(m.previous(), Some(&key("a")));
        m.held_changed(holding(&["b", "c"])).ok();
        assert!(m.switcher_open(), "two still held");
        assert_eq!(m.front(), Some(&key("b")));
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.previous(), None);
        m.held_changed(holding(&["b"])).ok();
        assert!(!m.switcher_open());
        // Held again, it does not come back open.
        m.held_changed(holding(&["b", "c"])).ok();
        assert!(!m.switcher_open());
    }

    #[test]
    fn the_transition_closes_the_switcher_and_its_switch_shows_the_snackbar_without_focus() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        let asked = m.focus_request();
        m.open_notification(NotificationOpened::Identity(key("b")), false, 0);
        assert!(!m.switcher_open());
        m.act(IdentityIntent::OpenSwitcher, false);
        assert!(!m.switcher_open(), "not over the transition");
        assert!(m.opening_ready(SWITCHING_HOLD_MS).is_some());
        assert!(m.switch_snackbar().is_some());
        assert_ne!(m.focus_request(), asked, "the Chats it opens takes focus");
        assert_eq!(
            m.focus_request().map(|(_, to)| to),
            Some(IdentityFocus::ChatsTitle),
            "on its title, not the switch"
        );
    }

    /// Cards §5.7.5, identities §9: the view has the transition, naming
    /// the identity opened as, from the open until it leaves, and not
    /// after, and nothing before. Mutations: `transition` answering
    /// `None` -- the first assert fails; answering the identity left --
    /// the name assert fails; `tick` not taking `opening` -- the last
    /// fails.
    #[test]
    fn the_transition_is_in_the_view_from_its_start_until_it_leaves() {
        let mut m = model(&["a", "b"]);
        assert_eq!(m.transition(), None, "before any open");
        m.open_notification(NotificationOpened::Identity(key("a")), false, 0);
        assert_eq!(m.transition(), None, "the front's own shows none");
        m.open_notification(NotificationOpened::Identity(key("b")), false, 10);
        let t = m.transition().expect("the transition shows");
        assert_eq!(t.to, key("b"));
        assert_eq!(t.said.english(), format!("Switching to {}", name("b")));
        assert_eq!(m.tick(10 + SWITCHING_HOLD_MS), None, "held, not ready");
        assert!(m.transition().is_some(), "still shown while not ready");
        m.opening_ready(10 + SWITCHING_HOLD_MS - 1);
        assert!(m.transition().is_some(), "still shown before its second");
        assert!(m.tick(10 + SWITCHING_HOLD_MS).is_some());
        assert_eq!(m.transition(), None, "gone once it leaves");
    }

    /// Identities §11, F18: the end of a notification's transition asks
    /// focus on Chats' title, once, and the start of it asks none.
    /// Mutations: dropping the `ask_focus` in `tick` -- the request stays
    /// as the transition's start left it; asking `Switch` -- the variant
    /// differs.
    #[test]
    fn the_transitions_end_asks_focus_on_chats_title() {
        let mut m = model(&["a", "b"]);
        let before = m.focus_request();
        m.open_notification(NotificationOpened::Identity(key("b")), false, 0);
        assert_eq!(m.focus_request(), before, "none asked as it begins");
        m.opening_ready(SWITCHING_HOLD_MS).expect("left");
        let (seq, to) = m.focus_request().expect("asked at its end");
        assert_eq!(to, IdentityFocus::ChatsTitle);
        assert_eq!(m.tick(SWITCHING_HOLD_MS + 1), None);
        assert_eq!(
            m.focus_request().map(|(s, _)| s),
            Some(seq),
            "once, not again"
        );
    }

    #[test]
    fn the_switch_keeps_three_graphemes_of_the_name() {
        let mut held = holding(&["a", "b"]);
        // "e" with a combining acute is one grapheme of two characters.
        held[0].card_name = Some("e\u{301}xyz".to_owned());
        let mut m = Identities::new();
        m.held_changed(held.clone()).ok();
        m.start(None);
        assert_eq!(
            m.switch_view().map(|v| v.least),
            Some("e\u{301}xy".to_owned())
        );
        held[0].card_name = Some("Al".to_owned());
        m.held_changed(held).ok();
        assert_eq!(m.switch_view().map(|v| v.least), Some("Al".to_owned()));
    }

    #[test]
    fn every_held_identitys_least_is_offered_whoever_is_in_front() {
        let mut held = holding(&["a", "b", "c"]);
        held[0].card_name = Some("Al".to_owned());
        held[1].card_name = Some("Wolfgang".to_owned());
        held[2].card_name = Some("e\u{301}xyz".to_owned());
        let mut m = Identities::new();
        m.held_changed(held).ok();
        m.start(None);
        let every = vec!["Al".to_owned(), "Wol".to_owned(), "e\u{301}xy".to_owned()];
        assert_eq!(m.switch_view().map(|v| v.leasts), Some(every.clone()));
        m.act(IdentityIntent::OpenSwitcher, false);
        m.act(IdentityIntent::Choose(m.held()[1].key.clone()), false);
        let after = m.switch_view().expect("two or more held");
        assert_eq!(after.least, "Wol", "the premise: another in front");
        assert_eq!(after.leasts, every, "the same, whoever is in front");
    }

    fn page(m: &Identities) -> IdentitiesPage {
        m.your_identities().expect("Your identities shown")
    }

    fn row<'a>(page: &'a IdentitiesPage, tag: &str) -> &'a IdentityRow {
        page.rows
            .iter()
            .find(|r| r.key == key(tag))
            .expect("the row")
    }

    /// F4: Your identities at the switcher's bottom closes the switcher,
    /// opens the list -- it opened nothing before (identities §6.1, U3)
    /// -- and its title takes focus; nothing switches. Mutation: the
    /// act left as it was, closing the switcher alone.
    #[test]
    fn your_identities_opens_from_the_switcher_and_focuses_its_title() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenSwitcher, false);
        assert_eq!(
            m.act(IdentityIntent::OpenIdentities, false),
            FrontOutcome::Unchanged
        );
        assert!(!m.switcher_open());
        assert!(m.identities_open());
        assert_eq!(focus(&m), Some(IdentityFocus::IdentitiesTitle));
        assert_eq!(m.front(), Some(&key("a")), "nothing switched");
        let p = page(&m);
        assert_eq!(p.title, UiText::IdentitiesTitle);
        assert_eq!(p.statement, HostText::IdentitiesShareDevice);
        assert_eq!(p.unlisted, UiText::IdentitiesUnlisted);

        assert_eq!(
            m.act(IdentityIntent::CloseIdentities, false),
            FrontOutcome::Unchanged
        );
        assert!(m.your_identities().is_none(), "closed");
    }

    /// Cards §5.1: the list is shown while two or more are held; with
    /// one, the root opens that identity's card and the list opens
    /// nothing, then or when a second identity arrives unasked. Back to
    /// one, an open list closes. Mutation: the list opened whatever is
    /// held.
    #[test]
    fn with_one_identity_there_is_no_list() {
        let mut m = model(&["a"]);
        m.act(IdentityIntent::OpenIdentities, false);
        assert!(m.your_identities().is_none());
        assert_eq!(focus(&m), None, "no title to focus");
        m.held_changed(holding(&["a", "b"])).expect("held");
        assert!(m.your_identities().is_none(), "not opened by the arrival");

        m.act(IdentityIntent::OpenIdentities, false);
        assert!(m.your_identities().is_some());
        m.held_changed(holding(&["a"])).expect("held");
        assert!(m.your_identities().is_none());
        m.held_changed(holding(&["a", "b"])).expect("held");
        assert!(m.your_identities().is_none(), "closed on the way to one");
    }

    /// Cards §5.1 and identities §6.1: each row, in the order held,
    /// reads its name -- the card's, else the alias -- its short
    /// `EndpointId` with `IdentityIdLabel`, `IdentityDefault` on the
    /// default's row alone, and the check mark with `IdentityInFront` on
    /// the identity in front alone; a row that cannot act shows its
    /// state and Try again as the switcher's does. A row opens its page
    /// and switches nothing. Mutation: every row marked in use.
    #[test]
    fn a_row_reads_its_name_its_short_id_default_and_in_use() {
        let mut m = Identities::new();
        let mut held = holding(&["a", "b", "c"]);
        held[1].card_name = None;
        held[2].state = IdentityState::NotHidden;
        m.held_changed(held).expect("held");
        m.start(Some(key("c")));
        m.act(IdentityIntent::OpenIdentities, false);
        let p = page(&m);
        let keys: Vec<_> = p.rows.iter().map(|r| r.key.clone()).collect();
        assert_eq!(keys, [key("a"), key("b"), key("c")], "the held order");

        let first = row(&p, "a");
        assert_eq!(first.name, "Name a");
        assert_eq!(first.second_line, key("a").short());
        assert_eq!(first.second_line_label.text, UiText::IdentityIdLabel);
        assert_eq!(
            first.second_line_label.values,
            [("short", key("a").short())]
        );
        assert_eq!(first.default, Some(UiText::IdentityDefault));
        assert!(!first.in_front);
        assert_eq!(first.description, None);
        assert_eq!(first.state, None);

        let second = row(&p, "b");
        assert_eq!(second.name, "alias-b", "no card: the alias");
        assert_eq!(second.default, None);
        assert!(!second.in_front);

        let third = row(&p, "c");
        assert!(third.in_front);
        assert_eq!(third.description, Some(UiText::IdentityInFront));
        assert_eq!(
            third.state.as_ref().map(|s| s.text),
            Some(UiText::IdentityNotHidden)
        );
        assert_eq!(third.try_again.map(|t| t.enabled), Some(true));
        assert_eq!(p.rows.iter().filter(|r| r.in_front).count(), 1);

        assert_eq!(
            m.act(IdentityIntent::OpenRow(key("b")), false),
            FrontOutcome::OpenPage(key("b"))
        );
        assert_eq!(m.front(), Some(&key("c")), "opening switched nothing");
        assert_eq!(
            m.act(IdentityIntent::OpenRow(key("z")), false),
            FrontOutcome::Unchanged,
            "not held"
        );
    }

    /// Android composes its roster with no add (plan §1.1, "Root can
    /// add"): Add is drawn only where the root said it can add, and is
    /// not drawn until it says so. Mutation: a root that can add by
    /// default.
    #[test]
    fn add_is_drawn_only_on_a_root_that_can_add() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenIdentities, false);
        assert_eq!(page(&m).add, None);
        assert_eq!(m.act(IdentityIntent::Add, false), FrontOutcome::Unchanged);

        m.set_adds(true);
        assert_eq!(
            page(&m).add,
            Some(AddControl {
                text: UiText::AddIdentity,
                limit: None,
                disabled: None,
            })
        );
        assert_eq!(
            m.act(IdentityIntent::Add, false),
            FrontOutcome::OpenAdd(AddFrom::Identities)
        );

        m.set_adds(false);
        assert_eq!(page(&m).add, None);
    }

    /// F8 and cards §5.1, "At the bound", before an endpoint list answered:
    /// the list counts the identities held, so with 63 held Add opens the
    /// form, and with 64 -- `IDENTITY_CAP`, the profile's bound -- it
    /// opens nothing, `IdentityLimit` stands under it and takes focus.
    /// Mutation: `<=` for `<` in `can_add`.
    #[test]
    fn at_the_bound_add_opens_nothing_and_the_limit_takes_focus() {
        let tags: Vec<String> = (0..IDENTITY_CAP).map(|n| format!("i{n}")).collect();
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        let mut m = model(&tags[..IDENTITY_CAP - 1]);
        m.set_adds(true);
        m.act(IdentityIntent::OpenIdentities, false);
        assert_eq!(page(&m).add.and_then(|a| a.limit), None);
        assert_eq!(
            m.act(IdentityIntent::Add, false),
            FrontOutcome::OpenAdd(AddFrom::Identities)
        );

        m.held_changed(holding(&tags)).expect("64 held");
        assert_eq!(
            page(&m).add.and_then(|a| a.limit),
            Some(UiText::IdentityLimit)
        );
        assert_eq!(m.act(IdentityIntent::Add, false), FrontOutcome::Unchanged);
        assert_eq!(focus(&m), Some(IdentityFocus::Limit));
    }

    /// F6 and F9, identities §6.2's last outcome: Done opens the list on
    /// the new row; with its card not saved the row is named by its
    /// alias and says `IdentityCardNotSaved` until a held list says its
    /// card saved, whatever else that list changes. A row not held yet
    /// sends focus to the title (Q-U5). The marks are as many as a
    /// profile holds. Mutation: the mark kept when the card is saved.
    #[test]
    fn a_row_whose_card_was_not_saved_says_so_until_its_card_is_saved() {
        let mut m = model(&["a", "b"]);
        let mut held = holding(&["a", "b", "c"]);
        held[2].card_name = None;
        held[2].card_saved = false;
        m.held_changed(held.clone()).expect("held");
        m.added(&key("c"), Some(AddValues::default()));
        assert_eq!(focus(&m), Some(IdentityFocus::Row));
        assert_eq!(m.focus_row(), Some(&key("c")));
        let p = page(&m);
        let c = row(&p, "c");
        assert_eq!(c.name, "alias-c");
        assert_eq!(c.card_not_saved, Some(UiText::IdentityCardNotSaved));
        assert_eq!(row(&p, "b").card_not_saved, None);

        held[2].unread = 3;
        m.held_changed(held.clone()).expect("held");
        assert_eq!(
            row(&page(&m), "c").card_not_saved,
            Some(UiText::IdentityCardNotSaved),
            "still no card"
        );
        held[2].card_name = Some("Name c".to_owned());
        held[2].card_saved = true;
        m.held_changed(held).expect("held");
        assert_eq!(row(&page(&m), "c").card_not_saved, None, "saved");

        m.added(&key("b"), None);
        assert_eq!(row(&page(&m), "b").card_not_saved, None);
        assert_eq!(focus(&m), Some(IdentityFocus::Row));
        assert_eq!(m.focus_row(), Some(&key("b")));
        m.added(&key("not-held"), None);
        assert_eq!(focus(&m), Some(IdentityFocus::IdentitiesTitle));

        for n in 0..=IDENTITY_CAP {
            m.added(&key(&format!("x{n}")), Some(AddValues::default()));
        }
        assert_eq!(m.cards_not_saved.len(), IDENTITY_CAP);
        assert!(m.kept_values(&key("x0")).is_none(), "the oldest went");
    }

    /// F9 with contact-cards §5.7.6: a row whose add-form card was not
    /// written, later saved by the person with its route label kept as
    /// the name, is a saved card -- the note goes, and its page holds the
    /// form's values no more -- though its row still shows the alias, the
    /// label being no name to show. A card read back with a name but not
    /// saved keeps the note. Mutations (as run): `held_changed` clearing
    /// the note on a non-empty `card_name` in place of `card_saved` --
    /// fails on "a name read back, not saved"; clearing it never -- fails
    /// on "the label saved as the name".
    #[test]
    fn a_card_not_saved_then_saved_with_the_label_as_its_name_drops_the_note() {
        let mut m = model(&["a", "b"]);
        let mut held = holding(&["a", "b", "c"]);
        held[2].card_name = None;
        held[2].card_saved = false;
        m.held_changed(held.clone()).expect("held");
        m.added(&key("c"), Some(AddValues::default()));
        assert_eq!(
            row(&page(&m), "c").card_not_saved,
            Some(UiText::IdentityCardNotSaved)
        );

        held[2].card_name = Some("Name c".to_owned());
        m.held_changed(held.clone()).expect("held");
        assert_eq!(
            row(&page(&m), "c").card_not_saved,
            Some(UiText::IdentityCardNotSaved),
            "a name read back, not saved"
        );

        held[2].card_name = None;
        held[2].card_saved = true;
        m.held_changed(held).expect("held");
        let p = page(&m);
        let c = row(&p, "c");
        assert_eq!(c.card_not_saved, None, "the label saved as the name");
        assert_eq!(c.name, "alias-c", "the alias still shown");
        assert!(m.kept_values(&key("c")).is_none(), "no values held");
    }

    /// With one identity held before, Done may come before the new
    /// identity is held: the list it opened shows once that identity is,
    /// a held list of one in between closing nothing (identities §6.2
    /// step 4, Q-U5). Mutation: any held list of one closing the list.
    #[test]
    fn done_before_the_new_identity_is_held_shows_the_list_when_it_is() {
        let mut m = model(&["a"]);
        m.added(&key("c"), Some(AddValues::default()));
        assert!(m.your_identities().is_none(), "one held: no list yet");
        assert_eq!(focus(&m), Some(IdentityFocus::IdentitiesTitle));
        let mut one = holding(&["a"]);
        one[0].unread = 1;
        m.held_changed(one).expect("held");
        let mut held = holding(&["a", "c"]);
        held[1].card_name = None;
        held[1].card_saved = false;
        m.held_changed(held).expect("held");
        let p = page(&m);
        assert_eq!(
            row(&p, "c").card_not_saved,
            Some(UiText::IdentityCardNotSaved)
        );
    }

    /// Cards §5.7.3 and `Pane::YourIdentities`: Your identities belongs
    /// to no identity, so a switch leaves it open and its check mark
    /// moves to the new identity in front. Mutation: a switch closing
    /// the list.
    #[test]
    fn the_list_stays_across_a_switch_and_its_check_mark_moves() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenIdentities, false);
        assert!(row(&page(&m), "a").in_front);
        assert!(!Pane::YourIdentities.closes_on_switch());

        switched(m.switch(&key("b"), false));
        let p = page(&m);
        assert!(!row(&p, "a").in_front);
        assert!(row(&p, "b").in_front);
        assert_eq!(row(&p, "b").description, Some(UiText::IdentityInFront));
    }

    fn opened_page(m: &Identities) -> IdentityPageView {
        m.identity_page().expect("an identity's page shown")
    }

    /// Cards §5.1 and identities §6.2 step 4: a row of Your identities
    /// opens that identity's page, the identity in front unchanged and
    /// nothing switched; a row chosen with the list closed opens nothing.
    /// Mutation: opening the row switches to it.
    #[test]
    fn a_row_opens_that_identitys_page_and_switches_nothing() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenIdentities, false);
        assert_eq!(
            m.act(IdentityIntent::OpenRow(key("b")), false),
            FrontOutcome::OpenPage(key("b"))
        );
        assert_eq!(m.front(), Some(&key("a")), "nothing switched");
        assert_eq!(m.previous(), None);
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(opened_page(&m).key, key("b"));

        m.act(IdentityIntent::CloseIdentities, false);
        assert_eq!(m.identity_page(), None, "the list's close closes it");
        assert_eq!(
            m.act(IdentityIntent::OpenRow(key("b")), false),
            FrontOutcome::Unchanged,
            "no list, no row to choose"
        );
        assert_eq!(m.identity_page(), None);
    }

    /// Identities §5's N10 and cards §5.7.2: the page names its identity
    /// as its subtitle and, when it is not the identity in front, says so
    /// with `IdentityNotInFront`, naming both; the page of the identity in
    /// front does not. Mutation: the line given on the front's page too.
    #[test]
    fn a_page_not_in_front_says_whose_it_is_and_the_fronts_page_does_not() {
        let mut m = model(&["a", "b"]);
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        let p = opened_page(&m);
        assert_eq!(p.subtitle, "Name b");
        let line = p.not_in_front.expect("not in front");
        assert_eq!(line.text, UiText::IdentityNotInFront);
        assert_eq!(
            line.english(),
            format!(
                "You are using {}. What you change on this page applies to {}.",
                name("a"),
                name("b")
            )
        );
        assert_eq!(p.back, UiText::BackToIdentities);

        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("a")), false);
        let p = opened_page(&m);
        assert_eq!(p.subtitle, "Name a");
        assert_eq!(p.not_in_front, None, "the front's own page");
    }

    /// Identities §6.2, "The alias" and "Its Copy": the page shows
    /// `IdentityAlias` with the alias its last characters, bare -- no
    /// isolate or punctuation after it -- and Copy, labelled `CopyAlias`,
    /// named `CopyAliasName`, putting the alias alone on the clipboard
    /// and confirmed by `AliasCopied`; an identity with no alias (a first
    /// identity authored without one) has no line. Mutation: the alias
    /// isolated as a name is.
    #[test]
    fn the_alias_line_ends_with_the_alias_and_is_absent_without_one() {
        let mut held = holding(&["a", "b"]);
        held[1].alias = "anna-rossi".to_owned();
        held[0].alias = String::new();
        let mut m = Identities::new();
        m.held_changed(held).expect("held");
        m.start(None);
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        let alias = opened_page(&m).alias.expect("an alias line");
        assert_eq!(alias.said.text, UiText::IdentityAlias);
        let line = alias.said.english();
        assert!(line.ends_with(": anna-rossi"), "{line:?}");
        assert_eq!(alias.alias, "anna-rossi", "the alias alone");
        assert_eq!(alias.copy, UiText::CopyAlias);
        assert_eq!(alias.copy_name, UiText::CopyAliasName);
        assert_eq!(alias.copied, UiText::AliasCopied);
        assert!(
            placeholder_en::text(alias.copy_name).starts_with(placeholder_en::text(alias.copy)),
            "the accessible name begins with the visible label (WCAG 2.5.3)"
        );

        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("a")), false);
        assert_eq!(opened_page(&m).alias, None, "no alias, no line");
    }

    /// Identities §6.2: Back from a row's page returns to Your
    /// identities, focus on that row; Back with no page open moves
    /// nothing. Mutation: focus sent to the list's title.
    #[test]
    fn back_from_a_rows_page_returns_to_the_list_on_that_row() {
        let mut m = model(&["a", "b", "c"]);
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("c")), false);
        assert_eq!(
            m.act(IdentityIntent::ClosePage, false),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.identity_page(), None);
        assert!(m.identities_open(), "the list shows again");
        assert_eq!(focus(&m), Some(IdentityFocus::Row));
        assert_eq!(m.focus_row(), Some(&key("c")));

        let before = m.focus_request();
        m.act(IdentityIntent::ClosePage, false);
        assert_eq!(m.focus_request(), before, "no page, nothing moves");
    }

    /// F9 and cards §5.2: the page of a row whose card Done did not write
    /// opens holding the form's values, as unsaved changes; another
    /// row's page holds none, and once a held list says that identity's
    /// card saved its page holds none either. Mutation: the values not
    /// kept by `added`.
    #[test]
    fn a_page_opened_from_a_card_not_saved_row_holds_the_forms_values_unsaved() {
        let mut m = model(&["a", "b"]);
        let mut held = holding(&["a", "b", "c"]);
        held[2].card_name = None;
        held[2].card_saved = false;
        m.held_changed(held.clone()).expect("held");
        let values = AddValues {
            name: "Anna".to_owned(),
            surname: "Rossi".to_owned(),
            photo: false,
        };
        m.added(&key("c"), Some(values.clone()));
        m.act(IdentityIntent::OpenRow(key("c")), false);
        assert_eq!(opened_page(&m).unsaved, Some(values));
        m.act(IdentityIntent::ClosePage, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        assert_eq!(opened_page(&m).unsaved, None, "another identity's");

        m.act(IdentityIntent::ClosePage, false);
        held[2].card_name = Some("Anna Rossi".to_owned());
        held[2].card_saved = true;
        m.held_changed(held).expect("held");
        m.act(IdentityIntent::OpenRow(key("c")), false);
        assert_eq!(opened_page(&m).unsaved, None, "its card saved since");
    }

    /// Identities §5.3 and `Pane::IdentityPage`: an identity's page is one
    /// identity's pane, so a switch closes it, as does a notification's
    /// switch; the list under it stays. A page whose identity is no longer
    /// held closes too. Mutation: a switch leaving the page open.
    #[test]
    fn a_switch_closes_an_identitys_page() {
        assert!(Pane::IdentityPage.closes_on_switch());
        let mut m = model(&["a", "b", "c"]);
        m.act(IdentityIntent::OpenIdentities, false);
        m.act(IdentityIntent::OpenRow(key("b")), false);
        switched(m.switch(&key("c"), false));
        assert_eq!(m.identity_page(), None);
        assert!(m.identities_open(), "the list stays");

        m.act(IdentityIntent::OpenRow(key("b")), false);
        let opened = m.open_notification(NotificationOpened::Identity(key("a")), false, 0);
        assert!(matches!(opened, FrontOutcome::Opening(_)), "{opened:?}");
        assert_eq!(m.identity_page(), None, "a notification's switch");

        m.act(IdentityIntent::OpenRow(key("b")), false);
        m.held_changed(holding(&["a", "c"])).expect("held");
        assert_eq!(m.identity_page(), None, "b no longer held");
    }

    /// Cards §5.1, "Store degraded": while the store cannot write, Add is
    /// drawn disabled with the degraded notice, `StorageDegraded`, as its
    /// reason, and choosing it opens nothing and moves no focus; once the
    /// store writes again Add opens the form. Mutation: the fact ignored
    /// by `act` and by the view.
    #[test]
    fn add_is_disabled_while_the_store_is_degraded() {
        let mut m = model(&["a", "b"]);
        m.set_adds(true);
        m.act(IdentityIntent::OpenIdentities, false);
        m.set_store_degraded(true);
        assert_eq!(
            page(&m).add.and_then(|a| a.disabled),
            Some(UiText::StorageDegraded)
        );
        let before = m.focus_request();
        assert_eq!(m.act(IdentityIntent::Add, false), FrontOutcome::Unchanged);
        assert_eq!(m.focus_request(), before);

        m.set_store_degraded(false);
        assert_eq!(page(&m).add.and_then(|a| a.disabled), None);
        assert_eq!(
            m.act(IdentityIntent::Add, false),
            FrontOutcome::OpenAdd(AddFrom::Identities)
        );
    }

    /// Cards §5.2 and identities F28: the card editor's overflow offers
    /// Add another identity with one identity held on a root that can add,
    /// and it opens the form from the card; with two or more held the
    /// first identity's overflow holds nothing in this build (Q-A1 (a)),
    /// so none is drawn and the act opens nothing. Mutation: the item
    /// offered whatever the number held.
    #[test]
    fn the_editors_overflow_offers_add_another_with_one_held_alone() {
        let mut m = model(&["a"]);
        assert_eq!(m.editor_overflow(), None, "a root that cannot add");
        m.set_adds(true);
        assert_eq!(m.editor_overflow(), Some(UiText::AddAnotherIdentity));
        assert_eq!(
            m.act(IdentityIntent::AddAnother, false),
            FrontOutcome::OpenAdd(AddFrom::Card)
        );
        m.held_changed(holding(&["a", "b"])).expect("held");
        assert_eq!(m.editor_overflow(), None);
        assert_eq!(
            m.act(IdentityIntent::AddAnother, false),
            FrontOutcome::Unchanged
        );
    }

    /// Identities §6.2, "With the store degraded" (acceptance 11d's
    /// second run): with one identity held the card editor's Add another
    /// identity stays an item, disabled, and choosing it opens nothing
    /// and moves no focus; once the store writes again it is enabled and
    /// opens the form. Mutations: the item enabled while degraded; the
    /// item removed instead of disabled; not enabled again after.
    #[test]
    fn add_another_is_disabled_while_the_store_is_degraded() {
        let mut m = model(&["a"]);
        m.set_adds(true);
        assert!(!m.editor_overflow_disabled());
        m.set_store_degraded(true);
        assert_eq!(
            m.editor_overflow(),
            Some(UiText::AddAnotherIdentity),
            "still an item"
        );
        assert!(m.editor_overflow_disabled());
        let before = m.focus_request();
        assert_eq!(
            m.act(IdentityIntent::AddAnother, false),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.focus_request(), before);

        m.set_store_degraded(false);
        assert!(!m.editor_overflow_disabled());
        assert_eq!(
            m.act(IdentityIntent::AddAnother, false),
            FrontOutcome::OpenAdd(AddFrom::Card)
        );
    }

    /// Identities §6.2 step 4: Done's `ConfirmIdentityAdded` is the one
    /// snackbar, replacing the switch's, and closes by its own id; a
    /// switch's snackbar replaces it in turn. Mutation: the close taken
    /// whatever its id.
    #[test]
    fn dones_snackbar_is_the_one_snackbar_and_closes_by_its_id() {
        let mut m = model(&["a", "b"]);
        switched(m.switch(&key("b"), false));
        assert!(m.switch_snackbar().is_some());
        m.confirm_added(Said::of(UiText::ConfirmIdentityAdded));
        assert_eq!(m.switch_snackbar(), None, "replaced");
        let (id, said) = m.added_snackbar().expect("up");
        assert_eq!(said.text, UiText::ConfirmIdentityAdded);
        m.act(IdentityIntent::SnackbarClosed(id.wrapping_add(1)), false);
        assert!(m.added_snackbar().is_some(), "another id");
        m.act(IdentityIntent::SnackbarClosed(id), false);
        assert_eq!(m.added_snackbar(), None);

        m.confirm_added(Said::of(UiText::ConfirmIdentityAdded));
        switched(m.switch(&key("a"), false));
        assert_eq!(m.added_snackbar(), None, "the switch's replaces it");
    }

    /// Cards §5.7.3, "Where the switch's snackbar shows, and when it
    /// closes": Chats left closes the switch's snackbar by its own id, for
    /// good, and it is not a going -- the way of leaving puts focus.
    /// Nothing else changes: the identity in front and the previous one
    /// stay. Mutations: the close taken whatever its id; the going
    /// marked; the snackbar kept.
    #[test]
    fn chats_left_closes_the_switch_snackbar_and_is_not_a_going() {
        let mut m = model(&["a", "b"]);
        switched(m.switch(&key("b"), false));
        let id = m.switch_snackbar().map(|s| s.id).expect("up");
        m.act(IdentityIntent::SnackbarLeft(id.wrapping_add(1)), false);
        assert!(m.switch_snackbar().is_some(), "another id closes nothing");
        assert_eq!(m.switch_went(), None, "control: no going yet");
        m.act(IdentityIntent::SnackbarLeft(id), false);
        assert_eq!(m.switch_snackbar(), None, "closed");
        assert_eq!(m.switch_went(), None, "not a going");
        assert_eq!(m.front(), Some(&key("b")));
        assert_eq!(m.previous(), Some(&key("a")));
        // Its Switch back answers nothing once it closed.
        assert_eq!(
            m.act(IdentityIntent::SwitchBack(id), false),
            FrontOutcome::Unchanged
        );
        assert_eq!(m.front(), Some(&key("b")));
    }

    /// Cards §5.2, "When a snackbar goes while its Undo has focus", for
    /// Switch back: its time or a swipe, Done's snackbar and the identity
    /// Switch back returns to gone each mark the switch's snackbar gone,
    /// newer each time; Switch back, a switch and the front gone mark
    /// nothing.
    /// Mutations: each `switch_gone` call dropped in turn; one added to
    /// `switch_now`, to the `SwitchBack` arm, and to the front-gone branch.
    #[test]
    fn the_switch_snackbar_going_by_anything_but_switch_back_says_it_went() {
        let newer = |m: &Identities, was: Option<u64>| {
            m.switch_went()
                .is_some_and(|w| was.is_none_or(|was| w > was))
        };
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("b"), false));
        // Switch back, and a switch over the snackbar, mark nothing.
        let id = m.switch_snackbar().map(|s| s.id).expect("up");
        switched(m.act(IdentityIntent::SwitchBack(id), false));
        switched(m.switch(&key("b"), false));
        assert_eq!(m.switch_went(), None, "a switch is no going");

        // Its time (or a swipe).
        let id = m.switch_snackbar().map(|s| s.id).expect("up");
        m.act(IdentityIntent::SnackbarClosed(id), false);
        assert!(newer(&m, None), "its time");
        let was = m.switch_went();

        // Done's snackbar in its place.
        switched(m.switch(&key("a"), false));
        assert_eq!(m.switch_went(), was, "the switch marks nothing");
        m.confirm_added(Said::of(UiText::ConfirmIdentityAdded));
        assert!(newer(&m, was), "Done's in its place");
        let was = m.switch_went();

        // A change's end in its place is
        // `a_changes_end_in_the_switch_snackbars_place_says_it_went`
        // (identity_default.rs).

        // The identity Switch back returns to gone, the front kept.
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("b"), false));
        m.held_changed(holding(&["b", "c"])).ok();
        assert_eq!(m.front(), Some(&key("b")), "control: front kept");
        assert_eq!(m.switch_snackbar(), None);
        assert!(newer(&m, was), "its target gone");

        // The front gone: Remove's end or the leaving asks focus.
        let mut m = model(&["a", "b", "c"]);
        switched(m.switch(&key("c"), false));
        let change = m.held_changed(holding(&["a", "b"]));
        assert_eq!(change.map(|c| c.came_in_front), Ok(Some(key("a"))));
        assert_eq!(m.switch_snackbar(), None);
        assert_eq!(m.switch_went(), None, "the front gone is no going");
    }
}
