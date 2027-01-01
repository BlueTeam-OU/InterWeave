// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The human client's UI model (plan §17 (6)): presentation state only,
//! pure and synchronous, between the transport facade and the views. Its
//! surface was agreed with the client's role before it was built (relay
//! seqs 10630, 10639, 10642; amended 10707, 10710, 10713): the
//! composition root feeds it what the
//! facade and the store did, a view renders what it returns, and a
//! person's actions come back as [`Intent`]s -- a view never reaches the
//! facade, the store, or IPC.
//!
//! It names the client's vocabulary (`interweave-human-client-api`) and
//! nothing that reaches a store, a transport or a toolkit (plan §17 P2).

#![forbid(unsafe_code)]

pub mod body;
mod channels;
pub mod cluster;
mod connect;
pub mod cut;
pub mod direction;
mod identities;
mod identity_add;
mod identity_default;
mod identity_flow;
mod identity_profile;
mod identity_remove;
mod identity_replace;
mod labels;
mod look;
mod mark;
mod migrated;
mod model;
mod order;
mod peers;
mod picker;
mod presence;
pub mod preview;
mod start_hold;
mod store_recovery;
mod trust;
mod unlock;
mod waiting;

pub use channels::{
    CancelledPost, ChannelAct, ChannelFocus, ChannelFocusAsk, ChannelLineView, ChannelSnackbar,
    ChannelStanding, ChannelsInput, IdProblem, JOIN_CAP, JoinControl, JoinOutcome, JoinPageView,
    JoinRefusalView, LEFT_CAP, LeaveControl, LeaveCounts, LeaveDialogView, LeaveEnding, LeaveTold,
    drawn_channel, trimmed as trimmed_channel_id, typed as typed_channel_id,
};
pub use connect::{Connect, ConnectFocus, ConnectGate, ConnectInput, ConnectLine, ConnectPhase};
pub use identities::{
    AddControl, AliasLine, Badge, ComposerLine, FrontOutcome, HeldChange, HeldIdentity,
    HeldProblem, IDENTITY_CAP, Identities, IdentitiesPage, IdentityFocus, IdentityIntent,
    IdentityKey, IdentityPageView, IdentityRow, IdentityState, LockedEntry, NotificationOpened,
    OverflowItem, PageItem, Pane, SWITCHING_HOLD_MS, Said, SendControl, ShownSwitchSnackbar,
    SwitchSnackbar, SwitchView, Switched, Switcher, SwitcherRow, Transition, TryAgainControl,
};
pub use identity_add::{
    AddDone, AddEnding, AddFocus, AddForm, AddFormView, AddFrom, AddIntent, AddValues,
    CreateControl, InPlace, Leave, PROGRESS_AFTER_MS,
};
pub use identity_default::{DefaultEnding, SnackbarUndo};
pub use identity_flow::{
    Effect, IdentityFlow, Notice, RecoveryReason, ScreenId, Start, StepFailed, UncheckedRefused,
    Words,
};
pub use identity_profile::{ProfileEndpoint, ProfileFacts};
pub use identity_remove::{DialogCancel, DialogRemove, RemoveDialogView, RemoveEnding};
pub use identity_replace::{
    BlockLine, ReplaceAction, ReplaceActionKind, ReplaceBlockView, ReplaceDialogKind,
    ReplaceDialogView, ReplaceStanding, SHARE_AGAIN_LIMIT, ShareAgainEntry, ShareAgainView,
    TrustLineKind, told_of,
};
/// The store row an intent names, as the model hands it to a view.
pub use interweave_human_core::RowId;
pub use labels::{
    ErrorClass, HostText, LabelKey, RuntimeHost, UiText, attention_class, by_count, channel_label,
    fill, isolated, outbound_label, placeholder_en, send_error_class, send_problem_class,
    session_problem_class, short_peer, visible_destination,
};
pub use look::{Avatar, AvatarHue, Day, LocalTime, Weekday, initials, local_time};
pub use migrated::{MigratedCounts, MigratedLine, MigratedNotice};
pub use model::cards::{
    AcceptLine, CardAnswer, CardFit, CardOutcome, CardSwipe, ContactRef, ContactRowTitle,
    ContactTrustLine, ContactView, IdentityView, KeyProblem, KeyStep, KeyView, MoveRefusal,
    NameProblem, NotSavedLine, NotSavedText, OwnKey, OwnPhotoStep, OwnSaid, OwnSaveEnd,
    OwnSaveState, Photo, PhotoBasis, PhotoChange, PhotoEdit, Proposal, ProposalContext,
    ProposalItem, ProposalNote, READ_PROPOSAL_CAP, RouteActions, RouteView, SentCard, ShareForm,
    ShareShown, ShareState, ValueChanges, name_problem,
};
pub use model::directory::{ContactsState, DirectoryContact, PHOTO_CAP, PhotoAsk, PhotoState};
pub use model::replies::ReplyAsk;
pub use model::route_move::{MoveConfirmation, MoveDialog, MoveInput, MoveRow};
pub use model::summaries::{NewestAsk, NewestRow, StoredSummary};
pub use model::window::{
    Anchor, DrawnAt, Edge, GapSpan, HELD_ROW_CAP, MarkKind, MarkPlace, PageAsk, PageEnd, PageMark,
    PageOrder, PageRows, WindowEvent, WindowInput, WindowMark,
};
pub use model::{
    Announce, Composer, Confirmation, ContactChange, ConversationKey, ConversationSummary,
    DEDUP_CAP, Direction, FocusTarget, HELD_UPDATE_CAP, Intent, ItemDiagnostics, ItemKey,
    ItemStatus, LastMessage, ListedInbound, ListedOutbound, MessageItem, Outcome, Released, Reply,
    Retention, RouteLabel, RowAction, SESSION_ITEM_CAP, SessionNotice, Snackbar, StartBusy,
    SwipeOffer, Table, TitleShows, Trust, UiModel, UndoClosed, ViewEvent,
};
pub use order::{compare_names, contact_order};
pub use peers::{
    ADDRESS_BOUND, AddNote, AddResult, Barred, BlockHeld, BlockProblem, BlockState, BlockView,
    CODE_LINES, ConnectAdd, LineSelection, LineSource, ListProblem, PeerRow, Peers, PeersFocus,
    PeersInput, PeersSnack, Refusal, RowReadBack, RowState, ScanControl, ScanVerdict, ShowProblem,
    ShowState, SnackHold, TYPED_LINES, TrustLine, is_address_list, lines_of,
};
pub use picker::{MAX_CHIPS, PHRASE_WORDS, PhraseEntry, Suggestions, WordPicker};
pub use presence::{PresenceGate, Prompted};
pub use start_hold::{BOUND_MS, STARTING_AFTER_MS, StartHold};
pub use store_recovery::{
    DiscardConfirmation, DiscardKind, Effect as StoreEffect, Phase as StorePhase, StoreRecovery,
    StoreScreen,
};
pub use trust::{EntryProblem, OutcomeFrom, TrustChange, TrustInput, TrustOutcome, TrustSettings};
pub use unlock::{
    KeyUnlock, PendingWay, ResealLeft, UnlockChange, UnlockEnded, UnlockFacts, UnlockLine,
    UnlockLineKind, UnlockReason, change as unlock_change,
};
pub use waiting::{age_text, announced_change, next_age_change, waiting_text};
