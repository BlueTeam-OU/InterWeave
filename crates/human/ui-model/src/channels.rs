// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The channels an identity joined (design/2026-12-03-channel-join-leave.md;
//! `architecture/clients/human/STATE.md`, "An identity's joined
//! channels"): what the person typed on the Join page, read as a
//! `ChannelId` the transport would take, or refused with the first fault
//! the design names; and where each channel stands for the identity whose
//! model this is, which the Chats list, a conversation's line in its
//! composer's place, its overflow and its Details read.

use std::collections::{BTreeMap, BTreeSet};

use interweave_transport_api::ChannelId;
use unicode_segmentation::UnicodeSegmentation;

use interweave_human_core::RowId;

use crate::identities::Said;
use crate::identity_remove::DialogCancel;
use crate::labels::{UiText, by_count, visible_id_char};
use crate::model::ConversationKey;

/// Why what was typed is not a channel ID, the first fault in the
/// design's order (§5.1, steps 2 and 3). A position counts grapheme
/// clusters, the first being 1, so a character typed as a letter and a
/// combining mark is one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdProblem {
    /// Nothing is left once the ends and one leading `#` are trimmed:
    /// `ChannelIdNeeded`.
    Needed,
    /// A character that is not allowed, other than a space:
    /// `ChannelIdChar`. The first cluster holding a scalar that is not
    /// ASCII, else the first byte outside the grammar. `char` is the whole
    /// cluster, a control, an invisible character or a space other than
    /// the ASCII one in it named by its code point (`<U+200B>`,
    /// `<U+00A0>`), so the quotes never hold a blank
    /// (`a_character_is_a_cluster_and_an_invisible_one_is_named_by_its_code_point`).
    Char {
        /// The character as the refusal names it.
        char: String,
        /// Its place.
        position: usize,
    },
    /// A space inside the id, named in words: `ChannelIdSpace`.
    Space {
        /// Its place.
        position: usize,
    },
    /// More than [`ChannelId::MAX_BYTES`] characters, every one ASCII by
    /// then, so a character is a byte: `ChannelIdTooLong`.
    TooLong {
        /// How many were typed.
        count: usize,
    },
    /// The first character is not a letter or a digit: `ChannelIdFirst`.
    First,
}

impl IdProblem {
    /// The refusal's reason, filled.
    #[must_use]
    pub fn reason(&self) -> Said {
        match self {
            Self::Needed => Said::of(UiText::ChannelIdNeeded),
            Self::Char { char, position } => Said::of(UiText::ChannelIdChar)
                .with("char", char.clone())
                .with("position", position.to_string()),
            Self::Space { position } => {
                Said::of(UiText::ChannelIdSpace).with("position", position.to_string())
            }
            Self::TooLong { count } => {
                Said::of(UiText::ChannelIdTooLong).with("n", count.to_string())
            }
            Self::First => Said::of(UiText::ChannelIdFirst),
        }
    }
}

/// What was typed, trimmed as the Join page trims it (§5.1, step 1):
/// spaces and tabs at both ends dropped, then one leading `#`. `#` is no
/// byte of a `ChannelId`, so the trim never turns one channel into another:
/// an id typed whole reads as itself
/// (`a_typed_id_is_accepted_exactly_when_the_transport_parses_it`). It is
/// also what a refusal shows as "the id as typed".
#[must_use]
pub fn trimmed(text: &str) -> &str {
    let ends = text.trim_matches([' ', '\t']);
    ends.strip_prefix('#').unwrap_or(ends)
}

/// What was typed, as the `ChannelId` it names, or the first fault in the
/// design's order: empty, then a character that is not ASCII, then the
/// length, then the first character, then any other character. It is
/// `Ok` exactly when [`ChannelId::parse`] takes the trimmed text
/// (`a_typed_id_is_accepted_exactly_when_the_transport_parses_it`), so
/// the page never sends what the transport refuses, nor refuses what it
/// takes.
///
/// # Errors
///
/// The first [`IdProblem`].
pub fn typed(text: &str) -> Result<ChannelId, IdProblem> {
    let id = trimmed(text);
    if id.is_empty() {
        return Err(IdProblem::Needed);
    }
    // Before the length, so that a length is a count of ASCII characters,
    // the count the person reads (§5.1: 65 "é" are refused for the "é",
    // never as too long).
    if let Some((index, cluster)) = id.graphemes(true).enumerate().find(|(_, g)| !g.is_ascii()) {
        return Err(IdProblem::Char {
            char: visible_id_char(cluster),
            position: index + 1,
        });
    }
    if id.len() > ChannelId::MAX_BYTES {
        return Err(IdProblem::TooLong { count: id.len() });
    }
    if !id.as_bytes()[0].is_ascii_alphanumeric() {
        return Err(IdProblem::First);
    }
    if let Some((index, cluster)) = id
        .graphemes(true)
        .enumerate()
        .find(|(_, g)| !g.bytes().all(allowed))
    {
        let position = index + 1;
        return Err(if cluster == " " {
            IdProblem::Space { position }
        } else {
            IdProblem::Char {
                char: visible_id_char(cluster),
                position,
            }
        });
    }
    // Every fault the grammar names was refused above; the parse is the
    // transport's own word on it.
    ChannelId::parse(id).map_err(|_| IdProblem::First)
}

/// A byte the grammar takes past the first.
const fn allowed(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'/' | b'-')
}

/// The stored joins one identity holds at most (STATE.md: "at most 64
/// rows under each `local_endpoint_id`"): at this count the Join page
/// opens with `JoinLimit` in Join's place (§6.2). The configuration's
/// channels are not stored joins and do not count
/// (`at_64_joins_the_page_opens_with_the_limit_in_joins_place`).
pub const JOIN_CAP: usize = 64;

/// How many channels left in this run the model remembers as left, the
/// oldest Leave forgotten first, those carried from the model made before
/// it in the same process included. A channel forgotten so is drawn as
/// one not joined, which is what a new process draws it as anyway
/// (STATE.md, A 2026-12-05: nothing of a Leave is kept; A 2026-12-07:
/// the telling is the process's), so the memory is bounded
/// (`the_channels_remembered_as_left_are_bounded`,
/// `left_channels_carried_are_bounded_and_keep_their_order`).
pub const LEFT_CAP: usize = 256;

/// Where a channel stands for the identity whose model this is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelStanding {
    /// A stored join holds it, and the session did not refuse it.
    Joined,
    /// A stored join holds it, and the session refused it at its open or
    /// after (§8): `ChannelNotJoinedNow` on its row.
    NotJoinedNow,
    /// The configuration's (`channels.desired`), the first identity's
    /// alone: no Leave, also where a stored join names it too.
    Settings,
    /// Left in this run (§7.3): `ChannelLeftTag`.
    Left,
    /// Neither a stored join nor the configuration holds it and it was not
    /// left in this run: a failed Join's posts, or a channel left before a
    /// restart (§6.4; STATE.md, A 2026-12-05): `ChannelNotHeldTag`.
    NotHeld,
}

impl ChannelStanding {
    /// The words a Chats row ends its second line with, after the
    /// preview: a left or a not-joined channel's tag.
    #[must_use]
    pub const fn row_tag(self) -> Option<UiText> {
        match self {
            Self::Left => Some(UiText::ChannelLeftTag),
            Self::NotHeld => Some(UiText::ChannelNotHeldTag),
            Self::Joined | Self::NotJoinedNow | Self::Settings => None,
        }
    }

    /// The words a Chats row shows in its preview's place: a refused
    /// stored join's `ChannelNotJoinedNow` (§8). A row with no post reads
    /// `ChannelNoPostsYet` (§5.3) where this says nothing.
    #[must_use]
    pub const fn in_preview_place(self) -> Option<UiText> {
        match self {
            Self::NotJoinedNow => Some(UiText::ChannelNotJoinedNow),
            Self::Joined | Self::Settings | Self::Left | Self::NotHeld => None,
        }
    }

    /// Whether a post may be sent from its conversation: the composer
    /// shows, rather than a line in its place.
    const fn composes(self) -> bool {
        matches!(self, Self::Joined | Self::Settings)
    }

    /// Whether it is listed only while it holds an unread or kept post
    /// (STATE.md: "after a Leave the conversation stays listed while it
    /// holds an unread or kept row and no longer").
    pub(crate) const fn listed_while_held(self) -> bool {
        matches!(self, Self::Left | Self::NotHeld)
    }
}

/// How a Join the root carried out ended, as it tells it
/// ([`crate::UiModel::join_ended`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    /// The session joined, and the stored join committed at `at`, the
    /// local time the list orders it by until a post arrives. For a
    /// stored join the session had refused (§8's Try again) no row is
    /// written, and the join keeps the time it has.
    Joined {
        /// The stored join's `joined_at`.
        at: u64,
    },
    /// A stored join already held it, and the session holds it.
    AlreadyJoined,
    /// A stored join holds it that the session does not hold now: no
    /// call was made (§5.1 step 4, acceptance 11b).
    NotJoinedNow,
    /// The configuration's, the first identity's: nothing was written.
    Settings,
    /// The identity's [`JOIN_CAP`] stored joins: refused before the
    /// session was asked (§6.2).
    Limit,
    /// No session to ask: refused before the call (§6.1).
    NoSession,
    /// The session refused the join: `JoinRefusedSession` (§6.3).
    Refused,
    /// The answer was lost, or the stored join did not commit, and the
    /// root ended the session's join: `JoinFailed` (§6.4), never
    /// `JoinRefusedSession`'s text
    /// (`each_outcome_shows_its_own_text_and_keeps_the_field`).
    Failed,
}

/// What the Leave dialog says, counted from the store as it opens
/// (§7.2); the model counts the read posts it shows itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeaveCounts {
    /// The channel's unread posts, which stay.
    pub unread: u64,
    /// Its kept posts, which stay.
    pub kept: u64,
    /// The identity's posts waiting to be sent to it, which the Leave
    /// cancels: the total the confirm carries ([`ChannelAct::Leave`]).
    pub pending: u64,
    /// Of `pending`, those an attempt of which may have reached the
    /// channel: never said to be unsent (STATE.md, A 2026-12-05;
    /// `each_count_line_shows_only_when_not_zero`).
    pub may_have_reached: u64,
}

impl LeaveCounts {
    /// The two counts the dialog's pending lines tell, as they render:
    /// the posts not sent are `pending - may_have_reached`, so a
    /// `may_have_reached` above `pending` is told as `pending`
    /// (`the_leave_carries_the_two_counts_the_dialog_tells`).
    #[must_use]
    pub fn told(&self) -> LeaveTold {
        LeaveTold {
            pending: self.pending,
            may_have_reached: self.may_have_reached.min(self.pending),
        }
    }
}

/// The two counts a Leave's dialog told the person, which the Leave
/// carries and its recount holds the person to: more posts in all, or more
/// of them holding an attempt, refuses it with nothing changed (STATE.md,
/// A 2026-12-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LeaveTold {
    /// The pending posts, in all.
    pub pending: u64,
    /// Of `pending`, those told as posts an attempt of which may have
    /// reached the channel.
    pub may_have_reached: u64,
}

/// A post waiting to be sent that a Leave cancelled. Whatever it held,
/// it is gone from the conversation at once, as a single Cancel's row is
/// hidden at once, and no row shows a cancelled status (design §7.3,
/// acceptance 9e; `leave_done_drops_the_pending_posts_and_shows_the_left_line`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CancelledPost {
    /// Its pending row.
    pub row: RowId,
    /// Whether an attempt of it may have reached the channel: what a
    /// client that reports the Leave's outcome in words tells. The
    /// conversation draws it as any other cancelled post; the dialog said
    /// it before the act (`LeavePendingMayHaveReached`).
    pub may_have_reached: bool,
}

/// How a Leave ended, as the root tells it
/// ([`crate::UiModel::leave_ended`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaveEnding {
    /// The stored join and the pending posts were deleted in one
    /// transaction; the session's leave follows and holds nothing here.
    Done {
        /// The posts it cancelled.
        cancelled: Vec<CancelledPost>,
    },
    /// Nothing was changed: the store refused or the act was taken up past
    /// its bound. `LeaveFailed`, with Try again leaving again with the
    /// counts the person was told.
    Failed,
    /// Nothing was changed: more posts were pending than the person was
    /// told of, or more of them held an attempt than were told as posts
    /// that may have reached the channel. `LeaveFailedMorePending`, which
    /// says why the dialog comes back, with Try again counting again, so
    /// the person is told the new counts before anything is cancelled
    /// (`a_leave_refused_for_more_pending_counts_again_on_try_again`).
    MorePending,
}

/// What the person did on the Join page, a channel's line or a channel
/// snackbar: the root passes it to [`crate::UiModel::channels_input`] and
/// carries out the acts it returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelsInput {
    /// Join a channel, the Chats menu's first item: the page opens.
    OpenJoin,
    /// Back, Escape or the back arrow: the page closes with nothing
    /// changed, except while its Join runs, when it does nothing.
    CloseJoin,
    /// The field as it now reads.
    Field(String),
    /// Join, or Enter in the field.
    Join,
    /// The button at the end of a channel's line: Join again, Join, or a
    /// refused stored join's Try again.
    LineAction(ChannelId),
    /// Leave channel, the last item of the channel's overflow.
    OpenLeave(ChannelId),
    /// The Leave dialog's Cancel, Escape, Back or a tap outside.
    CancelLeave,
    /// The Leave dialog's Leave.
    ConfirmLeave,
    /// The Try again of the channel snackbar with this id: `LeaveFailed`'s
    /// or `LeaveFailedMorePending`'s.
    SnackbarTryAgain(u64),
    /// The channel snackbar with this id closed with its action not
    /// taken: its timeout, a swipe away, leaving the conversation -- as an
    /// Undo snackbar closes.
    SnackbarClosed(u64),
}

/// What the root carries out for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelAct {
    /// Join the channel as the identity in front: the session is asked,
    /// and the stored join committed on its answer. Told back by
    /// [`crate::UiModel::join_ended`].
    Join(ChannelId),
    /// Ask the session again for a stored join it refused (§8's Try
    /// again): no row is written. Told back by
    /// [`crate::UiModel::join_ended`].
    JoinAgain(ChannelId),
    /// Count what the Leave dialog says ([`LeaveCounts`]), told back by
    /// [`crate::UiModel::leave_counted`]: no dialog opens before.
    CountLeave(ChannelId),
    /// Leave: delete the stored join and the pending posts in one
    /// transaction, then end the session's join. Told back by
    /// [`crate::UiModel::leave_ended`].
    Leave {
        /// The channel.
        channel: ChannelId,
        /// The two counts of pending posts the person was told of
        /// ([`LeaveCounts::told`]): a recount above either refuses the
        /// Leave with nothing changed (STATE.md, A 2026-12-07).
        told: LeaveTold,
    },
}

/// Join on the Join page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinControl {
    /// It joins.
    Enabled,
    /// It does nothing: the identity holds no session (§6.1), or a
    /// channel's line runs a Join.
    Disabled,
    /// The page's Join runs: progress in it, inert; `name` its accessible
    /// name, `Joining` (§5.2).
    Running {
        /// `Joining {channel}`.
        name: Said,
    },
    /// `JoinLimit` in its place (§6.2).
    Limit(Said),
}

/// A refusal under the Join page's field (§5.1, §6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinRefusalView {
    /// `JoinRefusedLead`, or `None` for `ChannelIdNeeded`, a line alone.
    pub lead: Option<UiText>,
    /// The id as typed, after the trim, in the code font as a
    /// left-to-right run; `None` with no lead.
    pub id: Option<String>,
    /// Why.
    pub reason: Said,
}

/// The Join page, top to bottom (§5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinPageView {
    /// `JoinChannelTitle`.
    pub title: UiText,
    /// The back arrow's accessible name, `JoinClose`.
    pub close: UiText,
    /// `JoinAs` with two or more identities held, or in its place the
    /// state's line while the identity holds no session (§6.1).
    pub as_line: Option<Said>,
    /// The field's label, `ChannelIdField`.
    pub field_label: UiText,
    /// The field's text.
    pub field: String,
    /// The field is read-only while the page's Join runs.
    pub read_only: bool,
    /// `ChannelIdHelp`.
    pub help: UiText,
    /// The refusal, when one shows.
    pub refusal: Option<JoinRefusalView>,
    /// Join, or `JoinLimit` in its place.
    pub join: JoinControl,
    /// Escape, Back, the back arrow and a tap outside close it: not while
    /// its Join runs.
    pub closes: bool,
}

/// A channel's snackbar: the one snackbar while it is up, closing any
/// other as it opens, and closed by any other that opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSnackbar {
    /// Its identity: the view closes it by it, so an answer to one
    /// already replaced does nothing.
    pub id: u64,
    /// What it says, announced politely as it opens.
    pub said: Said,
    /// The conversation it shows in.
    pub conversation: ConversationKey,
    /// `TryAgain` as its action, `LeaveFailed`'s or
    /// `LeaveFailedMorePending`'s ([`ChannelsInput::SnackbarTryAgain`]); it closes and times out as
    /// an Undo snackbar does (the ux proposal as built).
    pub try_again: bool,
}

/// The Leave dialog's Leave, filled, in the `error` role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaveControl {
    /// `LeaveAction`.
    pub text: UiText,
    /// Its accessible name while it runs, `Leaving`; `None` for its
    /// label.
    pub running_name: Option<Said>,
    /// The progress indicator in it, inert, while it runs (F12: focus
    /// stays on it).
    pub progress: bool,
}

/// The Leave dialog, top to bottom (§7.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaveDialogView {
    /// The channel it leaves.
    pub channel: ChannelId,
    /// `LeaveTitle`.
    pub title: Said,
    /// The body, in §7.2's order: `LeaveBody`, the unread and kept posts
    /// that stay, what goes of the read ones, the pending posts it
    /// cancels, `LeaveOthers`.
    pub lines: Vec<Said>,
    /// Cancel, the first focus; disabled and out of the tab order while
    /// Leave runs (F12).
    pub cancel: DialogCancel,
    /// Leave.
    pub leave: LeaveControl,
    /// Escape, Back and a tap outside close it: not while Leave runs.
    pub closes: bool,
}

/// Where focus goes (the design's §10 focus table, F1-F14). F3 and F12
/// keep focus where it is, so ask nothing; F5 is the view's own, since a
/// Join disabled under focus is what the view sees and the model does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelFocus {
    /// The Join page's field, the caret at the end (F1, F2).
    Field,
    /// The Join page's title, when `JoinLimit` stands in Join's place (F1).
    PageTitle,
    /// The conversation's composer field (F4, F8).
    Composer(ConversationKey),
    /// The button at the end of the conversation's line (F7, F9, F10,
    /// F14).
    LineButton(ConversationKey),
    /// The Chats menu's button, `AppOptions` (F11).
    AppOptions,
    /// The Leave dialog's Cancel (F6).
    LeaveCancel,
    /// The conversation's overflow button (F6 on Cancel, F13).
    Overflow(ConversationKey),
    /// The conversation's header title, while a Leave from a snackbar's
    /// Try again runs, `Leaving` announced with it (F10): the title is
    /// not a control, so nothing under focus can start a second Leave.
    HeaderTitle(ConversationKey),
}

/// A focus request, acted on once by its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelFocusAsk {
    /// Its identity.
    pub id: u64,
    /// Where.
    pub target: ChannelFocus,
    /// What is announced once with it: a refusal's reason (F2, F9).
    pub announce: Option<Said>,
}

/// A channel as a text names it, `{channel}`: `#` and its id, in an
/// isolated left-to-right run (design §9).
#[must_use]
pub fn drawn_channel(channel: &ChannelId) -> String {
    format!("\u{2066}#{}\u{2069}", channel.as_str())
}

/// What stands in a channel conversation's composer's place (§6.4, §7.3,
/// §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLineView {
    /// `JoinRefusedLead` before `text` when the line's Join was refused;
    /// no id follows it, the conversation names the channel.
    pub lead: Option<UiText>,
    /// The line: `ChannelLeftLine`, `ChannelNotHeldLine`,
    /// `ChannelNotJoinedLine` (its `{reason}` filled from `reason`), or
    /// the refusal's reason after `lead`.
    pub text: Said,
    /// `ChannelNotJoinedLine`'s `{reason}`, which a view fills from its
    /// own rendering of this.
    pub reason: Option<Said>,
    /// The button at its end: `JoinAgain`, `JoinAction` or `TryAgain`.
    pub button: UiText,
    /// While its Join runs: the button's accessible name, `Joining`, and
    /// the button inert with progress in it.
    pub running: Option<Said>,
}

/// What the model knows of the identity whose model this is, for the
/// texts and the checks here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ctx {
    /// It is the first identity: the configuration's channels are its.
    pub(crate) first: bool,
    /// Its name, isolated, with two or more identities held.
    pub(crate) name: Option<String>,
    /// It can send now: its composer's Send is enabled (identities §5.2).
    pub(crate) session: bool,
    /// The state's line its composer shows while it cannot send, which
    /// the Join page shows in `JoinAs`'s place (§6.1).
    pub(crate) state_line: Option<Said>,
}

/// A Join being carried out, and where it was pressed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    channel: ChannelId,
    from_page: bool,
}

/// The Join page's own state.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Page {
    field: String,
    refusal: Option<JoinRefusalView>,
}

/// The Leave dialog's own state.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Dialog {
    channel: ChannelId,
    counts: LeaveCounts,
    /// The conversation showed read, not kept posts as it opened.
    read_shown: bool,
    running: bool,
}

/// The channels of one identity, and the Join and Leave in hand.
#[derive(Debug, Clone, Default)]
pub(crate) struct Channels {
    /// The root said what is joined: before it, nothing here changes what
    /// a model shows, as for a root that names no channel.
    told: bool,
    /// The stored joins, with their `joined_at`.
    joined: BTreeMap<ChannelId, u64>,
    /// The configuration's channels, as the client read them at its start.
    configured: BTreeSet<ChannelId>,
    /// The stored joins the session does not hold now.
    refused: BTreeSet<ChannelId>,
    /// The channels left in this run, by the order of their Leave, at
    /// most [`LEFT_CAP`].
    left: BTreeMap<ChannelId, u64>,
    left_seq: u64,
    page: Option<Page>,
    dialog: Option<Dialog>,
    /// The Leave whose counts are asked.
    counting: Option<ChannelId>,
    /// The Leave being carried out, with the counts it carries.
    leaving: Option<(ChannelId, LeaveTold)>,
    /// A refused Leave's Try again: the channel, and the counts the person
    /// was told, `None` where no dialog opened or the recount was higher,
    /// so that Try again counts again.
    snack_retry: Option<(ChannelId, Option<LeaveTold>)>,
    /// One Join at a time, from the page or a line.
    running: Option<Running>,
    /// A line's Join refused, shown in that line after `JoinRefusedLead`.
    line_refusal: Option<(ChannelId, Said)>,
    snack: Option<ChannelSnackbar>,
    /// A snackbar opened since the model last looked: it closes the
    /// model's other snackbar, the one snackbar there is.
    snack_opened: bool,
    focus: Option<ChannelFocusAsk>,
    /// The conversation a Join from the page opens, by the request's id.
    open: Option<(u64, ConversationKey)>,
    seq: u64,
}

/// `one` with one identity held, `named` naming it with two or more.
fn said_as(ctx: &Ctx, one: UiText, named: UiText) -> Said {
    match &ctx.name {
        Some(name) => Said::of(named).with("identity", name.clone()),
        None => Said::of(one),
    }
}

impl Channels {
    /// What the identity joined, `first` saying whether the
    /// configuration's channels are its own.
    pub(crate) fn listed(
        &mut self,
        first: bool,
        joined: Vec<(ChannelId, u64)>,
        configured: Vec<ChannelId>,
    ) {
        self.told = true;
        self.joined = joined.into_iter().collect();
        self.configured = configured.into_iter().collect();
        self.refused.retain(|c| self.joined.contains_key(c));
        // A channel joined again elsewhere -- another window, the command
        // line -- is no longer the one left here; nor is one the
        // configuration names for the first identity, so that a later
        // start whose configuration no longer names it does not tell it
        // left again (STATE.md, A 2026-12-07: a row or the configuration
        // standing for its join ends the telling;
        // `a_start_whose_configuration_names_a_left_channel_ends_left`).
        let configured = &self.configured;
        let joined = &self.joined;
        let stands = |c: &ChannelId| joined.contains_key(c) || (first && configured.contains(c));
        self.left.retain(|c, _| !stands(c));
    }

    /// The channels left, the oldest Leave first, for the model made after
    /// this one in the same process to be told ([`Self::carry_left`]).
    pub(crate) fn left_in_order(&self) -> Vec<ChannelId> {
        let mut left: Vec<(&ChannelId, u64)> = self.left.iter().map(|(c, s)| (c, *s)).collect();
        left.sort_by_key(|(_, seq)| *seq);
        left.into_iter().map(|(c, _)| c.clone()).collect()
    }

    /// `left`, the oldest first, told as left here after any left already:
    /// a channel told again moves to the newest. Bounded as a Leave is
    /// (`LEFT_CAP`); the next listing ends what a row or the
    /// configuration now stands for.
    pub(crate) fn carry_left(&mut self, left: Vec<ChannelId>) {
        for channel in left {
            self.remember_left(channel);
        }
    }

    /// `channel` is the newest left, the oldest forgotten past
    /// [`LEFT_CAP`].
    fn remember_left(&mut self, channel: ChannelId) {
        self.left_seq += 1;
        self.left.insert(channel, self.left_seq);
        while self.left.len() > LEFT_CAP {
            let oldest = self
                .left
                .iter()
                .min_by_key(|(_, seq)| **seq)
                .map(|(c, _)| c.clone());
            if let Some(oldest) = oldest {
                self.left.remove(&oldest);
            }
        }
    }

    pub(crate) fn refused_changed(&mut self, refused: Vec<ChannelId>) {
        self.refused = refused.into_iter().collect();
    }

    pub(crate) fn standing(&self, ctx: &Ctx, channel: &ChannelId) -> Option<ChannelStanding> {
        if !self.told {
            return None;
        }
        Some(if ctx.first && self.configured.contains(channel) {
            ChannelStanding::Settings
        } else if self.joined.contains_key(channel) {
            if self.refused.contains(channel) {
                ChannelStanding::NotJoinedNow
            } else {
                ChannelStanding::Joined
            }
        } else if self.left.contains_key(channel) {
            ChannelStanding::Left
        } else {
            ChannelStanding::NotHeld
        })
    }

    /// Every channel listed before any post, with its join's time: the
    /// stored joins at their `joined_at`, and for the first identity the
    /// configuration's, each at the `joined_at` of a stored join that
    /// names it too and with no time when none does (design §5.3).
    pub(crate) fn listed_before_posts(&self, ctx: &Ctx) -> Vec<(ChannelId, Option<u64>)> {
        if !self.told {
            return Vec::new();
        }
        let mut out: Vec<(ChannelId, Option<u64>)> = Vec::new();
        if ctx.first {
            out.extend(
                self.configured
                    .iter()
                    .map(|c| (c.clone(), self.joined.get(c).copied())),
            );
        }
        out.extend(
            self.joined
                .iter()
                .filter(|(c, _)| !(ctx.first && self.configured.contains(*c)))
                .map(|(c, at)| (c.clone(), Some(*at))),
        );
        out
    }

    /// The channel's Leave is offered: a stored join stands for it, the
    /// configuration does not name it for this identity, and no Leave of
    /// it runs, from the dialog or a snackbar's Try again -- one Leave of
    /// a channel at a time (§7.1;
    /// `leave_is_absent_while_a_leave_of_the_channel_runs`).
    pub(crate) fn leave_offered(&self, ctx: &Ctx, channel: &ChannelId) -> bool {
        let runs = self.leaving.as_ref().is_some_and(|(c, _)| c == channel);
        !runs
            && matches!(
                self.standing(ctx, channel),
                Some(ChannelStanding::Joined | ChannelStanding::NotJoinedNow)
            )
    }

    pub(crate) fn details(&self, ctx: &Ctx, channel: &ChannelId) -> Option<Said> {
        (self.standing(ctx, channel) == Some(ChannelStanding::Settings)).then(|| {
            said_as(
                ctx,
                UiText::ChannelFromSettings,
                UiText::ChannelFromSettingsAs,
            )
        })
    }

    pub(crate) fn line(&self, ctx: &Ctx, channel: &ChannelId) -> Option<ChannelLineView> {
        let standing = self.standing(ctx, channel)?;
        if standing.composes() {
            return None;
        }
        let running = self
            .running
            .as_ref()
            .filter(|r| &r.channel == channel && !r.from_page)
            .map(|_| Said::of(UiText::Joining).with("channel", drawn_channel(channel)));
        let (text, reason, button) = match standing {
            ChannelStanding::NotJoinedNow => (
                Said::of(UiText::ChannelNotJoinedLine),
                Some(said_as(
                    ctx,
                    UiText::ChannelNotJoinedReason,
                    UiText::ChannelNotJoinedReasonAs,
                )),
                UiText::TryAgain,
            ),
            ChannelStanding::Left => (
                said_as(ctx, UiText::ChannelLeftLine, UiText::ChannelLeftLineAs),
                None,
                UiText::JoinAgain,
            ),
            _ => (
                said_as(
                    ctx,
                    UiText::ChannelNotHeldLine,
                    UiText::ChannelNotHeldLineAs,
                ),
                None,
                UiText::JoinAction,
            ),
        };
        // A refused stored join's line stays as it is when its Try again is
        // refused (§8): its own reason is read again, and no refusal
        // replaces it.
        let refusal = self
            .line_refusal
            .as_ref()
            .filter(|(c, _)| c == channel && standing != ChannelStanding::NotJoinedNow);
        Some(match refusal {
            Some((_, refused)) => ChannelLineView {
                lead: Some(UiText::JoinRefusedLead),
                text: refused.clone(),
                reason: None,
                button,
                running,
            },
            None => ChannelLineView {
                lead: None,
                text,
                reason,
                button,
                running,
            },
        })
    }

    /// A left channel's conversation closed with nothing unread or kept:
    /// it leaves the list, and nothing of it need be remembered as left.
    pub(crate) fn forget_left(&mut self, channel: &ChannelId) {
        self.left.remove(channel);
    }

    fn next(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    fn ask_focus(&mut self, target: ChannelFocus, announce: Option<Said>) {
        let id = self.next();
        self.focus = Some(ChannelFocusAsk {
            id,
            target,
            announce,
        });
    }

    pub(crate) fn show_snackbar(&mut self, said: Said, channel: &ChannelId) {
        self.close_snack();
        let id = self.next();
        self.snack = Some(ChannelSnackbar {
            id,
            said,
            conversation: ConversationKey::Channel(channel.clone()),
            try_again: false,
        });
        self.snack_opened = true;
    }

    fn open_conversation(&mut self, channel: &ChannelId) {
        let id = self.next();
        self.open = Some((id, ConversationKey::Channel(channel.clone())));
    }

    /// Whether a snackbar opened here since the last ask, which closes
    /// the model's other one.
    pub(crate) const fn take_snack_opened(&mut self) -> bool {
        std::mem::replace(&mut self.snack_opened, false)
    }

    /// The snackbar closed, by the view or for another.
    pub(crate) fn close_snack(&mut self) {
        self.snack = None;
        self.snack_retry = None;
    }

    pub(crate) const fn snack(&self) -> Option<&ChannelSnackbar> {
        self.snack.as_ref()
    }

    pub(crate) const fn focus(&self) -> Option<&ChannelFocusAsk> {
        self.focus.as_ref()
    }

    pub(crate) fn open_request(&self) -> Option<(u64, &ConversationKey)> {
        self.open.as_ref().map(|(id, k)| (*id, k))
    }

    fn at_limit(&self) -> bool {
        self.joined.len() >= JOIN_CAP
    }

    fn page_runs(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.from_page)
    }

    pub(crate) fn page(&self, ctx: &Ctx) -> Option<JoinPageView> {
        let page = self.page.as_ref()?;
        let join = match &self.running {
            Some(r) if r.from_page => JoinControl::Running {
                name: Said::of(UiText::Joining).with("channel", drawn_channel(&r.channel)),
            },
            _ if self.at_limit() => {
                JoinControl::Limit(said_as(ctx, UiText::JoinLimit, UiText::JoinLimitAs))
            }
            None if ctx.session => JoinControl::Enabled,
            // No session, or a line's Join runs.
            _ => JoinControl::Disabled,
        };
        let as_line = if ctx.session {
            ctx.name
                .as_ref()
                .map(|n| Said::of(UiText::JoinAs).with("identity", n.clone()))
        } else {
            ctx.state_line.clone()
        };
        Some(JoinPageView {
            title: UiText::JoinChannelTitle,
            close: UiText::JoinClose,
            as_line,
            field_label: UiText::ChannelIdField,
            field: page.field.clone(),
            read_only: self.page_runs(),
            help: UiText::ChannelIdHelp,
            refusal: page.refusal.clone(),
            join,
            closes: !self.page_runs(),
        })
    }

    /// What the person did on the page, a line or a snackbar, and the
    /// acts the root carries out for it.
    pub(crate) fn input(&mut self, ctx: &Ctx, input: ChannelsInput) -> Vec<ChannelAct> {
        match input {
            ChannelsInput::OpenJoin => {
                if self.page.is_none() {
                    self.page = Some(Page {
                        field: String::new(),
                        refusal: None,
                    });
                    let target = if self.at_limit() {
                        ChannelFocus::PageTitle
                    } else {
                        ChannelFocus::Field
                    };
                    self.ask_focus(target, None);
                }
            }
            ChannelsInput::CloseJoin => {
                if self.page.is_some() && !self.page_runs() {
                    self.page = None;
                    self.ask_focus(ChannelFocus::AppOptions, None);
                }
            }
            ChannelsInput::Field(text) => {
                let runs = self.page_runs();
                if let Some(page) = self.page.as_mut().filter(|_| !runs) {
                    page.field = text;
                }
            }
            ChannelsInput::Join => return self.page_join(ctx),
            ChannelsInput::LineAction(channel) => return self.line_join(ctx, channel),
            ChannelsInput::OpenLeave(channel) => {
                if self.leave_offered(ctx, &channel) && !self.leave_in_hand() {
                    self.counting = Some(channel.clone());
                    return vec![ChannelAct::CountLeave(channel)];
                }
            }
            ChannelsInput::CancelLeave => {
                if let Some(d) = self.dialog.take_if(|d| !d.running) {
                    self.ask_focus(
                        ChannelFocus::Overflow(ConversationKey::Channel(d.channel)),
                        None,
                    );
                }
            }
            ChannelsInput::ConfirmLeave => {
                if let Some(d) = self.dialog.as_mut().filter(|d| !d.running) {
                    // F12: focus stays on Leave, so none is asked.
                    d.running = true;
                    let (channel, told) = (d.channel.clone(), d.counts.told());
                    self.leaving = Some((channel.clone(), told));
                    return vec![ChannelAct::Leave { channel, told }];
                }
            }
            ChannelsInput::SnackbarTryAgain(id) => {
                if self.snack.as_ref().is_some_and(|s| s.id == id)
                    && !self.leave_in_hand()
                    && let Some((channel, told)) = self.snack_retry.take()
                {
                    self.close_snack();
                    // Leave again with no second dialog, carrying the
                    // counts the person was told, focus on the header
                    // title while it runs and `Leaving` said once (F10);
                    // where no dialog could open, or the counts were
                    // stale, the counts are asked again.
                    if let Some(told) = told {
                        self.leaving = Some((channel.clone(), told));
                        self.ask_focus(
                            ChannelFocus::HeaderTitle(ConversationKey::Channel(channel.clone())),
                            Some(
                                Said::of(UiText::Leaving).with("channel", drawn_channel(&channel)),
                            ),
                        );
                        return vec![ChannelAct::Leave { channel, told }];
                    }
                    self.counting = Some(channel.clone());
                    return vec![ChannelAct::CountLeave(channel)];
                }
            }
            ChannelsInput::SnackbarClosed(id) => {
                if self.snack.as_ref().is_some_and(|s| s.id == id) {
                    self.close_snack();
                }
            }
        }
        Vec::new()
    }

    /// Join on the page: §5.1's checks, in its order.
    fn page_join(&mut self, ctx: &Ctx) -> Vec<ChannelAct> {
        // Inert while a Join runs, absent at the limit, disabled with no
        // session: a press of any of these does nothing
        // (`a_second_press_and_a_close_do_nothing_while_a_join_runs`).
        if self.running.is_some() || self.at_limit() || !ctx.session {
            return Vec::new();
        }
        let Some(page) = self.page.as_mut() else {
            return Vec::new();
        };
        match typed(&page.field) {
            Ok(channel) => {
                page.refusal = None;
                self.press(ctx, channel, true)
            }
            Err(problem) => {
                let reason = problem.reason();
                page.refusal = Some(if problem == IdProblem::Needed {
                    JoinRefusalView {
                        lead: None,
                        id: None,
                        reason: reason.clone(),
                    }
                } else {
                    JoinRefusalView {
                        lead: Some(UiText::JoinRefusedLead),
                        id: Some(trimmed(&page.field).to_owned()),
                        reason: reason.clone(),
                    }
                });
                self.ask_focus(ChannelFocus::Field, Some(reason));
                Vec::new()
            }
        }
    }

    /// The button at the end of a channel's line: a refused stored join's
    /// Try again asks the session again; Join again and Join run §5.1 from
    /// step 4 (§6.4, §7.3).
    fn line_join(&mut self, ctx: &Ctx, channel: ChannelId) -> Vec<ChannelAct> {
        if self.running.is_some() {
            return Vec::new();
        }
        match self.standing(ctx, &channel) {
            Some(ChannelStanding::NotJoinedNow) => {
                self.running = Some(Running {
                    channel: channel.clone(),
                    from_page: false,
                });
                vec![ChannelAct::JoinAgain(channel)]
            }
            Some(ChannelStanding::Left | ChannelStanding::NotHeld) => {
                self.press(ctx, channel, false)
            }
            _ => Vec::new(),
        }
    }

    /// A Join pressed for `channel`, checked as §5.1 steps 4 to 6 check
    /// it: answered here where the model knows the answer, else carried
    /// out.
    fn press(&mut self, ctx: &Ctx, channel: ChannelId, from_page: bool) -> Vec<ChannelAct> {
        let known = if ctx.first && self.configured.contains(&channel) {
            Some(JoinOutcome::Settings)
        } else if self.joined.contains_key(&channel) {
            Some(if self.refused.contains(&channel) {
                JoinOutcome::NotJoinedNow
            } else {
                JoinOutcome::AlreadyJoined
            })
        } else if self.at_limit() {
            Some(JoinOutcome::Limit)
        } else if !ctx.session {
            Some(JoinOutcome::NoSession)
        } else {
            None
        };
        self.running = Some(Running {
            channel: channel.clone(),
            from_page,
        });
        match known {
            Some(outcome) => {
                self.ended(ctx, &channel, outcome);
                Vec::new()
            }
            None => vec![ChannelAct::Join(channel)],
        }
    }

    /// How a Join of `channel` ended: what is joined changes, and the page
    /// or line it was pressed on says so.
    pub(crate) fn ended(&mut self, ctx: &Ctx, channel: &ChannelId, outcome: JoinOutcome) {
        let before = self.standing(ctx, channel);
        match outcome {
            // A stored join keeps the time it was made: §8's Try again
            // writes no row.
            JoinOutcome::Joined { at } => {
                self.joined.entry(channel.clone()).or_insert(at);
                self.refused.remove(channel);
                self.left.remove(channel);
            }
            JoinOutcome::NotJoinedNow => {
                self.refused.insert(channel.clone());
            }
            _ => {}
        }
        let Some(running) = self.running.take_if(|r| &r.channel == channel) else {
            return;
        };
        let conversation = ConversationKey::Channel(channel.clone());
        let named =
            |one, as_named| said_as(ctx, one, as_named).with("channel", drawn_channel(channel));
        let joined = match outcome {
            JoinOutcome::Joined { .. } => {
                Some(Said::of(UiText::ConfirmJoined).with("channel", drawn_channel(channel)))
            }
            JoinOutcome::AlreadyJoined => {
                Some(named(UiText::AlreadyJoined, UiText::AlreadyJoinedAs))
            }
            JoinOutcome::Settings => Some(named(
                UiText::AlreadyJoinedSettings,
                UiText::AlreadyJoinedSettingsAs,
            )),
            _ => None,
        };
        if let Some(said) = joined {
            // F4, F8: the page closes and the conversation opens.
            self.line_refusal = None;
            if running.from_page {
                self.page = None;
                self.open_conversation(channel);
            }
            self.show_snackbar(said, channel);
            self.ask_focus(ChannelFocus::Composer(conversation), None);
            return;
        }
        if outcome == JoinOutcome::NotJoinedNow {
            // F14, with no snackbar: "already joined" would contradict the
            // line the conversation shows (§5.1 step 4).
            self.line_refusal = None;
            if running.from_page {
                self.page = None;
                self.open_conversation(channel);
            }
            self.ask_focus(ChannelFocus::LineButton(conversation), None);
            return;
        }
        let reason = match outcome {
            JoinOutcome::Limit => said_as(ctx, UiText::JoinLimit, UiText::JoinLimitAs),
            JoinOutcome::NoSession => said_as(ctx, UiText::JoinNoSession, UiText::JoinNoSessionAs),
            JoinOutcome::Refused => Said::of(UiText::JoinRefusedSession),
            // A left channel's line names Join again, the only button
            // there (§7.3); the page and a never-held channel's line name
            // Join.
            _ if before == Some(ChannelStanding::Left) && !running.from_page => {
                Said::of(UiText::JoinAgainFailed)
            }
            _ => Said::of(UiText::JoinFailed),
        };
        if running.from_page {
            // F2: the field keeps its text and takes focus.
            if let Some(page) = self.page.as_mut() {
                page.refusal = Some(JoinRefusalView {
                    lead: Some(UiText::JoinRefusedLead),
                    id: Some(trimmed(&page.field).to_owned()),
                    reason: reason.clone(),
                });
            }
            self.ask_focus(ChannelFocus::Field, Some(reason));
            return;
        }
        // F9: focus stays on the button, the new reason read once. A
        // refused stored join's line stays, and its own reason is read.
        let announce = if before == Some(ChannelStanding::NotJoinedNow) {
            self.line(ctx, channel).and_then(|l| l.reason)
        } else {
            self.line_refusal = Some((channel.clone(), reason.clone()));
            Some(reason)
        };
        self.ask_focus(ChannelFocus::LineButton(conversation), announce);
    }

    /// A Leave is counted, shown or carried out: one at a time.
    const fn leave_in_hand(&self) -> bool {
        self.dialog.is_some() || self.counting.is_some() || self.leaving.is_some()
    }

    pub(crate) fn dialog(&self, ctx: &Ctx) -> Option<LeaveDialogView> {
        let d = self.dialog.as_ref()?;
        let channel = drawn_channel(&d.channel);
        let counted = |n: u64, one: UiText, other: UiText| {
            (n > 0).then(|| Said::of(by_count(n, one, other)).with("n", n.to_string()))
        };
        let c = d.counts;
        let mut lines = vec![said_as(ctx, UiText::LeaveBody, UiText::LeaveBodyAs)];
        lines.extend(counted(
            c.unread,
            UiText::LeaveKeepsUnreadOne,
            UiText::LeaveKeepsUnreadOther,
        ));
        lines.extend(counted(
            c.kept,
            UiText::LeaveKeepsKeptOne,
            UiText::LeaveKeepsKeptOther,
        ));
        // One of the two, never both (`read_go_and_read_go_later_are_never_both`).
        if d.read_shown {
            lines.push(Said::of(if c.unread == 0 && c.kept == 0 {
                UiText::LeaveReadGo
            } else {
                UiText::LeaveReadGoLater
            }));
        }
        // A post whose attempt may have reached the channel is never said
        // to be unsent: it has its own line (STATE.md, A 2026-12-05;
        // `each_count_line_shows_only_when_not_zero`).
        // What the Leave carries is what these two lines say.
        let told = c.told();
        let maybe = told.may_have_reached;
        lines.extend(counted(
            told.pending - maybe,
            UiText::LeavePendingOne,
            UiText::LeavePendingOther,
        ));
        lines.extend(counted(
            maybe,
            UiText::LeavePendingMayHaveReachedOne,
            UiText::LeavePendingMayHaveReachedOther,
        ));
        if ctx.name.is_some() {
            lines.push(Said::of(UiText::LeaveOthers));
        }
        Some(LeaveDialogView {
            channel: d.channel.clone(),
            title: Said::of(UiText::LeaveTitle).with("channel", channel.clone()),
            lines,
            cancel: DialogCancel {
                text: UiText::Cancel,
                enabled: !d.running,
                in_tab_order: !d.running,
            },
            leave: LeaveControl {
                text: UiText::LeaveAction,
                running_name: d
                    .running
                    .then(|| Said::of(UiText::Leaving).with("channel", channel)),
                progress: d.running,
            },
            closes: !d.running,
        })
    }

    /// The counts of `channel`'s Leave were read, or could not be
    /// (`None`): with them the dialog opens, Cancel focused (F6); without,
    /// no dialog opens that cannot say how many posts it cancels, and the
    /// Leave is refused with nothing changed (STATE.md, A 2026-12-05).
    pub(crate) fn counted(
        &mut self,
        channel: &ChannelId,
        counts: Option<LeaveCounts>,
        read_shown: bool,
    ) {
        if self.counting.as_ref() != Some(channel) {
            return;
        }
        self.counting = None;
        match counts {
            None => self.leave_failed(channel, None, UiText::LeaveFailed),
            Some(counts) => {
                self.dialog = Some(Dialog {
                    channel: channel.clone(),
                    counts,
                    read_shown,
                    running: false,
                });
                self.ask_focus(ChannelFocus::LeaveCancel, None);
            }
        }
    }

    /// `said`, `LeaveFailed` or `LeaveFailedMorePending`, with Try again;
    /// focus on the overflow button (F13).
    fn leave_failed(&mut self, channel: &ChannelId, told: Option<LeaveTold>, said: UiText) {
        self.dialog = None;
        self.show_snackbar(
            Said::of(said).with("channel", drawn_channel(channel)),
            channel,
        );
        if let Some(snack) = self.snack.as_mut() {
            snack.try_again = true;
        }
        self.snack_retry = Some((channel.clone(), told));
        self.ask_focus(
            ChannelFocus::Overflow(ConversationKey::Channel(channel.clone())),
            None,
        );
    }

    /// How the Leave of `channel` ended. Done: the channel is left in this
    /// run, `ConfirmLeft` shows, and focus goes to Join again (F7, F10).
    pub(crate) fn leave_ended(&mut self, channel: &ChannelId, ending: &LeaveEnding) {
        let told = self
            .leaving
            .take_if(|(c, _)| c == channel)
            .map(|(_, told)| told);
        match ending {
            LeaveEnding::Done { .. } => {
                self.joined.remove(channel);
                self.refused.remove(channel);
                self.remember_left(channel.clone());
                if self
                    .line_refusal
                    .as_ref()
                    .is_some_and(|(c, _)| c == channel)
                {
                    self.line_refusal = None;
                }
                self.dialog.take_if(|d| &d.channel == channel);
                self.show_snackbar(
                    Said::of(UiText::ConfirmLeft).with("channel", drawn_channel(channel)),
                    channel,
                );
                self.ask_focus(
                    ChannelFocus::LineButton(ConversationKey::Channel(channel.clone())),
                    None,
                );
            }
            LeaveEnding::Failed => self.leave_failed(channel, told, UiText::LeaveFailed),
            // The told counts are stale: Try again asks for the counts, and
            // the snackbar says why the dialog comes back.
            LeaveEnding::MorePending => {
                self.leave_failed(channel, None, UiText::LeaveFailedMorePending);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_id_is_trimmed_and_loses_one_leading_hash() {
        assert_eq!(typed(" #test.one ").unwrap().as_str(), "test.one");
        assert_eq!(typed("\t#test.one\t").unwrap().as_str(), "test.one");
        assert_eq!(typed("test.one").unwrap().as_str(), "test.one");
        assert_eq!(typed("##x"), Err(IdProblem::First), "one # only");
        assert_eq!(typed("# x"), Err(IdProblem::First), "a space after the #");
        assert_eq!(typed("#"), Err(IdProblem::Needed));
        assert_eq!(typed(" \t "), Err(IdProblem::Needed));
        assert_eq!(trimmed(" #Test One "), "Test One");
    }

    /// Design acceptance 3's four inputs, exactly. Mutation: the length
    /// checked before the non-ASCII character -- 65 "é" are 130 bytes and
    /// read as too long.
    #[test]
    fn each_refused_id_names_its_first_fault_in_the_designs_order() {
        assert_eq!(typed("Test One"), Err(IdProblem::Space { position: 5 }));
        assert_eq!(typed(".x"), Err(IdProblem::First));
        let long = "a".repeat(129);
        assert_eq!(typed(&long), Err(IdProblem::TooLong { count: 129 }));
        assert_eq!(
            typed(&"é".repeat(65)),
            Err(IdProblem::Char {
                char: "é".to_owned(),
                position: 1
            })
        );
        assert_eq!(
            IdProblem::Space { position: 5 }.reason().english(),
            "A space at position 5 is not allowed in a channel ID."
        );
        assert_eq!(
            IdProblem::TooLong { count: 129 }.reason().english(),
            "A channel ID has at most 128 characters. This one has 129."
        );
    }

    /// The ux proposal as built: a position counts clusters, a letter with
    /// a combining mark is one character named whole, and an invisible or
    /// control character, or a space other than the ASCII one, is named by
    /// its code point while the rest of its cluster shows as itself
    /// (§5.1, step 3; acceptance 3). Mutations: positions counted in
    /// scalars -- the "!" after "é" reads at position 4; the space clause
    /// left out of `visible_id_char` -- the no-break space reads as a
    /// blank between the quotes.
    #[test]
    fn a_character_is_a_cluster_and_an_invisible_one_is_named_by_its_code_point() {
        // Acceptance 3, as written.
        for (typed_text, named) in [
            ("abe\u{301}c", "e\u{301}"),
            ("ab\u{200B}c", "<U+200B>"),
            ("ab\u{A0}c", "<U+00A0>"),
            ("aba\u{200D}c", "a<U+200D>"),
            // The other spaces, each a blank were it shown; U+0085 is a
            // control as well.
            ("ab\u{3000}c", "<U+3000>"),
            ("ab\u{2007}c", "<U+2007>"),
            ("ab\u{85}c", "<U+0085>"),
            ("ab\u{2028}c", "<U+2028>"),
        ] {
            assert_eq!(
                typed(typed_text),
                Err(IdProblem::Char {
                    char: named.to_owned(),
                    position: 3
                }),
                "{typed_text:?}"
            );
        }
        assert_eq!(
            typed("ae\u{301}x"),
            Err(IdProblem::Char {
                char: "e\u{301}".to_owned(),
                position: 2
            })
        );
        assert_eq!(
            typed("a\u{200B}b"),
            Err(IdProblem::Char {
                char: "<U+200B>".to_owned(),
                position: 2
            })
        );
        assert_eq!(
            typed("ab\tc"),
            Err(IdProblem::Char {
                char: "<U+0009>".to_owned(),
                position: 3
            })
        );
        assert_eq!(
            typed("ab!c"),
            Err(IdProblem::Char {
                char: "!".to_owned(),
                position: 3
            })
        );
        assert_eq!(
            IdProblem::Char {
                char: "!".to_owned(),
                position: 3
            }
            .reason()
            .english(),
            "\"!\" at position 3 is not allowed in a channel ID."
        );
    }

    /// Over every string of up to three characters from an alphabet that
    /// holds each class the grammar and the trim name, and at the length
    /// bound: `typed` is `Ok` exactly when the transport parses the
    /// trimmed text, and names the same id. Mutation: `.` left out of
    /// `allowed` -- "a.b" is refused here and parsed there.
    #[test]
    fn a_typed_id_is_accepted_exactly_when_the_transport_parses_it() {
        let alphabet = [
            "a", "Z", "0", ".", "_", ":", "/", "-", "#", " ", "\t", "é", "\u{200B}", "!", "\n",
        ];
        let mut inputs: Vec<String> = vec![String::new()];
        for _ in 0..3 {
            let mut longer = Vec::new();
            for s in &inputs {
                for c in alphabet {
                    longer.push(format!("{s}{c}"));
                }
            }
            inputs.extend(longer);
        }
        for n in [127, 128, 129] {
            inputs.push("a".repeat(n));
            inputs.push(format!("#{}", "b".repeat(n)));
            inputs.push(format!(" {}-", "c".repeat(n - 1)));
        }
        for input in &inputs {
            let ours = typed(input);
            let theirs = ChannelId::parse(trimmed(input));
            assert_eq!(
                ours.as_ref().ok().map(ChannelId::as_str),
                theirs.as_ref().ok().map(ChannelId::as_str),
                "{input:?}: {ours:?} against {theirs:?}"
            );
            if let Ok(whole) = ChannelId::parse(input.as_str()) {
                assert_eq!(ours.as_ref(), Ok(&whole), "{input:?} reads as itself");
            }
        }
    }
}
