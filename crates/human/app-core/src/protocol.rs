// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the model side asks of the facade side, and what the facade side
//! reports back. The two sides may live on different threads -- on the
//! desktop the facade runs on its own runtime, because `ipc-client` loses
//! its lease when a session's events go undrained -- so everything that
//! crosses is a plain value.

use interweave_human_chat_protocol::HumanChatV2;
use interweave_human_client_api::{
    AddressAnswer, AddressChangeFailure, AddressList, AddressProblem, ClientEvent, Destination,
    Diagnostics, Received, SendError, ShowAddresses, TrustList, TrustProblem, TrustSetFailure,
};
use interweave_human_store::RowId;
use interweave_human_ui_model::{
    CardOutcome, ContactChange, ConversationKey, DirectoryContact, IdentityView, ItemKey,
    ListedOutbound, MigratedCounts, NewestAsk, NewestRow, PageAsk, PageRows, Photo, PhotoAsk,
    PhotoEdit, Proposal, ProposalContext, ReplyAsk, StoredSummary, Table, TrustChange,
};
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};

/// What the model side hands the facade side, each naming the identity
/// it is for (plan §30): a wrapper at the crossing, so a [`Command`] stays
/// the same whichever identity carries it out. What comes back is each
/// identity's [`Update`]s by identity ([`crate::Routed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Crossing {
    /// Carry out `command` as `identity`.
    Command {
        /// The identity it is for.
        identity: EndpointId,
        /// What to carry out.
        command: Command,
    },
    /// Bring this identity in front ([`crate::Roster::set_front`]): sent
    /// after every command of the identity it replaces
    /// ([`crate::ModelSide::switch`]).
    Front(EndpointId),
}

/// What [`Command::MoveRoute`] carries: one route of a contact, the contact
/// it moves to, and what the person was told. A named struct behind a box
/// so that [`Command`] stays small.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RouteMove {
    /// The contact the route is under.
    pub source: String,
    /// The route's `PeerId`.
    pub peer: TransportIdentity,
    /// The route's `EndpointId`.
    pub endpoint: EndpointId,
    /// The contact it moves to.
    pub target: String,
    /// Whether the person was told the Move deletes `source`.
    pub said_last: Option<bool>,
}

/// A person's intent, resolved by the model, for the facade side to carry
/// out against the facade and the store.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Command {
    /// Send `draft` to the conversation `key`.
    Send {
        /// The conversation.
        key: ConversationKey,
        /// The text as the person wrote it.
        draft: String,
    },
    /// Mark an unread row read.
    MarkRead(RowId),
    /// Keep the read message `item`, from the copy `from`'s read or
    /// unkeep handed back.
    Keep {
        /// The item.
        item: ItemKey,
        /// The row whose read or unkeep handed back the content.
        from: (Table, RowId),
    },
    /// Remove Keep from a kept row.
    Unkeep(RowId),
    /// Retry a pending row now.
    Retry(RowId),
    /// Cancel a pending row.
    Cancel(RowId),
    /// Take a cancel back: restore the record the cancel of this row
    /// deleted, if the facade side still holds it.
    Restore(RowId),
    /// Let go of the record held for the Undo of this row's cancel: its
    /// snackbar closed.
    ForgetCancelled(RowId),
    /// Let go of the read copy a Keep of a now hidden message would have
    /// used, by the row whose read or unkeep handed it back.
    ForgetCopy((Table, RowId)),
    /// Join `channel` as this identity (design/2026-12-03-channel-join-leave.md
    /// §5.1; [`interweave_human_ui_model::ChannelAct::Join`]): a channel
    /// the configuration names or a stored join holds is answered at once,
    /// so is the 65th, and so is a Join with no session; otherwise the
    /// session is asked and the stored join committed in the turn that
    /// reads its answer. Every case ends with one [`Update::JoinEnded`].
    JoinChannel(ChannelId),
    /// Ask the session again for a stored join it refused (§8's Try again;
    /// [`interweave_human_ui_model::ChannelAct::JoinAgain`]): no row is
    /// written. Ends with one [`Update::JoinEnded`].
    JoinAgain(ChannelId),
    /// Try opening the session again.
    Reopen,
    /// Re-check storage now.
    RecheckStorage,
    /// Delete the store's row of what schema v14 discarded: the person
    /// pressed OK on the migration notice, and on nothing else
    /// (STATE.md §Migrations). The row is the client's, not an identity's,
    /// so whichever identity carries it out deletes the one row.
    ForgetMigrated,
    /// Read the trust of the identity this side speaks as: its own set,
    /// never the operator's list.
    ReadTrust,
    /// Make a trust change the person confirmed, for the identity this
    /// side speaks as: written into both members of its set.
    SetTrust(TrustChange),
    /// Read the addresses this device holds for reaching peers.
    ReadAddresses,
    /// Add these lines, all or none (ADR-0062 decision 4).
    AddAddresses(Vec<String>),
    /// Remove an address added here.
    RemoveAddress(String),
    /// Read this device's own addresses, for Show.
    ReadOwnAddresses,
    /// Accept the card an unread row holds: the row is read, the card
    /// verified again, and the contact written as its proposal said.
    AcceptCard {
        /// The row.
        row: RowId,
        /// The context the person was shown. The facade reads it again
        /// from the store and writes nothing when the two differ
        /// ([`Failure::ProposalChanged`]).
        shown: Box<ProposalContext>,
    },
    /// Decline it: the row is read, and nothing more is written.
    DeclineCard(RowId),
    /// Take back the last Accept or Decline, of this row: an accepted
    /// card's contact goes back to what it was, and the proposal returns,
    /// read, for the person to decide again (contact-cards design
    /// sections 5.4.2 and 5.4.3). Only while the facade side holds it.
    UndoCard(RowId),
    /// Let go of what the Undo of this row's Accept or Decline would have
    /// needed: its snackbar closed.
    ForgetCard(RowId),
    /// Send this identity's own card on a direct conversation's route,
    /// its photo with it when it has one: over the payload limit, nothing
    /// is sent ([`Failure::CardNotSent`]). Queued as the own card's Save
    /// is, and told `Done` only once its row is made, or `Failed` with
    /// nothing written, once: one not started
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] after its press is dropped
    /// ([`Failure::NotStarted`]); the share sheet stays up until then
    /// (contact-cards design 5.3, "While Share runs").
    ShareCard(ConversationKey),
    /// The same card without its photo, as the share sheet's Share
    /// without the photo confirmed it.
    ShareCardWithoutPhoto(ConversationKey),
    /// Prepare a photo chosen for the own card, as its file holds it, off
    /// the facade's own task, and hold it for the Save that names it
    /// ([`PhotoEdit::Prepared`](interweave_human_ui_model::PhotoEdit)).
    PrepareOwnPhoto {
        /// The image, as its file holds it.
        chosen: Vec<u8>,
        /// The model's number for this choice, which the answer carries.
        seq: u64,
        /// What it falls back to, as the model shows it.
        basis: interweave_human_ui_model::PhotoBasis,
    },
    /// Let go of the own card's prepared photo: its editor closed unsaved.
    ForgetOwnPhoto,
    /// The own card's editor removed its photo: unsaved, so a Save naming
    /// the prepared photo writes none.
    RemoveOwnPhoto,
    /// Write the identity's own card as the person edited it.
    SetOwnCard {
        /// The name.
        name: String,
        /// The surname, if any.
        surname: Option<String>,
        /// What happens to the photo.
        photo: PhotoEdit,
    },
    /// The person's own name for a contact.
    RenameContact {
        /// The contact.
        contact_id: String,
        /// The name.
        name: String,
    },
    /// The person's own photo for a contact, or its removal.
    SetContactPhoto {
        /// The contact.
        contact_id: String,
        /// What happens to the photo.
        photo: PhotoEdit,
    },
    /// Delete a contact, its routes and their recorded keys.
    DeleteContact(String),
    /// Take back the last delete of this contact, or removal of its
    /// photo: what was removed is written back as it was (contact-cards
    /// design section 6.3). Only while the facade side holds it.
    UndoContact {
        /// The contact.
        contact_id: String,
        /// What is taken back.
        change: ContactChange,
        /// The hold [`Update::ContactChanged`] named.
        hold: u64,
    },
    /// Let go of what that Undo would have needed, by its hold: its
    /// snackbar closed.
    ForgetContact(u64),
    /// Delete one route of a contact and its recorded key; the store
    /// refuses the contact's last.
    DeleteRoute {
        /// The contact.
        contact_id: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// Move one route of a contact to another contact of the identity,
    /// deleting the source when the route was its last (contact-cards
    /// design section 6.3); the store checks every condition again in the
    /// transaction that moves. `said_last` is what the person was told,
    /// `None` when nothing was (the command line).
    /// Boxed so the variant does not make every [`Command`] (and every
    /// `Result<_, Command>`) large.
    MoveRoute(Box<RouteMove>),
    /// Open the identity in front's key once more.
    RetryKey,
    /// What the windowed mode reads from the store as the person moves
    /// (design/2026-10-27-start-window.md): one variant, so the platforms
    /// that name every command name these once.
    Window(WindowCommand),
}

/// What the person did with an add form or the list of identities
/// (`design/2026-11-04-identities.md` §6.2; ADR-0061 decision 7): apart
/// from [`Command`], since it is no held identity's to carry out, and so
/// that no exhaustive match of a [`Command`] elsewhere changes with it.
/// One add form is open at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddAct {
    /// An add form opened. The form may open in any run; Create is
    /// offered only once a first-identity seed answered in this run
    /// ([`AddTold::Offered`]).
    Opened,
    /// Create, with the card the new identity is given. One that ends
    /// Created closes the form -- Done is a way of leaving it, and so a
    /// settle moment -- and the next [`Self::Opened`] opens a new form.
    /// One that does not start is told [`AddTold::NotStarted`].
    Create {
        /// The name.
        name: String,
        /// The surname, if any.
        surname: Option<String>,
        /// The photo as a card carries it: already prepared
        /// ([`crate::card_photo::prepare_photo`]'s bytes), or none.
        photo: Option<Vec<u8>>,
    },
    /// The form was left, by any way of leaving other than Done, which a
    /// Create ending Created makes itself: a settle moment. The app's
    /// end is not a leaving.
    Left,
    /// The list of identities opened: a settle moment.
    ListOpened,
    /// A photo was chosen on the add form: re-encode it for a card
    /// ([`crate::card_photo::prepare_photo`]), off the turn, and tell it
    /// [`AddTold::PhotoPrepared`] by `seq`. It belongs to no identity:
    /// nothing is written, and no held identity's photo changes. The form
    /// holds what comes back, and its Create carries the bytes.
    PreparePhoto {
        /// The file the person chose, as read.
        chosen: Vec<u8>,
        /// The choice's number, the form's: a later choice replaces it.
        seq: u64,
    },
}

/// A photo prepared for the add form's card: what Create carries, and
/// what the form shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPhoto {
    /// The re-encoded bytes, `image/jpeg`, within a card's bound.
    pub bytes: Vec<u8>,
    /// Those bytes decoded for display.
    pub shown: Photo,
}

/// What became of an [`AddAct`], or of a settle, for the form and the
/// list to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddTold {
    /// Create is offered: a first-identity seed answered in this run.
    Offered,
    /// Create is not offered yet: no seed answered in this run, and the
    /// form asks for one, waiting at most
    /// [`ADD_WAIT_MS`](interweave_human_transport_client::ADD_WAIT_MS).
    WaitsSeed,
    /// Create is not offered: the form's own seed ask ended unanswered.
    /// [`AddAct::Opened`] again -- the form's Try again -- asks once more;
    /// a seed answered meanwhile on another connection, by a trust act of
    /// any identity, is told [`Self::Offered`] at the next poll.
    NoSeed,
    /// A Create was refused because the seed is not answered and the
    /// form's own ask runs: [`Self::WaitsSeed`]'s meaning, told only in
    /// answer to a Create, so that a running Create ends on this and
    /// never on a `WaitsSeed` that answers an [`AddAct::Opened`]
    /// (`add_is_offered_only_once_the_first_seed_answered` and
    /// `a_create_before_the_new_rosters_seed_answers_waits_and_the_next_runs`
    /// in app-core's `tests/adding.rs`; `ModelSide`'s
    /// `a_stale_seed_told_does_not_end_a_running_create`).
    CreateWaitsSeed,
    /// A Create was refused because the seed is not answered and the
    /// form asks none: [`Self::NoSeed`]'s meaning, told only in answer to
    /// a Create (see [`Self::CreateWaitsSeed`]).
    CreateNoSeed,
    /// The card a Create carried is outside a card's bounds: nothing was
    /// made, written or sent.
    OutOfBounds,
    /// A Create did not start: no form was open -- none opened, or the
    /// last closed at Done -- or a Create of it was running. Nothing was
    /// made, written or sent.
    NotStarted,
    /// A Create ended. `card` is said for a Create that made the
    /// identity alone: whether its card was written.
    Ended {
        /// How it ended.
        outcome: interweave_human_transport_client::AddOutcome,
        /// For [`AddOutcome::Created`](interweave_human_transport_client::AddOutcome::Created):
        /// whether the card was saved. A card not saved still ends
        /// Created.
        card: Option<CardSaved>,
    },
    /// An identity is held from now on, by a Create or a settle: no
    /// restart, the identity in front unchanged.
    Held(EndpointId),
    /// An identity a Create made or a settle found could not be held
    /// yet -- the store unread, or as many held as a client holds -- and
    /// its hold is tried again at each later poll, [`Self::Held`] told
    /// when it is.
    NotHeld(EndpointId),
    /// As [`Self::NotHeld`], and no later poll tries it: the queue of
    /// identities waiting to be held is full. Told apart so that no retry
    /// is promised that will not happen; only a restart can hold it.
    NotHeldUntilRestart(EndpointId),
    /// The add form's [`AddAct::PreparePhoto`] numbered `seq` ended:
    /// `None` when the file cannot be used on a card (`PhotoUnusable`).
    PhotoPrepared {
        /// The choice's number, as the act carried it.
        seq: u64,
        /// The photo, prepared and decoded.
        photo: Option<FormPhoto>,
    },
}

impl AddTold {
    /// What came of an add act or a settle, as a log names it: its class,
    /// never the identity, its alias or anything its card says
    /// (`every_told_class_names_no_id_alias_or_name`). Kept beside the
    /// enum so that a variant added to it is named here, and no other
    /// package matches it whole.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        use interweave_human_transport_client::AddOutcome;
        match self {
            Self::Offered => "create offered",
            Self::WaitsSeed => "create waits for the first identity's seed",
            Self::NoSeed => "the first identity's seed was not answered",
            Self::CreateWaitsSeed => "create refused, waits for the first identity's seed",
            Self::CreateNoSeed => "create refused, the first identity's seed was not answered",
            Self::OutOfBounds => "the card is outside a card's bounds",
            Self::NotStarted => "create did not start",
            Self::Ended { outcome, card } => match (outcome, card) {
                (AddOutcome::Created { .. }, Some(CardSaved::Saved)) => "created, card saved",
                (AddOutcome::Created { .. }, Some(CardSaved::NotSaved)) => {
                    "created, card not saved"
                }
                (AddOutcome::Created { .. }, None) => "created",
                (AddOutcome::NotFinished, _) => "created, not finished",
                (AddOutcome::Failed, _) => "refused, nothing created",
                (AddOutcome::Unknown, _) => "outcome unknown",
                (AddOutcome::Limit, _) => "refused at the limit",
                (AddOutcome::KeyGone, _) => "the form's key is gone",
            },
            Self::Held(_) => "an identity is held from now on",
            Self::NotHeld(_) => "an identity is not held yet, tried again",
            Self::NotHeldUntilRestart(_) => {
                "an identity is not held, not tried again until restart"
            }
            Self::PhotoPrepared { photo: Some(_), .. } => "the form's photo was prepared",
            Self::PhotoPrepared { photo: None, .. } => "the form's photo cannot be used",
        }
    }
}

/// What the person did that changes an identity of the profile
/// (`design/2026-11-04-identities.md` §7; cards §5.2): apart from
/// [`Command`], as [`AddAct`] is, since a held identity's facade side
/// does not carry it out -- the roster does, over the identity's key, its
/// rows and its session together ([`crate::Roster::change`]) -- and so
/// that no exhaustive match of a [`Command`] elsewhere changes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityAct {
    /// The Remove dialog opened on this identity: the count of its
    /// messages that may already have arrived is asked
    /// ([`IdentityTold::RemoveCount`]).
    RemoveAsked(EndpointId),
    /// The dialog's Remove was pressed on this identity. It ends with
    /// [`IdentityTold::RemoveEnded`], once.
    Remove(EndpointId),
    /// Make this endpoint the profile's default: Make default on an
    /// identity, or the Undo of one, which may name a route that is no
    /// identity (cards §5.2, "A default that is no identity"). It ends
    /// with [`IdentityTold::DefaultEnded`], once.
    MakeDefault(EndpointId),
    /// Turn this identity on (`on` true) or off: Turn off of the first
    /// identity, Turn on of one that is off, or the Undo of a Turn off
    /// (cards §5.2). It ends with [`IdentityTold::EnabledEnded`], once.
    SetEnabled {
        /// The identity.
        identity: EndpointId,
        /// Whether it is turned on.
        on: bool,
    },
    /// The Replace dialog opened on this identity
    /// (`design/2026-10-24-identity-key.md` §5.2): the conversations its
    /// share-again list would hold are counted
    /// ([`IdentityTold::ReplaceCount`]), and the Remove list's count
    /// ([`IdentityTold::RemoveCount`]) with them.
    ReplaceAsked(EndpointId),
    /// Replace pressed on this identity (§5.3): its dialog's Replace, or,
    /// while a replaces record names it, Replace with no dialog, which
    /// settles the record. `told` is the count the dialog showed (0 where
    /// none was shown). Each change of its state is told with
    /// [`IdentityTold::Replace`].
    Replace {
        /// The identity replaced.
        identity: EndpointId,
        /// The matching count the person was told.
        told: u64,
    },
    /// Finish replacing pressed on this identity (§5.3): steps 2 to 5,
    /// after a settle of its record. `told` is the count the dialog
    /// "Finish replacing over the list's bound" showed, `None` where no
    /// dialog was shown: a list still to be written over its bound is
    /// then not written, and the count is told
    /// ([`IdentityTold::FinishCount`]) for the person to be asked.
    FinishReplacing {
        /// The identity replaced.
        identity: EndpointId,
        /// The count the dialog showed, if one did.
        told: Option<u64>,
    },
    /// The share-again list of this new identity is asked for: told with
    /// [`IdentityTold::ShareAgain`] (§5.4).
    ShareAgainAsked(EndpointId),
    /// Done on the share-again list of this new identity: every row of it
    /// goes (§5.4), told with [`IdentityTold::ShareAgain`].
    ShareAgainDone(EndpointId),
    /// Leave channel on `channel` of this identity
    /// (design/2026-12-03-channel-join-leave.md §7.2;
    /// [`interweave_human_ui_model::ChannelAct::CountLeave`]): what its
    /// dialog says is counted, told with [`IdentityTold::LeaveCount`].
    LeaveAsked {
        /// The identity.
        identity: EndpointId,
        /// The channel.
        channel: ChannelId,
    },
    /// The Leave dialog's Leave on `channel` of this identity
    /// ([`interweave_human_ui_model::ChannelAct::Leave`]): the stored join
    /// and the pending posts to the channel deleted in one transaction,
    /// then the facade's pending rows cancelled and the session's join
    /// ended. An identity act and not a [`Command`] because §7.2 bounds it
    /// from the press -- taken up at or past
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] it deletes nothing -- and only an
    /// identity act carries the press's moment to the facade. Ends with
    /// [`IdentityTold::LeaveEnded`], once.
    LeaveChannel {
        /// The identity.
        identity: EndpointId,
        /// The channel.
        channel: ChannelId,
        /// The two counts of pending posts the person was told of: a
        /// recount above either deletes nothing (STATE.md, A 2026-12-07).
        told: interweave_human_ui_model::LeaveTold,
    },
}

/// Where a Replace of an old identity stands, as its page shows it
/// (`design/2026-10-24-identity-key.md` §5.3, §5.4). Neutral: no toolkit
/// and no transport type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceState {
    /// No replaces record names it: Replace is offered, its dialog opens.
    Offered,
    /// Step 1, steps 2 to 5 or a settle of its record runs:
    /// `KeyReplacing`, Remove and Replace not offered.
    Running,
    /// Step 1 failed and no record is left: `KeyReplaceFailed`, Replace
    /// offered again (for this session).
    Failed,
    /// A record is kept whose add is not known: `KeyReplaceUnknown`,
    /// Replace offered, which settles it and opens no dialog.
    Unknown {
        /// The new identity the kept record names.
        new: EndpointId,
    },
    /// Step 1 registered `new` and steps 2 to 5 have not all run:
    /// `KeyReplaceUnfinished` and Finish replacing, with the line
    /// `trust_line` names under it where step 2 stopped at the trust
    /// overlay's row bound.
    Unfinished {
        /// The new identity.
        new: EndpointId,
        /// The line under `KeyReplaceUnfinished`, if any.
        trust_line: Option<TrustLine>,
    },
    /// The new identity's key is missing: `KeyReplaceNewKeyMissing` and
    /// Open {new}, no Finish replacing and no Replace.
    NewKeyMissing {
        /// The new identity.
        new: EndpointId,
    },
    /// The first identity's replacement is finished: the record naming it
    /// has its second mark set, step 5 having turned it off (§5.4).
    /// `KeyReplacedBy`, no Replace and no Finish replacing, whether it is
    /// on or off; the record stays while `new` exists.
    ReplacedBy {
        /// The new identity.
        new: EndpointId,
    },
    /// The first identity's replacement is finished, and a settle of its
    /// record -- the list lacking `new` -- could not tell whether `new`
    /// is still on the device, so the record is kept (§5.4, "A finished
    /// replacement whose new identity the list lacks"):
    /// `KeyReplacedByUnknown`, Replace offered, which settles the record
    /// again with no dialog and no key. The mark stays set.
    ReplacedByUnknown {
        /// The new identity the kept record names.
        new: EndpointId,
    },
    /// A settle of the first identity's record whose second mark is set
    /// runs (§5.4, "A finished replacement whose new identity the list
    /// lacks"), at a list moment, the app's open or Replace pressed on
    /// `ReplacedByUnknown`: `KeyReplacing` and the overflow disabled, as
    /// [`Self::Running`]'s, but the replacement stays finished, so Turn
    /// on stays in the overflow, disabled
    /// (`a_marked_settle_not_known_is_replaced_by_unknown_and_replace_settles_it`).
    ReplacedBySettling {
        /// The new identity the record names.
        new: EndpointId,
    },
}

/// The line under `KeyReplaceUnfinished` where step 2 stopped at the
/// trust overlay's row bound (§5.3, "Which line shows"). None is told
/// where that read was not answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustLine {
    /// `KeyReplaceTrustFull`, with `KeyReplaceTrustFullRemove` after it
    /// where `remove_line`.
    Full {
        /// Whether the node has an added identity other than the two.
        remove_line: bool,
    },
    /// `KeyReplaceTrustFullOutside`.
    Outside,
    /// `KeyReplaceTrustFullInherited`.
    Inherited,
}

/// One row of a new identity's share-again list (§5.4): the route, and
/// its title from the new identity's contact for it, `None` where it has
/// none (the route is then shown as the client shows a route).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareAgainRow {
    /// The remote peer.
    pub peer: TransportIdentity,
    /// The remote endpoint.
    pub endpoint: EndpointId,
    /// The new identity's contact's name for the route.
    pub title: Option<String>,
}

/// What became of an [`IdentityAct`], for the identities' views to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityTold {
    /// How many of `identity`'s messages waiting to be sent may already
    /// have arrived (`IdentityRemoveMayHaveReached`): that identity's
    /// alone, and none for an identity whose rows a Remove deleted.
    RemoveCount {
        /// The identity the dialog is on.
        identity: EndpointId,
        /// The count.
        count: u64,
    },
    /// How a Remove of `identity` ended. Done is told after the held list
    /// without it ([`crate::Roster::held_if_changed`]), as the view asks
    /// ([`interweave_human_ui_model::Identities::remove_ended`]).
    RemoveEnded {
        /// The identity.
        identity: EndpointId,
        /// How it ended.
        ending: interweave_human_ui_model::RemoveEnding,
    },
    /// The profile's endpoint list answered
    /// ([`interweave_human_ui_model::Identities::profile_told`]).
    Profile(interweave_human_ui_model::ProfileFacts),
    /// An identity left by the rule "An identity that cannot come back
    /// leaves with nothing of it left" (identities §7): told after the
    /// held list without it
    /// ([`interweave_human_ui_model::Identities::left`]).
    Left(EndpointId),
    /// How a change of the default to `to` ended
    /// ([`interweave_human_ui_model::Identities::default_ended`]); Done is
    /// told after the held list that names the new default.
    DefaultEnded {
        /// The endpoint the change made, or would have made, the default.
        to: EndpointId,
        /// How it ended.
        ending: interweave_human_ui_model::DefaultEnding,
    },
    /// How turning `identity` on or off ended
    /// ([`interweave_human_ui_model::Identities::enabled_ended`]); Done is
    /// told after the endpoint list's facts that show it made
    /// ([`Self::Profile`]).
    EnabledEnded {
        /// The identity.
        identity: EndpointId,
        /// Whether the change turned it on.
        on: bool,
        /// How it ended.
        ending: interweave_human_ui_model::DefaultEnding,
    },
    /// How many of `identity`'s conversations match the share-again
    /// list's predicate, and whether it holds own card rows not yet
    /// accepted, for the Replace dialog (§5.2, `KeyReplaceListOver` past
    /// `SHARE_AGAIN_CAP`, `KeyReplacePending`). Told once for every
    /// [`IdentityAct::ReplaceAsked`] that reaches a held identity whose
    /// rows no Remove deleted this run, read or not, so the dialog never
    /// waits on a count that is not coming
    /// (`a_count_that_cannot_be_read_is_told_as_none`). For an identity
    /// not held, or one whose rows a Remove deleted, nothing is told.
    ReplaceCount {
        /// The identity the dialog is on.
        identity: EndpointId,
        /// The matching conversations; `None` where they could not be
        /// counted: the dialog then opens as at or under the bound, no
        /// line held back, and the store's recount at the write stops the
        /// step where more match (§5.2, as the design owner ruled
        /// 2026-12-02).
        matching: Option<u64>,
        /// Whether it holds own card rows the transport has not accepted
        /// (`KeyReplacePending`); `None` where they could not be read.
        pending: Option<bool>,
        /// Whether it holds a stored join (`KeyReplaceChannels`); `None`
        /// where they could not be read: the dialog then says nothing of
        /// channels and refuses nothing (STATE.md A 2026-12-03 (iv);
        /// `a_join_table_that_cannot_be_read_says_nothing_and_refuses_no_replacement`).
        joined: Option<bool>,
    },
    /// A Finish replacing found more conversations matching than the list
    /// holds, with no dialog shown or past the count it showed: nothing
    /// of step 2 was written, and the person is asked with `matching`
    /// (§5.3, "Finish replacing over the list's bound").
    FinishCount {
        /// The identity replaced.
        identity: EndpointId,
        /// The matching conversations now.
        matching: u64,
    },
    /// Where a Replace of `identity` stands now: told at each change.
    Replace {
        /// The identity replaced.
        identity: EndpointId,
        /// Its state.
        state: ReplaceState,
    },
    /// A Replace or a Finish replacing pressed was not taken up, nothing
    /// changed, before step 1 or a settle started: a roster that changes
    /// no identity; an identity not held or partly removed; the first
    /// identity on a roster that does not replace it; a Remove, or
    /// another replacement or a settle, running; a store that cannot
    /// write (degraded); the `replaces` records that cannot be read; an
    /// old identity whose record says its replacement finished, except a
    /// Replace while it stands `ReplacedByUnknown`, which settles the
    /// record; or the new identity of a record not yet finished, while
    /// the record names it. A Turn running is no cause
    /// (`a_replace_is_taken_up_while_a_turn_runs`). The cause set is
    /// `Roster::replace_refused`'s, with `replace_act`'s refusal of a
    /// record that cannot be read. `finishing` names the action refused,
    /// since `KeyReplaceRefused` has one form for each, also for a press
    /// the model did not ask (identity-key §5.4, "Refused before step 1";
    /// `a_refusal_names_the_action_refused`).
    ReplaceRefused {
        /// The identity the press was on.
        identity: EndpointId,
        /// Finish replacing was refused, not Replace.
        finishing: bool,
    },
    /// The replacement is done (§5.4, `KeyReplaced`): the session's line,
    /// stored nowhere. Told after the held list without `old`, and the
    /// roster has brought `new` in front.
    Replaced {
        /// The new identity.
        new: EndpointId,
        /// The identity it replaced.
        old: EndpointId,
    },
    /// The share-again list of `new`, in its order (§5.4).
    ShareAgain {
        /// The new identity.
        new: EndpointId,
        /// Its rows.
        rows: Vec<ShareAgainRow>,
    },
    /// The profile's `channels.desired` names a channel: the first
    /// identity's Replace dialog says `KeyReplaceDesired` (identity-key
    /// §5.2). Told once, by a roster that replaces the first identity.
    DesiredChannels,
    /// What the Leave dialog of `channel` says
    /// ([`interweave_human_ui_model::UiModel::leave_counted`]): `None`
    /// where it could not be counted, the channel is the configuration's,
    /// or the identity is not held or its rows are gone -- no dialog then
    /// opens and nothing changes (STATE.md, A 2026-12-05). Told once for
    /// every [`IdentityAct::LeaveAsked`].
    LeaveCount {
        /// The identity.
        identity: EndpointId,
        /// The channel.
        channel: ChannelId,
        /// The counts.
        counts: Option<interweave_human_ui_model::LeaveCounts>,
    },
    /// How a Leave of `channel` ended
    /// ([`interweave_human_ui_model::UiModel::leave_ended`]): told once
    /// for every [`IdentityAct::LeaveChannel`].
    LeaveEnded {
        /// The identity.
        identity: EndpointId,
        /// The channel.
        channel: ChannelId,
        /// How it ended.
        ending: interweave_human_ui_model::LeaveEnding,
    },
}

impl IdentityTold {
    /// What became of an identity act, as a log names it: its class,
    /// never the identity, its alias or anything its card says
    /// (`every_identity_told_class_names_no_id_alias_or_name`). Kept
    /// beside the enum so that a variant added to it is named here, and
    /// no other package matches it whole.
    #[must_use]
    pub const fn class(&self) -> &'static str {
        use interweave_human_ui_model::{DefaultEnding, RemoveEnding};
        match self {
            Self::RemoveCount { .. } => "the remove dialog's count was read",
            Self::RemoveEnded { ending, .. } => match ending {
                RemoveEnding::Done => "removed",
                RemoveEnding::Refused => "remove refused, nothing changed",
                RemoveEnding::Unfinished => "remove not finished, the rows kept",
                RemoveEnding::UnfinishedRows => "remove not finished, the rows deleted",
            },
            Self::Profile(_) => "the endpoint list answered",
            Self::Left(_) => "an identity that cannot come back left",
            Self::DefaultEnded { ending, .. } => match ending {
                DefaultEnding::Done => "the default was set",
                DefaultEnding::Refused => "the default's change refused, nothing changed",
                DefaultEnding::Unknown => "the default's change not known",
            },
            Self::EnabledEnded { on, ending, .. } => match (on, ending) {
                (false, DefaultEnding::Done) => "an identity was turned off",
                (false, DefaultEnding::Refused) => "turning off refused, nothing changed",
                (false, DefaultEnding::Unknown) => "turning off not known",
                (true, DefaultEnding::Done) => "an identity was turned on",
                (true, DefaultEnding::Refused) => "turning on refused, nothing changed",
                (true, DefaultEnding::Unknown) => "turning on not known",
            },
            Self::ReplaceCount {
                matching: Some(_), ..
            } => "the replace dialog's count was read",
            Self::ReplaceCount { matching: None, .. } => "the replace dialog's count was not read",
            Self::FinishCount { .. } => "finish replacing asks with a new count",
            Self::Replace { state, .. } => match state {
                ReplaceState::Offered => "replace offered",
                ReplaceState::Running => "replace running",
                ReplaceState::Failed => "replace failed, no record left",
                ReplaceState::Unknown { .. } => "replace not known, the record kept",
                ReplaceState::Unfinished { .. } => "replace not finished",
                ReplaceState::NewKeyMissing { .. } => "replace cannot finish, the new key missing",
                ReplaceState::ReplacedBy { .. } => "replaced, the first identity kept",
                ReplaceState::ReplacedByUnknown { .. } => {
                    "replaced, the new identity not known, the record kept"
                }
                ReplaceState::ReplacedBySettling { .. } => "replaced, the record settling",
            },
            Self::ReplaceRefused {
                finishing: false, ..
            } => "replace refused, nothing changed",
            Self::ReplaceRefused {
                finishing: true, ..
            } => "finish replacing refused, nothing changed",
            Self::Replaced { .. } => "replaced",
            Self::ShareAgain { .. } => "the share-again list was read",
            Self::DesiredChannels => "the profile desires channels",
            Self::LeaveCount {
                counts: Some(_), ..
            } => "the leave dialog's counts were read",
            Self::LeaveCount { counts: None, .. } => "the leave dialog's counts were not read",
            Self::LeaveEnded { ending, .. } => match ending {
                interweave_human_ui_model::LeaveEnding::Done { .. } => "a channel was left",
                interweave_human_ui_model::LeaveEnding::Failed => "leave refused, nothing changed",
                interweave_human_ui_model::LeaveEnding::MorePending => {
                    "leave refused, more posts waiting than told"
                }
            },
        }
    }
}

/// Whether the card of a Create that made its identity was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardSaved {
    /// Written.
    Saved,
    /// Not written: the identity exists, named by its alias.
    NotSaved,
}

/// The windowed mode's reads.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WindowCommand {
    /// One page of the open conversation's stored rows, as the model asked
    /// it ([`UiModel::take_page_asks`](interweave_human_ui_model::UiModel::take_page_asks)).
    FetchPage(Box<PageAsk>),
    /// Every contact again, without their photos: the Contacts list's Try
    /// again.
    ReadContacts,
    /// One contact's photo, as it stood when the model asked.
    ReadPhoto(PhotoAsk),
    /// Whether a conversation stores a reply's target the model does not
    /// hold ([`UiModel::take_reply_asks`](interweave_human_ui_model::UiModel::take_reply_asks)).
    ReadReplyTarget(ReplyAsk),
    /// The newest row a conversation stores now, after the one its summary
    /// previewed left the store
    /// ([`UiModel::take_newest_asks`](interweave_human_ui_model::UiModel::take_newest_asks)).
    ReadNewest(NewestAsk),
}

/// The store at a windowed start (design/2026-10-27-start-window.md
/// section 3): the pending rows, each conversation's summary, the contacts
/// without their photos -- and no conversation's rows, which its opening
/// pages in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// Pending outbound rows: every one held, whatever the window.
    pub pending: Vec<ListedOutbound>,
    /// Each conversation the store shows a row of: its unread count and
    /// its newest row.
    pub summaries: Vec<StoredSummary>,
    /// The unread table's high-water mark, read with the counts: a row
    /// handed over later at or below it is in them already.
    pub counted_through: Option<RowId>,
    /// Unread rows of a kind this build cannot show: never shown, counted.
    pub undecodable_unread: usize,
    /// Kept rows likewise, and pending rows that do not decode.
    pub undecodable_other: usize,
    /// The unread cards pages of this facade set aside as corrupt, each
    /// with its conversation, which the model takes out of that
    /// conversation's unread count and counts among the rows not shown
    /// ([`Update::CardSetAside`]): carried by every start, so a model made
    /// again over the same facade (Android's window, made again in the
    /// same process) keeps what the facade will not tell a second time.
    /// At most [`crate::facade::TOLD_SET_ASIDE_CAP`].
    pub set_aside: Vec<(ConversationKey, RowId)>,
    /// Kept rows of a kind this build shows, counted in the store with
    /// the hidden ones: what a command line's `status` says, held rows or
    /// not (architect-cto's 01a18ecf Q1).
    pub kept: usize,
    /// The contacts, or the read's failure: no contact is then known, and
    /// none is written until a read succeeds (section 11).
    pub contacts: Result<Vec<DirectoryContact>, Failure>,
    /// The identity in front, when the root holds its key.
    pub identity: Option<IdentityView>,
    /// What schema v14 discarded, as the store's row counts it, until the
    /// person acknowledges it (design/2026-11-19-stage22-migration-notice.md):
    /// `None` when the store holds no row, when the row could not be read
    /// -- no notice then, and the row waits for the next open -- and
    /// after this side, or another side its roster holds, carried out
    /// [`Command::ForgetMigrated`] in this process.
    pub migrated: Option<MigratedCounts>,
    /// Why that row could not be read at this start, by class, when it
    /// could not: [`Self::migrated`] is `None` then and nothing is
    /// deleted, and the model side says the class once for the root's log
    /// ([`crate::Problem::MigratedNotRead`]). A class, never the row.
    pub migrated_unread: Option<Failure>,
    /// The identity's channels as the start reads them
    /// ([`interweave_human_ui_model::UiModel::channels_listed`]).
    pub channels: ChannelsStart,
    /// Each direct conversation whose `card_shared_at` holds a value, with
    /// it: a share is told once its Accepted writes it
    /// ([`Update::CardShared`]), and a start tells those written before,
    /// which Details shows and which keeps the empty conversation's offer
    /// away (contact-cards section 5.3).
    pub cards_shared: Vec<(ConversationKey, u64)>,
}

/// An identity's channels at a start (STATE.md, "An identity's joined
/// channels"): what lists a channel before any post, and which stored
/// joins the session does not hold now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelsStart {
    /// Its stored joins, each with its `joined_at`.
    pub joined: Vec<(ChannelId, u64)>,
    /// The configuration's channels its client was built with: the first
    /// identity's `channels.desired`, none for any other.
    pub configured: Vec<ChannelId>,
    /// Its stored joins the session was refused (`refused_rows`), as they
    /// stand at the start; a change later is [`Update::ChannelsRefused`].
    pub refused: Vec<ChannelId>,
}

/// What the facade side did, for the model side to apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// The store at start: its summaries, not its rows, which the open
    /// conversation pages in. Applied before anything else, since the model
    /// treats the pending rows it carries as authoritative.
    Started(Box<Start>),
    /// A page of the open conversation, as its [`WindowCommand::FetchPage`]
    /// asked: a failed read is that command's [`Update::Failed`].
    Page(Box<PageRows>),
    /// The store's answer to a [`WindowCommand::ReadReplyTarget`]: a
    /// failed read is that command's [`Update::Failed`].
    ReplyTarget {
        /// The ask it answers.
        ask: ReplyAsk,
        /// Whether the conversation stores the target as a row the app
        /// can show.
        stored: bool,
    },
    /// The store's answer to a [`WindowCommand::ReadNewest`]: a failed read
    /// is that command's [`Update::Failed`].
    Newest {
        /// The ask it answers.
        ask: NewestAsk,
        /// The conversation's newest unread or kept row the app can show,
        /// `None` when it holds none.
        newest: Option<NewestRow>,
    },
    /// Every contact, without their photos, read again: or why not, and
    /// none is then known.
    ContactDirectory(Result<Vec<DirectoryContact>, Failure>),
    /// A contact's photo as [`WindowCommand::ReadPhoto`] asked it: `None`
    /// when it cannot be decoded, or is no longer the one asked for.
    ContactPhoto {
        /// The contact.
        contact_id: String,
        /// The photo's time, as asked.
        photo_at: Option<u64>,
        /// The photo, decoded.
        photo: Option<Photo>,
    },
    /// The store again, after the facade reported unread content it holds
    /// but did not hand over (`ClientEvent::UnreadInStore`): each conversation's
    /// summary read again, with the unread table's mark read beside it,
    /// and no row of any conversation.
    SummariesListed {
        /// Each conversation's count and newest row.
        summaries: Vec<StoredSummary>,
        /// The unread table's high-water mark, read with the counts.
        counted_through: Option<RowId>,
        /// Unread rows of a kind this build cannot show: never shown,
        /// counted.
        undecodable: usize,
        /// Kept rows of a kind this build shows, counted again.
        kept: usize,
    },
    /// The summaries could not be read again, or a card committed unread
    /// could not be judged: content the store holds stays unshown until a
    /// later read of the summaries or the conversation's next page. Also
    /// told after a page that set aside a card whose context the store
    /// refuses as corrupt, which no later page shows while that damage
    /// stands.
    UnreadNotListed(Failure),
    /// An unread card a page set aside as corrupt, told once per row in a
    /// run beside [`Update::UnreadNotListed`]: the session takes it out of
    /// its conversation's unread count and into the count of rows not
    /// shown. Nothing is written, so it is counted as a card again at the
    /// next start.
    CardSetAside {
        /// The conversation whose page set it aside.
        conversation: ConversationKey,
        /// The card's row.
        row: RowId,
    },
    /// A message committed unread and handed over.
    Received(Received),
    /// A contact card committed unread and handed over: a proposal, which
    /// nothing writes to the contacts before the person accepts it.
    ReceivedCard(Box<Proposal>),
    /// A held proposal judged again after a contact changed
    /// ([`UiModel::card_judged`](interweave_human_ui_model::UiModel::card_judged)):
    /// it replaces a proposal the model holds and brings back none.
    ProposalJudged(Box<Proposal>),
    /// A proposal was accepted or declined: it is gone.
    CardResolved {
        /// Its row.
        row: RowId,
        /// What became of it.
        outcome: CardOutcome,
    },
    /// An Undo brought a resolved proposal back, read, judged as the
    /// store stands now.
    ProposalRestored(Box<Proposal>),
    /// An Undo of this row's answer was carried out, but its card could not
    /// be judged again, so its proposal does not return.
    ProposalNotRestored(RowId),
    /// Reading the cards failed: the cards or contacts after an answer or
    /// its Undo, so what is shown may lag the store; or the own cards on
    /// their way, before a turn or command, so a share accepted until the
    /// read holds may not be recorded.
    CardsNotRead(Failure),
    /// An own card was accepted and the store refused to record the share
    /// (`card_shared_at`): the facade writes it again at each turn until
    /// it holds, and says this once.
    ShareNotRecorded(Failure),
    /// A contact was deleted, or its photo removed, and the facade side
    /// holds what its Undo writes back.
    ContactChanged {
        /// The contact.
        contact_id: String,
        /// What changed.
        change: ContactChange,
        /// The facade side's hold for it, one per change: what its Undo
        /// and its release name.
        hold: u64,
    },
    /// A route was removed from its contact, and the facade side holds
    /// what its Undo writes back, under the contact Undo's hold
    /// (identities design section 10).
    RouteRemoved {
        /// The contact it left.
        contact_id: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
        /// The facade side's hold for it.
        hold: u64,
    },
    /// A route was moved to another contact, and the facade side holds
    /// what its Undo writes back, under the contact Undo's hold
    /// (contact-cards design section 6.3).
    RouteMoved {
        /// The contact it left.
        source: String,
        /// The contact it is under now.
        target: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
        /// Whether the Move deleted `source`, the route its last.
        source_deleted: bool,
        /// The facade side's hold for it.
        hold: u64,
    },
    /// A Move moved nothing: what it was asked under no longer held when
    /// the store checked it (identities design section 10). The contacts
    /// were read again before it.
    RouteNotMoved {
        /// The contact the route was under when the Move was asked.
        source: String,
        /// The route's `PeerId`.
        peer: TransportIdentity,
        /// The route's `EndpointId`.
        endpoint: EndpointId,
    },
    /// That Undo was carried out.
    ContactRestored {
        /// The contact.
        contact_id: String,
        /// What was taken back.
        change: ContactChange,
    },
    /// The facade side let go of a deleted contact's Undo, a removed
    /// route's or a moved route's: a route it held, or the route, came
    /// under a contact by an Accept, which one route never is under two
    /// contacts for, and which no Move undo can tell apart from the
    /// target's own values.
    ContactUndoWithdrawn(u64),
    /// The facade side let go of the Undo of every own card row's Cancel:
    /// a replacement's step 3, whether or not it then withdrew a row. A
    /// card row's Cancel snackbar closes with its Undo (identity-key
    /// §5.3).
    CardUndosWithdrawn,
    /// The identity in front, after its own card changed.
    IdentityShown(IdentityView),
    /// Whether the identity's own card fits the payload limit, with its
    /// photo, without it, or not at all: measured on a card built and
    /// signed as a share builds it, through the encoding a share sends,
    /// whenever the card, the key or this node's `PeerId` changed
    /// (contact-cards design 5.3, "Too large for this profile").
    CardFit(interweave_human_ui_model::CardFit),
    /// What preparing the own card's chosen photo `seq` came to: the photo
    /// as a share sends it, decoded for the preview, or `None` when it
    /// could not be read or prepared.
    OwnPhotoPrepared {
        /// The choice's number, as the command carried it.
        seq: u64,
        /// The photo, decoded.
        photo: Option<interweave_human_ui_model::Photo>,
    },
    /// The key was opened once more.
    KeyRetried(IdentityView),
    /// This identity's card was queued on `key` as pending `row`: not yet
    /// a share, which only its Accepted makes ([`Update::CardShared`]).
    CardQueued {
        /// The conversation.
        key: ConversationKey,
        /// Its pending row.
        row: RowId,
        /// The card's application id.
        app_message_id: String,
        /// The card as it went, for its own card row.
        card: interweave_human_ui_model::SentCard,
        /// When, on the wall clock.
        at: u64,
    },
    /// The conversation's card row reached Accepted by remote transport,
    /// and its `card_shared_at` is written (cards section 5.3): the share
    /// Details names. A card cancelled or never accepted says nothing.
    CardShared {
        /// The conversation.
        key: ConversationKey,
        /// When, on the wall clock.
        at: u64,
    },
    /// An event from the facade.
    Client(ClientEvent),
    /// How a [`Command::JoinChannel`] or [`Command::JoinAgain`] of
    /// `channel` ended ([`interweave_human_ui_model::UiModel::join_ended`]):
    /// in its own execute where it was answered at once, else in the turn
    /// that read the session's answer, after the stored join's commit.
    JoinEnded {
        /// The channel.
        channel: ChannelId,
        /// How it ended.
        outcome: interweave_human_ui_model::JoinOutcome,
    },
    /// The stored joins the session does not hold now changed -- refused
    /// at an open, or by a join asked after it -- told by the turn that
    /// reads the change ([`interweave_human_ui_model::UiModel::channels_refused`]).
    ChannelsRefused(Vec<ChannelId>),
    /// The facade's counters changed.
    Diagnostics(Diagnostics),
    /// This node's `PeerId`, once a session is ready and the facade
    /// knows it: Peers reads an address naming it as this device's own,
    /// whether or not the trust list was ever read (design section 5.2).
    ThisDevice(TransportIdentity),
    /// A send was committed as `row`.
    Sent {
        /// The conversation it was sent from.
        key: ConversationKey,
        /// Its pending row.
        row: RowId,
        /// Where it went.
        destination: Destination,
        /// What was sent.
        envelope: HumanChatV2,
        /// When, on the wall clock.
        at: u64,
    },
    /// A send was refused with no row: the composer keeps its text.
    SendRefused {
        /// The conversation.
        key: ConversationKey,
        /// The text that was refused.
        draft: String,
        /// Why.
        error: SendError,
    },
    /// An unread row was marked read.
    Read(RowId),
    /// `item` was kept as `row`.
    Kept {
        /// The item.
        item: ItemKey,
        /// Its kept row.
        row: RowId,
    },
    /// A kept row was unkept.
    Unkept(RowId),
    /// A pending row was cancelled as the person asked. `restorable`
    /// says whether the facade side holds the record an Undo restores.
    Cancelled {
        /// The cancelled row.
        row: RowId,
        /// Whether an Undo can restore it.
        restorable: bool,
    },
    /// The record cancelled as `cancelled` was restored as pending `row`.
    Restored {
        /// The row the cancel ended.
        cancelled: RowId,
        /// The restored row.
        row: RowId,
    },
    /// The daemon's answer to reading the identity's trust. A failure is
    /// the settings view's to say, not a command's: the command is `Done`.
    TrustRead(Result<TrustList, TrustProblem>),
    /// The daemon's answer to a trust change: the identity's trust read
    /// back, or why not and whether the change was made.
    TrustSet {
        /// The change.
        change: TrustChange,
        /// The answer.
        answer: Result<TrustList, TrustSetFailure>,
    },
    /// The runtime's answer to reading the addresses.
    AddressesRead(Result<AddressList, AddressProblem>),
    /// The runtime's answer to reading this device's own addresses.
    OwnAddressesRead(Result<ShowAddresses, AddressProblem>),
    /// The runtime's answer to an add of `lines`.
    AddressesAdded {
        /// The lines, as sent.
        lines: Vec<String>,
        /// The answer.
        answer: Result<AddressAnswer, AddressChangeFailure>,
    },
    /// The runtime's answer to a removal of `address`.
    AddressRemoved {
        /// The address.
        address: String,
        /// The answer.
        answer: Result<AddressAnswer, AddressChangeFailure>,
    },
    /// A command finished. Every command ends with this or `Failed`, so
    /// the model side can offer the same action again; an admin command
    /// whose answer is an update of its own is freed by that answer too.
    /// A settings command the daemon does not answer at once ends at a
    /// later turn, its answer then this (`FacadeSide::execute`), and one
    /// still held when the side closes ends with neither.
    Done(Command),
    /// A command could not be carried out; nothing changed.
    Failed {
        /// The command.
        command: Command,
        /// Why, as a class: never content.
        why: Failure,
    },
}

/// Why a command, or a listing, could not be carried out. A class, so it
/// can be logged and shown without carrying a message's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The content a Keep needs is no longer held this session: the
    /// facade side dropped its copy past [`crate::READ_COPY_CAP`].
    CopyGone,
    /// No such row: already read, kept, unkept, sent or cancelled.
    NoSuchRow,
    /// The store cannot record it now (unavailable, full, degraded).
    StorageUnavailable,
    /// The store refused it: a kept copy with this message's id already
    /// holds different content, or Keep is not allowed for it.
    Refused,
    /// A stored row could not be read back.
    Corrupt,
    /// Too many of the same action are still on their way: the cancels
    /// whose records an Undo may need ([`crate::CANCELLED_CAP`]). A Cancel
    /// the model side refuses so is logged as this and also told to the
    /// person (design §8, `UiModel::cancel_refused_too_many`).
    TooMany,
    /// The row held no card this build verifies on its route: nothing was
    /// written to the contacts.
    NotACard,
    /// The identity has no key to sign its card with, or no session says
    /// this node's `PeerId`: nothing was sent.
    NoIdentityKey,
    /// The card could not be sent: too large for the route, or refused
    /// before any row was made.
    CardNotSent,
    /// An edit outside a card's bounds: a name or surname too long, empty
    /// or holding a control character, or a photo that cannot be read or
    /// made to fit. Nothing was written.
    OutOfBounds,
    /// What Accept would do changed since the proposal was shown -- another
    /// card accepted on its route, a key recorded, a contact renamed.
    /// Nothing was written, and the proposal is given again as it stands
    /// ([`Update::ProposalJudged`]) for the person to decide.
    ProposalChanged,
    /// No facade took the command: the service was not running, or was
    /// stopping. Nothing was carried out (owner's finding P2-2).
    ServiceStopped,
    /// A facade took the command and stopped before it answered: it may
    /// have been carried out or not, and the store says which. Told only
    /// of a Share in flight at a stop (`ModelSide::stopped`,
    /// `fail_in_flight`), whose row is written in one transaction, so the
    /// share sheet says neither made nor not sent
    /// (`a_share_in_flight_at_a_stop_closes_the_sheet_and_says_nothing`).
    AnswerLost,
    /// A Save of the own card whose write had not started
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] after its photo was ready, or a
    /// Share not started that long after its press: dropped from the
    /// queue before its first statement. Nothing was written.
    NotStarted,
    /// A Save of the own card that waited for its new photo, which proved
    /// unusable: nothing was written, the name included (contact-cards
    /// design 5.2, "A photo that cannot be used, found while Save waits
    /// for it"). The editor's photo is what it showed before that choice.
    PhotoUnusable,
    /// A Save of the own card whose new photo was not ready
    /// [`crate::OWN_PHOTO_WAIT_MS`] after the press: nothing was written,
    /// and nothing it carried ever will be; the photo's preparation goes
    /// on for the editor (design 5.2, "A photo not ready within 30
    /// seconds").
    PhotoNotReady,
}

#[cfg(test)]
mod tests {
    use super::{AddTold, CardSaved};
    use interweave_human_transport_client::AddOutcome;
    use interweave_transport_api::{ChannelId, EndpointId};

    /// TM-45's rule for the add: no class a told names holds the
    /// identity's id, its alias or its card's name, for each variant built
    /// with an id and the alias `anna-rossi`, so the log line that asks
    /// for it carries nothing more; and each told names its own class.
    /// Mutation: the alias written into Created's class.
    #[test]
    fn every_told_class_names_no_id_alias_or_name() {
        let id = EndpointId::from_ed25519_public(&[7; 32]);
        let alias = "anna-rossi";
        let created = |card| AddTold::Ended {
            outcome: AddOutcome::Created {
                endpoint: id.clone(),
                alias: Some(alias.to_owned()),
            },
            card,
        };
        let ended = |outcome| AddTold::Ended {
            outcome,
            card: None,
        };
        let every = [
            AddTold::Offered,
            AddTold::WaitsSeed,
            AddTold::NoSeed,
            AddTold::CreateWaitsSeed,
            AddTold::CreateNoSeed,
            AddTold::OutOfBounds,
            AddTold::NotStarted,
            created(Some(CardSaved::Saved)),
            created(Some(CardSaved::NotSaved)),
            created(None),
            ended(AddOutcome::NotFinished),
            ended(AddOutcome::Failed),
            ended(AddOutcome::Unknown),
            ended(AddOutcome::Limit),
            ended(AddOutcome::KeyGone),
            AddTold::Held(id.clone()),
            AddTold::NotHeld(id.clone()),
            AddTold::NotHeldUntilRestart(id.clone()),
            AddTold::PhotoPrepared {
                seq: 1,
                photo: Some(super::FormPhoto {
                    bytes: vec![0xFF, 0xD8],
                    shown: interweave_human_ui_model::Photo {
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4],
                    },
                }),
            },
            AddTold::PhotoPrepared {
                seq: 2,
                photo: None,
            },
        ];
        let planted = [
            id.as_str().to_lowercase(),
            alias.to_owned(),
            "anna".to_owned(),
            "rossi".to_owned(),
        ];
        let mut classes = Vec::new();
        for told in &every {
            let class = told.class();
            assert!(!class.is_empty(), "{told:?} names no class");
            for word in &planted {
                assert!(
                    !class.to_lowercase().contains(word.as_str()),
                    "{told:?}'s class {class:?} names {word:?}"
                );
            }
            classes.push(class);
        }
        let mut distinct = classes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), classes.len(), "{classes:?}");
    }

    /// TM-45's rule for the identity acts, as the add's: no class names
    /// the identity's id, its alias or its card's name, and each told
    /// names its own class. Mutation: the id written into the count's
    /// class.
    #[test]
    fn every_identity_told_class_names_no_id_alias_or_name() {
        use super::IdentityTold;
        use interweave_human_ui_model::RemoveEnding;
        let id = EndpointId::from_ed25519_public(&[7; 32]);
        let ended = |ending| IdentityTold::RemoveEnded {
            identity: id.clone(),
            ending,
        };
        let defaulted = |ending| IdentityTold::DefaultEnded {
            to: id.clone(),
            ending,
        };
        let replace = |state| IdentityTold::Replace {
            identity: id.clone(),
            state,
        };
        // A channel named as a person might name one: no class carries it.
        let Ok(room) = ChannelId::parse("anna") else {
            panic!("a valid channel id");
        };
        let left = |ending| IdentityTold::LeaveEnded {
            identity: id.clone(),
            channel: room.clone(),
            ending,
        };
        let every = [
            IdentityTold::RemoveCount {
                identity: id.clone(),
                count: 3,
            },
            ended(RemoveEnding::Done),
            ended(RemoveEnding::Refused),
            ended(RemoveEnding::Unfinished),
            ended(RemoveEnding::UnfinishedRows),
            IdentityTold::Profile(interweave_human_ui_model::ProfileFacts::default()),
            IdentityTold::Left(id.clone()),
            defaulted(interweave_human_ui_model::DefaultEnding::Done),
            defaulted(interweave_human_ui_model::DefaultEnding::Refused),
            defaulted(interweave_human_ui_model::DefaultEnding::Unknown),
            IdentityTold::EnabledEnded {
                identity: id.clone(),
                on: false,
                ending: interweave_human_ui_model::DefaultEnding::Done,
            },
            IdentityTold::EnabledEnded {
                identity: id.clone(),
                on: true,
                ending: interweave_human_ui_model::DefaultEnding::Unknown,
            },
            IdentityTold::ReplaceCount {
                identity: id.clone(),
                matching: Some(2),
                pending: Some(true),
                joined: Some(true),
            },
            IdentityTold::ReplaceCount {
                identity: id.clone(),
                matching: None,
                pending: None,
                joined: None,
            },
            IdentityTold::FinishCount {
                identity: id.clone(),
                matching: 5_000,
            },
            replace(super::ReplaceState::Offered),
            replace(super::ReplaceState::Running),
            replace(super::ReplaceState::Failed),
            replace(super::ReplaceState::Unknown { new: id.clone() }),
            replace(super::ReplaceState::Unfinished {
                new: id.clone(),
                trust_line: None,
            }),
            replace(super::ReplaceState::NewKeyMissing { new: id.clone() }),
            replace(super::ReplaceState::ReplacedBy { new: id.clone() }),
            replace(super::ReplaceState::ReplacedByUnknown { new: id.clone() }),
            replace(super::ReplaceState::ReplacedBySettling { new: id.clone() }),
            IdentityTold::ReplaceRefused {
                identity: id.clone(),
                finishing: false,
            },
            IdentityTold::ReplaceRefused {
                identity: id.clone(),
                finishing: true,
            },
            IdentityTold::Replaced {
                new: id.clone(),
                old: id.clone(),
            },
            IdentityTold::ShareAgain {
                new: id.clone(),
                rows: Vec::new(),
            },
            IdentityTold::DesiredChannels,
            IdentityTold::LeaveCount {
                identity: id.clone(),
                channel: room.clone(),
                counts: Some(interweave_human_ui_model::LeaveCounts::default()),
            },
            IdentityTold::LeaveCount {
                identity: id.clone(),
                channel: room.clone(),
                counts: None,
            },
            left(interweave_human_ui_model::LeaveEnding::Done {
                cancelled: Vec::new(),
            }),
            left(interweave_human_ui_model::LeaveEnding::Failed),
            left(interweave_human_ui_model::LeaveEnding::MorePending),
        ];
        let planted = [
            id.as_str().to_lowercase(),
            "anna-rossi".to_owned(),
            "anna".to_owned(),
            "rossi".to_owned(),
        ];
        let mut classes = Vec::new();
        for told in &every {
            let class = told.class();
            assert!(!class.is_empty(), "{told:?} names no class");
            for word in &planted {
                assert!(
                    !class.to_lowercase().contains(word.as_str()),
                    "{told:?}'s class {class:?} names {word:?}"
                );
            }
            classes.push(class);
        }
        let mut distinct = classes.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), classes.len(), "{classes:?}");
    }
}
