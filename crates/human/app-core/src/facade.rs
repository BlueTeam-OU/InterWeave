// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade side: owns the transport facade (and through it the store),
//! turns the model side's [`Command`]s into facade and store calls, and
//! reports what happened as [`Update`]s.
//!
//! It is driven, never self-driving: the root calls [`FacadeSide::turn`]
//! often enough that the session's events never wait long -- on the
//! desktop, from its own runtime, since a session whose events go
//! undrained stops answering keepalive pings and loses its lease.

use std::collections::{BTreeMap, HashMap, VecDeque};

use interweave_human_chat_protocol::Card;
use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_client_api::{
    AddressChangeFailure, AddressProblem, ClientEvent, Destination, Diagnostics, Inbound,
    OutboundUpdate, RowError, SendError, SessionState, TrustProblem, TrustSetFailure,
};
use interweave_human_store::identity_key::IdentityKey;
use interweave_human_store::{
    AcceptUndo, AcceptUndone, ContactRestored, DeletedContact, HumanStore, MoveUndone, MovedRoute,
    PhotoAccepted, ReadEphemeral, RemovedPhoto, RemovedRoute, RouteMoved, RouteRestored, RowId,
    StoreError,
};
use interweave_human_store::{CHANNEL_JOIN_CAP, JoinWritten};
use interweave_human_transport_client::{
    ADD_WAIT_MS, CancelledSend, ChangingAddresses, JoinError, JoinRefusal, JoinStarted,
    ReadingAddresses, ReadingOwnAddresses, ReadingTrust, SettingTrust, TransportClient,
};
use interweave_human_ui_model::{
    ConversationKey, JoinOutcome, PhotoBasis, PhotoEdit, Proposal, ProposalContext, Table,
    TrustChange,
};
use interweave_local_client_api::AdminBinding;
use interweave_transport_api::{ChannelId, EndpointId, TransportIdentity};

use crate::protocol::{Command, Failure, RouteMove, Start, Update, WindowCommand};
use crate::{cards, listing};
use interweave_human_ui_model::CardOutcome;

/// How many read-and-unkept copies the facade side holds for a later
/// Keep, at most. Each is a message's content, up to the 48 KiB payload
/// limit, so the bound is on memory as much as on count; past it the
/// oldest copy is dropped and a Keep of that message fails (reported as
/// [`Update::Failed`] with [`Failure::CopyGone`], nothing changed, and the
/// model stops offering it).
pub const READ_COPY_CAP: usize = 256;

/// How many cancelled records the facade side holds for an Undo, at most:
/// past it the oldest goes. The open snackbar's record is the newest answer
/// the model has applied, so only records of cancels still in flight are
/// newer, and the model side keeps at most this many minus two of them
/// (`ModelSide::turn`): the open record is never the one evicted, however
/// late the answers come. Records of closed snackbars are let go with
/// `ForgetCancelled` at the next turn, and any still held are older, so
/// evicted first. Each holds a message's bytes, up to the 48 KiB payload
/// limit, so this is about 3 MiB at most.
pub const CANCELLED_CAP: usize = 65;

/// How many set-aside card rows a run moves out of its counts and tells
/// ([`ToldRows`]): 256 per facade. Past it the 257th and later rows of a run
/// are neither moved nor told; they stay in their conversations' unread
/// counts as at a start. The memory is bounded (AGENTS.md section 6) and never
/// evicts: a row is moved once per session, and forgetting one would move
/// it a second time, taking a second card off the count. It is emptied whole
/// only by the identity's Remove, once its rows are deleted and no page can
/// meet them again (`FacadeSide::close_for_remove`,
/// `a_start_after_a_remove_carries_no_set_aside_rows`). Once it is full a
/// NEW row is not moved and not told: it stays counted as at a start, in
/// its conversation's unread count, the safe state
/// (`the_told_memory_is_bounded_and_never_forgets`).
pub const TOLD_SET_ASIDE_CAP: usize = 256;

/// The set-aside rows moved and told in this run, in the order met.
#[derive(Default)]
struct ToldRows(Vec<(ConversationKey, RowId)>);

impl ToldRows {
    /// Whether `row` is met now for the first time and there is room: it is
    /// kept from now on. False for a row held, and for any row once full.
    fn remember(&mut self, conversation: &ConversationKey, row: RowId) -> bool {
        if self.0.len() >= TOLD_SET_ASIDE_CAP || self.0.iter().any(|(_, r)| *r == row) {
            return false;
        }
        self.0.push((conversation.clone(), row));
        true
    }
}

#[cfg(test)]
mod told_rows_tests {
    use super::*;

    /// The memory never grows past its cap, a row held is not new, and a
    /// row met once full is not remembered and not new, nor is a held one
    /// forgotten. Mutations: the cap check removed -- the length passes the
    /// cap; the `contains` check removed -- a row is new twice.
    #[test]
    fn the_told_memory_is_bounded_and_never_forgets() {
        let mut told = ToldRows::default();
        let key = ConversationKey::Channel(
            interweave_transport_api::ChannelId::parse("general").expect("a channel"),
        );
        let cap = i64::try_from(TOLD_SET_ASIDE_CAP).unwrap();
        for n in 1..=cap {
            assert!(told.remember(&key, RowId::from_stored(n)), "first time");
        }
        assert!(
            !told.remember(&key, RowId::from_stored(1)),
            "held, so not new"
        );
        assert!(!told.remember(&key, RowId::from_stored(cap + 1)), "full");
        assert!(
            !told.remember(&key, RowId::from_stored(cap + 1)),
            "still not"
        );
        assert_eq!(told.0.len(), TOLD_SET_ASIDE_CAP);
        assert!(
            !told.remember(&key, RowId::from_stored(1)),
            "never forgotten"
        );
    }
}

/// How many received messages one turn hands over, at most.
const DRAIN_PER_TURN: usize = 64;

/// How many settings acts -- the trust read and change, the address
/// list, the own addresses, an add, a remove -- one facade side holds at
/// most, the one running and those queued behind it together. Only the
/// running one holds an administrative connection (its own); a queued
/// one has sent nothing.
/// Past it a command of those sends nothing and is answered at once as
/// not sent -- a read `Unavailable`, a change `NotMade(Unavailable)` --
/// with its `Done`
/// (`past_the_cap_a_settings_command_sends_nothing_and_is_answered_not_sent`).
pub const SETTINGS_ACT_CAP: usize = 8;

/// A settings act on its way, with what its answer's update names.
enum SettingsAct {
    ReadTrust(ReadingTrust),
    SetTrust(TrustChange, SettingTrust),
    ReadAddresses(ReadingAddresses),
    ReadOwnAddresses(ReadingOwnAddresses),
    AddAddresses(Vec<String>, ChangingAddresses),
    RemoveAddress(String, ChangingAddresses),
}

impl SettingsAct {
    /// The act `command` asks, started at `now` with nothing sent yet;
    /// `None` for any other command.
    fn start<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
        client: &TransportClient<B, A>,
        command: &Command,
        now: u64,
    ) -> Option<Self> {
        Some(match command {
            Command::ReadTrust => Self::ReadTrust(client.start_identity_trust(now)),
            Command::SetTrust(change) => Self::SetTrust(
                change.clone(),
                client.start_set_identity_trust(change.peer.clone(), change.allowed, now),
            ),
            Command::ReadAddresses => Self::ReadAddresses(client.start_addresses(now)),
            Command::ReadOwnAddresses => Self::ReadOwnAddresses(client.start_own_addresses(now)),
            // One add, all or none, whatever its lines (ADR-0062
            // decision 4): the facade chooses the method.
            Command::AddAddresses(lines) => Self::AddAddresses(
                lines.clone(),
                client.start_add_addresses(lines.clone(), now),
            ),
            Command::RemoveAddress(address) => Self::RemoveAddress(
                address.clone(),
                client.start_remove_address(address.clone(), now),
            ),
            _ => return None,
        })
    }

    /// The answer's update once the act has ended; `None` while it is
    /// waited for.
    fn poll<B: interweave_human_transport_client::SessionBinding, A: AdminBinding>(
        &mut self,
        client: &TransportClient<B, A>,
        now: u64,
    ) -> Option<Update> {
        Some(match self {
            Self::ReadTrust(act) => Update::TrustRead(client.poll_identity_trust(act, now)?),
            Self::SetTrust(change, act) => Update::TrustSet {
                answer: client.poll_set_identity_trust(act, now)?,
                change: change.clone(),
            },
            Self::ReadAddresses(act) => Update::AddressesRead(act.poll(now)?),
            Self::ReadOwnAddresses(act) => Update::OwnAddressesRead(act.poll(now)?),
            Self::AddAddresses(lines, act) => Update::AddressesAdded {
                answer: act.poll(now)?,
                lines: lines.clone(),
            },
            Self::RemoveAddress(address, act) => Update::AddressRemoved {
                answer: act.poll(now)?,
                address: address.clone(),
            },
        })
    }

    /// The answer of an act never sent: dropped at the cap, or queued
    /// until its bound had passed.
    fn not_sent(self) -> Update {
        match self {
            Self::ReadTrust(_) => Update::TrustRead(Err(TrustProblem::Unavailable)),
            Self::SetTrust(change, _) => Update::TrustSet {
                change,
                answer: Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
            },
            Self::ReadAddresses(_) => Update::AddressesRead(Err(AddressProblem::Unavailable)),
            Self::ReadOwnAddresses(_) => Update::OwnAddressesRead(Err(AddressProblem::Unavailable)),
            Self::AddAddresses(lines, _) => Update::AddressesAdded {
                lines,
                answer: Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            },
            Self::RemoveAddress(address, _) => Update::AddressRemoved {
                address,
                answer: Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            },
        }
    }
}

/// What an identity's row read of its key, held while the view a Remove
/// stopped after its key step owes is untold
/// ([`FacadeSide::row_key_problem`]): `None` inside is a key that opened.
#[derive(Debug)]
struct RowKey(Option<interweave_human_ui_model::KeyProblem>);

/// A settings act held by a facade side, with its command.
struct HeldAct {
    command: Command,
    act: SettingsAct,
    /// When its command was carried out: its bound is `ADD_WAIT_MS` from
    /// here, however long it waited in line.
    asked: u64,
    /// Whether it has been polled, so has run: an act not yet polled has
    /// sent nothing and opened no connection, since its future is lazy.
    running: bool,
    /// TEST/DEBUG BUILDS ONLY: an address change's answer the hook holds
    /// ([`crate::test_hooks::PEERS_ANSWER_HOLD_FILE_VARIABLE`]), and the
    /// turn's clock when it came.
    #[cfg(feature = "test-hooks")]
    answered: Option<(Update, u64)>,
}

/// The facade side of the root.
pub struct FacadeSide<B: interweave_human_transport_client::SessionBinding, A: AdminBinding> {
    client: TransportClient<B, A>,
    /// The identity its store speaks as: what a root names its updates by.
    speaks_as: EndpointId,
    wall: Box<dyn Fn() -> u64 + Send + Sync>,
    copies: ReadCopies<ReadEphemeral>,
    /// The records cancels deleted, for their snackbars' Undo, by row: let
    /// go when a snackbar closes or is replaced, or its Undo runs. More than
    /// one, since a cancel can run before the Undo of the snackbar it
    /// replaces (review F2 on #289); at most [`CANCELLED_CAP`], the oldest
    /// going first.
    cancelled: VecDeque<CancelledSend>,
    /// The rows of `cancelled` that held the identity's own card: what a
    /// replacement's step 3 lets go with their Undo
    /// ([`Self::withdraw_own_cards`]), let go with their record.
    cancelled_cards: std::collections::BTreeSet<RowId>,
    reported: Option<Diagnostics>,
    /// Each pending row's last reported status, until it is terminal: a
    /// listing shows a pending row as a first attempt, and the facade
    /// reports a row only when it changes, so a view listing after the
    /// facade has run is told these ([`Self::outbound_now`]), or a row
    /// the facade holds as not confirmed reads "Sending" until its next
    /// attempt fails (#304 F10).
    outbound: BTreeMap<RowId, OutboundUpdate>,
    /// Each own card row still pending, with its conversation: read from
    /// the store before the facade's first turn or command sends anything
    /// (`card_rows_read`), queued by Share, or brought back by an Undo of
    /// its Cancel. Held here because the store drops the row before its
    /// Accepted is told, and that Accepted is what writes `card_shared_at`
    /// (cards section 5.3).
    card_rows: BTreeMap<RowId, ConversationKey>,
    /// Whether the store's pending own card rows are in `card_rows`: read
    /// once, at the first turn or command -- not by a listing, which on
    /// Android waits for a view while the facade runs (#467 F1) -- and
    /// read again at the next while a read fails.
    card_rows_read: bool,
    /// Shares accepted whose `card_shared_at` write failed: written again
    /// at each turn until it holds (#467 F5), since the row that told it
    /// is gone, at the wall clock of the write that holds.
    shares_owed: Vec<ConversationKey>,
    /// The identity's own key, which signs its card: opened or made from
    /// the root's [`crate::KeySource`] ([`Self::set_key_source`]), or set
    /// directly by a test ([`Self::set_identity_key`]); without it nothing
    /// is shared. Opened again by Try again ([`Self::retry_key`]) and by a
    /// Remove that stopped after its key step ([`Self::key_removed`]),
    /// which finds no file. Not made anew here: the key is the identity
    /// (ADR-0067 decision 5).
    identity: Option<IdentityKey>,
    /// Where the key lives, when the root gave it ([`Self::set_key_source`]):
    /// what opens it again.
    key_source: Option<crate::KeySource>,
    /// Why the key could not be used, while it cannot. The session does
    /// not wait on it: an identity whose key is missing or refused is
    /// asserted and leased as any other, and only sharing its card stops
    /// (ADR-0067 decisions 3 and 5;
    /// `an_added_identity_without_its_key_is_leased_and_given_no_key`).
    /// Not so once a Remove of it deleted its rows: the roster then
    /// closes this side for good ([`Self::close_for_remove`]), turns it
    /// no more and hands it no command
    /// (`a_partly_removed_identity_is_never_leased_again_in_this_run`).
    key_problem: Option<interweave_human_ui_model::KeyProblem>,
    /// Whether the identity's own view is owed to the model since
    /// [`Self::key_removed`], a Try again whose view could not be read
    /// ([`Self::retry_key`]), or a Save whose view could not be read
    /// (`a_save_written_whose_view_cannot_be_read_is_done_and_told_next_turn`)
    /// changed it: told at the next turn, and again at each turn while the
    /// store cannot read it.
    key_view_owed: bool,
    /// Whether the own card's fit is owed to the model
    /// ([`Self::card_fit_due`]): from the start, and again whenever the
    /// card, the key or the session's `PeerId` -- each a part of the
    /// signed card the fit is measured on -- may have changed.
    card_fit: FitDue,
    /// What the identity's row read of its key when [`Self::key_removed`]
    /// or [`Self::retry_key`] changed it, held while the view it owes is
    /// untold: the row follows the page in the act that tells it, never a
    /// turn before
    /// (`the_row_follows_a_stopped_remove_in_the_turn_that_tells_the_page`).
    key_row_before: Option<RowKey>,
    /// The last Accept or Decline, held for its Undo until its snackbar
    /// closes ([`Command::ForgetCard`]) or the next one replaces it: one
    /// snackbar is up at a time, so one is held (message-swipe design
    /// section 6).
    card_undo: Option<Box<CardUndo>>,
    /// The last delete of a contact or removal of its photo, held for its
    /// Undo until its snackbar closes ([`Command::ForgetContact`]) or
    /// another change replaces it, as `card_undo` is.
    contact_undo: Option<Box<HeldContact>>,
    /// The last hold handed out: each change gets the next.
    contact_holds: u64,
    /// The own card editor's photo: held, or being prepared on a thread
    /// of its own, until a Save takes it or the editor lets it go.
    own_photo: OwnPhoto,
    /// The own card's Saves not yet written, in the order they were made:
    /// one that named a photo still being prepared waits for it, and the
    /// ones after it wait their turn, so a later edit never lands before
    /// an earlier one and none is dropped (contact-cards design 5.2:
    /// "Save waits for it"; #449 F3).
    own_saves: VecDeque<OwnSave>,
    /// How many times the editor's photo changed hands: each photo
    /// command and each Save that takes it counts one. A Save that wrote
    /// nothing gives its photo back only while this is still the count it
    /// took it at, so no later choice is overwritten.
    own_photo_epoch: u64,
    /// TEST/DEBUG BUILDS ONLY: the file whose existence holds the own
    /// photo's preparations ([`crate::test_hooks::OWN_PHOTO_HOLD_FILE_VARIABLE`]).
    #[cfg(feature = "test-hooks")]
    own_photo_hold: Option<std::path::PathBuf>,
    /// TEST/DEBUG BUILDS ONLY: the file whose existence holds the own
    /// card's Saves from starting their write
    /// ([`crate::test_hooks::OWN_SAVE_HOLD_FILE_VARIABLE`]).
    #[cfg(feature = "test-hooks")]
    own_save_hold: Option<std::path::PathBuf>,
    /// The share sheet's Shares not yet ended, in the order chosen: the
    /// front is taken up at once when it can be, else by the turns, and
    /// each ends once (`share_asks_due`).
    share_asks: VecDeque<ShareAsk>,
    /// TEST/DEBUG BUILDS ONLY: the share sheet's hook files. Boxed: the
    /// side is held inside futures that clippy's `large_futures` bounds.
    #[cfg(feature = "test-hooks")]
    share_hooks: Box<ShareHooks>,
    /// How many stored rows have been read and decoded ([`Self::rows_read`]).
    rows_read: u64,
    /// The card rows a page set aside that were already told as
    /// `UnreadNotListed`, oldest first, at most [`TOLD_SET_ASIDE_CAP`]. A
    /// row id is local and never reused (the unread table's AUTOINCREMENT,
    /// store `the_unique_key_and_the_autoincrement_are_part_of_the_verified_shape`),
    /// so it names the same card for the run.
    told_set_aside: ToldRows,
    /// The settings acts the daemon has not answered yet, in the order
    /// their commands were carried out. One runs at a time, the front: it
    /// alone is polled, at every turn and never awaited, so a daemon that
    /// stops answering holds no turn and no other command; the rest wait
    /// in line unpolled, nothing sent. The daemon admits few
    /// administrative connections, and the client holds one already for
    /// status, so acts on connections of their own at once crowd one
    /// another out (CI run 46381935879), and which of two writes the
    /// daemon calls superseded follows the order their connections were
    /// admitted in. At most [`SETTINGS_ACT_CAP`], running and queued; all
    /// dropped -- the running one's connection with it -- by a close.
    settings_acts: VecDeque<HeldAct>,
    /// TEST/DEBUG BUILDS ONLY: the file whose existence holds an address
    /// change's answer ([`crate::test_hooks::PEERS_ANSWER_HOLD_FILE_VARIABLE`]).
    #[cfg(feature = "test-hooks")]
    peers_answer_hold: Option<std::path::PathBuf>,
    /// [`Command::ForgetMigrated`] was carried out here, or by another
    /// side the same roster holds ([`Self::acknowledge_migrated`]): the
    /// person pressed OK, so a later start of this side carries no counts,
    /// even when the store refused the delete and the row is still there
    /// (the migration notice design, section 5:
    /// `an_acknowledgement_the_store_refuses_leaves_the_row_and_degrades_the_session`).
    migrated_acknowledged: bool,
    /// The configuration's channels (`channels.desired`) as this side's
    /// client was built with them: the first identity's, none for any
    /// other ([`Self::with_configured_channels`]). A Join of one is
    /// answered as the configuration's and writes no row.
    configured: Vec<ChannelId>,
    /// The channels the session was asked to join for a [`Command::JoinChannel`]
    /// or a [`Command::JoinAgain`], each until its answer is read: a
    /// channel is in it once, since the facade asks nothing new for a
    /// channel whose join is on its way.
    joins_asked: BTreeMap<ChannelId, JoinAsked>,
    /// The facade's events a Leave drained to read its cancelled posts'
    /// statuses, but those: reported by the next turn ahead of the
    /// client's own, in their order.
    held_events: Vec<ClientEvent>,
    /// The stored joins the session does not hold, as last told: at the
    /// start, then by the turn that saw them change.
    refused_told: std::collections::BTreeSet<ChannelId>,
    /// What came of the identity acts this side carries out alone
    /// ([`crate::Facade::change`] on a side alone), until taken.
    change_told: Vec<crate::protocol::IdentityTold>,
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): the
    /// faults a test lays on the windowed reads.
    #[cfg(feature = "test-hooks")]
    faults: Option<std::sync::Arc<crate::test_hooks::StoreFaults>>,
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): the
    /// posts a Leave's race committed where nothing could be told
    /// ([`Self::change_alone`]), told by the next turn.
    #[cfg(feature = "test-hooks")]
    raced: Vec<Update>,
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): the
    /// channel a `post-held` race posts to at the first moment the attempts are
    /// held.
    #[cfg(feature = "test-hooks")]
    race_held: Option<ChannelId>,
}

/// A windowed read a test build can lay a fault on.
#[derive(Debug, Clone, Copy)]
enum Hooked {
    Page,
    Contacts,
    StartListing,
    UnreadListing,
    OwnCards,
    ShareRecord,
    OwnView,
    JoinCommit,
    LeaveCounts,
    LeaveDelete,
}

/// Which call a Join the session was asked for came from: the person's
/// Join, whose answer joined commits a stored join, or a Try again of a
/// stored join the session refused, whose row is committed already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JoinAsked {
    Join,
    Again,
}

/// What the own card's editor holds of its photo, on the facade side.
#[derive(Default)]
enum Held {
    /// The saved card's: nothing chosen, or a choice that came to nothing
    /// over it.
    #[default]
    Card,
    /// Removed in the editor: a Save writes no photo.
    Removed,
    /// Prepared for the model's choice `seq`: these bytes, exactly what a
    /// share sends.
    Photo {
        seq: u64,
        bytes: Vec<u8>,
        /// What it replaced, which a later choice may still name: the model
        /// may not have taken this answer yet (#449 F4).
        under: Box<Held>,
    },
}

impl Held {
    /// The photo a choice's basis names in what this side holds: the
    /// prepared photo of that choice, found under any answer the model has
    /// not taken, else the card's; a removal; or the card's.
    fn named(self, basis: PhotoBasis) -> Self {
        let PhotoBasis::Prepared(wanted) = basis else {
            return match basis {
                PhotoBasis::Removed => Self::Removed,
                PhotoBasis::Card | PhotoBasis::Prepared(_) => Self::Card,
            };
        };
        let mut held = self;
        loop {
            match held {
                Self::Photo { seq, bytes, .. } if seq == wanted => {
                    return Self::Photo {
                        seq,
                        bytes,
                        under: Box::new(Self::Card),
                    };
                }
                Self::Photo { under, .. } => held = *under,
                Self::Card | Self::Removed => return Self::Card,
            }
        }
    }

    /// What a preparation came to: its photo over its fallback, or the
    /// fallback.
    fn prepared(prepared: Option<Vec<u8>>, seq: u64, fallback: Self) -> Self {
        match prepared {
            Some(bytes) => Self::Photo {
                seq,
                bytes,
                under: Box::new(fallback),
            },
            None => fallback,
        }
    }
}

/// A choice being prepared: a decode and an encode of a camera-sized
/// image, kept off the task that carries messages.
struct Preparing {
    /// The model's number for the choice, which the answer carries.
    seq: u64,
    done: std::sync::mpsc::Receiver<Option<Vec<u8>>>,
    /// What the editor showed before the choice, which stands should it
    /// come to nothing (design 5.2).
    fallback: Held,
}

/// Where a preparation stands.
enum Answer {
    /// Still running.
    Waiting,
    /// Over: the photo, or `None` when nothing could be prepared.
    Came(Option<Vec<u8>>),
}

impl Preparing {
    fn answer(&self) -> Answer {
        match self.done.try_recv() {
            Ok(prepared) => Answer::Came(prepared),
            Err(std::sync::mpsc::TryRecvError::Empty) => Answer::Waiting,
            // The thread went without an answer: nothing was prepared.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Answer::Came(None),
        }
    }
}

/// The own card editor's photo, on the facade side.
enum OwnPhoto {
    Held(Held),
    Preparing(Preparing),
}

/// A Share of the own card (contact-cards design 5.3, "While Share
/// runs"), not yet ended.
///
/// Its queue bound is decided at take-up, as a Save's is: one not
/// started [`crate::CHANGE_QUEUE_WAIT_MS`] after its press is dropped
/// before anything is written and ends [`Failure::NotStarted`]
/// (`a_share_not_started_within_its_bound_is_dropped_and_writes_nothing`).
/// Once started, it ends when its work does: its row made and told
/// `Done`, or nothing sent and told `Failed`.
struct ShareAsk {
    /// [`Command::ShareCard`] or [`Command::ShareCardWithoutPhoto`].
    command: Command,
    /// When the person chose it, on the caller's clock.
    asked_at: u64,
    /// When its work started, once it has: its bound no longer applies.
    started_at: Option<u64>,
}

/// TEST/DEBUG BUILDS ONLY: the files the share sheet's hooks read.
#[cfg(feature = "test-hooks")]
struct ShareHooks {
    /// Holds the Shares from starting while it exists
    /// ([`crate::test_hooks::SHARE_START_HOLD_FILE_VARIABLE`]).
    start_hold: Option<std::path::PathBuf>,
    /// Holds a started Share's work and says how it ends
    /// ([`crate::test_hooks::SHARE_HOLD_FILE_VARIABLE`]).
    work_hold: Option<std::path::PathBuf>,
    /// Names a lower payload limit, read at each turn and each command
    /// ([`crate::test_hooks::PAYLOAD_LIMIT_FILE_VARIABLE`]).
    payload_limit: Option<std::path::PathBuf>,
}

/// What a started Share's work does now, under a test's hold: always
/// [`Self::Run`] in a build without the hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShareWork {
    /// It runs: its row is made, or it sends nothing as the client says.
    Run,
    /// It waits, nothing written.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    Held,
    /// It ends having sent nothing, nothing written.
    #[cfg_attr(not(feature = "test-hooks"), allow(dead_code))]
    Nothing,
}

/// A Save of the own card, not yet written.
///
/// Its queue bound (contact-cards design 5.2) is decided once, at the
/// take-up that would start its write (`own_saves_due`): a Save
/// whose write has not started [`crate::CHANGE_QUEUE_WAIT_MS`] after its
/// photo was ready is dropped before its first statement and ends
/// [`Failure::NotStarted`]. The bound is the queue's, so it is kept here
/// and no timer in a view can fire while the write still lands. Two
/// limits: the drop is decided at take-up, so on this one task a Save
/// behind a long command learns its ending only when that command ends;
/// and a photo that was still being prepared counts as ready at the
/// `now` of the call that first saw it arrive, not at its true moment.
///
/// Every Save ends exactly once, told as `Done` when its write landed
/// and as `Failed` otherwise, never `Done` at the press
/// (`a_saves_done_comes_once_and_only_once_it_is_written`): before its
/// photo, a photo still being prepared [`crate::OWN_PHOTO_WAIT_MS`] after
/// the press ends it [`Failure::PhotoNotReady`] at the first turn at or
/// past that bound, and one that comes back unusable ends it
/// [`Failure::PhotoUnusable`]; nothing is written in either. One limit: a
/// preparation whose unusable answer this side had taken, but the model
/// not yet, when the person pressed Save is the editor's fallback
/// already, so that Save writes the card without the new photo.
struct OwnSave {
    command: Command,
    /// The editor's photo as the Save took it: held, or still being
    /// prepared.
    photo: OwnPhoto,
    /// The photo it waited for came back unusable: `photo` holds what it
    /// fell back to, which goes back to the editor.
    unusable: bool,
    /// [`FacadeSide::own_photo_epoch`] once it took the photo.
    epoch: u64,
    /// When the person pressed Save, on the caller's clock.
    asked_at: u64,
    /// When the photo was ready: the press for a held photo, the call that
    /// saw a prepared one arrive otherwise.
    ready_at: Option<u64>,
}

/// What a Save writes for the own card's photo, resolved against what the
/// editor held.
#[derive(Clone, Copy)]
enum OwnCardPhoto<'a> {
    /// The card's, as it is.
    Keep,
    /// None.
    Remove,
    /// These bytes, which this side prepared.
    Prepared(&'a [u8]),
    /// An image as its file holds it, prepared as the write starts.
    Chosen(&'a [u8]),
}

/// A contact's change held for its Undo, by the hold the model names it by.
struct HeldContact {
    hold: u64,
    undo: ContactUndo,
}

/// What the Undo of a contact's change writes back.
enum ContactUndo {
    /// A deleted contact, with the routes it held: an Accept that puts one
    /// of them under a contact withdraws it.
    Deleted {
        deleted: DeletedContact,
        routes: Vec<(TransportIdentity, EndpointId)>,
    },
    /// A removed photo.
    Photo(RemovedPhoto),
    /// A route removed from its contact, by its `PeerId` and `EndpointId`:
    /// an Accept that puts the route under a contact withdraws it.
    Route {
        removed: RemovedRoute,
        peer: TransportIdentity,
        endpoint: EndpointId,
    },
    /// A route moved to another contact, by its `PeerId` and
    /// `EndpointId`: an Accept on the route withdraws it.
    Moved {
        moved: MovedRoute,
        peer: TransportIdentity,
        endpoint: EndpointId,
    },
}

impl ContactUndo {
    fn contact_id(&self) -> &str {
        match self {
            Self::Deleted { deleted, .. } => deleted.contact_id(),
            Self::Photo(removed) => removed.contact_id(),
            Self::Route { removed, .. } => removed.contact_id(),
            Self::Moved { moved, .. } => moved.source(),
        }
    }

    const fn change(&self) -> interweave_human_ui_model::ContactChange {
        match self {
            Self::Deleted { .. } => interweave_human_ui_model::ContactChange::Deleted,
            Self::Photo(_) => interweave_human_ui_model::ContactChange::PhotoRemoved,
            Self::Route { .. } => interweave_human_ui_model::ContactChange::RouteRemoved,
            Self::Moved { .. } => interweave_human_ui_model::ContactChange::RouteMoved,
        }
    }
}

/// What the Undo of an Accept or a Decline needs: the card's read copy,
/// which the proposal returns with, and for an Accept what the store
/// writes back.
struct CardUndo {
    row: RowId,
    held: ReadEphemeral,
    accept: Option<AcceptUndo>,
}

impl<B: interweave_human_transport_client::SessionBinding, A: AdminBinding> FacadeSide<B, A> {
    /// Wrap a facade, `wall` the wall clock in Unix milliseconds. A sent
    /// message names as its `from_endpoint` the endpoint the facade
    /// leases ([`TransportClient::endpoint`]), which an open may move.
    pub fn new(
        mut client: TransportClient<B, A>,
        wall: impl Fn() -> u64 + Send + Sync + 'static,
    ) -> Self {
        let speaks_as = client.store_mut().identity().clone();
        #[cfg(feature = "test-hooks")]
        client.hold_attempts_while(crate::test_hooks::env_send_hold_file());
        Self {
            client,
            speaks_as,
            wall: Box::new(wall),
            copies: ReadCopies::default(),
            cancelled: VecDeque::new(),
            cancelled_cards: std::collections::BTreeSet::new(),
            reported: None,
            outbound: BTreeMap::new(),
            card_rows: BTreeMap::new(),
            card_rows_read: false,
            shares_owed: Vec::new(),
            identity: None,
            key_source: None,
            key_problem: None,
            key_view_owed: false,
            card_fit: FitDue::Owed,
            key_row_before: None,
            card_undo: None,
            contact_undo: None,
            contact_holds: 0,
            own_photo: OwnPhoto::Held(Held::Card),
            own_saves: VecDeque::new(),
            own_photo_epoch: 0,
            #[cfg(feature = "test-hooks")]
            own_photo_hold: crate::test_hooks::env_own_photo_hold_file(),
            #[cfg(feature = "test-hooks")]
            own_save_hold: crate::test_hooks::env_own_save_hold_file(),
            share_asks: VecDeque::new(),
            #[cfg(feature = "test-hooks")]
            share_hooks: Box::new(ShareHooks {
                start_hold: crate::test_hooks::env_share_start_hold_file(),
                work_hold: crate::test_hooks::env_share_hold_file(),
                payload_limit: crate::test_hooks::env_payload_limit_file(),
            }),
            rows_read: 0,
            told_set_aside: ToldRows::default(),
            settings_acts: VecDeque::new(),
            #[cfg(feature = "test-hooks")]
            peers_answer_hold: crate::test_hooks::env_peers_answer_hold_file(),
            migrated_acknowledged: false,
            configured: Vec::new(),
            joins_asked: BTreeMap::new(),
            held_events: Vec::new(),
            refused_told: std::collections::BTreeSet::new(),
            change_told: Vec::new(),
            #[cfg(feature = "test-hooks")]
            faults: None,
            #[cfg(feature = "test-hooks")]
            raced: Vec::new(),
            #[cfg(feature = "test-hooks")]
            race_held: None,
        }
    }

    /// A side told the configuration's channels its client was built with
    /// (`ClientConfig::channels`): the first identity's `channels.desired`,
    /// which a Join answers as the configuration's and a Leave never
    /// leaves (`a_leave_of_the_configurations_channel_is_refused_also_with_a_row`).
    /// A side not told holds none.
    #[must_use]
    pub fn with_configured_channels(mut self, channels: Vec<ChannelId>) -> Self {
        self.configured = channels;
        self
    }

    /// TEST/DEBUG BUILDS ONLY: hold every own photo preparation made from
    /// now on while `file` exists, as
    /// [`crate::test_hooks::OWN_PHOTO_HOLD_FILE_VARIABLE`] names one; `None`
    /// lifts it for the preparations after.
    #[cfg(feature = "test-hooks")]
    pub fn hold_own_photos_while(&mut self, file: Option<std::path::PathBuf>) {
        self.own_photo_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY: hold the own card's Saves from starting
    /// their write while `file` exists, as
    /// [`crate::test_hooks::OWN_SAVE_HOLD_FILE_VARIABLE`] names one; `None`
    /// lifts it.
    #[cfg(feature = "test-hooks")]
    pub fn hold_own_saves_while(&mut self, file: Option<std::path::PathBuf>) {
        self.own_save_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY: hold the Shares from starting while `file`
    /// exists, as [`crate::test_hooks::SHARE_START_HOLD_FILE_VARIABLE`]
    /// names one; `None` lifts it.
    #[cfg(feature = "test-hooks")]
    pub fn hold_share_starts_while(&mut self, file: Option<std::path::PathBuf>) {
        self.share_hooks.start_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY: hold a started Share's work while `file`
    /// exists, ended as it says, as
    /// [`crate::test_hooks::SHARE_HOLD_FILE_VARIABLE`] names one; `None`
    /// lifts it.
    #[cfg(feature = "test-hooks")]
    pub fn hold_shares_while(&mut self, file: Option<std::path::PathBuf>) {
        self.share_hooks.work_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY: read the payload limit from `file` at each
    /// turn and each command, as
    /// [`crate::test_hooks::PAYLOAD_LIMIT_FILE_VARIABLE`] names one; `None`
    /// lifts it at the next of either.
    #[cfg(feature = "test-hooks")]
    pub fn limit_payload_from(&mut self, file: Option<std::path::PathBuf>) {
        self.share_hooks.payload_limit = file;
    }

    /// TEST/DEBUG BUILDS ONLY: the payload limit read from its file
    /// ([`Self::limit_payload_from`]) and handed to the client. Read at the
    /// top of each entry that can measure or send a payload -- every turn
    /// and every command ([`Self::execute_asked`]) -- so a Share taken up
    /// before the next turn is measured under the limit the file says
    /// now, not the one the last turn read
    /// (`a_share_executed_before_a_turn_is_measured_under_the_limit_written_since`).
    /// The fit is left as it was told: the sheet keeps the form it showed,
    /// as under a limit lowered while it is open (acceptance 31 (d)).
    #[cfg(feature = "test-hooks")]
    fn read_test_payload_limit(&mut self) {
        let limit = crate::test_hooks::payload_limit(self.share_hooks.payload_limit.as_deref());
        self.client.limit_payload_for_test(limit);
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): lay
    /// `faults` on this side's windowed reads.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn with_store_faults(
        mut self,
        faults: std::sync::Arc<crate::test_hooks::StoreFaults>,
    ) -> Self {
        self.lay_store_faults(faults);
        self
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): lay
    /// `faults` on a side a roster already holds.
    #[cfg(feature = "test-hooks")]
    pub fn lay_store_faults(&mut self, faults: std::sync::Arc<crate::test_hooks::StoreFaults>) {
        self.faults = Some(faults);
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): while a
    /// file exists at `file`, an address change's answer and `Done` are
    /// not handed over; `None` lifts it. What
    /// [`crate::test_hooks::PEERS_ANSWER_HOLD_FILE_VARIABLE`] sets when the
    /// side is built.
    #[cfg(feature = "test-hooks")]
    pub fn hold_peers_answers_while(&mut self, file: Option<std::path::PathBuf>) {
        self.peers_answer_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): while
    /// a file exists at `file`, this side's turns attempt no pending post;
    /// `None` lifts it. What [`crate::test_hooks::SEND_HOLD_FILE_VARIABLE`], or
    /// [`crate::test_hooks::name_send_hold_file`], sets when the side is built.
    #[cfg(feature = "test-hooks")]
    pub fn hold_attempts_while(&mut self, file: Option<std::path::PathBuf>) {
        self.client.hold_attempts_while(file);
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): what a
    /// real [`ClientEvent::UnreadInStore`] does, raised here because the
    /// client raises it only when a session closes over more handed-back
    /// rows than it holds, which no test can bring about in a running
    /// app: the event itself handed to [`Self::on_event`], so the updates
    /// are the event and the conversation summaries listed again (or
    /// [`Update::UnreadNotListed`]) exactly as the real one gives them --
    /// what a start-window step that lists the summaries again needs
    /// (design/2026-10-27-start-window.md section 10, 13b (c) and (g);
    /// `the_relist_hook_hands_on_what_a_real_unread_in_store_does`).
    #[cfg(feature = "test-hooks")]
    pub fn relist_as_unread_in_store(&mut self) -> Vec<Update> {
        let mut updates = Vec::new();
        self.on_event(
            ClientEvent::UnreadInStore { not_handed_over: 0 },
            &mut updates,
        );
        updates
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): the
    /// race of Move's dialog at `moment` -- laid by the test's faults, else the
    /// environment's, once in the process, at a moment of its kind -- carried
    /// out through the store's own calls, then the contacts read again and the
    /// proposals judged again, as after any change to them. `None` when no race
    /// acts at this moment; else the updates and the line the client says on
    /// its standard error: what the race did, or `nothing:` and the state it
    /// needed, with nothing written (identities design F33; acceptance 18;
    /// `each_move_race_makes_its_change_through_the_store`,
    /// `a_move_race_whose_state_is_missing_writes_nothing_and_says_so`).
    #[cfg(feature = "test-hooks")]
    pub fn race_move(
        &mut self,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Option<(Vec<Update>, String)> {
        let race = self
            .faults
            .as_ref()
            .and_then(|faults| faults.take_move_race(moment))
            .or_else(|| crate::test_hooks::take_env_move_race(moment))?;
        let did = self.race_move_now(race, moment);
        let line = format!(
            "move race {}: {}",
            race.value(),
            did.as_ref()
                .map_or_else(|nothing| format!("nothing: {nothing}"), Clone::clone)
        );
        let mut updates = Vec::new();
        if did.is_ok() {
            say(&mut updates, contacts_update(self.client.store_mut()));
            self.proposals_again(&mut updates);
        }
        Some((updates, line))
    }

    /// What `race` does at `moment`: `Ok` with what it did, or `Err` with
    /// the state it needed, nothing written.
    #[cfg(feature = "test-hooks")]
    fn race_move_now(
        &mut self,
        race: crate::test_hooks::MoveRace,
        moment: &crate::test_hooks::MoveMoment,
    ) -> Result<String, String> {
        use crate::test_hooks::{MoveMoment, MoveRace};
        use interweave_human_store::RouteDeleted;
        let store = self.client.store_mut();
        let failed = |e: StoreError| format!("the store refused it ({e})");
        let contacts = store.contacts().map_err(failed)?;
        match (race, moment) {
            (MoveRace::DeleteOnlyTarget, MoveMoment::PickerOpened { listed, .. }) => {
                let [only] = listed.as_slice() else {
                    return Err(format!(
                        "the picker lists {} contacts, not one",
                        listed.len()
                    ));
                };
                if store.delete_contact(only).map_err(failed)? {
                    Ok("deleted the one contact the picker lists".to_owned())
                } else {
                    Err("the one contact the picker lists is no longer held".to_owned())
                }
            }
            (
                MoveRace::RouteToListed,
                MoveMoment::PickerOpened {
                    source,
                    peer,
                    listed,
                    ..
                },
            ) => {
                let first = listed
                    .first()
                    .ok_or_else(|| "the picker lists no contact".to_owned())?;
                let (holder, endpoint) = contacts
                    .iter()
                    .filter(|c| &c.contact_id != source && !listed.contains(&c.contact_id))
                    .find_map(|c| {
                        c.routes
                            .iter()
                            .find(|r| &r.peer == peer)
                            .map(|r| (c.contact_id.clone(), r.endpoint.clone()))
                    })
                    .ok_or_else(|| {
                        "no contact the picker left out holds another route of this PeerId"
                            .to_owned()
                    })?;
                match store
                    .move_route(&holder, peer, &endpoint, first, None)
                    .map_err(failed)?
                {
                    interweave_human_store::RouteMoved::Moved(_) => Ok(
                        "moved a route of this PeerId under the first listed contact".to_owned(),
                    ),
                    refused => Err(format!("the store refused the move ({refused:?})")),
                }
            }
            (MoveRace::DeleteChosen, MoveMoment::ConfirmationShown { chosen, .. }) => {
                if store.delete_contact(chosen).map_err(failed)? {
                    Ok("deleted the chosen contact".to_owned())
                } else {
                    Err("the chosen contact is no longer held".to_owned())
                }
            }
            (
                MoveRace::RemoveRoute,
                MoveMoment::ConfirmationShown {
                    source,
                    peer,
                    endpoint,
                    ..
                },
            ) => match store.delete_route(source, peer, endpoint).map_err(failed)? {
                RouteDeleted::Deleted => Ok("removed the route from its contact".to_owned()),
                RouteDeleted::LastRoute => {
                    Err("the route is its contact's only one, which no Remove takes".to_owned())
                }
                RouteDeleted::NoSuchRoute => Err("the contact holds no such route".to_owned()),
            },
            (
                MoveRace::RemoveOtherRoute,
                MoveMoment::ConfirmationShown {
                    source,
                    peer,
                    endpoint,
                    last,
                    ..
                },
            ) => {
                if *last {
                    return Err("the confirmation says MoveRouteLast".to_owned());
                }
                let other = contacts
                    .iter()
                    .find(|c| &c.contact_id == source)
                    .and_then(|c| {
                        c.routes
                            .iter()
                            .find(|r| &r.peer != peer || &r.endpoint != endpoint)
                    })
                    .ok_or_else(|| "the contact holds no other route".to_owned())?;
                match store
                    .delete_route(source, &other.peer, &other.endpoint)
                    .map_err(failed)?
                {
                    RouteDeleted::Deleted => Ok("removed the contact's other route".to_owned()),
                    refused => Err(format!("the store refused the removal ({refused:?})")),
                }
            }
            (
                MoveRace::MoveOtherRouteIn,
                MoveMoment::ConfirmationShown {
                    source,
                    peer,
                    chosen,
                    last,
                    ..
                },
            ) => {
                if !*last {
                    return Err("the confirmation does not say MoveRouteLast".to_owned());
                }
                let (holder, route) = contacts
                    .iter()
                    .filter(|c| &c.contact_id != source && &c.contact_id != chosen)
                    .find_map(|c| {
                        c.routes
                            .iter()
                            .find(|r| &r.peer != peer)
                            .map(|r| (c.contact_id.clone(), r.clone()))
                    })
                    .ok_or_else(|| {
                        "no contact but the chosen one holds a route on another PeerId".to_owned()
                    })?;
                match store
                    .move_route(&holder, &route.peer, &route.endpoint, source, None)
                    .map_err(failed)?
                {
                    interweave_human_store::RouteMoved::Moved(_) => {
                        Ok("moved another contact's route under the route's contact".to_owned())
                    }
                    refused => Err(format!("the store refused the move ({refused:?})")),
                }
            }
            // A race is taken at a moment of its kind alone
            // (`MoveRace::acts_at`; `the_move_race_is_read_from_the_environment_once`).
            _ => Err("a moment of another kind".to_owned()),
        }
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): the
    /// race of a Leave dialog whose counts were just read for `channel` -- laid
    /// by the test's faults, else the environment's, once in the process --
    /// carried out
    /// (`a_post_raced_after_the_count_refuses_the_leave_it_was_not_told_of`,
    /// `an_attempt_raced_after_the_count_refuses_the_leave_it_was_not_told_of`,
    /// `a_held_race_posts_once_the_hold_begins_and_never_attempts_it`).
    #[cfg(feature = "test-hooks")]
    fn race_leave(&mut self, channel: &ChannelId, now: u64) {
        use crate::test_hooks::LeaveRace;
        let race = self
            .faults
            .as_ref()
            .and_then(|faults| faults.take_leave_race())
            .or_else(crate::test_hooks::take_env_leave_race);
        match race {
            None => {}
            Some(LeaveRace::Post) => self.race_post(channel, now),
            Some(LeaveRace::Attempt) => {
                let at = (self.wall)();
                let store = self.client.store_mut();
                // Oldest first: the store lists them by row.
                let unattempted = store
                    .channel_pending(channel)
                    .ok()
                    .and_then(|rows| rows.into_iter().find(|row| !row.attempted));
                if let Some(row) = unattempted {
                    let _ = store.record_attempt(row.row_id, at);
                }
            }
            Some(LeaveRace::PostHeld) => {
                self.race_held = Some(channel.clone());
                self.race_held_due(now);
            }
        }
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): a
    /// `post-held` race's post, committed once the attempts are held, and not
    /// before.
    #[cfg(feature = "test-hooks")]
    fn race_held_due(&mut self, now: u64) {
        if !self.client.attempts_held() {
            return;
        }
        if let Some(channel) = self.race_held.take() {
            self.race_post(&channel, now);
        }
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): one
    /// pending post to `channel`, committed as a Send commits one and told by
    /// the next turn as a Send's is.
    #[cfg(feature = "test-hooks")]
    fn race_post(&mut self, channel: &ChannelId, now: u64) {
        let destination = Destination::Broadcast(channel.clone());
        let (envelope, at) = self.envelope("A post the test build's Leave race added");
        if let Ok(row) = self.client.send_now(destination.clone(), &envelope, now) {
            self.raced.push(Update::Sent {
                key: ConversationKey::Channel(channel.clone()),
                row,
                destination,
                envelope,
                at,
            });
        }
    }

    /// Whether a hooked `read` may go on; always, in a build without the
    /// hooks.
    #[allow(clippy::unused_self)]
    fn admits(&self, #[allow(unused_variables)] read: Hooked) -> bool {
        #[cfg(feature = "test-hooks")]
        if let Some(faults) = &self.faults {
            return faults.admits(match read {
                Hooked::Page => crate::test_hooks::Read::Page,
                Hooked::Contacts => crate::test_hooks::Read::Contacts,
                Hooked::StartListing => crate::test_hooks::Read::StartListing,
                Hooked::UnreadListing => crate::test_hooks::Read::UnreadListing,
                Hooked::OwnCards => crate::test_hooks::Read::OwnCards,
                Hooked::ShareRecord => crate::test_hooks::Read::ShareRecord,
                Hooked::OwnView => crate::test_hooks::Read::OwnView,
                Hooked::JoinCommit => crate::test_hooks::Read::JoinCommit,
                Hooked::LeaveCounts => crate::test_hooks::Read::LeaveCounts,
                Hooked::LeaveDelete => crate::test_hooks::Read::LeaveDelete,
            });
        }
        true
    }

    /// Whether the hooks refuse a read or a decline of `row`; never, in a
    /// build without them.
    #[allow(clippy::unused_self)]
    fn refuses(&self, #[allow(unused_variables)] row: RowId) -> bool {
        #[cfg(feature = "test-hooks")]
        if let Some(faults) = &self.faults {
            return faults.refuses(row);
        }
        false
    }

    /// The identity's own key, which signs the card Share sends. Its
    /// endpoint must be the one the facade leases.
    pub fn set_identity_key(&mut self, key: IdentityKey) {
        self.identity = Some(key);
        self.key_problem = None;
        self.card_fit = FitDue::Owed;
    }

    /// Where the identity's key lives: it is opened now, by the root's
    /// rule, and a refusal is kept for the identity's page to say
    /// (design/2026-10-24-identity-key.md section 3), never a key made in
    /// its place. Its endpoint must be the one the facade leases.
    pub fn set_key_source(&mut self, source: crate::KeySource) {
        self.key_source = Some(source);
        self.open_key();
    }

    /// The person pressed the migration notice's OK in this process,
    /// through this side or another the client holds: a later start of
    /// this side carries no counts. The roster tells every side it holds,
    /// and each it holds later
    /// (`ok_through_one_identity_leaves_no_counts_in_any_other_start`).
    pub(crate) const fn acknowledge_migrated(&mut self) {
        self.migrated_acknowledged = true;
    }

    /// How many settings acts the daemon has not answered yet, the one
    /// running and those queued behind it: each one's answer and its
    /// `Done` come at a later [`Self::turn`]. A loop that
    /// waits for the client to settle waits for none to be held, since
    /// the model side asks nothing while it waits.
    #[must_use]
    pub fn settings_acts_held(&self) -> usize {
        self.settings_acts.len()
    }

    /// Whether a message of this identity waits for the person: a pending
    /// row the facade will not retry on its own (`NeedsAttention`), as
    /// last reported.
    #[must_use]
    pub fn not_sent(&self) -> bool {
        self.outbound.values().any(|u| {
            matches!(
                u.status,
                interweave_human_client_api::OutboundStatus::NeedsAttention { .. }
            )
        })
    }

    /// Why the identity's key cannot be used, while it cannot: what a
    /// root that logs says.
    #[must_use]
    pub const fn key_problem(&self) -> Option<&interweave_human_ui_model::KeyProblem> {
        self.key_problem.as_ref()
    }

    /// Why the identity's key cannot be used, as its Your identities row
    /// reads it (design/2026-10-24-identity-key.md section 4.2): what its
    /// page was last told: the row changes in whichever act or turn tells
    /// the page its own view -- a Remove stopped after its key step at the
    /// next turn; Try again, a Save or a start in its own act; a Try again
    /// or a Save whose view could not be read at the next turn that reads
    /// it (`the_row_follows_try_again_in_its_act`; `own_view_told`'s
    /// tests; `the_row_follows_a_start_after_a_stopped_remove`;
    /// `a_try_again_whose_view_cannot_be_read_moves_the_row_with_the_next_turn`;
    /// `a_save_written_whose_view_cannot_be_read_is_done_and_told_next_turn`).
    #[must_use]
    pub fn row_key_problem(&self) -> Option<interweave_human_ui_model::KeyProblem> {
        match &self.key_row_before {
            Some(RowKey(before)) => before.clone(),
            None => self.key_problem_now(),
        }
    }

    /// Why the key cannot be used now, as [`Self::own_view`] reads it:
    /// with no key held and a source to open it from; none with neither,
    /// which has no page either.
    fn key_problem_now(&self) -> Option<interweave_human_ui_model::KeyProblem> {
        match (&self.identity, &self.key_source) {
            (None, Some(_)) => Some(
                self.key_problem
                    .clone()
                    .unwrap_or(interweave_human_ui_model::KeyProblem::NotNow),
            ),
            _ => None,
        }
    }

    /// Open the key from its source: held, or its refusal kept.
    fn open_key(&mut self) {
        let Some(source) = &self.key_source else {
            return;
        };
        self.card_fit = FitDue::Owed;
        match source.open(self.client.store_mut()) {
            Ok(key) => {
                self.identity = Some(key);
                self.key_problem = None;
            }
            Err(e) => {
                self.identity = None;
                self.key_problem = Some(source.problem(&e));
            }
        }
    }

    /// A Remove of this identity stopped after its key step took the key
    /// file from its path -- its directory not synced, its platform key
    /// not retired, or its rows' delete refused (identities §7, "Its key
    /// path"; ADR-0063 decision 2): the key held is dropped and opened
    /// again from its source, so the identity reads as a start without
    /// the file reads it, a key-missing identity that receives and signs
    /// no card, and no key is made in its place (ADR-0067 decision 5).
    /// With no source -- a key a test set directly -- the problem is the
    /// one a start that finds no file gives, `Missing`. Its own view is
    /// told at its next turn ([`Update::IdentityShown`]), since the act
    /// that stopped hands the model no update
    /// (`a_remove_stopped_after_its_key_step_holds_no_key`).
    pub fn key_removed(&mut self) {
        self.hold_row_key();
        self.identity = None;
        if self.key_source.is_some() {
            self.open_key();
        } else {
            self.key_problem = Some(interweave_human_ui_model::KeyProblem::Missing);
        }
        self.key_view_owed = true;
    }

    /// The own view [`Self::key_removed`], or a Try again or a Save whose
    /// view could not be read, owes: told once read; with no key and no source there
    /// is no view to tell.
    fn key_view_due(&mut self, updates: &mut Vec<Update>) {
        if !self.key_view_owed {
            return;
        }
        // A read that fails is tried again at the next turn: the model
        // must not go on showing a key that is no longer held.
        if let Ok(view) = self.own_view() {
            self.own_view_told();
            updates.extend(view.map(Update::IdentityShown));
        }
    }

    /// Before an act changes the key the page was told: the row goes on
    /// reading what the page reads until [`Self::own_view_told`]. A
    /// snapshot already held is the page's still, and is kept.
    fn hold_row_key(&mut self) {
        if self.key_row_before.is_none() {
            self.key_row_before = Some(RowKey(self.key_problem_now()));
        }
    }

    /// An own view reached the page, in whichever act or turn told it: the
    /// row reads the key as it is now, and no view is owed
    /// (`the_row_follows_try_again_after_a_stopped_remove_in_its_act`,
    /// `the_row_follows_a_save_after_a_stopped_remove_in_its_act`).
    fn own_view_told(&mut self) {
        self.key_view_owed = false;
        self.key_row_before = None;
    }

    /// The identity in front as its page shows it: its card, and its key
    /// or why it cannot be used. `None` with neither a key nor a source.
    fn own_view(&mut self) -> Result<Option<interweave_human_ui_model::IdentityView>, StoreError> {
        use interweave_human_ui_model::{KeyProblem, OwnKey};
        if !self.admits(Hooked::OwnView) {
            return Err(StoreError::Degraded);
        }
        let (endpoint, key) = match (&self.identity, &self.key_source) {
            (Some(key), _) => (
                key.endpoint().clone(),
                OwnKey::Ready {
                    fingerprint: key.fingerprint().to_string(),
                },
            ),
            (None, Some(source)) => (
                source.endpoint().clone(),
                OwnKey::Unusable(self.key_problem.clone().unwrap_or(KeyProblem::NotNow)),
            ),
            (None, None) => return Ok(None),
        };
        let peer = self.client.local_peer().cloned();
        let at = (self.wall)();
        cards::identity_view(self.client.store_mut(), &endpoint, key, peer.as_ref(), at).map(Some)
    }

    /// The identity this side's store speaks as: the one its updates are
    /// for.
    #[must_use]
    pub const fn speaks_as(&self) -> &EndpointId {
        &self.speaks_as
    }

    /// The facade, to read its state.
    #[must_use]
    pub const fn client(&self) -> &TransportClient<B, A> {
        &self.client
    }

    /// Re-open a refused session, as Try again does: its identity was
    /// turned on again ([`crate::Roster::change`]).
    pub(crate) fn reopen(&mut self, now: u64) {
        self.client.reopen(now);
    }

    /// Every pending row's status as last reported, for a view that lists
    /// after the facade has run: applied after the listing.
    pub fn outbound_now(&self) -> impl Iterator<Item = Update> + '_ {
        self.outbound
            .values()
            .map(|update| Update::Client(ClientEvent::Outbound(update.clone())))
    }

    /// The store at start: the pending rows, each conversation's count and newest row, and the
    /// contacts without their photos -- no conversation's rows, so what it
    /// reads grows with the conversations and the pending rows, never with
    /// a backlog (design/2026-10-27-start-window.md section 3).
    ///
    /// # Errors
    /// The store's, when the rows, the counts or the stored joins cannot be
    /// read. A failed read of the contacts is the start's
    /// [`Start::contacts`], not an error.
    pub fn start(&mut self) -> Result<Start, StoreError> {
        if !self.admits(Hooked::StartListing) {
            return Err(StoreError::Degraded);
        }
        listing::reclassify_if_stale(self.client.store_mut(), &mut self.rows_read)?;
        let store = self.client.store_mut();
        let (pending, undecodable_pending) = listing::list_pending(store)?;
        let summarised = listing::summaries(store)?;
        let counts = store.inbound_counts()?;
        let contacts = cards::contact_directory(store).map_err(|e| store_failure(&e));
        let contacts = if self.admits(Hooked::Contacts) {
            contacts
        } else {
            Err(Failure::StorageUnavailable)
        };
        // A read that fails shows no notice at this start, and deletes
        // nothing: the row waits for the next open
        // (`a_row_that_cannot_be_read_shows_no_notice_and_stays`).
        // A failed read's class goes with the start, for the root's log
        // (`a_row_that_cannot_be_read_shows_no_notice_and_stays`).
        let (migrated, migrated_unread) = if self.migrated_acknowledged {
            (None, None)
        } else {
            match self.client.store_mut().discarded_at_v14() {
                Ok(row) => (row.map(|d| migrated_counts(&d)), None),
                Err(e) => (None, Some(store_failure(&e))),
            }
        };
        let rows = pending.len() + undecodable_pending;
        self.rows_read += u64::try_from(rows).unwrap_or(u64::MAX) + summarised.read;
        let channels = self.channels_start()?;
        let cards_shared = self
            .client
            .store_mut()
            .cards_shared()?
            .into_iter()
            .map(|(peer, endpoint, at)| {
                (
                    ConversationKey::Direct {
                        peer,
                        endpoint: Some(endpoint),
                    },
                    at,
                )
            })
            .collect();
        self.read_card_rows()?;
        let identity = self.own_view()?;
        // The start tells the page its own view: the row reads the key as
        // that view does (`the_row_follows_a_start_after_a_stopped_remove`).
        self.own_view_told();
        // A start may be a new model's first word -- the Android root
        // makes one for a view attaching late -- and the fit told to the
        // model before it went with that model: owed again, told by the
        // next turn. Not in the start itself, which a store open makes
        // before the session's `PeerId` the measure needs is known
        // (`a_view_attaching_after_the_fit_is_told_it_at_its_start`).
        self.card_fit = FitDue::Owed;
        Ok(Start {
            pending,
            summaries: summarised.summaries,
            counted_through: summarised.counted_through,
            undecodable_unread: usize::try_from(counts.hidden_unread).unwrap_or(usize::MAX),
            undecodable_other: usize::try_from(counts.hidden_kept)
                .unwrap_or(usize::MAX)
                .saturating_add(undecodable_pending),
            set_aside: self.told_set_aside.0.clone(),
            kept: usize::try_from(counts.kept).unwrap_or(usize::MAX),
            contacts,
            identity,
            migrated,
            migrated_unread,
            channels,
            cards_shared,
        })
    }

    /// The identity's channels for a start: its stored joins, the
    /// configuration's channels, and the stored joins the session does
    /// not hold now, which the turns tell again only once they change
    /// (`a_row_refused_at_an_open_is_told_by_the_turn_and_untold_at_the_next_open`).
    fn channels_start(&mut self) -> Result<crate::protocol::ChannelsStart, StoreError> {
        let joined = self
            .client
            .store_mut()
            .channel_joins()?
            .into_iter()
            .map(|row| (row.channel, row.joined_at))
            .collect();
        let refused = self.client.refused_rows().clone();
        self.refused_told.clone_from(&refused);
        Ok(crate::protocol::ChannelsStart {
            joined,
            configured: self.configured.clone(),
            refused: refused.into_iter().collect(),
        })
    }

    /// The stored joins the session does not hold now, told when they
    /// changed since last told: at an open, or by a join asked after it.
    fn refused_due(&mut self, updates: &mut Vec<Update>) {
        if *self.client.refused_rows() != self.refused_told {
            self.refused_told.clone_from(self.client.refused_rows());
            updates.push(Update::ChannelsRefused(
                self.refused_told.iter().cloned().collect(),
            ));
        }
    }

    /// The windowed mode's reads: a page, the contacts, a photo, a reply's
    /// target.
    fn window_command(
        &mut self,
        command: &WindowCommand,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        match command {
            WindowCommand::FetchPage(_) if !self.admits(Hooked::Page) => {
                return Err(Failure::StorageUnavailable);
            }
            WindowCommand::ReadContacts if !self.admits(Hooked::Contacts) => {
                updates.push(Update::ContactDirectory(Err(Failure::StorageUnavailable)));
                return Ok(());
            }
            _ => {}
        }
        #[cfg(feature = "test-hooks")]
        let unreadable = match (command, &self.faults) {
            (WindowCommand::ReadPhoto(ask), Some(faults)) => {
                let (delay, unreadable) = faults.photo(&ask.contact_id);
                std::thread::sleep(delay);
                unreadable
            }
            _ => false,
        };
        #[cfg(not(feature = "test-hooks"))]
        let unreadable = false;
        let store = self.client.store_mut();
        match command {
            WindowCommand::FetchPage(ask) => {
                let (rows, read, set_aside) =
                    listing::page(store, (**ask).clone()).map_err(|e| store_failure(&e))?;
                self.rows_read += read;
                updates.push(Update::Page(Box::new(rows)));
                // A card the page set aside stays unread and unshown: told
                // as an arriving card's failure is, once per row.
                Self::tell_set_aside(
                    &ask.conversation,
                    &mut self.told_set_aside,
                    set_aside,
                    updates,
                );
            }
            WindowCommand::ReadReplyTarget(ask) => updates.push(Update::ReplyTarget {
                stored: listing::reply_target(store, ask).map_err(|e| store_failure(&e))?,
                ask: ask.clone(),
            }),
            WindowCommand::ReadNewest(ask) => {
                let (newest, read) = listing::newest(store, ask).map_err(|e| store_failure(&e))?;
                self.rows_read += read;
                updates.push(Update::Newest {
                    ask: ask.clone(),
                    newest,
                });
            }
            // A failed read is the list's to say, as the start's is: the
            // command is done either way.
            WindowCommand::ReadContacts => updates.push(Update::ContactDirectory(
                cards::contact_directory(store).map_err(|e| store_failure(&e)),
            )),
            WindowCommand::ReadPhoto(ask) => {
                // The photo as it stood when asked, or none: one set or
                // removed since has another time, and the model asks for it
                // under that time once the contacts are read again.
                let photo = store
                    .contact(&ask.contact_id)
                    .map_err(|e| store_failure(&e))?
                    .filter(|contact| contact.photo_at == ask.photo_at)
                    .and_then(|contact| contact.photo)
                    .as_deref()
                    .and_then(cards::shown)
                    .filter(|_| !unreadable);
                updates.push(Update::ContactPhoto {
                    contact_id: ask.contact_id.clone(),
                    photo_at: ask.photo_at,
                    photo,
                });
            }
        }
        Ok(())
    }

    /// Tell the rows of `set_aside` not told before in this run: the first
    /// one's failure as unread content not listed, and each row's move out
    /// of its conversation's counts. Told again at no later page (a card
    /// set aside stays unread, so every page sets it aside again).
    fn tell_set_aside(
        conversation: &ConversationKey,
        told: &mut ToldRows,
        set_aside: Vec<(RowId, StoreError)>,
        updates: &mut Vec<Update>,
    ) {
        let mut first = None;
        for (row, error) in set_aside {
            if told.remember(conversation, row) {
                first.get_or_insert(error);
                updates.push(Update::CardSetAside {
                    conversation: conversation.clone(),
                    row,
                });
            }
        }
        if let Some(e) = first {
            updates.push(Update::UnreadNotListed(store_failure(&e)));
        }
    }

    /// How many stored rows this side has read and decoded so far --
    /// classified, listed (the pending rows), summarised, paged, or read
    /// to judge the proposals again: what a start's cost, and a contact
    /// change's, is measured in, since a memory figure says nothing a
    /// test can hold.
    #[must_use]
    pub const fn rows_read(&self) -> u64 {
        self.rows_read
    }

    /// One turn of the facade: run it, hand over what it received, settle
    /// the session's answers to the Joins asked, each stored join
    /// committed before the turn returns ([`Self::joins_answered`]), and
    /// report its events, the settings acts that ended since -- the
    /// running one polled and, once it ends, the next in line started in
    /// the same turn; each told by its answer, then its command's
    /// [`Update::Done`], in the order the commands were carried out
    /// (`settings_acts_run_one_at_a_time_in_the_order_asked`) -- and any
    /// change in its counters; first, the own view a Remove stopped after
    /// its key step, or a Try again or a Save whose view could not be
    /// read, owes
    /// (`key_view_due`); and the own card's queued Saves, each ending
    /// once, written or dropped (`own_saves_due`).
    /// `now` is the caller's monotonic clock in milliseconds.
    pub async fn turn(&mut self, now: u64) -> Vec<Update> {
        let mut updates = Vec::new();
        #[cfg(feature = "test-hooks")]
        {
            self.race_held_due(now);
            updates.append(&mut self.raced);
            self.read_test_payload_limit();
        }
        self.key_view_due(&mut updates);
        self.card_rows_due(&mut updates);
        self.shares_due(&mut updates);
        // Boxed: the facade's futures are large.
        Box::pin(self.client.tick(now)).await;
        let received = Box::pin(self.client.drain_inbound(DRAIN_PER_TURN, now)).await;
        for inbound in received {
            updates.push(match inbound {
                Inbound::Message(received) => Update::Received(received),
                Inbound::Card(card) => match if self.admits(Hooked::UnreadListing) {
                    cards::proposal(self.client.store_mut(), card)
                } else {
                    Err(StoreError::Degraded)
                } {
                    Ok(proposal) => Update::ReceivedCard(Box::new(proposal)),
                    // Committed unread: the conversation's next page or
                    // the next read of the summaries shows it.
                    Err(e) => Update::UnreadNotListed(store_failure(&e)),
                },
            });
        }
        // After the drain, so a post the session handed over with the
        // answer is committed as the Join's.
        self.joins_answered(now, &mut updates);
        self.events_due(&mut updates);
        self.refused_due(&mut updates);
        self.settings_acts_due(now, &mut updates);
        let diagnostics = self.client.diagnostics();
        if self.reported != Some(diagnostics) {
            self.reported = Some(diagnostics);
            updates.push(Update::Diagnostics(diagnostics));
        }
        self.own_photo_turn(now, &mut updates);
        Box::pin(self.share_asks_due(now, &mut updates)).await;
        // After the events, so a session that became ready in this turn
        // measures on its PeerId now.
        self.card_fit_due(&mut updates);
        updates
    }

    /// The running settings act polled; once it ends, its answer then its
    /// command's `Done` told, and the next in line started and polled in
    /// the same call, and so on while acts end at once. One in line whose
    /// bound passed before it was first polled is answered not sent, with
    /// its `Done`, and never polled: nothing is sent and no connection
    /// opened for it
    /// (`a_queued_act_whose_bound_passed_in_line_is_answered_not_sent`).
    fn settings_acts_due(&mut self, now: u64, updates: &mut Vec<Update>) {
        while let Some(front) = self.settings_acts.front_mut() {
            #[cfg(feature = "test-hooks")]
            let mut released = None;
            #[cfg(feature = "test-hooks")]
            if let Some((_, came)) = &front.answered {
                if crate::test_hooks::peers_answer_held(
                    self.peers_answer_hold.as_deref(),
                    now.saturating_sub(*came),
                ) {
                    return;
                }
                released = front.answered.take().map(|(answer, _)| answer);
            }
            #[cfg(feature = "test-hooks")]
            let ended = released;
            #[cfg(not(feature = "test-hooks"))]
            let ended: Option<Update> = None;
            // `None`: queued past its bound, never to be polled.
            let answer = if ended.is_some() {
                ended
            } else if front.running || now.saturating_sub(front.asked) < ADD_WAIT_MS {
                front.running = true;
                let Some(answer) = front.act.poll(&self.client, now) else {
                    return;
                };
                #[cfg(feature = "test-hooks")]
                if matches!(
                    answer,
                    Update::AddressesAdded { .. } | Update::AddressRemoved { .. }
                ) && crate::test_hooks::peers_answer_held(self.peers_answer_hold.as_deref(), 0)
                {
                    front.answered = Some((answer, now));
                    return;
                }
                Some(answer)
            } else {
                None
            };
            let Some(HeldAct { command, act, .. }) = self.settings_acts.pop_front() else {
                return;
            };
            updates.push(answer.unwrap_or_else(|| act.not_sent()));
            updates.push(Update::Done(command));
        }
    }

    /// A settings command: its act queued, and with none running before
    /// it, started and polled once. Answered at once, its answer and
    /// `Done` are told now, as any command's are; otherwise nothing is
    /// told of it now, and the turns run it once those before it end.
    /// Past [`SETTINGS_ACT_CAP`] the act is dropped unsent and answered
    /// as not sent.
    fn settings_command(
        &mut self,
        command: Command,
        act: SettingsAct,
        now: u64,
        updates: &mut Vec<Update>,
    ) {
        if self.settings_acts.len() >= SETTINGS_ACT_CAP {
            updates.push(act.not_sent());
            updates.push(Update::Done(command));
            return;
        }
        let first = self.settings_acts.is_empty();
        self.settings_acts.push_back(HeldAct {
            command,
            act,
            asked: now,
            running: false,
            #[cfg(feature = "test-hooks")]
            answered: None,
        });
        // With one running, the new act waits for the turns: polling the
        // running one here would tell a command's answer by another's
        // execute.
        if first {
            self.settings_acts_due(now, updates);
        }
    }

    /// The own card's photo, once a preparation is over: the Saves that
    /// waited for theirs, in their order, then the editor's preview --
    /// after the Saves, so a photo a Save that wrote nothing gave back is
    /// polled in the same turn.
    fn own_photo_turn(&mut self, now: u64, updates: &mut Vec<Update>) {
        for save in &mut self.own_saves {
            if let OwnPhoto::Preparing(preparing) = &save.photo
                && let Answer::Came(prepared) = preparing.answer()
            {
                let OwnPhoto::Preparing(preparing) =
                    std::mem::replace(&mut save.photo, OwnPhoto::Held(Held::Card))
                else {
                    continue;
                };
                let seq = preparing.seq;
                save.unusable = prepared.is_none();
                save.photo = OwnPhoto::Held(Held::prepared(prepared, seq, preparing.fallback));
                save.ready_at = Some(now);
            }
        }
        self.own_saves_due(now, updates);
        if let OwnPhoto::Preparing(preparing) = &self.own_photo
            && let Answer::Came(prepared) = preparing.answer()
        {
            let seq = preparing.seq;
            updates.push(Update::OwnPhotoPrepared {
                seq,
                photo: prepared.as_deref().and_then(cards::shown),
            });
            let OwnPhoto::Preparing(preparing) =
                std::mem::replace(&mut self.own_photo, OwnPhoto::Held(Held::Card))
            else {
                return;
            };
            self.own_photo = OwnPhoto::Held(Held::prepared(prepared, seq, preparing.fallback));
        }
    }

    /// Decide the Saves at the queue's front, in their order, each ending
    /// once: written and told `Done`, or told `Failed` with nothing
    /// written. One still waiting for its photo holds the rest until
    /// [`crate::OWN_PHOTO_WAIT_MS`] after its press, when it ends
    /// [`Failure::PhotoNotReady`]; one whose photo came back unusable ends
    /// [`Failure::PhotoUnusable`]; one whose photo was ready
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] or more before `now` (counted from
    /// the later of the press and the photo's readiness) is dropped and
    /// ends [`Failure::NotStarted`]. A Save that wrote nothing gives the
    /// editor back the photo it took. The ones behind are judged in turn.
    fn own_saves_due(&mut self, now: u64, updates: &mut Vec<Update>) {
        while let Some(front) = self.own_saves.front() {
            let why = match &front.photo {
                OwnPhoto::Preparing(_)
                    if now.saturating_sub(front.asked_at) >= crate::OWN_PHOTO_WAIT_MS =>
                {
                    Some(Failure::PhotoNotReady)
                }
                OwnPhoto::Preparing(_) => break,
                OwnPhoto::Held(_) if front.unusable => Some(Failure::PhotoUnusable),
                OwnPhoto::Held(_) => {
                    let ready = front
                        .ready_at
                        .map_or(front.asked_at, |at| at.max(front.asked_at));
                    if now.saturating_sub(ready) >= crate::CHANGE_QUEUE_WAIT_MS {
                        Some(Failure::NotStarted)
                    } else if self.own_save_held() {
                        break;
                    } else {
                        None
                    }
                }
            };
            let Some(OwnSave {
                command,
                photo,
                epoch,
                ..
            }) = self.own_saves.pop_front()
            else {
                break;
            };
            let ended = match (why, &photo) {
                (Some(why), _) => Err(why),
                (None, OwnPhoto::Held(held)) => self.write_own_save(&command, held, updates),
                // Decided above: a Save still waiting is never written.
                (None, OwnPhoto::Preparing(_)) => Err(Failure::NotStarted),
            };
            match ended {
                Ok(()) => {
                    // Measured with what it wrote, so the sheet it returns
                    // to shows the new card's fit with the card.
                    self.card_fit_due(updates);
                    updates.push(Update::Done(command));
                }
                Err(why) => {
                    if self.own_photo_epoch == epoch {
                        self.own_photo = photo;
                    }
                    updates.push(Update::Failed { command, why });
                }
            }
        }
    }

    /// Write a Save of the own card, its photo resolved against `held`,
    /// what the editor held when it took it: the prepared photo's bytes,
    /// no photo after a removal, or the card's own.
    fn write_own_save(
        &mut self,
        command: &Command,
        held: &Held,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let Command::SetOwnCard {
            name,
            surname,
            photo,
        } = command
        else {
            return Err(Failure::Refused);
        };
        let photo = match (photo, held) {
            (PhotoEdit::Prepared, Held::Photo { bytes, .. }) => OwnCardPhoto::Prepared(bytes),
            (PhotoEdit::Prepared, Held::Removed) | (PhotoEdit::Remove, _) => OwnCardPhoto::Remove,
            (PhotoEdit::Prepared, Held::Card) | (PhotoEdit::Keep, _) => OwnCardPhoto::Keep,
            (PhotoEdit::Chosen(chosen), _) => OwnCardPhoto::Chosen(chosen),
        };
        self.set_own_card(name, surname.as_deref(), photo, updates)
    }

    /// Whether a test holds the own card's Saves from starting their
    /// write ([`crate::test_hooks::OWN_SAVE_HOLD_FILE_VARIABLE`]): never in
    /// a build without the hooks.
    #[cfg(feature = "test-hooks")]
    fn own_save_held(&self) -> bool {
        self.own_save_hold
            .as_ref()
            .is_some_and(|file| file.exists())
    }

    #[cfg(not(feature = "test-hooks"))]
    #[allow(clippy::unused_self, reason = "the hooked build reads its own")]
    const fn own_save_held(&self) -> bool {
        false
    }

    /// A Share chosen at `asked_at`, queued behind any not yet ended and
    /// decided now as far as it can be (`share_asks_due`); a fit still
    /// owed is told with it.
    async fn share_command(
        &mut self,
        command: Command,
        asked_at: u64,
        now: u64,
        updates: &mut Vec<Update>,
    ) {
        self.share_asks.push_back(ShareAsk {
            command,
            asked_at,
            started_at: None,
        });
        Box::pin(self.share_asks_due(now, updates)).await;
        self.card_fit_due(updates);
    }

    /// Decide the Shares at the queue's front, in their order, each ending
    /// once (contact-cards design 5.3, "While Share runs"). One not
    /// started [`crate::CHANGE_QUEUE_WAIT_MS`] or more after its press is
    /// dropped, nothing written, and ends [`Failure::NotStarted`] -- the
    /// bound judged before any hold, so a held one is dropped at it too;
    /// one held from starting waits, and the ones behind it; one started
    /// runs its work, `Done` once its row is made. A Share that sent
    /// nothing has the card measured again before its `Failed`, so the
    /// form the sheet shows next and the line its ending gives come from
    /// one answer
    /// (`a_share_that_sends_nothing_is_told_its_fit_before_its_failure`).
    async fn share_asks_due(&mut self, now: u64, updates: &mut Vec<Update>) {
        loop {
            let start_held = self.share_start_held();
            let Some(front) = self.share_asks.front_mut() else {
                break;
            };
            let mut why = None;
            if front.started_at.is_none() {
                if now.saturating_sub(front.asked_at) >= crate::CHANGE_QUEUE_WAIT_MS {
                    why = Some(Failure::NotStarted);
                } else if start_held {
                    break;
                } else {
                    front.started_at = Some(now);
                }
            }
            if why.is_none() {
                let started_at = self
                    .share_asks
                    .front()
                    .and_then(|ask| ask.started_at)
                    .unwrap_or(now);
                match self.share_work_held(started_at, now) {
                    ShareWork::Held => break,
                    ShareWork::Nothing => why = Some(Failure::CardNotSent),
                    ShareWork::Run => {}
                }
            }
            let Some(ShareAsk { command, .. }) = self.share_asks.pop_front() else {
                break;
            };
            let ended = match (why, &command) {
                (Some(why), _) => Err(why),
                (None, Command::ShareCard(key)) => {
                    Box::pin(self.share_card(key, true, now, updates)).await
                }
                (None, Command::ShareCardWithoutPhoto(key)) => {
                    Box::pin(self.share_card(key, false, now, updates)).await
                }
                (None, _) => Err(Failure::Refused),
            };
            match ended {
                Ok(()) => {
                    self.card_fit_due(updates);
                    updates.push(Update::Done(command));
                }
                Err(why) => {
                    self.card_fit = FitDue::Owed;
                    self.card_fit_due(updates);
                    updates.push(Update::Failed { command, why });
                }
            }
        }
    }

    /// Whether a test holds the Shares from starting
    /// ([`crate::test_hooks::SHARE_START_HOLD_FILE_VARIABLE`]): never in a
    /// build without the hooks.
    #[cfg(feature = "test-hooks")]
    fn share_start_held(&self) -> bool {
        self.share_hooks
            .start_hold
            .as_ref()
            .is_some_and(|file| file.exists())
    }

    #[cfg(not(feature = "test-hooks"))]
    #[allow(clippy::unused_self, reason = "the hooked build reads its own")]
    const fn share_start_held(&self) -> bool {
        false
    }

    /// What a test's hold says of a Share started at `started_at`
    /// ([`crate::test_hooks::SHARE_HOLD_FILE_VARIABLE`]): always run in a
    /// build without the hooks.
    #[cfg(feature = "test-hooks")]
    fn share_work_held(&self, started_at: u64, now: u64) -> ShareWork {
        crate::test_hooks::share_released(
            self.share_hooks.work_hold.as_deref(),
            now.saturating_sub(started_at),
        )
    }

    #[cfg(not(feature = "test-hooks"))]
    #[allow(clippy::unused_self, reason = "the hooked build reads its own")]
    const fn share_work_held(&self, _started_at: u64, _now: u64) -> ShareWork {
        ShareWork::Run
    }

    /// The own card's photo and its Save (contact-cards design 5.2).
    fn own_card_command(
        &mut self,
        command: &Command,
        asked_at: u64,
        now: u64,
        updates: &mut Vec<Update>,
    ) {
        match command {
            Command::PrepareOwnPhoto { chosen, seq, basis } => {
                // A choice not yet saved is replaced: its thread runs out
                // and its answer goes nowhere. The fallback is what the
                // model showed before it, as it names it: a photo this side
                // holds counts only when it is that choice's, since an
                // answer the model has not taken is no photo it showed
                // (#449 F4).
                let held = match std::mem::replace(&mut self.own_photo, OwnPhoto::Held(Held::Card))
                {
                    OwnPhoto::Held(held) => held,
                    OwnPhoto::Preparing(preparing) => preparing.fallback,
                };
                let fallback = held.named(*basis);
                self.own_photo_epoch += 1;
                let chosen = chosen.clone();
                let (answer, done) = std::sync::mpsc::channel();
                #[cfg(feature = "test-hooks")]
                let release_file = self.own_photo_hold.clone();
                let spawned = std::thread::Builder::new()
                    .name("own-photo".to_owned())
                    .spawn(move || {
                        let prepared = crate::card_photo::prepare_photo(&chosen)
                            .ok()
                            .map(|p| p.bytes);
                        #[cfg(feature = "test-hooks")]
                        let prepared = crate::test_hooks::own_photo_released(
                            release_file.as_deref(),
                            prepared,
                        );
                        let _ = answer.send(prepared);
                    });
                self.own_photo = if spawned.is_ok() {
                    OwnPhoto::Preparing(Preparing {
                        seq: *seq,
                        done,
                        fallback,
                    })
                } else {
                    // No thread: as an image that could not be prepared.
                    updates.push(Update::OwnPhotoPrepared {
                        seq: *seq,
                        photo: None,
                    });
                    OwnPhoto::Held(fallback)
                };
            }
            Command::ForgetOwnPhoto => {
                self.own_photo_epoch += 1;
                self.own_photo = OwnPhoto::Held(Held::Card);
            }
            Command::RemoveOwnPhoto => {
                self.own_photo_epoch += 1;
                self.own_photo = OwnPhoto::Held(Held::Removed);
            }
            Command::SetOwnCard { photo, .. } => {
                // The editor's photo goes with the Save that names it; after
                // a Save that wrote the editor starts again from the card,
                // as the model's does, and one that wrote nothing gives it
                // back (`own_saves_due`).
                self.own_photo_epoch += 1;
                let held = std::mem::replace(&mut self.own_photo, OwnPhoto::Held(Held::Card));
                let photo = if matches!(photo, PhotoEdit::Prepared) {
                    held
                } else {
                    OwnPhoto::Held(Held::Card)
                };
                // A held photo is ready at the press; a preparing one when a
                // turn sees it arrive.
                let ready_at = matches!(photo, OwnPhoto::Held(_)).then_some(asked_at);
                self.own_saves.push_back(OwnSave {
                    command: command.clone(),
                    photo,
                    unusable: false,
                    epoch: self.own_photo_epoch,
                    asked_at,
                    ready_at,
                });
                self.own_saves_due(now, updates);
            }
            _ => {}
        }
    }

    /// One facade event, and what follows from it.
    fn on_event(&mut self, event: ClientEvent, updates: &mut Vec<Update>) {
        let relist = matches!(event, ClientEvent::UnreadInStore { .. });
        if let ClientEvent::Outbound(update) = &event {
            if update.status.is_terminal() {
                self.outbound.remove(&update.row);
                if let Some(key) = self.card_rows.remove(&update.row)
                    && matches!(
                        update.status,
                        interweave_human_client_api::OutboundStatus::Accepted { .. }
                    )
                {
                    self.card_accepted(key, updates);
                }
            } else {
                self.outbound.insert(update.row, update.clone());
            }
        }
        if matches!(event, ClientEvent::Session(SessionState::Ready { .. }))
            && let Some(peer) = self.client.local_peer()
        {
            updates.push(Update::ThisDevice(peer.clone()));
            // The card a share signs names this node's PeerId.
            self.card_fit = FitDue::Owed;
        }
        updates.push(Update::Client(event));
        if relist {
            // The rows wait in the store, which the counts and the newest
            // rows say; the open conversation's window reads them.
            let admitted = self.admits(Hooked::UnreadListing);
            let store = self.client.store_mut();
            match if admitted {
                listing::summaries(store).and_then(|s| Ok((s, store.inbound_counts()?)))
            } else {
                Err(StoreError::Degraded)
            } {
                Ok((summarised, counts)) => {
                    self.rows_read += summarised.read;
                    updates.push(Update::SummariesListed {
                        summaries: summarised.summaries,
                        counted_through: summarised.counted_through,
                        undecodable: usize::try_from(counts.hidden_unread).unwrap_or(usize::MAX),
                        kept: usize::try_from(counts.kept).unwrap_or(usize::MAX),
                    });
                }
                Err(e) => updates.push(Update::UnreadNotListed(store_failure(&e))),
            }
        }
    }

    /// Carry out `command`. The updates end with [`Update::Done`] or
    /// [`Update::Failed`] for it, whatever happened -- but for a settings
    /// command the daemon does not answer at once: [`Command::ReadTrust`],
    /// [`Command::SetTrust`], [`Command::ReadAddresses`],
    /// [`Command::ReadOwnAddresses`], [`Command::AddAddresses`] and
    /// [`Command::RemoveAddress`] are each an act on the daemon, never
    /// awaited, and one runs at a time, in the order carried out: with
    /// none running, the act is started and polled once here; with one
    /// running, it is queued, nothing sent. One not answered at once is
    /// held, nothing told of it now, and a later [`Self::turn`] tells its
    /// answer and its `Done` once it ends -- at the latest the first turn
    /// at or past `ADD_WAIT_MS` from here, its answer then naming the
    /// stage it stopped in, or, still queued then, answered not sent --
    /// so a daemon that stops answering holds no command and no turn
    /// (`a_settings_command_never_answered_holds_nothing_and_ends_at_its_bound`).
    /// A close drops what is held, and tells nothing of it.
    /// [`Command::SetOwnCard`] is queued in the same way: its `Done` or
    /// `Failed` is told here when its turn comes at once, else by the
    /// later [`Self::turn`] that writes it or drops it
    /// (`own_saves_due`; app-core `tests/cards.rs`
    /// `a_save_that_waited_past_its_bound_is_dropped_and_writes_nothing`),
    /// and so are [`Command::ShareCard`] and
    /// [`Command::ShareCardWithoutPhoto`] (`share_asks_due`;
    /// `a_share_not_started_within_its_bound_is_dropped_and_writes_nothing`).
    pub async fn execute(&mut self, command: Command, now: u64) -> Vec<Update> {
        self.execute_asked(command, now, now).await
    }

    /// [`Self::execute`] for a command pressed at `asked_at` and taken up
    /// at `now`, on the caller's clock: the own card's Save is bound to
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] from the press, as an identity act is
    /// (`OwnSave`), and so is a Share (`ShareAsk`). Every other command
    /// ignores `asked_at`.
    pub async fn execute_asked(
        &mut self,
        command: Command,
        asked_at: u64,
        now: u64,
    ) -> Vec<Update> {
        let mut updates = Vec::new();
        #[cfg(feature = "test-hooks")]
        self.read_test_payload_limit();
        self.card_rows_due(&mut updates);
        if let Some(act) = SettingsAct::start(&self.client, &command, now) {
            self.settings_command(command, act, now, &mut updates);
            return updates;
        }
        let outcome: Result<(), Failure> = match &command {
            Command::Send { key, draft } => {
                updates.push(self.send(key, draft, now).await);
                Ok(())
            }
            Command::MarkRead(row) | Command::DeclineCard(row) if self.refuses(*row) => {
                Err(Failure::StorageUnavailable)
            }
            Command::MarkRead(row) => {
                let at = (self.wall)();
                self.client
                    .store_mut()
                    .mark_read(*row, at)
                    .map(|held| {
                        self.copies.insert((Table::Unread, *row), held);
                        updates.push(Update::Read(*row));
                    })
                    .map_err(|e| store_failure(&e))
            }
            Command::Keep { item, from } => {
                let at = (self.wall)();
                match self.copies.get(from) {
                    None => Err(Failure::CopyGone),
                    // A card has no Keep, asked for through any path
                    // (RETENTION.md): its copy stays for Accept or Decline.
                    Some(held) if cards::holds_card(held) => Err(Failure::Refused),
                    Some(held) => match self.client.store_mut().keep(held, at) {
                        Ok(row) => {
                            self.copies.remove(from);
                            updates.push(Update::Kept { item: *item, row });
                            Ok(())
                        }
                        Err(e) => Err(store_failure(&e)),
                    },
                }
            }
            Command::Unkeep(row) => self
                .client
                .store_mut()
                .unkeep(*row, (self.wall)())
                .map(|held| {
                    if let Some(held) = held {
                        self.copies.insert((Table::Kept, *row), held);
                    }
                    updates.push(Update::Unkept(*row));
                })
                .map_err(|e| store_failure(&e)),
            Command::Retry(row) => self.client.retry(*row, now).map_err(|e| row_failure(&e)),
            Command::Cancel(row) => {
                // Read before the cancel, whose Cancelled status takes the
                // row out of `card_rows`.
                let card = self.card_rows.contains_key(row);
                match self.client.cancel(*row) {
                    Ok(record) => {
                        // The row's Cancelled status first, so the model
                        // reads whether it may have reached the remote
                        // from it.
                        self.events_due(&mut updates);
                        updates.push(Update::Cancelled {
                            row: *row,
                            restorable: record.is_some(),
                        });
                        if let Some(record) = record {
                            if card {
                                self.cancelled_cards.insert(*row);
                            }
                            self.cancelled.push_back(record);
                            while self.cancelled.len() > CANCELLED_CAP {
                                if let Some(gone) = self.cancelled.pop_front() {
                                    self.cancelled_cards.remove(&gone.row());
                                }
                            }
                        }
                        Ok(())
                    }
                    Err(e) => Err(row_failure(&e)),
                }
            }
            Command::Restore(row) => match self
                .cancelled
                .iter()
                .position(|c| c.row() == *row)
                .and_then(|at| {
                    self.cancelled_cards.remove(row);
                    self.cancelled.remove(at)
                }) {
                None => Err(Failure::NoSuchRow),
                Some(record) => match Box::pin(self.client.restore(record, now)).await {
                    Ok(restored) => {
                        self.card_row_restored(restored, &mut updates);
                        updates.push(Update::Restored {
                            cancelled: *row,
                            row: restored,
                        });
                        Ok(())
                    }
                    Err(e) => Err(restore_failure(&e)),
                },
            },
            Command::ForgetCancelled(row) => {
                self.cancelled.retain(|c| c.row() != *row);
                self.cancelled_cards.remove(row);
                Ok(())
            }
            Command::ForgetCopy(from) => {
                self.copies.remove(from);
                Ok(())
            }
            Command::JoinChannel(channel) => self.join_channel(channel, now, &mut updates),
            Command::JoinAgain(channel) => {
                self.join_again(channel, now, &mut updates);
                Ok(())
            }
            Command::Reopen => {
                self.client.reopen(now);
                Ok(())
            }
            Command::RecheckStorage => {
                self.client.recheck(now);
                Ok(())
            }
            Command::ForgetMigrated => {
                // Gone for the session whatever the delete does: a refused
                // one leaves the row for the next open (design section 5).
                // A delete the medium refuses degrades the store's health,
                // as every store write's medium failure does, and the
                // client's next tick enters storage degraded on it, whose
                // notice is the person's.
                self.acknowledge_migrated();
                self.client
                    .store_mut()
                    .forget_discarded_at_v14()
                    .map_err(|e| store_failure(&e))
            }
            // Started as acts above, never reaching this match.
            Command::ReadTrust
            | Command::SetTrust(_)
            | Command::ReadAddresses
            | Command::ReadOwnAddresses
            | Command::AddAddresses(_)
            | Command::RemoveAddress(_) => Ok(()),
            Command::AcceptCard { row, shown } => self.accept_card(*row, shown, &mut updates),
            Command::DeclineCard(row) => self.decline_card(*row, &mut updates),
            Command::UndoCard(row) => self.undo_card(*row, &mut updates),
            Command::RetryKey => self.retry_key(&mut updates),
            Command::Window(window) => self.window_command(window, &mut updates),
            Command::ForgetCard(row) => {
                if self.card_undo.as_ref().is_some_and(|u| u.row == *row) {
                    self.card_undo = None;
                }
                Ok(())
            }
            // A Share is told `Done` or `Failed` where it ends, once
            // (`share_asks_due`): here when it can start and end now, else
            // by the turn that ends it.
            Command::ShareCard(_) | Command::ShareCardWithoutPhoto(_) => {
                Box::pin(self.share_command(command.clone(), asked_at, now, &mut updates)).await;
                return updates;
            }
            // A Save is told `Done` or `Failed` where it ends, once
            // (`own_saves_due`): never here, at the press, before its write.
            Command::SetOwnCard { .. } => {
                self.own_card_command(&command, asked_at, now, &mut updates);
                return updates;
            }
            Command::PrepareOwnPhoto { .. } | Command::ForgetOwnPhoto | Command::RemoveOwnPhoto => {
                self.own_card_command(&command, asked_at, now, &mut updates);
                Ok(())
            }
            Command::RenameContact { contact_id, name } => {
                self.rename_contact(contact_id, name, &mut updates)
            }
            Command::SetContactPhoto { contact_id, photo } => {
                self.set_contact_photo(contact_id, photo, &mut updates)
            }
            Command::DeleteContact(contact_id) => self.delete_contact(contact_id, &mut updates),
            Command::UndoContact {
                contact_id,
                change,
                hold,
            } => self.undo_contact(contact_id, *change, *hold, &mut updates),
            Command::ForgetContact(hold) => {
                if self.contact_undo.as_ref().is_some_and(|h| h.hold == *hold) {
                    self.contact_undo = None;
                }
                Ok(())
            }
            Command::DeleteRoute {
                contact_id,
                peer,
                endpoint,
            } => self.delete_route(contact_id, peer, endpoint, &mut updates),
            Command::MoveRoute(mv) => {
                let RouteMove {
                    source,
                    peer,
                    endpoint,
                    target,
                    said_last,
                } = &**mv;
                self.move_route(source, peer, endpoint, target, *said_last, &mut updates)
            }
        };
        // A fit still owed is told with this command's ending, at the
        // first command that can measure it; the own card's Save measures
        // its own after its write, in `own_saves_due`.
        self.card_fit_due(&mut updates);
        updates.push(match outcome {
            Ok(()) => Update::Done(command),
            Err(why) => Update::Failed { command, why },
        });
        updates
    }

    /// The facade's events since the last call -- those a Leave held
    /// first, in their order -- each reported ([`Self::on_event`]).
    fn events_due(&mut self, updates: &mut Vec<Update>) {
        for event in std::mem::take(&mut self.held_events) {
            self.on_event(event, updates);
        }
        while let Some(event) = self.client.next_event() {
            self.on_event(event, updates);
        }
    }

    /// What the Leave dialog of `channel` says (design §7.2): the store's
    /// counts of the channel's unread, kept and pending posts, this
    /// identity's alone, and of the pending ones those that may have
    /// reached the channel: every one whose row holds an attempt, and one
    /// on the wire now. That is what the Leave's transaction recounts
    /// ([`HumanStore::leave_channel`]), so a post whose last attempt said
    /// it never left is counted here as the store counts it, whatever the
    /// facade last reported of it; counted by that report, its Leave was
    /// refused on every Try again (STATE.md, A 2026-12-07 (ii);
    /// `a_channel_whose_post_never_left_is_left_its_post_told_as_may_have_reached`).
    /// A single Cancel's words and a row's status do not read this.
    /// `None`, so that no dialog opens and nothing changes,
    /// where they cannot be read (STATE.md, A 2026-12-05;
    /// `counts_that_cannot_be_read_refuse_the_leave`) or the channel is
    /// the configuration's, which no Leave leaves.
    fn leave_counts(
        &mut self,
        channel: &ChannelId,
    ) -> Option<interweave_human_ui_model::LeaveCounts> {
        if self.configured.contains(channel) || !self.admits(Hooked::LeaveCounts) {
            return None;
        }
        let store = self.client.store_mut();
        let counts = store.leave_counts(channel).ok()?;
        // The channel's own rows, payload-free: the identity's pending rows
        // elsewhere, in any number, do not refuse the counts
        // (`the_leave_counts_are_read_beside_more_than_a_page_of_other_pending_rows`).
        let pending = store.channel_pending(channel).ok()?;
        let may_have_reached = pending
            .iter()
            .filter(|p| p.attempted || self.client.in_flight(p.row_id))
            .count();
        Some(interweave_human_ui_model::LeaveCounts {
            unread: counts.unread,
            kept: counts.kept,
            pending: counts.pending,
            may_have_reached: u64::try_from(may_have_reached).unwrap_or(u64::MAX),
        })
    }

    /// The Leave of `channel`, in STATE.md's order: ONE store transaction
    /// deletes the stored join and the identity's pending posts to the
    /// channel ([`HumanStore::leave_channel`]); then the facade cancels
    /// each deleted row, before its next tick, so none is attempted
    /// (`leave_cancels_the_pending_posts_in_the_facade_too`), no restore
    /// kept for it; then the session is asked to leave
    /// (`leave_deletes_the_row_then_asks_the_session_to_leave`). Each
    /// cancelled post says whether an attempt of it may have reached the
    /// channel, as the facade's cancel reported it; those reports are the
    /// Leave's and reach no view as a row's status, the model letting go
    /// of the rows itself.
    ///
    /// Nothing changes, `Failed`, for the configuration's channel, a
    /// stored join or not (`a_leave_of_the_configurations_channel_is_refused_also_with_a_row`),
    /// and for a store that refuses the transaction
    /// (`a_leave_the_store_refuses_changes_nothing`); `MorePending` where
    /// more posts wait than the person was told
    /// (`a_leave_with_more_pending_than_told_deletes_nothing`), or, the
    /// total no higher, more of them hold an attempt than were told as
    /// posts that may have reached the channel
    /// (`a_leave_after_an_attempt_gained_since_the_count_deletes_nothing`). With no stored join left
    /// to delete -- another client left it -- nothing is deleted and the
    /// Leave is done: the channel is not joined.
    fn leave_channel(
        &mut self,
        channel: &ChannelId,
        told: interweave_human_ui_model::LeaveTold,
        now: u64,
    ) -> interweave_human_ui_model::LeaveEnding {
        use interweave_human_client_api::OutboundStatus;
        use interweave_human_store::{LeaveTold, Left};
        use interweave_human_ui_model::{CancelledPost, LeaveEnding};
        if self.configured.contains(channel) {
            return LeaveEnding::Failed;
        }
        let left = if self.admits(Hooked::LeaveDelete) {
            self.client.store_mut().leave_channel(
                channel,
                LeaveTold {
                    pending: told.pending,
                    may_have_reached: told.may_have_reached,
                },
            )
        } else {
            Err(StoreError::Degraded)
        };
        let cancelled = match left {
            Ok(Left::Done { cancelled }) => cancelled,
            Ok(Left::NotJoined) => Vec::new(),
            Ok(Left::MorePending { .. }) => return LeaveEnding::MorePending,
            Err(_) => return LeaveEnding::Failed,
        };
        for row in &cancelled {
            // The row is gone from the store: the facade settles its own
            // copy, and no restore is offered. A row it did not hold has
            // nothing to settle.
            let _ = self.client.cancel(*row);
        }
        let mut reached = BTreeMap::new();
        while let Some(event) = self.client.next_event() {
            match &event {
                ClientEvent::Outbound(update) if cancelled.contains(&update.row) => {
                    if let OutboundStatus::Cancelled { may_have_reached } = update.status {
                        reached.insert(update.row, may_have_reached);
                    }
                    self.outbound.remove(&update.row);
                    self.card_rows.remove(&update.row);
                }
                _ => self.held_events.push(event),
            }
        }
        // A channel no stored join or configuration names: the facade
        // answers `NotHeld` and asks nothing.
        let _ = self.client.leave(channel, now);
        LeaveEnding::Done {
            cancelled: cancelled
                .iter()
                .map(|row| CancelledPost {
                    row: *row,
                    may_have_reached: reached.get(row).copied().unwrap_or(false),
                })
                .collect(),
        }
    }

    /// What came of the identity acts this side carried out alone.
    pub(crate) fn take_change_told(&mut self) -> Vec<crate::protocol::IdentityTold> {
        std::mem::take(&mut self.change_told)
    }

    /// An identity act carried out by this side alone, as a roster of
    /// one would: a Leave's counts and its Leave, bound to
    /// [`crate::CHANGE_QUEUE_WAIT_MS`] from the press as the roster's
    /// are; any other act, or one naming another identity, does nothing.
    pub(crate) fn change_alone(
        &mut self,
        act: crate::protocol::IdentityAct,
        asked_at: u64,
        now: u64,
    ) {
        use crate::protocol::{IdentityAct, IdentityTold};
        match act {
            IdentityAct::LeaveAsked { identity, channel } if identity == self.speaks_as => {
                let counts = self.leave_counts(&channel);
                // After the counts, so the dialog tells those from before.
                #[cfg(feature = "test-hooks")]
                if counts.is_some() {
                    self.race_leave(&channel, now);
                }
                self.change_told.push(IdentityTold::LeaveCount {
                    identity,
                    channel,
                    counts,
                });
            }
            IdentityAct::LeaveChannel {
                identity,
                channel,
                told,
            } if identity == self.speaks_as => {
                let ending = if now.saturating_sub(asked_at) >= crate::CHANGE_QUEUE_WAIT_MS {
                    interweave_human_ui_model::LeaveEnding::Failed
                } else {
                    self.leave_channel(&channel, told, now)
                };
                self.change_told.push(IdentityTold::LeaveEnded {
                    identity,
                    channel,
                    ending,
                });
            }
            _ => {}
        }
    }

    /// The person's Join of `channel` (STATE.md, "An identity's joined
    /// channels"; design/2026-12-03-channel-join-leave.md §5.1), checked
    /// in this order, the first that holds deciding: the configuration
    /// names it -- `Settings`, nothing written, whatever the count of
    /// stored joins (`a_join_of_the_configurations_channel_writes_no_row_whatever_the_count`);
    /// a stored join holds it -- `AlreadyJoined`, or `NotJoinedNow` with
    /// nothing asked where the session refused it
    /// (`a_join_of_a_row_refused_at_the_open_asks_nothing_and_says_not_joined_now`);
    /// the identity holds [`CHANNEL_JOIN_CAP`] stored joins -- `Limit`,
    /// the session not asked (`the_65th_join_is_refused_before_the_session_is_asked`);
    /// no session -- `NoSession`. Else the session is asked, and the turn
    /// that reads its answer commits the stored join ([`Self::joins_answered`]).
    /// A store that cannot read the stored joins ends it `Failed`, the
    /// command failed with the store's class.
    fn join_channel(
        &mut self,
        channel: &ChannelId,
        now: u64,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let mut ended = |outcome| {
            updates.push(Update::JoinEnded {
                channel: channel.clone(),
                outcome,
            });
        };
        if self.configured.contains(channel) {
            ended(JoinOutcome::Settings);
            return Ok(());
        }
        let rows = match self.client.store_mut().channel_joins() {
            Ok(rows) => rows,
            Err(e) => {
                ended(JoinOutcome::Failed);
                return Err(store_failure(&e));
            }
        };
        if rows.iter().any(|row| &row.channel == channel) {
            ended(if self.client.refused_rows().contains(channel) {
                JoinOutcome::NotJoinedNow
            } else {
                JoinOutcome::AlreadyJoined
            });
            return Ok(());
        }
        if rows.len() >= CHANNEL_JOIN_CAP {
            ended(JoinOutcome::Limit);
            return Ok(());
        }
        match self.client.join(channel.clone(), now) {
            Ok(JoinStarted::Asked) => {
                self.joins_asked.insert(channel.clone(), JoinAsked::Join);
            }
            // A Join on its way holds it: that one's answer ends this.
            Ok(JoinStarted::Held) if self.joins_asked.contains_key(channel) => {}
            Ok(JoinStarted::Held) => ended(JoinOutcome::AlreadyJoined),
            Ok(JoinStarted::Configured) => ended(JoinOutcome::Settings),
            Err(JoinError::NoSession) => ended(JoinOutcome::NoSession),
            // `join` never answers it: a channel no row holds is asked
            // (transport-client's `a_reopen_joins_the_rows_as_they_stand`).
            // A Join refused for it changed nothing.
            Err(JoinError::NotARow) => ended(JoinOutcome::Failed),
        }
        Ok(())
    }

    /// The person's Try again of a stored join the session refused (§8):
    /// the session is asked again and no row is written; an answer joined
    /// is `Joined`, with the row's own time kept by the model.
    fn join_again(&mut self, channel: &ChannelId, now: u64, updates: &mut Vec<Update>) {
        let outcome = match self.client.join_again(channel, now) {
            Ok(JoinStarted::Asked) => {
                self.joins_asked
                    .entry(channel.clone())
                    .or_insert(JoinAsked::Again);
                return;
            }
            // An open joined it since it was refused.
            Ok(JoinStarted::Held) => JoinOutcome::Joined { at: (self.wall)() },
            Ok(JoinStarted::Configured) => JoinOutcome::Settings,
            Err(JoinError::NoSession) => JoinOutcome::NoSession,
            // Left meanwhile: nothing to join again.
            Err(JoinError::NotARow) => JoinOutcome::Failed,
        };
        updates.push(Update::JoinEnded {
            channel: channel.clone(),
            outcome,
        });
    }

    /// The session's answers to the Joins and Try agains asked, each
    /// settled in this call, so in the turn that reads it: a Join answered
    /// joined has its stored join committed and the facade told
    /// ([`TransportClient::join_committed`]), or, where the commit fails or
    /// a 65th raced in, the facade ends the session's join
    /// ([`TransportClient::join_not_committed`]) and the Join is `Failed`
    /// or `Limit` (`a_join_commits_its_row_in_the_turn_that_reads_the_answer`,
    /// `a_join_whose_row_does_not_commit_is_left_and_told_failed`). A
    /// refusal by the session is `Refused` and a lost answer `Failed`,
    /// kept apart (STATE.md A 2026-12-03 (ii)), and neither writes a row
    /// (`a_join_the_session_refuses_writes_no_row_and_is_not_asked_again`).
    fn joins_answered(&mut self, now: u64, updates: &mut Vec<Update>) {
        for (channel, answer) in self.client.take_join_answers() {
            let asked = self.joins_asked.remove(&channel).unwrap_or(JoinAsked::Join);
            let outcome = match (asked, answer) {
                (_, Err(JoinRefusal::Refused)) => JoinOutcome::Refused,
                (_, Err(JoinRefusal::Lost)) => JoinOutcome::Failed,
                (JoinAsked::Again, Ok(())) => JoinOutcome::Joined { at: (self.wall)() },
                (JoinAsked::Join, Ok(())) => self.commit_join(&channel, now),
            };
            updates.push(Update::JoinEnded { channel, outcome });
        }
    }

    /// The stored join of a Join the session made, written at the wall
    /// clock's now.
    fn commit_join(&mut self, channel: &ChannelId, now: u64) -> JoinOutcome {
        let at = (self.wall)();
        let written = if self.admits(Hooked::JoinCommit) {
            self.client.store_mut().add_channel_join(channel, at)
        } else {
            Err(StoreError::Degraded)
        };
        match written {
            Ok(JoinWritten::Added | JoinWritten::Held) => {
                self.client.join_committed(channel, now);
                JoinOutcome::Joined { at }
            }
            Ok(JoinWritten::Full) => {
                self.client.join_not_committed(channel, now);
                JoinOutcome::Limit
            }
            Err(_) => {
                self.client.join_not_committed(channel, now);
                JoinOutcome::Failed
            }
        }
    }

    /// Accept: the row is read, which removes its unread copy (a card has
    /// no Keep), the card it held is verified again on its route, and the
    /// contact written as the proposal said -- only when the store still
    /// says what `shown` says. Whatever stops it short of the write puts
    /// the copy back for this session, so nothing the person can still
    /// decide is lost: a row that held no card, a context that changed
    /// (given again as it stands), a write that failed.
    fn accept_card(
        &mut self,
        row: RowId,
        shown: &ProposalContext,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let at = (self.wall)();
        let (held, read_now) = self.held_card(row, at)?;
        if read_now {
            updates.push(Update::Read(row));
        }
        let Some((peer, endpoint, card)) = cards::card_of(&held) else {
            self.copies.insert((Table::Unread, row), held);
            return Err(Failure::NotACard);
        };
        let store = self.client.store_mut();
        let written = match cards::context(store, &peer, &endpoint, &card) {
            Err(e) => Err(store_failure(&e)),
            Ok(now) if now != *shown => {
                let received_at = held.received_at();
                // Judged again, not received: a row the model has let go
                // is not brought back.
                updates.push(Update::ProposalJudged(Box::new(Proposal {
                    row,
                    peer: peer.clone(),
                    endpoint: endpoint.clone(),
                    card: card.clone(),
                    received_at,
                    context: now,
                })));
                Err(Failure::ProposalChanged)
            }
            Ok(_) => {
                let mut accepted = cards::accepted(&peer, &endpoint, &card);
                accepted.photo = cards::kept_photo(&card);
                let photo_dropped = card.photo.is_some() && accepted.photo.is_none();
                store
                    .accept_card(&accepted, at)
                    .map(|a| (a, photo_dropped))
                    .map_err(|e| store_failure(&e))
            }
        };
        let (accepted, photo_dropped) = match written {
            Ok(written) => written,
            Err(why) => {
                self.copies.insert((Table::Unread, row), held);
                return Err(why);
            }
        };
        updates.push(Update::CardResolved {
            row,
            outcome: CardOutcome::Accepted {
                contact_id: accepted.contact_id,
                created: accepted.created,
                name: accepted.name,
                photo_dropped,
                photo_removed: accepted.photo == PhotoAccepted::Removed,
            },
        });
        self.card_undo = Some(Box::new(CardUndo {
            row,
            held,
            accept: Some(accepted.undo),
        }));
        // The route is under a contact now: a deleted contact that held it,
        // or the contact a removal took it from, cannot have it back without
        // putting it under two (cards design 6.3, identities design 10).
        // A Move of the route is withdrawn too: the Accept may have written
        // its name and photo to the target, which no Move undo can tell
        // apart from the target's own (cards 6.3, section 9 item 8).
        let held_route = match self.contact_undo.as_deref() {
            Some(HeldContact {
                undo: ContactUndo::Deleted { routes, .. },
                ..
            }) => routes.iter().any(|(p, e)| *p == peer && *e == endpoint),
            Some(HeldContact {
                undo:
                    ContactUndo::Route {
                        peer: p,
                        endpoint: e,
                        ..
                    }
                    | ContactUndo::Moved {
                        peer: p,
                        endpoint: e,
                        ..
                    },
                ..
            }) => *p == peer && *e == endpoint,
            _ => false,
        };
        if held_route && let Some(held) = self.contact_undo.take() {
            updates.push(Update::ContactUndoWithdrawn(held.hold));
        }
        // The Accept is written: a contacts list that cannot be read now is
        // a problem of its own, never a refusal of what was done (#414 F8).
        say(updates, contacts_update(self.client.store_mut()));
        self.proposals_again(updates);
        Ok(())
    }

    /// Try again: the key opened once more, and the identity as it finds
    /// it (design/2026-10-24-identity-key.md section 6).
    /// A view that cannot be read leaves the page as it was, so the row
    /// keeps what the page shows and the view is owed to the next turn,
    /// which tells both ([`Self::key_view_due`]).
    fn retry_key(&mut self, updates: &mut Vec<Update>) -> Result<(), Failure> {
        self.hold_row_key();
        self.open_key();
        let view = match self.own_view() {
            Ok(view) => view,
            Err(e) => {
                self.key_view_owed = true;
                return Err(store_failure(&e));
            }
        };
        // No key and no source: no page, and the row has no key to read.
        self.own_view_told();
        updates.push(Update::KeyRetried(view.ok_or(Failure::NoIdentityKey)?));
        Ok(())
    }

    /// Decline: the row is read and dropped, which removes its unread copy
    /// and writes nothing to the contacts.
    fn decline_card(&mut self, row: RowId, updates: &mut Vec<Update>) -> Result<(), Failure> {
        let at = (self.wall)();
        let (held, _) = self.held_card(row, at)?;
        self.card_undo = Some(Box::new(CardUndo {
            row,
            held,
            accept: None,
        }));
        updates.push(Update::CardResolved {
            row,
            outcome: CardOutcome::Declined,
        });
        Ok(())
    }

    /// Undo the last Accept or Decline, of `row`, by [`undo_answer`]'s
    /// rule: refused only while the store wrote nothing, which keeps what
    /// the Undo needs; done once the store wrote it, whatever reading
    /// afterwards does.
    fn undo_card(&mut self, row: RowId, updates: &mut Vec<Update>) -> Result<(), Failure> {
        let Some(undo) = self.card_undo.take_if(|u| u.row == row) else {
            return Err(Failure::NoSuchRow);
        };
        let Some((peer, endpoint, card)) = cards::card_of(&undo.held) else {
            self.card_undo = Some(undo);
            return Err(Failure::NotACard);
        };
        let answer = UndoneAnswer {
            row,
            peer,
            endpoint,
            card,
            received_at: undo.held.received_at(),
        };
        match undo_answer(
            self.client.store_mut(),
            answer,
            undo.accept.as_ref(),
            updates,
        ) {
            Err(why) => {
                self.card_undo = Some(undo);
                Err(why)
            }
            // Withheld, nothing written: answered as a withdrawn Undo
            // (architect-cto's ruling M5), its hold let go and no proposal
            // back, since the Accept stands.
            Ok(None) => Err(Failure::NoSuchRow),
            Ok(Some(restored)) => {
                if restored {
                    self.copies.insert((Table::Unread, row), undo.held);
                }
                if undo.accept.is_some() {
                    self.proposals_again(updates);
                }
                Ok(())
            }
        }
    }

    /// The content of a card's row, its durable copy gone, and whether
    /// this call read it: the copy this session holds if showing the
    /// proposal read it, else read now. A proposal shown and past
    /// [`READ_COPY_CAP`] is gone, as a message's copy is
    /// ([`Failure::CopyGone`]).
    fn held_card(&mut self, row: RowId, at: u64) -> Result<(ReadEphemeral, bool), Failure> {
        if let Some(held) = self.copies.remove(&(Table::Unread, row)) {
            return Ok((held, false));
        }
        match self.client.store_mut().mark_read(row, at) {
            Ok(held) => Ok((held, true)),
            Err(StoreError::NoSuchRow | StoreError::AlreadyRead) => Err(Failure::CopyGone),
            Err(e) => Err(store_failure(&e)),
        }
    }

    /// The own card's fit, told once owed and measurable: with no key, no
    /// session's `PeerId` or the store unread it stays owed, and is
    /// measured at the next turn or command that can.
    fn card_fit_due(&mut self, updates: &mut Vec<Update>) {
        if self.card_fit == FitDue::Settled {
            return;
        }
        match self.measure_card_fit() {
            Measured::Fit(fit) => {
                self.card_fit = FitDue::Settled;
                updates.push(Update::CardFit(fit));
            }
            // A card the build refuses is sent by no Share either, which
            // says so (`Failure::CardNotSent`): no fit to tell, and no
            // build tried again at every turn.
            Measured::Unbuildable => self.card_fit = FitDue::Settled,
            Measured::NotYet => {}
        }
    }

    /// Whether the own card fits the payload limit, with its photo,
    /// without it, or not at all: each built and signed as
    /// [`Self::share_card`] builds it, and asked of the encoding a share
    /// sends ([`TransportClient::card_fits`]), never an estimate
    /// (`the_sheet_knows_the_cards_fit_before_any_send`).
    fn measure_card_fit(&mut self) -> Measured {
        use interweave_human_ui_model::CardFit;
        let (Some(identity), Some(own), Some(from)) = (
            self.identity.as_ref(),
            self.client.local_peer().cloned(),
            self.client.endpoint().cloned(),
        ) else {
            return Measured::NotYet;
        };
        if &from != identity.endpoint() {
            return Measured::NotYet;
        }
        let Ok(card) = self
            .client
            .store_mut()
            .ensure_own_card(&from, (self.wall)())
        else {
            return Measured::NotYet;
        };
        let app_message_id = format!("{:032x}", rand::random::<u128>());
        let fits = |with_photo: bool| {
            own_card_text(
                identity,
                &own,
                &from,
                &card,
                with_photo,
                &app_message_id,
                (self.wall)(),
            )
            .map(|text| self.client.card_fits(&text))
        };
        let Ok(whole) = fits(true) else {
            return Measured::Unbuildable;
        };
        if whole {
            return Measured::Fit(CardFit::Fits);
        }
        match (card.photo.is_some(), fits(false)) {
            (true, Ok(true)) => Measured::Fit(CardFit::WithoutPhoto),
            (_, Ok(_)) => Measured::Fit(CardFit::TooLarge),
            (_, Err(_)) => Measured::Unbuildable,
        }
    }

    /// Share: the identity's own card -- with its photo, or without it as
    /// the share sheet's Share without the photo confirmed -- signed by
    /// its key for the route it leaves on, this node's `PeerId` and the
    /// leased endpoint, sent to the conversation's route; the share is
    /// recorded when its row is accepted ([`Self::card_accepted`]). The
    /// form confirmed is the form sent: a card with its photo that no
    /// longer fits sends nothing, never the card without it
    /// (`a_share_confirmed_with_the_photo_that_no_longer_fits_sends_nothing`).
    async fn share_card(
        &mut self,
        key: &ConversationKey,
        with_photo: bool,
        now: u64,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let ConversationKey::Direct {
            peer,
            endpoint: Some(to),
        } = key
        else {
            return Err(Failure::CardNotSent);
        };
        let identity = self.identity.as_ref().ok_or(Failure::NoIdentityKey)?;
        let (Some(own), Some(from)) = (
            self.client.local_peer().cloned(),
            self.client.endpoint().cloned(),
        ) else {
            return Err(Failure::NoIdentityKey);
        };
        if &from != identity.endpoint() {
            return Err(Failure::NoIdentityKey);
        }
        let at = (self.wall)();
        let own_card = self
            .client
            .store_mut()
            .ensure_own_card(&from, at)
            .map_err(|e| store_failure(&e))?;
        let app_message_id = format!("{:032x}", rand::random::<u128>());
        let text = own_card_text(
            identity,
            &own,
            &from,
            &own_card,
            with_photo,
            &app_message_id,
            at,
        )
        .map_err(|_| Failure::CardNotSent)?;
        let row = Box::pin(self.client.send_card(peer.clone(), to.clone(), &text, now))
            .await
            .map_err(|_| Failure::CardNotSent)?;
        self.card_rows.insert(row, key.clone());
        // What went, for its own card row: never the card as edited later
        // (contact-cards section 5.5, `CardSharedStays`; tests/cards.rs
        // `a_shared_card_is_its_own_card_row_as_it_went`), and without
        // its photo when it went without
        // (`share_without_the_photo_sends_and_shows_the_card_without_it`).
        let card = cards::sent_card(
            &own_card.name,
            own_card.surname.as_deref(),
            own_card.photo.as_deref().filter(|_| with_photo),
        );
        updates.push(Update::CardQueued {
            key: key.clone(),
            row,
            app_message_id,
            card,
            at,
        });
        Ok(())
    }

    /// An own card row reached Accepted by remote transport: the
    /// conversation's `card_shared_at` is written now and by nothing
    /// earlier (cards section 5.3, architect-cto's ruling of 2026-10-27),
    /// so Details never names a share a cancel could still stop. A write
    /// that fails is said as such and owed: written again at each turn
    /// ([`Self::shares_due`]), since the card went all the same.
    fn card_accepted(&mut self, key: ConversationKey, updates: &mut Vec<Update>) {
        if let Err(why) = self.record_share(&key, updates) {
            updates.push(Update::ShareNotRecorded(why));
            self.shares_owed.push(key);
        }
    }

    /// Write a share now and tell it: `Err` when the store refused the
    /// write.
    fn record_share(
        &mut self,
        key: &ConversationKey,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let ConversationKey::Direct {
            peer,
            endpoint: Some(to),
        } = key
        else {
            return Ok(());
        };
        if !self.admits(Hooked::ShareRecord) {
            return Err(Failure::StorageUnavailable);
        }
        let at = (self.wall)();
        self.client
            .store_mut()
            .mark_card_shared(peer, to, at)
            .map_err(|e| store_failure(&e))?;
        updates.push(Update::CardShared {
            key: key.clone(),
            at,
        });
        Ok(())
    }

    /// Every owed share written again, quietly: its failure was said once
    /// when it was accepted. Recorded at this write's time, at most a turn
    /// after its Accepted while the store takes writes.
    fn shares_due(&mut self, updates: &mut Vec<Update>) {
        for key in std::mem::take(&mut self.shares_owed) {
            if self.record_share(&key, updates).is_err() {
                self.shares_owed.push(key);
            }
        }
    }

    /// The store's pending own card rows, read into `card_rows` once.
    fn read_card_rows(&mut self) -> Result<(), StoreError> {
        if self.card_rows_read {
            return Ok(());
        }
        for (row, peer, endpoint) in cards::own_cards_pending(self.client.store_mut())? {
            self.card_rows
                .entry(row)
                .or_insert(ConversationKey::Direct {
                    peer,
                    endpoint: Some(endpoint),
                });
        }
        self.card_rows_read = true;
        Ok(())
    }

    /// [`Self::read_card_rows`] before a turn or a command can send, a
    /// failure said and the read tried again at the next. The turn still
    /// sends: holding every send on this read would stall all messaging.
    fn card_rows_due(&mut self, updates: &mut Vec<Update>) {
        if !self.admits(Hooked::OwnCards) {
            say(updates, Update::CardsNotRead(Failure::StorageUnavailable));
            return;
        }
        if let Err(e) = self.read_card_rows() {
            say(updates, Update::CardsNotRead(store_failure(&e)));
        }
    }

    /// An Undo of a Cancel committed `row` again: an own card among them
    /// is pending once more, and its Accepted is a share.
    fn card_row_restored(&mut self, row: RowId, updates: &mut Vec<Update>) {
        match self.client.store_mut().pending_outbound_row(row) {
            Ok(Some(pending)) => {
                if let Some((peer, endpoint)) = cards::own_card_route(&pending) {
                    self.card_rows.insert(
                        row,
                        ConversationKey::Direct {
                            peer,
                            endpoint: Some(endpoint),
                        },
                    );
                }
            }
            Ok(None) => {}
            Err(e) => say(updates, Update::CardsNotRead(store_failure(&e))),
        }
    }

    /// The routes this identity holds an own card row on not yet Accepted
    /// by remote transport, each with the later of the time the row was
    /// written and the time of its last attempt (architect-cto's Q4,
    /// 2026-12-02): what a replacement's count and its carry read as
    /// `pending` (`HumanStore::share_again_matches`, `HumanStore::carry`;
    /// `step_3_withdraws_the_held_card_rows_and_lets_go_of_their_undo`).
    /// Read from the store, which keeps such a row until it is terminal:
    /// a row on the wire counts, as a row step 3 withdraws does (§5.4,
    /// "withdrawn or on its way").
    ///
    /// # Errors
    /// The store's.
    pub(crate) fn pending_card_routes(
        &mut self,
    ) -> Result<Vec<(TransportIdentity, EndpointId, u64)>, StoreError> {
        let store = self.client.store_mut();
        let rows = listing::walk(|after| store.pending_outbound_page(after, listing::limits()))?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                let (peer, endpoint) = cards::own_card_route(row)?;
                let at = row
                    .last_attempt_at
                    .map_or(row.created_at, |last| last.max(row.created_at));
                Some((peer, endpoint, at))
            })
            .collect())
    }

    /// A replacement's step 3 (`design/2026-10-24-identity-key.md` §5.3):
    /// every own card row this identity's client holds that is not on the
    /// wire -- Not sent, and Sending not yet handed to the transport --
    /// withdrawn with no Undo, and the Undo of every earlier Cancel of an
    /// own card row let go, so its snackbar's Undo restores nothing
    /// (`step_3_withdraws_the_held_card_rows_and_lets_go_of_their_undo`).
    /// The model is told of that letting go first, and on its own, so a
    /// card row's Cancel snackbar closes even where no row is left to
    /// withdraw
    /// (`step_3_closes_a_card_rows_cancel_snackbar_with_no_row_left`).
    /// A row on the wire is left: it may still arrive. What the withdrawals
    /// tell the identity's model comes back with whether every one held:
    /// one refused stops the step there, those before it withdrawn.
    pub(crate) fn withdraw_own_cards(&mut self) -> (Vec<Update>, Result<(), Failure>) {
        let mut updates = Vec::new();
        if let Err(e) = self.read_card_rows() {
            return (updates, Err(store_failure(&e)));
        }
        // An Undo restores nothing from here on, whatever follows.
        let cards = std::mem::take(&mut self.cancelled_cards);
        self.cancelled.retain(|c| !cards.contains(&c.row()));
        updates.push(Update::CardUndosWithdrawn);
        let rows: Vec<RowId> = self
            .card_rows
            .keys()
            .copied()
            .filter(|row| !self.client.in_flight(*row))
            .collect();
        for row in rows {
            match self.client.cancel(row) {
                Ok(_) => {
                    while let Some(event) = self.client.next_event() {
                        self.on_event(event, &mut updates);
                    }
                    updates.push(Update::Cancelled {
                        row,
                        restorable: false,
                    });
                }
                // Gone already: it reached a terminal status meanwhile.
                Err(RowError::NoSuchRow) => {
                    self.card_rows.remove(&row);
                }
                Err(e) => return (updates, Err(row_failure(&e))),
            }
        }
        (updates, Ok(()))
    }

    /// The identity's own card, as the person edited it: held to the bounds
    /// a receiver holds a card to, a chosen photo re-encoded with no
    /// metadata block first (`card_photo`). Nothing is written otherwise.
    fn set_own_card(
        &mut self,
        name: &str,
        surname: Option<&str>,
        photo: OwnCardPhoto<'_>,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        // The card is signed when it is shared, not when it is saved:
        // editing it needs no key (design/2026-10-24-identity-key.md
        // section 4.1), only the identity.
        let endpoint = match (&self.identity, &self.key_source) {
            (Some(key), _) => key.endpoint().clone(),
            (None, Some(source)) => source.endpoint().clone(),
            (None, None) => return Err(Failure::NoIdentityKey),
        };
        let at = (self.wall)();
        let store = self.client.store_mut();
        let current = store
            .ensure_own_card(&endpoint, at)
            .map_err(|e| store_failure(&e))?;
        let photo = match photo {
            OwnCardPhoto::Keep => current.photo,
            // The photo this side prepared: a Save whose photo could not
            // be prepared ended before this, having written nothing
            // (`own_saves_due`), never falling back to the card's here.
            OwnCardPhoto::Prepared(prepared) => Some(prepared.to_vec()),
            OwnCardPhoto::Remove => None,
            OwnCardPhoto::Chosen(chosen) => Some(
                crate::card_photo::prepare_photo(chosen)
                    .map_err(|_| Failure::OutOfBounds)?
                    .bytes,
            ),
        };
        interweave_human_chat_protocol::check_draft(interweave_human_chat_protocol::CardDraft {
            name,
            surname,
            photo: photo.as_deref().map(|p| ("image/jpeg", p)),
        })
        .map_err(|_| Failure::OutOfBounds)?;
        store
            .set_own_card(
                &interweave_human_store::OwnCard {
                    endpoint,
                    name: name.to_owned(),
                    surname: surname.map(str::to_owned),
                    photo,
                    // The editor's Save: a name the person typed, whatever
                    // it is, the label included, ends "No name yet".
                    person_saved: true,
                },
                at,
            )
            .map_err(|e| store_failure(&e))?;
        self.card_fit = FitDue::Owed;
        // The card is written, so the Save is done whatever the view's
        // read does: a failed command must have changed nothing. A view
        // that cannot be read now is owed, and the next turn that reads it
        // tells the page ([`Self::key_view_due`];
        // `a_save_written_whose_view_cannot_be_read_is_done_and_told_next_turn`).
        match self.own_view() {
            Ok(Some(view)) => {
                self.own_view_told();
                updates.push(Update::IdentityShown(view));
            }
            Ok(None) => {}
            Err(_) => self.key_view_owed = true,
        }
        Ok(())
    }

    /// Delete a contact (ADR-0059 decision 3): the store deletes it, its
    /// routes and their keys; the contacts' directory is read again and
    /// every card proposal held is judged again.
    fn delete_contact(
        &mut self,
        contact_id: &str,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let store = self.client.store_mut();
        let routes = store
            .contact(contact_id)
            .map_err(|e| store_failure(&e))?
            .map(|c| c.routes.into_iter().map(|r| (r.peer, r.endpoint)).collect())
            .unwrap_or_default();
        let Some(deleted) = store
            .delete_contact_for_undo(contact_id)
            .map_err(|e| store_failure(&e))?
        else {
            return Err(Failure::NoSuchRow);
        };
        let hold = self.hold(ContactUndo::Deleted { deleted, routes });
        // The delete is written: its snackbar opens whatever the reads
        // after it find.
        updates.push(Update::ContactChanged {
            contact_id: contact_id.to_owned(),
            change: interweave_human_ui_model::ContactChange::Deleted,
            hold,
        });
        say(updates, contacts_update(self.client.store_mut()));
        self.proposals_again(updates);
        Ok(())
    }

    /// The Undo of a contact's delete, photo removal, route removal or
    /// route Move (contact-cards design section 6.3, identities design
    /// section 10): what the store changed is written back as it was.
    /// Refused, nothing written, when the facade side no longer holds it,
    /// or when the store does not answer it restored: a route the deleted
    /// contact held, or the removed route, is under another contact now;
    /// the contact is gone, or holds a route of that `PeerId`; a moved
    /// route is gone from its target, or is all the target holds; a
    /// deleted source exists again; or a photo was set since the removal.
    fn undo_contact(
        &mut self,
        contact_id: &str,
        change: interweave_human_ui_model::ContactChange,
        hold: u64,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let taken = self
            .contact_undo
            .take_if(|h| {
                h.hold == hold && h.undo.contact_id() == contact_id && h.undo.change() == change
            })
            .ok_or(Failure::NoSuchRow)?;
        let store = self.client.store_mut();
        let restored = match &taken.undo {
            ContactUndo::Deleted { deleted, .. } => store
                .restore_contact(deleted)
                .map(|r| r == ContactRestored::Restored),
            ContactUndo::Photo(removed) => store.restore_contact_photo(removed),
            ContactUndo::Route { removed, .. } => store
                .restore_route(removed)
                .map(|r| r == RouteRestored::Restored),
            ContactUndo::Moved { moved, .. } => {
                store.undo_move(moved).map(|r| r == MoveUndone::Restored)
            }
        };
        // A refusal and a storage error alike write nothing, and the change
        // stands: the snackbar closed when its Undo was pressed, and what
        // was held goes with the taken hold (the model's refusal path).
        match restored {
            Ok(true) => {}
            Ok(false) => return Err(Failure::Refused),
            Err(e) => return Err(store_failure(&e)),
        }
        say(updates, contacts_update(self.client.store_mut()));
        updates.push(Update::ContactRestored {
            contact_id: contact_id.to_owned(),
            change,
        });
        self.proposals_again(updates);
        Ok(())
    }

    /// Remove one route from a contact (identities design section 10),
    /// held for its Undo: the contacts read back, and the proposals judged
    /// again, since a card from that route now makes a contact rather than
    /// updating this one. The store refuses the contact's last route,
    /// which the model never offers
    /// (`a_route_is_deleted_and_its_contact_keeps_the_other`). Its Undo is
    /// withdrawn by an Accept on the route, and replaced by any later
    /// change held, a contact's delete included
    /// (`a_removed_routes_undo_is_withdrawn_on_each_of_its_three_events`).
    fn delete_route(
        &mut self,
        contact_id: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        use interweave_human_store::RouteRemoved;
        let store = self.client.store_mut();
        let removed = match store
            .delete_route_for_undo(contact_id, peer, endpoint)
            .map_err(|e| store_failure(&e))?
        {
            RouteRemoved::Removed(removed) => removed,
            RouteRemoved::LastRoute => return Err(Failure::Refused),
            RouteRemoved::NoSuchRoute => return Err(Failure::NoSuchRow),
        };
        let hold = self.hold(ContactUndo::Route {
            removed,
            peer: peer.clone(),
            endpoint: endpoint.clone(),
        });
        // Before the contacts are read again: the model places focus by
        // the route's row while it still holds it (F14).
        updates.push(Update::RouteRemoved {
            contact_id: contact_id.to_owned(),
            peer: peer.clone(),
            endpoint: endpoint.clone(),
            hold,
        });
        say(updates, contacts_update(self.client.store_mut()));
        self.proposals_again(updates);
        Ok(())
    }

    /// The person's own name for a contact, held to a card name's bounds.
    fn rename_contact(
        &mut self,
        contact_id: &str,
        name: &str,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        interweave_human_chat_protocol::check_draft(interweave_human_chat_protocol::CardDraft {
            name,
            surname: None,
            photo: None,
        })
        .map_err(|_| Failure::OutOfBounds)?;
        let at = (self.wall)();
        let store = self.client.store_mut();
        if !store
            .set_contact_name(contact_id, name, at)
            .map_err(|e| store_failure(&e))?
        {
            return Err(Failure::NoSuchRow);
        }
        updates.push(contacts_now(store).map_err(|e| store_failure(&e))?);
        self.proposals_again(updates);
        Ok(())
    }

    /// The person's own photo for a contact, or its removal.
    fn set_contact_photo(
        &mut self,
        contact_id: &str,
        photo: &PhotoEdit,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let photo = match photo {
            PhotoEdit::Keep => return Ok(()),
            PhotoEdit::Remove => return self.remove_contact_photo(contact_id, updates),
            // What this side prepares is the own card's alone: a contact's
            // photo is chosen with its bytes.
            PhotoEdit::Prepared => return Err(Failure::OutOfBounds),
            PhotoEdit::Chosen(chosen) => Some(
                crate::card_photo::prepare_photo(chosen)
                    .map_err(|_| Failure::OutOfBounds)?
                    .bytes,
            ),
        };
        let at = (self.wall)();
        let store = self.client.store_mut();
        if !store
            .set_contact_photo(contact_id, photo.as_deref(), at)
            .map_err(|e| store_failure(&e))?
        {
            return Err(Failure::NoSuchRow);
        }
        updates.push(contacts_now(store).map_err(|e| store_failure(&e))?);
        self.proposals_again(updates);
        Ok(())
    }

    /// Move a route to another contact (contact-cards design section 6.3),
    /// held for its Undo; the contacts read back and the proposals judged
    /// again, since a card from the route now updates another contact. The
    /// store checks what the Move was asked under in its transaction: a
    /// refusal there wrote nothing, and is answered, the contacts read
    /// again first so the model judges F33 on them, with
    /// [`Update::RouteNotMoved`] and a command done
    /// (`a_move_whose_confirmation_no_longer_holds_writes_nothing_and_says_not_moved`).
    /// A store that cannot write is a failure, which opens no snackbar
    /// (identities design section 10). Its Undo is withdrawn by an Accept on
    /// the route, and replaced by any later change held: a route of its
    /// `PeerId` coming under the source is such a change, a Move.
    fn move_route(
        &mut self,
        source: &str,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        target: &str,
        said_last: Option<bool>,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let store = self.client.store_mut();
        let moved = match store
            .move_route(source, peer, endpoint, target, said_last)
            .map_err(|e| store_failure(&e))?
        {
            RouteMoved::Moved(moved) => moved,
            RouteMoved::NoSuchRoute
            | RouteMoved::NoSuchTarget
            | RouteMoved::SameContact
            | RouteMoved::PeerHeld
            | RouteMoved::LastChanged => {
                say(updates, contacts_update(self.client.store_mut()));
                updates.push(Update::RouteNotMoved {
                    source: source.to_owned(),
                    peer: peer.clone(),
                    endpoint: endpoint.clone(),
                });
                return Ok(());
            }
        };
        let source_deleted = moved.source_deleted();
        let hold = self.hold(ContactUndo::Moved {
            moved,
            peer: peer.clone(),
            endpoint: endpoint.clone(),
        });
        updates.push(Update::RouteMoved {
            source: source.to_owned(),
            target: target.to_owned(),
            peer: peer.clone(),
            endpoint: endpoint.clone(),
            source_deleted,
            hold,
        });
        say(updates, contacts_update(self.client.store_mut()));
        self.proposals_again(updates);
        Ok(())
    }

    /// Hold a contact's change for its Undo, replacing the one held: one
    /// snackbar is up at a time. Its hold, the next, names it.
    fn hold(&mut self, undo: ContactUndo) -> u64 {
        self.contact_holds += 1;
        let hold = self.contact_holds;
        self.contact_undo = Some(Box::new(HeldContact { hold, undo }));
        hold
    }

    /// The person's removal of a contact's photo, held for its Undo. A
    /// contact with no photo still takes the removal as the person's
    /// choice, so no card's photo replaces it (design section 6.3), with
    /// no Undo, since no bytes went (the command line's
    /// `a_contact_is_renamed_its_photo_removed_and_deleted_by_the_person`).
    fn remove_contact_photo(
        &mut self,
        contact_id: &str,
        updates: &mut Vec<Update>,
    ) -> Result<(), Failure> {
        let at = (self.wall)();
        let store = self.client.store_mut();
        match store
            .remove_contact_photo(contact_id, at)
            .map_err(|e| store_failure(&e))?
        {
            Some(removed) => {
                let hold = self.hold(ContactUndo::Photo(removed));
                updates.push(Update::ContactChanged {
                    contact_id: contact_id.to_owned(),
                    change: interweave_human_ui_model::ContactChange::PhotoRemoved,
                    hold,
                });
            }
            None => {
                if !store
                    .set_contact_photo(contact_id, None, at)
                    .map_err(|e| store_failure(&e))?
                {
                    return Err(Failure::NoSuchRow);
                }
            }
        }
        say(updates, contacts_update(self.client.store_mut()));
        self.proposals_again(updates);
        Ok(())
    }

    /// Every card proposal still held, judged again against the store
    /// after the person changed a contact -- an Accept, a rename, a photo,
    /// a delete: a proposal shows what Accept would do as the store stood
    /// when it was judged, and a card that matched its contact (case S,
    /// Close alone) must offer Accept again once the contact is gone or
    /// another card on its route changed it. Those not yet shown
    /// are in the store; those shown and undecided are this session's
    /// copies. The model replaces each it still holds, by its row
    /// ([`Update::ProposalJudged`]). The store's are its unread cards,
    /// read by their kind: a contact change reads no message.
    fn proposals_again(&mut self, updates: &mut Vec<Update>) {
        if let Some(unshown) = read_or_said(
            listing::list_unread_cards(self.client.store_mut(), &mut self.rows_read),
            updates,
        ) {
            for card in unshown {
                say(
                    updates,
                    judged(cards::proposal(self.client.store_mut(), card)),
                );
            }
        }
        let shown: Vec<_> = self
            .copies
            .by_row
            .iter()
            .filter(|((table, _), _)| *table == Table::Unread)
            .filter_map(|((_, row), held)| {
                cards::card_of(held).map(|card| (*row, held.received_at(), card))
            })
            .collect();
        for (row, received_at, (peer, endpoint, card)) in shown {
            let context = cards::context(self.client.store_mut(), &peer, &endpoint, &card);
            say(
                updates,
                judged(context.map(|context| Proposal {
                    row,
                    peer,
                    endpoint,
                    card,
                    received_at,
                    context,
                })),
            );
        }
    }

    /// Close the session: the endpoint lease is released. The daemon is
    /// not asked to stop -- closing a window never stops the transport
    /// (ADR-0040).
    /// Every settings act held, running or queued, is dropped first, the
    /// running one's connection with it, and told nothing
    /// (`a_close_drops_the_settings_acts_held`).
    pub async fn close(&mut self) {
        self.settings_acts.clear();
        Box::pin(self.client.close()).await;
    }

    /// Close the session for its identity's Remove, once the Remove
    /// deleted its rows: what the close hands back is committed nowhere
    /// and reported to no view, and the lease is released
    /// (`TransportClient::close_for_remove`; ADR-0061 decision 7,
    /// A 2026-11-28;
    /// `what_the_close_hands_back_is_committed_nowhere_and_told_to_no_view`).
    /// The side does nothing more until dropped. Its settings acts held
    /// are dropped as [`Self::close`] drops them, and the cards it told set
    /// aside with them: their rows are deleted, and a stopped Remove leaves
    /// the side held, so a later start would otherwise count rows gone
    /// among those not shown
    /// (`a_start_after_a_remove_carries_no_set_aside_rows`).
    pub async fn close_for_remove(&mut self) {
        self.settings_acts.clear();
        self.told_set_aside = ToldRows::default();
        Box::pin(self.client.close_for_remove()).await;
    }

    /// A text post of `draft` as a Send makes it, and the wall time it
    /// is stamped with.
    fn envelope(&self, draft: &str) -> (HumanChatV2, u64) {
        let at = (self.wall)();
        let envelope = HumanChatV2 {
            v: 2,
            kind: MessageKind::Text,
            app_message_id: format!("{:032x}", rand::random::<u128>()),
            text: draft.to_owned(),
            reply_to: None,
            sent_at_ms: Some(at),
            from_endpoint: self.client.endpoint().cloned(),
        };
        (envelope, at)
    }

    async fn send(&mut self, key: &ConversationKey, draft: &str, now: u64) -> Update {
        let destination = match key {
            ConversationKey::Direct { peer, endpoint } => Destination::Direct {
                peer: peer.clone(),
                endpoint: endpoint.clone(),
            },
            ConversationKey::Channel(channel) => Destination::Broadcast(channel.clone()),
        };
        let (envelope, at) = self.envelope(draft);
        match Box::pin(self.client.send(destination.clone(), &envelope, now)).await {
            Ok(row) => Update::Sent {
                key: key.clone(),
                row,
                destination,
                envelope,
                at,
            },
            Err(error) => Update::SendRefused {
                key: key.clone(),
                draft: draft.to_owned(),
                error,
            },
        }
    }
}

/// The store's v14 counts under the names the notice's lines use. The
/// destructuring names every field, so a count added to the store does not
/// build until it is carried.
const fn migrated_counts(
    discarded: &interweave_human_store::DiscardedAtV14,
) -> interweave_human_ui_model::MigratedCounts {
    let interweave_human_store::DiscardedAtV14 {
        conversations,
        unread,
        kept,
        pending_never_attempted,
        pending_may_have_reached,
        contacts,
        contacts_combined,
        card_proposals,
    } = *discarded;
    interweave_human_ui_model::MigratedCounts {
        not_sent: pending_never_attempted,
        may_have_reached: pending_may_have_reached,
        cards: card_proposals,
        unread,
        kept,
        conversations,
        contacts,
        combined: contacts_combined,
    }
}

/// Whether the own card's fit is owed to the model
/// ([`FacadeSide::card_fit_due`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FitDue {
    /// To be measured and told at the next turn or command that can.
    Owed,
    /// Told, or not measurable for good (the card cannot be built).
    Settled,
}

/// What measuring the own card's fit came to
/// ([`FacadeSide::card_fit_due`]).
enum Measured {
    /// The fit.
    Fit(interweave_human_ui_model::CardFit),
    /// The card cannot be built: no share could send it.
    Unbuildable,
    /// Not measurable now: no key, no session's `PeerId`, a lease that is
    /// not the key's, or the card not read.
    NotYet,
}

/// The own card's text as a share sends it: its name and surname, its
/// photo when `with_photo` and it has one, signed by the identity's key
/// for the route `own` / `from`. Both the share and the fit build through
/// this, so the fit is measured on the card a share would send.
fn own_card_text(
    identity: &IdentityKey,
    own: &TransportIdentity,
    from: &EndpointId,
    card: &interweave_human_store::OwnCard,
    with_photo: bool,
    app_message_id: &str,
    at: u64,
) -> Result<String, interweave_human_chat_protocol::CardBuildError> {
    interweave_human_chat_protocol::build_card(
        app_message_id,
        interweave_human_chat_protocol::CardDraft {
            name: &card.name,
            surname: card.surname.as_deref(),
            photo: card
                .photo
                .as_deref()
                .filter(|_| with_photo)
                .map(|p| ("image/jpeg", p)),
        },
        identity.public_key(),
        interweave_human_chat_protocol::CardRoute {
            source_peer: own,
            source_endpoint: from,
        },
        Some(at),
        |message| identity.sign(message),
    )
}

/// A store error's class: what a person or a log may be told.
pub(crate) fn store_failure(error: &StoreError) -> Failure {
    match error {
        StoreError::NoSuchRow => Failure::NoSuchRow,
        StoreError::IdentityConflict { .. } | StoreError::KeepRefused(_) => Failure::Refused,
        StoreError::Corrupt(_)
        | StoreError::Migration(_)
        | StoreError::MalformedAppMessageId { .. }
        | StoreError::TimestampOutOfRange { .. } => Failure::Corrupt,
        _ => Failure::StorageUnavailable,
    }
}

/// A refused restore's class. Nothing was committed or sent.
const fn restore_failure(error: &SendError) -> Failure {
    match error {
        SendError::StorageUnavailable => Failure::StorageUnavailable,
        // Another pending row holds the message, or this session can no
        // longer send there.
        _ => Failure::Refused,
    }
}

const fn row_failure(error: &RowError) -> Failure {
    match error {
        RowError::NoSuchRow => Failure::NoSuchRow,
        RowError::StorageUnavailable => Failure::StorageUnavailable,
    }
}

/// The read-and-unkept copies a Keep needs, keyed by the row whose read
/// or unkeep handed them back; the oldest goes first past the cap.
/// Generic only so the bound is testable: a `ReadEphemeral` is built by the
/// store alone.
struct ReadCopies<V> {
    by_row: HashMap<(Table, RowId), V>,
    order: VecDeque<(Table, RowId)>,
}

impl<V> Default for ReadCopies<V> {
    fn default() -> Self {
        Self {
            by_row: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<V> ReadCopies<V> {
    fn insert(&mut self, from: (Table, RowId), held: V) {
        if self.by_row.insert(from, held).is_none() {
            self.order.push_back(from);
        }
        while self.order.len() > READ_COPY_CAP {
            if let Some(oldest) = self.order.pop_front() {
                self.by_row.remove(&oldest);
            }
        }
    }

    fn get(&self, from: &(Table, RowId)) -> Option<&V> {
        self.by_row.get(from)
    }

    fn remove(&mut self, from: &(Table, RowId)) -> Option<V> {
        let held = self.by_row.remove(from)?;
        self.order.retain(|k| k != from);
        Some(held)
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.by_row.len()
    }
}

/// A held proposal judged again: given again as judged, or, when the
/// store cannot judge it, a failure to read the cards back -- never an
/// unread listing, which no judging is (#414 round 4, carried).
fn judged(proposal: Result<Proposal, StoreError>) -> Update {
    match proposal {
        Ok(proposal) => Update::ProposalJudged(Box::new(proposal)),
        Err(e) => Update::CardsNotRead(store_failure(&e)),
    }
}

/// What an Undo of a card's answer reads and writes in the store: the
/// human store, or a test's that fails at the step it is told to.
pub(crate) trait CardStore {
    /// What an Accept handed back for its Undo.
    type Undo;
    /// Write back what the Accept changed, or say why it was not.
    fn undo_accept(&mut self, undo: &Self::Undo) -> Result<AcceptUndone, StoreError>;
    /// Judge the card again, as the store stands.
    fn judge(
        &mut self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        card: &Card,
    ) -> Result<ProposalContext, StoreError>;
    /// The contacts without their photos' bytes: a view reads a photo when
    /// it shows it.
    fn directory(&mut self)
    -> Result<Vec<interweave_human_ui_model::DirectoryContact>, StoreError>;
}

impl CardStore for HumanStore {
    type Undo = AcceptUndo;

    fn undo_accept(&mut self, undo: &AcceptUndo) -> Result<AcceptUndone, StoreError> {
        Self::undo_accept_outcome(self, undo)
    }

    fn judge(
        &mut self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
        card: &Card,
    ) -> Result<ProposalContext, StoreError> {
        cards::context(self, peer, endpoint, card)
    }

    fn directory(
        &mut self,
    ) -> Result<Vec<interweave_human_ui_model::DirectoryContact>, StoreError> {
        cards::contact_directory(self)
    }
}

/// The answered card an Undo brings back.
struct UndoneAnswer {
    row: RowId,
    peer: TransportIdentity,
    endpoint: EndpointId,
    card: Card,
    received_at: u64,
}

/// Undo an answer (#414 F2, F7, F8): `accept` is what an Accept handed
/// back, `None` for a Decline.
///
/// - Refused, `Err`, only while the store wrote nothing: an Accept's
///   write-back the store refused, or a Decline's card that cannot be
///   judged again -- the answer stands as the snackbar said.
/// - Done, `Ok`, once an Accept's write-back is in the store: the
///   proposal returns judged as the store stands (`Ok(true)`), or, when it
///   cannot be judged, [`Update::CardsNotRead`] and
///   [`Update::ProposalNotRestored`] say so (`Ok(Some(false))`); a contacts
///   list that cannot be read is [`Update::CardsNotRead`] too, never a
///   refusal.
/// - Withheld, `Ok(None)`, when the store wrote nothing because the
///   contact the Accept created holds a route that Accept did not write
///   (architect-cto's ruling M5): the Accept stands and no proposal
///   returns (`an_accepts_undo_on_a_contact_that_gained_a_route_is_answered_as_withdrawn`);
///   or because the contact the Accept updated no longer holds the route
///   whose first key that Accept recorded (a Move took it), the same
///   answer (the store's
///   `an_accepts_undo_is_withheld_once_a_move_took_its_route_to_another_contact`).
fn undo_answer<S: CardStore>(
    store: &mut S,
    answer: UndoneAnswer,
    accept: Option<&S::Undo>,
    updates: &mut Vec<Update>,
) -> Result<Option<bool>, Failure> {
    if let Some(accept) = accept
        && store.undo_accept(accept).map_err(|e| store_failure(&e))? == AcceptUndone::Withheld
    {
        return Ok(None);
    }
    let restored = match store.judge(&answer.peer, &answer.endpoint, &answer.card) {
        Ok(context) => {
            updates.push(Update::ProposalRestored(Box::new(Proposal {
                row: answer.row,
                peer: answer.peer,
                endpoint: answer.endpoint,
                card: answer.card,
                received_at: answer.received_at,
                context,
            })));
            true
        }
        Err(e) if accept.is_none() => return Err(store_failure(&e)),
        Err(e) => {
            say(updates, Update::CardsNotRead(store_failure(&e)));
            updates.push(Update::ProposalNotRestored(answer.row));
            false
        }
    };
    if accept.is_some() {
        say(updates, contacts_update(store));
    }
    Ok(Some(restored))
}

/// A read of the cards after a change, or `None` with its failure said:
/// what is shown may lag the store, said once per command (#467 F4).
fn read_or_said<T>(read: Result<T, StoreError>, updates: &mut Vec<Update>) -> Option<T> {
    match read {
        Ok(read) => Some(read),
        Err(e) => {
            say(updates, Update::CardsNotRead(store_failure(&e)));
            None
        }
    }
}

/// Push `update`, unless it is a [`Update::CardsNotRead`] and the
/// command has said one already: the reads after one change fail
/// together -- the contacts and every proposal judged again -- and the
/// person is told once that what is shown may lag the store.
fn say(updates: &mut Vec<Update>, update: Update) {
    let again = matches!(update, Update::CardsNotRead(_))
        && updates.iter().any(|u| matches!(u, Update::CardsNotRead(_)));
    if !again {
        updates.push(update);
    }
}

/// The contacts after a write to them that is done: the directory, or,
/// when they cannot be read, [`Update::CardsNotRead`] -- never a refusal of the
/// write (#414 F8).
fn contacts_update(store: &mut impl CardStore) -> Update {
    contacts_now(store).unwrap_or_else(|e| Update::CardsNotRead(store_failure(&e)))
}

/// The contacts after a change to them, without a photo's bytes, which the
/// model reads one at a time as a view shows them, under its photo cap
/// (design section 11).
fn contacts_now(store: &mut impl CardStore) -> Result<Update, StoreError> {
    Ok(Update::ContactDirectory(Ok(store.directory()?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use interweave_test_support::endpoint_keys::endpoint_id;

    use interweave_human_client_api::{ClientEvent, Connectivity, OutboundStatus};
    use interweave_human_store::{
        AppMessageId, HumanStore, InboundOrigin, NewInbound, StoreOptions,
    };
    use interweave_human_transport_client::ClientConfig;
    use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
    use interweave_profile_identity::ProfileIdentity;
    use interweave_transport_api::MediaType;

    /// The own card's saved mark is local (contact-cards §5.7.6;
    /// architect-cto's ruling of 2026-12-16): the card a share sends is
    /// the same text, signature included, whether the person saved it or
    /// not, so no receiver can learn the mark. Mutation (as run):
    /// `own_card_text` giving the draft a surname when the mark is set --
    /// the texts differ.
    #[test]
    fn the_card_as_sent_is_the_same_whatever_the_saved_mark() {
        let key = IdentityKey::generate().expect("a key");
        let own = ProfileIdentity::generate()
            .transport_identity()
            .expect("peer");
        let from = key.endpoint().clone();
        let text = |person_saved: bool| {
            own_card_text(
                &key,
                &own,
                &from,
                &interweave_human_store::OwnCard {
                    endpoint: from.clone(),
                    name: from.as_str().to_owned(),
                    surname: None,
                    photo: None,
                    person_saved,
                },
                true,
                &"0".repeat(32),
                1,
            )
            .expect("built")
        };
        assert_eq!(text(false), text(true));
    }

    /// The session's start classifies rows no client has classified --
    /// every row `other`, as schema v10 leaves them -- before anything
    /// counts them. Mutation: `start` without the reclassification.
    #[test]
    fn the_start_classifies_the_stored_rows() {
        let human = endpoint_id("human");
        let config = || FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer"),
            endpoints: vec![FakeEndpoint::open(human.clone(), false)],
            default_endpoint: Some(human.clone()),
            queue_bound: 4,
        };
        let (node, _) = FakeNetwork::pair(config(), config());
        let mut store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let media =
            MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("media");
        let text = br#"{"v":2,"kind":"text","app_message_id":"000000000000000000000000000000aa","text":"a"}"#;
        for (id, payload) in [
            ("000000000000000000000000000000aa", text.to_vec()),
            ("000000000000000000000000000000ab", b"garbled".to_vec()),
        ] {
            store
                .commit_unread_inbound(&NewInbound {
                    app_message_id: AppMessageId::parse(id.to_owned()).expect("id"),
                    origin: InboundOrigin {
                        peer: node.peer().clone(),
                        endpoint: Some(human.clone()),
                        channel: None,
                    },
                    media_type: Some(media.clone()),
                    payload,
                    received_at: 1,
                    kind: interweave_human_store::InboundKind::Other,
                })
                .expect("committed");
        }
        let client = TransportClient::new(
            node.clone(),
            node,
            store,
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human],
                channels: vec![],
                max_payload_bytes: 49_152,
            },
            Box::new(|| 1),
            0,
        )
        .expect("facade");
        let mut side = FacadeSide::new(client, || 1);
        side.start().expect("started");
        let kinds: Vec<_> = side
            .client
            .store_mut()
            .unread_inbound()
            .expect("read")
            .iter()
            .map(|r| r.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                interweave_human_store::InboundKind::Text,
                interweave_human_store::InboundKind::Other
            ]
        );
    }

    /// The facade side reads the summaries again when the facade reports
    /// unread content it did not hand over -- the count and newest row the
    /// store holds, the rows it cannot show counted -- and lists no row of
    /// any conversation; any other event reads nothing. Mutation: no
    /// relist on the report.
    #[test]
    fn unread_in_store_reads_the_summaries_again() {
        let mut side = held_back_side();
        side.start().expect("started");
        let mut updates = Vec::new();
        side.on_event(
            ClientEvent::UnreadInStore { not_handed_over: 2 },
            &mut updates,
        );
        match updates.as_slice() {
            [
                Update::Client(ClientEvent::UnreadInStore { .. }),
                Update::SummariesListed {
                    summaries,
                    counted_through,
                    undecodable,
                    ..
                },
            ] => {
                assert_eq!(summaries.len(), 1);
                assert_eq!(summaries[0].unread, 1);
                assert_eq!(
                    summaries[0]
                        .newest
                        .as_ref()
                        .map(|n| n.preview.shown().into_owned()),
                    Some("held back".to_owned())
                );
                assert!(counted_through.is_some());
                assert_eq!(*undecodable, 1);
            }
            other => panic!("expected the event and the summaries: {other:?}"),
        }

        // Any other event reads nothing.
        let mut updates = Vec::new();
        side.on_event(
            ClientEvent::Connectivity(Connectivity::Unknown),
            &mut updates,
        );
        assert_eq!(
            updates,
            [Update::Client(ClientEvent::Connectivity(
                Connectivity::Unknown
            ))]
        );
    }

    /// The test build's relist hook hands on the event itself and the
    /// summaries read again from the store, as a real report does: the
    /// unread message is counted in its conversation, and the row it
    /// cannot show is counted as such. Mutations (as run): the hook returning
    /// no updates -- the match fails; the hook pushing the event alone,
    /// without `on_event` -- no summaries.
    #[test]
    fn the_relist_hook_hands_on_what_a_real_unread_in_store_does() {
        let mut side = held_back_side();
        side.start().expect("started");
        match side.relist_as_unread_in_store().as_slice() {
            [
                Update::Client(ClientEvent::UnreadInStore { not_handed_over: 0 }),
                Update::SummariesListed {
                    summaries,
                    undecodable,
                    ..
                },
            ] => {
                assert_eq!(summaries.len(), 1);
                assert_eq!(summaries[0].unread, 1);
                assert_eq!(*undecodable, 1);
            }
            other => panic!("expected the event and the summaries: {other:?}"),
        }
    }

    /// The start and each relist count the kept rows of a kind shown,
    /// from the store: a row kept since the start is in the relist's.
    /// Mutations: the start's count left at none; the relist's.
    #[test]
    fn the_start_and_a_relist_count_the_kept_rows_shown() {
        let mut side = held_back_side();
        let keep = |side: &mut FacadeSide<FakeNode, FakeNode>, text: &str| {
            let store = side.client.store_mut();
            let row = store
                .unread_inbound()
                .expect("unread")
                .into_iter()
                .find(|r| String::from_utf8_lossy(&r.payload).contains(text))
                .expect("the row")
                .row_id;
            let read = store.mark_read(row, 2).expect("read");
            store.keep(&read, 3).expect("kept");
        };
        keep(&mut side, "held back");
        let start = side.start().expect("started");
        assert_eq!(start.kept, 1);
        assert_eq!(start.undecodable_other, 0, "the hidden row is unread");
        keep(&mut side, "garbled");
        let mut updates = Vec::new();
        side.on_event(
            ClientEvent::UnreadInStore { not_handed_over: 1 },
            &mut updates,
        );
        assert!(
            updates
                .iter()
                .any(|u| matches!(u, Update::SummariesListed { kept: 1, .. })),
            "a hidden row kept is not counted shown: {updates:?}"
        );
    }

    /// A facade side whose store holds an unread message and an unread row
    /// it cannot show, as a facade that could not hand them over leaves it.
    fn held_back_side() -> FacadeSide<FakeNode, FakeNode> {
        let human = endpoint_id("human");
        let config = || FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer"),
            endpoints: vec![FakeEndpoint::open(human.clone(), false)],
            default_endpoint: Some(human.clone()),
            queue_bound: 4,
        };
        let (node, _) = FakeNetwork::pair(config(), config());
        let mut store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let media =
            MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("media");
        let held = br#"{"v":2,"kind":"text","app_message_id":"000000000000000000000000000000aa","text":"held back"}"#;
        for (id, payload, kind) in [
            (
                "000000000000000000000000000000aa",
                held.to_vec(),
                interweave_human_store::InboundKind::Text,
            ),
            (
                "000000000000000000000000000000ab",
                b"garbled".to_vec(),
                interweave_human_store::InboundKind::Other,
            ),
        ] {
            store
                .commit_unread_inbound(&NewInbound {
                    app_message_id: AppMessageId::parse(id.to_owned()).expect("id"),
                    origin: InboundOrigin {
                        peer: node.peer().clone(),
                        endpoint: Some(human.clone()),
                        channel: None,
                    },
                    media_type: Some(media.clone()),
                    payload,
                    received_at: 1,
                    kind,
                })
                .expect("committed");
        }
        let client = TransportClient::new(
            node.clone(),
            node,
            store,
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human.clone()],
                channels: vec![],
                max_payload_bytes: 49_152,
            },
            Box::new(|| 1),
            0,
        )
        .expect("facade");
        FacadeSide::new(client, || 1)
    }

    /// A facade over a fake network, its store empty.
    fn quiet_side() -> FacadeSide<FakeNode, FakeNode> {
        let human = endpoint_id("human");
        let config = || FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer"),
            endpoints: vec![FakeEndpoint::open(human.clone(), false)],
            default_endpoint: Some(human.clone()),
            queue_bound: 4,
        };
        let (node, _) = FakeNetwork::pair(config(), config());
        let store = HumanStore::open_in_memory(
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store");
        let client = TransportClient::new(
            node.clone(),
            node,
            store,
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human],
                channels: vec![],
                max_payload_bytes: 49_152,
            },
            Box::new(|| 1),
            0,
        )
        .expect("facade");
        FacadeSide::new(client, || 1)
    }

    /// A view listing after the facade has run reads each pending row's
    /// last status, not the listing's first attempt, and a row that went
    /// terminal is not told again (#304 F10).
    #[test]
    fn a_late_view_is_told_each_pending_rows_last_status() {
        let mut side = quiet_side();
        let update = |row: i64, status: OutboundStatus| OutboundUpdate {
            row: RowId::from_stored(row),
            app_message_id: AppMessageId::parse(format!("{row:032x}")).expect("id"),
            status,
            last_code: None,
        };
        let unconfirmed = OutboundStatus::Unconfirmed {
            next_retry_at: Some(300_000),
            last_problem: None,
        };
        let mut sink = Vec::new();
        for event in [
            update(
                1,
                OutboundStatus::Sending {
                    attempts: 1,
                    next_retry_at: Some(1_000),
                    last_problem: None,
                },
            ),
            update(2, OutboundStatus::Published),
            update(1, unconfirmed.clone()),
            update(3, unconfirmed.clone()),
            update(
                3,
                OutboundStatus::Cancelled {
                    may_have_reached: true,
                },
            ),
        ] {
            side.on_event(ClientEvent::Outbound(event), &mut sink);
        }
        assert_eq!(
            side.outbound_now().collect::<Vec<_>>(),
            [Update::Client(ClientEvent::Outbound(update(
                1,
                unconfirmed
            )))],
            "row 1's latest only; rows 2 and 3 ended"
        );
    }

    #[test]
    fn the_copies_never_hold_more_than_the_cap_and_drop_the_oldest() {
        let row = |n: usize| {
            (
                Table::Unread,
                RowId::from_stored(i64::try_from(n).expect("small")),
            )
        };
        let mut copies = ReadCopies::default();
        for n in 0..=READ_COPY_CAP {
            copies.insert(row(n), n);
        }
        assert_eq!(copies.len(), READ_COPY_CAP, "never past the cap");
        assert!(copies.get(&row(0)).is_none(), "the oldest went first");
        assert_eq!(copies.get(&row(READ_COPY_CAP)), Some(&READ_COPY_CAP));
        // A re-insert of a held row does not count twice.
        copies.insert(row(READ_COPY_CAP), 0);
        assert_eq!(copies.len(), READ_COPY_CAP);
        assert_eq!(copies.order.len(), READ_COPY_CAP);
        copies.remove(&row(READ_COPY_CAP));
        assert_eq!(
            copies.order.len(),
            READ_COPY_CAP - 1,
            "removal clears the order too"
        );
    }

    /// A store step a test store fails at.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Step {
        Write,
        Judge,
        Contacts,
    }

    /// A store that fails at the steps it is told to, recording a write.
    #[derive(Default)]
    struct Failing {
        at: Vec<Step>,
        written: bool,
    }

    impl Failing {
        fn at(step: Step) -> Self {
            Self::at_each(vec![step])
        }

        fn at_each(at: Vec<Step>) -> Self {
            Self { at, written: false }
        }

        fn fails(&self, step: Step) -> Result<(), StoreError> {
            if self.at.contains(&step) {
                return Err(StoreError::Corrupt("told to".to_owned()));
            }
            Ok(())
        }
    }

    impl super::CardStore for Failing {
        type Undo = ();

        fn undo_accept(&mut self, (): &()) -> Result<AcceptUndone, StoreError> {
            self.fails(Step::Write)?;
            self.written = true;
            Ok(AcceptUndone::Undone)
        }

        fn judge(
            &mut self,
            _: &TransportIdentity,
            _: &EndpointId,
            _: &Card,
        ) -> Result<ProposalContext, StoreError> {
            self.fails(Step::Judge)?;
            Ok(ProposalContext {
                updates: None,
                shares_node: Vec::new(),
                same_name: Vec::new(),
                key_matches: Vec::new(),
                key: interweave_human_ui_model::KeyView::New,
                fingerprint: "0123456789abcdef".to_owned(),
                changes_nothing: false,
                values: interweave_human_ui_model::ValueChanges::default(),
            })
        }

        fn directory(
            &mut self,
        ) -> Result<Vec<interweave_human_ui_model::DirectoryContact>, StoreError> {
            self.fails(Step::Contacts)?;
            Ok(Vec::new())
        }
    }

    fn answer() -> super::UndoneAnswer {
        super::UndoneAnswer {
            row: RowId::from_stored(7),
            peer: TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
                .expect("a PeerId"),
            endpoint: endpoint_id("human"),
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
        }
    }

    fn kinds(updates: &[Update]) -> Vec<&'static str> {
        updates
            .iter()
            .map(|u| match u {
                Update::ProposalRestored(_) => "restored",
                Update::ProposalNotRestored(_) => "not restored",
                Update::ContactDirectory(_) => "contacts",
                Update::CardsNotRead(_) => "not read",
                _ => "other",
            })
            .collect()
    }

    /// #414 F2, F7, F8: an Undo is refused only while the store wrote
    /// nothing; once an Accept's write-back is in, it is done, and what
    /// could not be read afterwards is said as a problem of its own.
    #[test]
    fn an_undo_is_refused_only_while_the_store_wrote_nothing() {
        let run = |store: &mut Failing, accept: bool| {
            let mut updates = Vec::new();
            let end = super::undo_answer(store, answer(), accept.then_some(&()), &mut updates);
            (end, kinds(&updates))
        };
        // An Accept's write-back refused: nothing written, refused.
        let mut s = Failing::at(Step::Write);
        assert_eq!(run(&mut s, true), (Err(Failure::Corrupt), vec![]));
        // A Decline whose card cannot be judged: it wrote nothing, refused.
        let mut s = Failing::at(Step::Judge);
        assert_eq!(run(&mut s, false), (Err(Failure::Corrupt), vec![]));
        // An Accept written, its card not judged: done, not back, said.
        let mut s = Failing::at(Step::Judge);
        assert_eq!(
            run(&mut s, true),
            (
                Ok(Some(false)),
                vec!["not read", "not restored", "contacts"]
            )
        );
        assert!(s.written);
        // An Accept written, neither its card nor the contacts read: the
        // lag is said once.
        let mut s = Failing::at_each(vec![Step::Judge, Step::Contacts]);
        assert_eq!(
            run(&mut s, true),
            (Ok(Some(false)), vec!["not read", "not restored"])
        );
        // An Accept written and judged, its contacts unread: done, back.
        let mut s = Failing::at(Step::Contacts);
        assert_eq!(
            run(&mut s, true),
            (Ok(Some(true)), vec!["restored", "not read"])
        );
        // Everything read: back, with the contacts.
        let mut s = Failing::default();
        assert_eq!(
            run(&mut s, true),
            (Ok(Some(true)), vec!["restored", "contacts"])
        );
        assert_eq!(
            run(&mut Failing::default(), false),
            (Ok(Some(true)), vec!["restored"])
        );
    }

    /// #467 F4: the unread listing that fails while proposals are judged
    /// again is a card read failure, said once per command.
    #[test]
    fn a_failed_listing_of_proposals_is_one_card_read_failure() {
        let failed = || Err::<(), _>(StoreError::Corrupt("told to".to_owned()));
        let mut said = Vec::new();
        assert_eq!(super::read_or_said(failed(), &mut said), None);
        assert_eq!(said, vec![Update::CardsNotRead(Failure::Corrupt)]);
        assert_eq!(super::read_or_said(failed(), &mut said), None);
        assert_eq!(said.len(), 1, "said once");
        assert_eq!(
            super::read_or_said(Ok::<_, StoreError>(7), &mut said),
            Some(7)
        );
    }

    /// A proposal the store cannot judge again is a failure to read the
    /// cards back, not an unread listing that never ran.
    #[test]
    fn a_proposal_not_judged_again_is_a_card_read_failure() {
        assert_eq!(
            super::judged(Err(StoreError::Corrupt("told to".to_owned()))),
            Update::CardsNotRead(Failure::Corrupt)
        );
    }
}
