// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade: the client's half of retention over any
//! [`DataSessionBinding`], with the admin `Status` connection beside it
//! for connectivity (plan §17 (1), (5)).
//!
//! Poll-driven, on purpose: [`TransportClient::tick`] runs what is due,
//! and no task is spawned (the one thread is the final close's sleeping
//! bound, `deadline`) -- so the same code runs in-process on Android,
//! which has no shell loop to drive one, and a test replays a schedule
//! exactly.
//!
//! TWO CLOCKS (agreed amendment A3). Every method's `now` is the
//! caller's MONOTONIC clock, and drives schedules only: when a retry, a
//! re-open or a re-check is due. What is persisted or sent -- a row's
//! creation and receipt times, an attempt's time, a broadcast's
//! `sent_at_ms` -- comes from the wall clock the constructor is given,
//! in Unix ms, because the store orders rows by those fields and a
//! monotonic clock restarts at boot.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::{Either, select};
use futures::stream::{FuturesUnordered, StreamExt as _};

use interweave_human_chat_protocol::{
    CardRoute, Classified, HumanChatV2, classify, decode_envelope_bytes, encode_outbound,
    encode_raw_envelope, is_card, parse_media_type,
};
use interweave_human_store::{
    AppMessageId, HumanStore, InboundOrigin, NewInbound, NewOutbound, OutboundDestination,
    PageLimits, PendingOutbound, RowId, StorageHealth, StoreError, TerminalCause,
};
use interweave_local_client_api::{
    AddressChange, AddressRefusal, AddressSource, AddressesChange, AdminBinding, AdminCapability,
    AdminPort, AdminStatus, CloseError, DataCapability, DataSessionBinding, DataSessionPort,
    LineChange, LocalSessionEvent, SessionEvent, SessionRequest, TrustChange, TrustRefusal,
};
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, ConnectivitySummary, DirectDestination, DirectInboundState,
    EndpointId, Health, MediaType, MessageId, PathReadiness, Payload, TransportError,
    TransportIdentity,
};

use crate::admin_call::{Answered, Answering, closed};
use crate::backoff::{RECHECK, REOPEN, SEND};
use crate::joins::{Channels, JoinError, JoinRefusal, JoinStarted, LeaveError, Membership};
use crate::problem::{
    AttemptFailure, OpenFailure, classify_address, classify_assertion, classify_open,
    classify_send, classify_trust, ends_session, may_have_reached,
};
use crate::queue::{Capped, EventQueue};
use crate::settings_acts::{
    AddressAsk, ChangingAddresses, Over, ReadingAddresses, ReadingOwnAddresses, ReadingTrust,
    SettingTrust, StartActs,
};
use crate::trust::{FirstSeed, IdentityTrustPort, NodePeer};
use interweave_human_client_api::{
    AddressAnswer, AddressChangeFailure, AddressList, AddressOrigin, AddressOutcome,
    AddressProblem, AddressRefused, ClientEvent, Connectivity, Destination, Diagnostics, Inbound,
    LineAdded, Origin, OutboundStatus, OutboundUpdate, PeerAddress, Received, ReceivedCard,
    RowError, SendError, SendProblem, SessionProblem, SessionState, ShowAddresses, TrustList,
    TrustOrigin, TrustProblem, TrustRow, TrustSetFailure,
};

/// How many committed messages wait for hand-over at most: one session
/// queue's ceiling. Past it a message stays unread in the store, is
/// counted (`Diagnostics::held_overflow`), and the caller is told to
/// re-list unread (`ClientEvent::UnreadInStore`); the facade test
/// `a_snapshot_past_the_cap_is_kept_in_the_store_and_announced` pins it.
const HELD_CAP: usize = interweave_local_client_api::MAX_EVENT_QUEUE;

/// What a session's close does with what the close hands back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Remainder {
    /// Committed unread before the session counts as closed: every close
    /// but a Remove's (`RETENTION.md` §4).
    Commit,
    /// Committed not at all: an identity's Remove (ADR-0061 decision 7).
    Discard,
}

/// Whether the store failed committing what a close handed back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
enum StoreFailed {
    Yes,
    No,
}

/// Why a send's commit left no row: refused before the store was
/// written, or the store failed the commit -- which the caller that can
/// wait answers by degrading ([`TransportClient::commit_send`]).
enum Unsent {
    Refused(SendError),
    StoreFailed,
}

/// Everything a close was handed, whether it returned it or failed
/// carrying it: an error never drops what the closer received
/// (`a_failed_close_hands_back_what_its_error_carries`).
fn handed_back(closed: Result<Vec<SessionEvent>, CloseError>) -> Vec<SessionEvent> {
    closed.unwrap_or_else(|e| e.remainder)
}

/// How many send attempts may be on the wire at once, across every
/// destination: one per wire slot (`Flight`), and this many in all,
/// under the 64 commands an IPC client may have outstanding
/// (`TRANSPORT.md` §Backpressure) so that its event reads and admin
/// calls keep room (architect-cto's rulings 01a1e901 and 01a1e96d, j288).
/// `a_silent_peer_holds_no_send_to_another_peer` pins the per-slot half,
/// `at_most_the_flight_cap_of_sends_is_in_flight` this one.
pub(crate) const FLIGHT_CAP: usize = 32;

/// The wire slot a send attempt holds: a peer (whichever of its
/// endpoints), or a channel. One attempt on the wire per slot; slots go
/// beside each other, so a peer that never answers holds no line to
/// another (architect-cto's ruling 01a1e901).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Flight {
    Peer(TransportIdentity),
    Channel(ChannelId),
}

/// The order unit: a conversation, the peer and the endpoint as the
/// destination names it (no endpoint, the peer's default, is its own
/// unit, never merged with the endpoint it may turn out to be), or a
/// channel. A conversation whose earliest pending row is on the wire or
/// waiting out its backoff takes no later row of its own; another
/// conversation with the same peer goes on (architect-cto's ruling
/// 01a1e96d, replacing 01a1e901's per-peer unit).
/// `a_row_waiting_its_backoff_holds_the_later_row_to_its_peer` and
/// `an_endpoint_that_never_takes_holds_only_its_own_conversation` pin it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    Conversation(TransportIdentity, Option<EndpointId>),
    Channel(ChannelId),
}

impl Order {
    fn of(destination: &OutboundDestination) -> Self {
        match destination {
            OutboundDestination::Direct(d) => {
                Self::Conversation(d.peer.clone(), d.endpoint.clone())
            }
            OutboundDestination::Broadcast(c) => Self::Channel(c.clone()),
        }
    }

    fn flight(&self) -> Flight {
        match self {
            Self::Conversation(peer, _) => Flight::Peer(peer.clone()),
            Self::Channel(c) => Flight::Channel(c.clone()),
        }
    }
}

/// Each conversation's head -- its earliest pending row not held for
/// attention and not gone from the store (`Row::gone`) -- in the store's
/// order, `(created_at, row_id)`, read from the facade's own rows: the
/// store is asked only for a head a pass is about to attempt, never
/// walked past the rows held for attention
/// (`a_row_held_for_attention_is_not_read_again_each_tick`). The order
/// across conversations is the sort below, not the map's
/// (`heads_come_in_the_stores_order_across_conversations`).
fn heads(rows: &BTreeMap<RowId, Row>) -> Vec<(RowId, &Order)> {
    let mut heads: BTreeMap<&Order, (u64, RowId)> = BTreeMap::new();
    for (row_id, row) in rows {
        if row.attention.is_some() || row.gone {
            continue;
        }
        let key = (row.created_at, *row_id);
        heads
            .entry(&row.order)
            .and_modify(|head| *head = (*head).min(key))
            .or_insert(key);
    }
    let mut heads: Vec<((u64, RowId), &Order)> =
        heads.into_iter().map(|(order, key)| (key, order)).collect();
    heads.sort_unstable();
    heads
        .into_iter()
        .map(|((_, row_id), order)| (row_id, order))
        .collect()
}

/// Whether a tick's pass could attempt anything: the flights are under
/// `FLIGHT_CAP`, and some conversation's head is due, not on the wire,
/// and its slot is free. A row behind a head waiting out its backoff
/// stays due and attempts nothing, so a guard that asked only "is any
/// row due" would start a pass every tick while a peer is unreachable
/// (`a_pass_is_due_only_for_a_head`).
fn attemptable(rows: &BTreeMap<RowId, Row>, flying: &BTreeMap<RowId, Flight>, now: u64) -> bool {
    if flying.len() >= FLIGHT_CAP {
        return false;
    }
    heads(rows)
        .into_iter()
        .any(|(row_id, order)| goes(rows, flying, row_id, order, now))
}

/// Whether `row_id`, its conversation's head, can go now: due, not on
/// the wire, and its slot free (a cancelled row's attempt may still be
/// there).
fn goes(
    rows: &BTreeMap<RowId, Row>,
    flying: &BTreeMap<RowId, Flight>,
    row_id: RowId,
    order: &Order,
    now: u64,
) -> bool {
    let slot = order.flight();
    rows.get(&row_id).is_some_and(|r| r.is_due(now))
        && !flying.contains_key(&row_id)
        && !flying.values().any(|f| *f == slot)
}

/// What a send attempt answers: how the row ends, and the endpoint that
/// accepted a direct one.
type Landing = Result<(TerminalCause, Option<EndpointId>), TransportError>;

/// One attempt on the wire, owning what it needs: the session shared, the
/// row it is for.
type InFlight = Pin<Box<dyn Future<Output = (RowId, Landing)> + Send>>;

/// One advertise assertion on its way: a short admin connection of its
/// own, opened for it, asked `set_advertise(endpoint, false)`, its answer
/// kept, then closed. Owned, so a tick that finds it unanswered leaves it
/// held and returns; at [`OPEN_WAIT_MS`] the answer it kept is its answer,
/// its close dropped mid-way
/// (`an_assertion_answered_before_its_bound_whose_close_never_answers_is_its_answer`).
type Asserting = Answering<Result<(), TransportError>>;

/// Whether the client asserts an identity's `advertise: false` before
/// each lease it takes (ADR-0061 decision 5). Set by the constructor and
/// by nothing else: [`TransportClient::new`] asserts and has no switch,
/// so a graphical client cannot be composed without the assertion, and
/// [`TransportClient::for_command_line`] is the one composition that
/// makes none.
enum Hiding {
    /// Before every acquisition -- the first open, Try again, a re-open
    /// after the daemon restarted or the store recovered -- the endpoint
    /// is asserted unadvertised, and no lease is asked before the answer
    /// is `Ok`.
    BeforeEveryLease(Box<dyn Fn(EndpointId) -> Asserting + Send + Sync>),
    /// No assertion: the command-line client's.
    NotAsserted,
}

/// Assert `endpoint` unadvertised over a connection of its own holding
/// `admin.endpoints` alone, never the standing status connection: the
/// answer kept, then the port closed, whatever the close answers.
fn assert_hidden<A: AssertingBinding>(binding: Arc<A>, endpoint: EndpointId) -> Asserting {
    Answering::closing(|keep| async move {
        let admin = match binding
            .admin(BTreeSet::from([AdminCapability::Endpoints]))
            .await
        {
            Ok(admin) => admin,
            Err(e) => return Some(Err(e)),
        };
        let answer = admin.set_endpoint_advertise(endpoint, false).await;
        keep.closing(admin, answer).await
    })
}

/// How often a healthy admin connection is asked for status.
const STATUS_INTERVAL_MS: u64 = 5_000;

/// How long a status read -- the standing admin connection's opening, if
/// none is held, and its `admin.status` -- waits for the daemon's answer.
/// Past it the read is dropped with its connection and connectivity is
/// `Unknown`, as for a read that failed
/// (`a_status_read_never_answered_holds_no_tick_and_reads_unknown_at_its_bound`).
pub const STATUS_WAIT_MS: u64 = 10_000;

/// How long an acquisition waits for the daemon's answer at each of its
/// two steps: the advertise assertion, and the data session's open with
/// its joins. Past it the step is dropped and the session re-opens on
/// its timer, as for one answered `Timeout`
/// (`an_open_never_answered_holds_no_tick_and_reopens_at_its_bound`,
/// `an_assertion_never_answered_is_dropped_at_its_bound_and_made_again`).
pub const OPEN_WAIT_MS: u64 = 30_000;

/// A status read on its way: the standing admin connection -- opened in
/// it when none is held -- asked `admin.status`, and handed back beside
/// a status for the next read to ask on, or closed before an error is
/// given. Owned, so a tick that finds it unanswered leaves it held and
/// returns; dropped at [`STATUS_WAIT_MS`] with the connection, whose
/// budget slot is then kept for the budget's close wait.
type Reading<P> =
    Pin<Box<dyn Future<Output = (Option<P>, Result<AdminStatus, TransportError>)> + Send>>;

/// What starts a [`Reading`], given the connection held, if any: made by
/// the constructor, where the binding is known to be shareable.
type ReadStatus<P> = Box<dyn Fn(Option<P>) -> Reading<P> + Send + Sync>;

/// The status reader over `binding`: each read asks on the connection it
/// is given, or opens one holding `admin.status` alone. A read that
/// answered hands the connection back to be held; one that failed closes
/// it before it answers, and the next read opens anew.
fn status_reader<A: AssertingBinding>(binding: &Arc<A>) -> ReadStatus<A::Admin> {
    let binding = Arc::clone(binding);
    Box::new(move |held| {
        let binding = Arc::clone(&binding);
        Box::pin(async move {
            let admin = match held {
                Some(admin) => admin,
                None => match binding
                    .admin(BTreeSet::from([AdminCapability::Status]))
                    .await
                {
                    Ok(admin) => admin,
                    Err(e) => return (None, Err(e)),
                },
            };
            let answer = admin.status().await;
            if answer.is_ok() {
                return (Some(admin), answer);
            }
            closed(admin, (None, answer)).await
        })
    })
}

/// A data session's open on its way, its joins made in it: owned, so a
/// tick that finds it unanswered leaves it held and returns; dropped at
/// [`OPEN_WAIT_MS`], or by a close that ends its acquisition, which drops
/// the session half made with it. Such a session is dropped unclosed:
/// no close is asked of it, so nothing is handed back, and whatever its
/// queue held between the lease and the drop is reachable by no one --
/// the daemon ends it with the session, unread and uncommitted. A
/// session the future closes itself, on a failed join, hands back what
/// it had with the error, for the facade to commit ([`OpenFailed`]).
type Opening<S> = Pin<Box<dyn Future<Output = Result<Opened<S>, OpenFailed>> + Send>>;

/// What an [`Opening`] that succeeded holds: the session, the endpoint it
/// leased, the channels it joined, and the identity's rows the session
/// refused, which leave it open (`STATE.md`, "An identity's joined
/// channels": a row whose join is refused stays a row, the refusal shown).
type Opened<S> = (
    S,
    Option<EndpointId>,
    BTreeSet<ChannelId>,
    BTreeSet<ChannelId>,
);

/// An [`Opening`] that failed: its error, and what the session's close
/// handed back if the open got as far as a session -- a join failed
/// after the lease, so its queue can hold a message accepted in between.
/// The future cannot reach the store, so the tick that reads it commits
/// what it carries ([`TransportClient::hold`]).
type OpenFailed = (TransportError, Vec<SessionEvent>);

/// A future that ends `after` from now: the final close's bound on an
/// open on its way, the one wait here measured on no caller's clock,
/// since the close is given none. A thread sleeps it out and wakes the
/// future; dropping the future ends the thread early. Not a runtime
/// timer: the facade reaches no runtime (the headless root it sits under
/// chooses none, `check_human_layering.sh` rule 5). A thread that cannot
/// be started drops its waker unsent, which ends the future at once, so
/// the close then waits no longer than one poll of the open.
fn deadline(after: Duration) -> impl Future<Output = ()> + Send {
    let (wake, woken) = oneshot::channel::<()>();
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    let _ = std::thread::Builder::new()
        .name("close-deadline".to_owned())
        .spawn(move || {
            if stopped.recv_timeout(after) == Err(RecvTimeoutError::Timeout) {
                let _ = wake.send(());
            }
        });
    async move {
        // Held until the future ends; its drop wakes the thread.
        let _stop = stop;
        let _ = woken.await;
    }
}

/// A join (`join`) or a leave of `channel` on `session`, owned so that it
/// is held across ticks rather than awaited.
fn membership<S>(session: &Arc<S>, channel: ChannelId, join: bool) -> Membership
where
    S: DataSessionPort + Send + Sync + 'static,
{
    let session = Arc::clone(session);
    Box::pin(async move {
        if join {
            session.join(channel).await
        } else {
            session.leave(channel).await
        }
    })
}

/// The wall clock in Unix milliseconds.
pub type WallClock = Box<dyn Fn() -> u64 + Send + Sync>;

/// What the facade is configured with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientConfig {
    /// The client kind the session declares.
    pub client_kind: String,
    /// The endpoints this client may lease; empty for a session that sends
    /// only broadcasts and receives none directly. It decides WHETHER the
    /// client leases, never WHICH: when it is not empty, every open asks
    /// for the identity the store speaks as ([`HumanStore::identity`]) and
    /// no other, and a store identity it does not list is refused before
    /// the runtime is asked (`a_store_identity_the_config_does_not_offer_is_refused_unasked`).
    /// Whether that identity is enabled is the runtime's effective state,
    /// which an administrator's change kept across restarts makes differ
    /// from the profile's file (ADR-0028 A 2026-10-11), so the client never
    /// decides it from configuration: a disabled one is the session's
    /// refusal.
    pub endpoints: Vec<EndpointId>,
    /// The channels to join while the session is ready, beside the
    /// identity's rows ([`TransportClient::joining`]): a broadcast may go
    /// to one of these or to a row, and to no other channel.
    pub channels: Vec<ChannelId>,
    /// The transport's effective payload limit for an outbound message.
    pub max_payload_bytes: usize,
}

/// Whether a card's text -- the JSON `build_card` made -- goes out under a
/// payload limit of `max_payload_bytes`: raw, or compressed when it may be
/// (`encode_raw_envelope`). The one encoding [`TransportClient::send_card`]
/// sends, so a share sheet that asks this knows what Share would do,
/// compression included, never an estimate of it
/// (`card_fits_answers_as_send_card_does_at_every_limit`;
/// contact-cards design section 5.3, "Too large for this profile").
#[must_use]
pub fn card_fits(card: &str, max_payload_bytes: usize) -> bool {
    encode_card(card, max_payload_bytes).is_ok()
}

/// A card's text as it goes on the wire: [`card_fits`] and
/// [`TransportClient::send_card`] both encode through this alone.
fn encode_card(
    card: &str,
    max_payload_bytes: usize,
) -> Result<interweave_human_chat_protocol::Encoded, interweave_human_chat_protocol::EncodeError> {
    encode_raw_envelope(card.as_bytes().to_vec(), max_payload_bytes)
}

#[derive(Debug, Clone)]
struct Row {
    app_message_id: AppMessageId,
    /// The conversation it is in order within, and its place there: the
    /// store pages pending rows by `(created_at, row_id)`.
    order: Order,
    created_at: u64,
    attempts: u32,
    /// `Some` while the facade will not retry on its own.
    attention: Option<SendProblem>,
    next_at: Option<u64>,
    last_problem: Option<SendProblem>,
    last_code: Option<TransportError>,
    /// One-way: once true, true until terminal (agreed amendment A1a).
    may_have_reached: bool,
    /// A retry pass found it no longer in the store, removed behind the
    /// facade: never a head again, so it holds nothing behind it
    /// (`a_head_gone_from_the_store_holds_nothing_behind_it`).
    gone: bool,
}

impl Row {
    fn is_due(&self, now: u64) -> bool {
        self.attention.is_none() && self.next_at.is_some_and(|at| at <= now)
    }

    fn status(&self) -> OutboundStatus {
        match (self.attention, self.may_have_reached) {
            (Some(problem), may_have_reached) => OutboundStatus::NeedsAttention {
                problem,
                may_have_reached,
            },
            (None, true) => OutboundStatus::Unconfirmed {
                next_retry_at: self.next_at,
                last_problem: self.last_problem,
            },
            (None, false) => OutboundStatus::Sending {
                attempts: self.attempts,
                next_retry_at: self.next_at,
                last_problem: self.last_problem,
            },
        }
    }
}

/// A pending record an explicit cancel deleted, held so the person can
/// take the cancel back ([`TransportClient::restore`]). Opaque: it carries
/// the stored bytes, and only the facade that cancelled it reads it.
pub struct CancelledSend {
    record: PendingOutbound,
    may_have_reached: bool,
}

impl CancelledSend {
    /// The row the cancel ended.
    #[must_use]
    pub const fn row(&self) -> RowId {
        self.record.row_id
    }
}

impl std::fmt::Debug for CancelledSend {
    // Never the payload: a log line is not a place for content.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CancelledSend")
            .field("row", &self.record.row_id)
            .field("attempts", &self.record.attempts)
            .field("may_have_reached", &self.may_have_reached)
            .finish_non_exhaustive()
    }
}

/// A binding whose sessions the facade's send attempts may share while
/// they are on the wire (each holds the session until it lands), and
/// that a session's open, held across ticks ([`Opening`]), shares: every
/// [`DataSessionBinding`] that is `Send + Sync + 'static` and whose
/// session is too, which the platform bindings are.
pub trait SessionBinding:
    DataSessionBinding<Session: Send + Sync + 'static> + Send + Sync + 'static
{
}

impl<T> SessionBinding for T where
    T: DataSessionBinding<Session: Send + Sync + 'static> + Send + Sync + 'static
{
}

/// An admin binding a graphical client's facade asserts through: its
/// assertions are owned futures held across ticks
/// ([`Hiding::BeforeEveryLease`]), so the binding is shared with them and
/// its port goes with them. Every platform binding is one.
pub trait AssertingBinding: AdminBinding<Admin: Send> + Send + Sync + 'static {}

impl<T> AssertingBinding for T where T: AdminBinding<Admin: Send> + Send + Sync + 'static {}

/// The human client's transport facade.
pub struct TransportClient<B: DataSessionBinding, A: AdminBinding> {
    /// Shared with the [`Opening`] held, which opens on it.
    binding: Arc<B>,
    /// Shared with [`Hiding::BeforeEveryLease`]'s assertions, which each
    /// open their own port on it.
    admin_binding: Arc<A>,
    hiding: Hiding,
    /// The assertion made for this acquisition, the endpoint it is for
    /// and when it was made, while the daemon has not answered it: polled
    /// at each tick and never awaited, so a call that blocks holds no
    /// other identity's turn
    /// (`an_assertion_that_blocks_takes_no_lease_until_it_answers`,
    /// `tests/hiding.rs`), and dropped at [`OPEN_WAIT_MS`]. The session
    /// stays `Reconnecting` meanwhile, and no lease is asked.
    asserting: Option<(EndpointId, u64, Asserting)>,
    /// The data session's open on its way, and when it was asked, on the
    /// caller's clock and on the process's: polled at each tick as the
    /// assertion is, and dropped at [`OPEN_WAIT_MS`] of the caller's
    /// clock; the final close, given no clock, waits for it instead for
    /// what is left of `close_open_wait` since the second
    /// ([`Self::close`]).
    opening: Option<(u64, Instant, Opening<B::Session>)>,
    /// How long an open on its way is waited for in all, by the final
    /// close: [`OPEN_WAIT_MS`] but in a test.
    close_open_wait: Duration,
    store: HumanStore,
    config: ClientConfig,
    wall: WallClock,
    /// Shared with the attempts on the wire, which each hold it until they
    /// land; a close drops them first.
    session: Option<Arc<B::Session>>,
    /// The send attempts on the wire, each landed by a later tick.
    in_flight: FuturesUnordered<InFlight>,
    /// Each row on the wire, and the destination it holds.
    flying: BTreeMap<RowId, Flight>,
    /// The endpoint the last open leased: what a sent message names as
    /// its own until another open leases a different one.
    leased: Option<EndpointId>,
    /// The standing status connection, between reads; a read on its way
    /// holds it (`reading`).
    admin: Option<A::Admin>,
    read_status: ReadStatus<A::Admin>,
    /// The status read on its way, and when it was asked.
    reading: Option<(u64, Reading<A::Admin>)>,
    /// What starts the settings acts over `admin_binding`, made where
    /// the binding is known to be shareable (`settings_acts.rs`).
    acts: Box<dyn StartActs>,
    state: SessionState,
    /// Where a degrade came from, if it was `Refused`: a recovered store
    /// returns there rather than re-opening on a timer.
    refused_before_degrade: Option<(SessionProblem, Option<TransportError>)>,
    reopen_attempt: u32,
    /// A [`Self::reopen`] asked while an attempt was on its way, which
    /// had nothing to leave yet: that attempt's refusal re-opens once
    /// rather than standing, since it may answer what the person has
    /// just changed (`a_reopen_asked_during_an_open_outlives_its_refusal`,
    /// `tests/silent_daemon.rs`). Cleared by any state the attempt ends
    /// in, so it is owed to that attempt alone
    /// (`a_reopen_owed_to_an_open_re_opens_once`).
    reopen_owed: bool,
    /// What the open or the assertion whose failure put the session in
    /// its state was answered: kept while the session is `Reconnecting`
    /// on the re-open timer or `Refused` from it, cleared by the next
    /// change of state ([`TransportClient::retrying_for_room`],
    /// [`TransportClient::refused_endpoint_unknown`]).
    cause: Option<TransportError>,
    recheck_attempt: u32,
    next_recheck_at: u64,
    connectivity: Connectivity,
    admin_attempt: u32,
    next_status_at: u64,
    /// Whether this client reads status at all; see
    /// [`without_status`](TransportClient::without_status).
    reads_status: bool,
    /// The first identity's seed, asked on each trust connection; see
    /// [`seeding`](TransportClient::seeding).
    seed: Option<FirstSeed>,
    /// This node's `PeerId` as the last session or status read of this
    /// client, or of any client sharing the cell
    /// ([`sharing_node_peer`](TransportClient::sharing_node_peer)),
    /// learned it: what a trust list names as the local peer, since an
    /// identity's set carries none, and kept after a session ends.
    node_peer: NodePeer,
    rows: BTreeMap<RowId, Row>,
    /// Inbound already committed but not yet handed over, because the
    /// facade took what a session held before closing it. Durable
    /// already; capped at [`HELD_CAP`].
    held: Capped<Inbound>,
    queue: EventQueue,
    diagnostics: Diagnostics,
    /// The configuration's channels, the identity's rows, and the joins
    /// and leaves on their way (`joins.rs`).
    channels: Channels,
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): while
    /// a file exists at this path, no pending row is attempted
    /// ([`Self::hold_attempts_while`]).
    #[cfg(feature = "test-hooks")]
    attempts_hold: Option<std::path::PathBuf>,
    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): a payload
    /// limit lower than the configured one ([`Self::limit_payload_for_test`]).
    #[cfg(feature = "test-hooks")]
    payload_limit_for_test: Option<usize>,
}

impl<B: SessionBinding, A: AdminBinding> TransportClient<B, A> {
    /// A facade over `binding` and `admin_binding`, holding `store`, with
    /// `wall` the wall clock in Unix ms for what is persisted or sent.
    ///
    /// Opens nothing yet: the first [`tick`](Self::tick) does. Every row
    /// the store holds pending is reported once, due now (agreed item
    /// 1e), so a row that needed attention before a restart is attempted
    /// once more -- its peer's trust may have changed meanwhile.
    ///
    /// Before each lease it takes, the client asserts the identity's
    /// endpoint `advertise: false` (ADR-0061 decision 5): see
    /// [`Hiding::BeforeEveryLease`]. This is the graphical clients'
    /// constructor, and it has no way to leave the assertion out.
    ///
    /// # Errors
    /// The store's, if its pending rows cannot be read.
    pub fn new(
        binding: B,
        admin_binding: A,
        store: HumanStore,
        config: ClientConfig,
        wall: WallClock,
        now: u64,
    ) -> Result<Self, StoreError>
    where
        A: AssertingBinding,
    {
        let admin_binding = Arc::new(admin_binding);
        let asserts = Arc::clone(&admin_binding);
        let hiding = Hiding::BeforeEveryLease(Box::new(move |endpoint| {
            let binding = Arc::clone(&asserts);
            assert_hidden(binding, endpoint)
        }));
        let read_status = status_reader(&admin_binding);
        let acts: Box<dyn StartActs> = Box::new(Over(Arc::clone(&admin_binding)));
        Self::build(
            binding,
            admin_binding,
            (hiding, read_status, acts),
            store,
            config,
            wall,
            now,
        )
    }

    /// The command-line client's facade: as [`Self::new`], except that it
    /// leases with NO advertise assertion. Plan §30's note on the
    /// command-line client's `--endpoint`: one run leases the one entry it
    /// names, any entry admitting `human-client`, authored or added, and
    /// such an entry is leased with no `advertise` assertion -- a deployed
    /// profile may author an entry advertised on purpose, and a run of a
    /// script must not turn that off (architect-cto's ruling, 2026-11-26).
    /// Nothing else composes without the assertion
    /// (`the_command_line_client_never_asserts`).
    ///
    /// # Errors
    /// The store's, if its pending rows cannot be read.
    pub fn for_command_line(
        binding: B,
        admin_binding: A,
        store: HumanStore,
        config: ClientConfig,
        wall: WallClock,
        now: u64,
    ) -> Result<Self, StoreError>
    where
        A: AssertingBinding,
    {
        let admin_binding = Arc::new(admin_binding);
        let read_status = status_reader(&admin_binding);
        let acts: Box<dyn StartActs> = Box::new(Over(Arc::clone(&admin_binding)));
        Self::build(
            binding,
            admin_binding,
            (Hiding::NotAsserted, read_status, acts),
            store,
            config,
            wall,
            now,
        )
    }

    fn build(
        binding: B,
        admin_binding: Arc<A>,
        (hiding, read_status, acts): (Hiding, ReadStatus<A::Admin>, Box<dyn StartActs>),
        store: HumanStore,
        config: ClientConfig,
        wall: WallClock,
        now: u64,
    ) -> Result<Self, StoreError> {
        let channels = Channels::new(&config.channels);
        let mut client = Self {
            binding: Arc::new(binding),
            admin_binding,
            hiding,
            asserting: None,
            opening: None,
            close_open_wait: Duration::from_millis(OPEN_WAIT_MS),
            store,
            config,
            wall,
            session: None,
            in_flight: FuturesUnordered::new(),
            flying: BTreeMap::new(),
            leased: None,
            admin: None,
            read_status,
            reading: None,
            acts,
            state: SessionState::Reconnecting {
                attempt: 0,
                next_at: now,
            },
            refused_before_degrade: None,
            reopen_attempt: 0,
            reopen_owed: false,
            cause: None,
            recheck_attempt: 0,
            next_recheck_at: now,
            connectivity: Connectivity::Unknown,
            admin_attempt: 0,
            next_status_at: now,
            reads_status: true,
            seed: None,
            node_peer: NodePeer::new(),
            rows: BTreeMap::new(),
            held: Capped::new(HELD_CAP),
            queue: EventQueue::default(),
            diagnostics: Diagnostics::default(),
            channels,
            #[cfg(feature = "test-hooks")]
            attempts_hold: None,
            #[cfg(feature = "test-hooks")]
            payload_limit_for_test: None,
        };
        let mut after = None;
        loop {
            let page = client
                .store
                .pending_outbound_page(after, PageLimits::default())?;
            for pending in page.items {
                client.rows.insert(
                    pending.row_id,
                    Row {
                        app_message_id: pending.app_message_id.clone(),
                        order: Order::of(&pending.destination),
                        created_at: pending.created_at,
                        attempts: pending.attempts,
                        attention: None,
                        next_at: Some(now),
                        last_problem: None,
                        last_code: None,
                        // Attempted before this process: its outcomes are
                        // not known here (agreed amendment A1b).
                        may_have_reached: pending.attempts > 0,
                        gone: false,
                    },
                );
                client.report(pending.row_id);
            }
            match page.next {
                Some(next) => after = Some(next),
                None => break,
            }
        }
        let state = client.state.clone();
        client.queue.push(ClientEvent::Session(state));
        client
            .queue
            .push(ClientEvent::Connectivity(Connectivity::Unknown));
        Ok(client)
    }

    /// The session's state.
    #[must_use]
    pub const fn session_state(&self) -> &SessionState {
        &self.state
    }

    /// Whether the session is re-opening on its timer because the daemon
    /// answered `Overloaded` -- its data open, or the advertise assertion
    /// made before it -- at its last attempt: the identity has no room at
    /// the daemon now, which the person cannot act on here
    /// (design/2026-11-04-identities.md §5.2, "No room at the daemon").
    /// False in any other state, and while re-opening for any other
    /// cause (`retrying_for_room_names_an_overloaded_retry_alone`).
    #[must_use]
    pub fn retrying_for_room(&self) -> bool {
        // The cause is set only beside a state its failure made, which
        // for `Overloaded` is `Reconnecting`, and every change of state
        // clears it (`set_state`), so it speaks for the state it was set
        // with alone.
        self.cause == Some(TransportError::Overloaded)
    }

    /// Whether the session stands `Refused` because the daemon answered
    /// its advertise assertion or its lease `EndpointUnknown`: no entry
    /// of the daemon holds the identity's id, which a later endpoint list
    /// naming the id enabled says is no longer so (ADR-0061 decision 5,
    /// A 2026-12-26). False for every other refusal, the other answers
    /// read `NotAvailableToThisClient` included, and in any other state
    /// (`refused_endpoint_unknown_names_that_refusal_alone`).
    #[must_use]
    pub fn refused_endpoint_unknown(&self) -> bool {
        matches!(self.state, SessionState::Refused { .. })
            && self.cause == Some(TransportError::EndpointUnknown)
    }

    /// How many of this identity's pending rows may have reached their
    /// remote: a row attempted with its outcome not known -- before this
    /// process, or by an answer that may have come after the request left
    /// -- and a row whose attempt is on the wire now. A pending row never
    /// attempted, or refused where the remote did not take it, is not
    /// counted, nor is one a retry pass found gone from the store
    /// (`Row::gone`): removed behind this client, it is no longer this
    /// identity's to remove. A row on the wire is counted whatever the
    /// store says. What the Remove dialog's `IdentityRemoveMayHaveReached`
    /// counts (`the_rows_that_may_have_reached_are_the_attempted_and_the_flying`,
    /// `a_row_gone_from_the_store_is_not_counted_as_may_have_reached`).
    #[must_use]
    pub fn may_have_reached_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|(row_id, row)| {
                (row.may_have_reached && !row.gone) || self.flying.contains_key(row_id)
            })
            .count()
    }

    /// Whether `row_id`'s attempt is on the wire now: handed to the
    /// transport and not yet answered. A pending row not on the wire --
    /// never attempted, or attempted and not sent -- answers false, as
    /// does a row this client does not hold. What a replacement's step 3
    /// reads to leave a row the transport took
    /// (`design/2026-10-24-identity-key.md` §5.3;
    /// `a_row_is_in_flight_only_while_its_attempt_is_on_the_wire`).
    #[must_use]
    pub fn in_flight(&self, row_id: RowId) -> bool {
        self.flying.contains_key(&row_id)
    }

    /// Connectivity as last read.
    #[must_use]
    pub const fn connectivity(&self) -> Connectivity {
        self.connectivity
    }

    /// The endpoint a message sent now names as its own: the one the last
    /// open leased, or before any lease the identity the store speaks as,
    /// the only one an open ever asks for; `None` for a broadcast-only
    /// client. The field is the sender's assertion, never the route
    /// (`HUMAN-CHAT.md`).
    #[must_use]
    pub fn endpoint(&self) -> Option<&EndpointId> {
        self.leased
            .as_ref()
            .or_else(|| (!self.config.endpoints.is_empty()).then(|| self.store.identity()))
    }

    /// The diagnostic counts.
    #[must_use]
    pub const fn diagnostics(&self) -> Diagnostics {
        self.diagnostics
    }

    /// The store, for the operations the facade does not own: read,
    /// keep and unkeep (agreed item 3).
    pub const fn store_mut(&mut self) -> &mut HumanStore {
        &mut self.store
    }

    /// The oldest pending event, coalesced per key.
    pub fn next_event(&mut self) -> Option<ClientEvent> {
        self.queue.pop()
    }

    /// Run what is due at `now`: re-check a degraded store, re-open a
    /// session that ended, read connectivity, and retry rows whose time
    /// has come.
    pub async fn tick(&mut self, now: u64) {
        // A store that went degraded outside a commit -- opened over its
        // quota, or failed a write the facade did not make -- is noticed
        // here, before a session is opened or kept on it.
        if self.store.health() == StorageHealth::Degraded {
            self.enter_degraded(now).await;
        }
        self.tick_storage(now);
        if self.tick_session(now) == StoreFailed::Yes {
            self.enter_degraded(now).await;
        }
        self.tick_connectivity(now);
        self.land_ready(now).await;
        self.tick_channels(now).await;
        if matches!(self.state, SessionState::Ready { .. }) {
            self.retry_due(now).await;
            // An attempt the binding answers at once lands in the tick
            // that made it.
            self.land_ready(now).await;
        }
    }

    /// Compose: commit the pending copy FIRST (`RETENTION.md` §2's
    /// order); the next [`Self::tick`] attempts it if the session is
    /// ready and no earlier row of its conversation is pending (`Order`),
    /// else it follows them in order. Not attempted here: the caller hands the new row to the
    /// person before an attempt to an unreachable peer has taken its time
    /// to fail (`the_first_attempt_waits_for_the_next_tick`).
    ///
    /// # Errors
    /// See [`SendError`]: no row exists after any of them.
    pub async fn send(
        &mut self,
        destination: Destination,
        envelope: &HumanChatV2,
        now: u64,
    ) -> Result<RowId, SendError> {
        // What every receiver will run on it: an envelope it would discard
        // as malformed is refused here, not reported accepted.
        let (app_message_id, encoded) = self.checked(envelope)?;
        self.commit_send(destination, app_message_id, encoded, now)
            .await
    }

    /// What every receiver will run on `envelope`, run here: its
    /// application id and its encoding, or the refusal [`Self::send`]
    /// answers.
    fn checked(
        &self,
        envelope: &HumanChatV2,
    ) -> Result<(AppMessageId, interweave_human_chat_protocol::Encoded), SendError> {
        let json = serde_json::to_string(envelope).map_err(|_| SendError::InvalidEnvelope)?;
        HumanChatV2::parse(&json).map_err(|_| SendError::InvalidEnvelope)?;
        let app_message_id = AppMessageId::parse(envelope.app_message_id.clone())
            .map_err(|_| SendError::InvalidEnvelope)?;
        let encoded =
            encode_outbound(envelope, self.payload_limit()).map_err(|_| SendError::TooLarge)?;
        Ok((app_message_id, encoded))
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`):
    /// [`Self::send`] with no wait, for a hook that commits a post where
    /// nothing can be awaited (app-core's `INTERWEAVE_TEST_LEAVE_RACE`). The
    /// row is committed and held as a sent one is, so it is attempted and
    /// cancelled as any other. A store that fails the commit leaves the degrade
    /// to the next [`Self::tick`], which notices it first.
    ///
    /// # Errors
    /// As [`Self::send`]: no row exists after any of them.
    #[cfg(feature = "test-hooks")]
    pub fn send_now(
        &mut self,
        destination: Destination,
        envelope: &HumanChatV2,
        now: u64,
    ) -> Result<RowId, SendError> {
        let (app_message_id, encoded) = self.checked(envelope)?;
        self.commit_send_now(destination, app_message_id, encoded, now)
            .map_err(|unsent| match unsent {
                Unsent::Refused(error) => error,
                Unsent::StoreFailed => SendError::StorageUnavailable,
            })
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): while
    /// a file exists at `file`, the turns attempt no pending row -- neither a
    /// first attempt nor a retry -- and do all else they do; an attempt already
    /// on the wire still lands. `None` lifts it. A test makes the file and
    /// removes it at the moments it chooses (app-core's
    /// `INTERWEAVE_TEST_SEND_HOLD_FILE`).
    #[cfg(feature = "test-hooks")]
    pub fn hold_attempts_while(&mut self, file: Option<std::path::PathBuf>) {
        self.attempts_hold = file;
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`):
    /// whether [`Self::hold_attempts_while`]'s file exists now.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn attempts_held(&self) -> bool {
        self.attempts_hold
            .as_deref()
            .is_some_and(std::path::Path::exists)
    }

    /// Send a contact card, the JSON `build_card` made, to one direct
    /// route: committed pending and attempted as a message is.
    ///
    /// What the receiver will run on it is run here first: a card that
    /// does not verify as [`Classified::Card`] on this node's own route
    /// (its `PeerId` and the endpoint it is sent from) would arrive
    /// malformed, and is refused before any row exists.
    ///
    /// # Errors
    /// [`SendError::InvalidEnvelope`] for such a card or with no session
    /// to say this node's `PeerId`; otherwise as [`Self::send`].
    pub async fn send_card(
        &mut self,
        peer: TransportIdentity,
        endpoint: EndpointId,
        card: &str,
        now: u64,
    ) -> Result<RowId, SendError> {
        let (Some(own), Some(from)) = (self.local_peer().cloned(), self.endpoint().cloned()) else {
            return Err(SendError::InvalidEnvelope);
        };
        let Classified::Card(parsed) = classify(
            card,
            CardRoute {
                source_peer: &own,
                source_endpoint: &from,
            },
        ) else {
            return Err(SendError::InvalidEnvelope);
        };
        let app_message_id =
            AppMessageId::parse(parsed.app_message_id).map_err(|_| SendError::InvalidEnvelope)?;
        let encoded = encode_card(card, self.payload_limit()).map_err(|_| SendError::TooLarge)?;
        self.commit_send(
            Destination::Direct {
                peer,
                endpoint: Some(endpoint),
            },
            app_message_id,
            encoded,
            now,
        )
        .await
    }

    /// Whether [`Self::send_card`] would encode `card` under this client's
    /// payload limit: [`card_fits`] at [`ClientConfig::max_payload_bytes`].
    #[must_use]
    pub fn card_fits(&self, card: &str) -> bool {
        card_fits(card, self.payload_limit())
    }

    /// The payload limit this client sends and measures under:
    /// [`ClientConfig::max_payload_bytes`], or a test's lower one
    /// ([`Self::limit_payload_for_test`]) in a build with the hooks.
    fn payload_limit(&self) -> usize {
        #[cfg(feature = "test-hooks")]
        if let Some(lower) = self.payload_limit_for_test {
            return lower.min(self.config.max_payload_bytes);
        }
        self.config.max_payload_bytes
    }

    /// TEST/DEBUG BUILDS ONLY (`check_shipped_test_hooks.sh`): send and
    /// measure under `limit` where it is lower than the configured one,
    /// from now on; `None` lifts it (app-core's
    /// `INTERWEAVE_TEST_PAYLOAD_LIMIT_FILE`). Never raises the limit
    /// (`a_test_limit_lowers_what_fits_and_never_raises_it`).
    #[cfg(feature = "test-hooks")]
    pub fn limit_payload_for_test(&mut self, limit: Option<usize>) {
        self.payload_limit_for_test = limit;
    }

    /// This node's `PeerId`, as the open session learned it; `None` while
    /// no session holds.
    #[must_use]
    pub fn local_peer(&self) -> Option<&TransportIdentity> {
        self.session.as_ref().map(|s| s.session().local_peer())
    }

    /// Whether a direct conversation with `peer`'s `endpoint` may be held:
    /// it is held already, or the peer has fewer than a profile's most
    /// endpoints (`MAX_ENDPOINTS`) in the store's conversations and its
    /// contacts' routes together -- the store's identity's alone, each
    /// identity counted apart (STATE.md schema v14).
    fn admits_endpoint(
        &self,
        peer: &TransportIdentity,
        endpoint: &EndpointId,
    ) -> Result<bool, interweave_human_store::StoreError> {
        if self.store.holds_endpoint(peer, endpoint)? {
            return Ok(true);
        }
        let held = self.store.remote_endpoints(peer)?;
        Ok(held < u64::try_from(interweave_profile_config::MAX_ENDPOINTS).unwrap_or(u64::MAX))
    }

    async fn commit_send(
        &mut self,
        destination: Destination,
        app_message_id: AppMessageId,
        encoded: interweave_human_chat_protocol::Encoded,
        now: u64,
    ) -> Result<RowId, SendError> {
        match self.commit_send_now(destination, app_message_id, encoded, now) {
            Ok(row_id) => Ok(row_id),
            Err(Unsent::Refused(error)) => Err(error),
            Err(Unsent::StoreFailed) => {
                if self.store.health() == StorageHealth::Degraded {
                    self.enter_degraded(now).await;
                }
                Err(SendError::StorageUnavailable)
            }
        }
    }

    /// [`Self::commit_send`] up to its wait: the row committed and held,
    /// or why not, a failed commit told apart so the caller can degrade.
    fn commit_send_now(
        &mut self,
        destination: Destination,
        app_message_id: AppMessageId,
        encoded: interweave_human_chat_protocol::Encoded,
        now: u64,
    ) -> Result<RowId, Unsent> {
        let media_type = MediaType::parse(encoded.media_type)
            .map_err(|_| Unsent::Refused(SendError::InvalidEnvelope))?;
        let destination = match destination {
            Destination::Direct { peer, endpoint } => {
                OutboundDestination::Direct(DirectDestination { peer, endpoint })
            }
            Destination::Broadcast(channel) => OutboundDestination::Broadcast(channel),
        };
        if !self.allows(&destination) {
            return Err(Unsent::Refused(SendError::NotConfigured));
        }
        // The person's own send counts toward the peer's endpoints as an
        // inbound does: one that would open a 65th is refused before its
        // pending row is written (HUMAN-CHAT.md, the bound's send side).
        if let OutboundDestination::Direct(DirectDestination {
            peer,
            endpoint: Some(endpoint),
        }) = &destination
        {
            match self.admits_endpoint(peer, endpoint) {
                Ok(true) => {}
                Ok(false) => return Err(Unsent::Refused(SendError::EndpointBound)),
                Err(_) => return Err(Unsent::Refused(SendError::StorageUnavailable)),
            }
        }
        let new = NewOutbound {
            app_message_id: app_message_id.clone(),
            // Minted once, here, and stored with the row: every retry --
            // after a restart too -- sends under it (HUMAN-CHAT.md
            // §Compression, schema v6). Random, never derived from the
            // application id (line 38's separation).
            transport_message_id: MessageId::from_bytes(rand::random()),
            destination,
            media_type: Some(media_type),
            payload: encoded.bytes,
            created_at: (self.wall)(),
        };
        let (order, created_at) = (Order::of(&new.destination), new.created_at);
        let row_id = match self.store.commit_pending_outbound(&new) {
            Ok(row_id) => row_id,
            Err(e) if e.is_duplicate() => return Err(Unsent::Refused(SendError::AlreadyPending)),
            Err(_) => return Err(Unsent::StoreFailed),
        };
        self.rows.insert(
            row_id,
            Row {
                app_message_id,
                order,
                created_at,
                attempts: 0,
                attention: None,
                next_at: Some(now),
                last_problem: None,
                last_code: None,
                may_have_reached: false,
                gone: false,
            },
        );
        self.report(row_id);
        Ok(row_id)
    }

    /// Retry a row now, whatever its state: the person's "try again". It
    /// is due at once, and so is every earlier row of its conversation
    /// waiting out a backoff, since the row goes only behind them: the
    /// next [`Self::tick`] attempts the conversation's head, and the row
    /// follows in order. The caller reports its `Sending` before the
    /// attempt's answer
    /// (`a_retry_behind_a_backoff_brings_its_conversation_due`).
    ///
    /// # Errors
    /// [`RowError::NoSuchRow`] for a row that is not pending.
    pub fn retry(&mut self, row_id: RowId, now: u64) -> Result<(), RowError> {
        let row = self.rows.get_mut(&row_id).ok_or(RowError::NoSuchRow)?;
        row.attention = None;
        row.next_at = Some(now);
        let (order, place) = (row.order.clone(), (row.created_at, row_id));
        let ahead: Vec<RowId> = self
            .rows
            .iter()
            .filter(|(id, r)| {
                r.order == order
                    && r.attention.is_none()
                    && (r.created_at, **id) < place
                    && r.next_at.is_some_and(|at| at > now)
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ahead {
            if let Some(r) = self.rows.get_mut(&id) {
                r.next_at = Some(now);
            }
            self.report(id);
        }
        self.report(row_id);
        Ok(())
    }

    /// Cancel a row: it is transport-terminal and its pending copy goes.
    ///
    /// Returns the record the cancel deleted, for the person to take the
    /// cancel back with [`Self::restore`] (`RETENTION.md` §2), or `None`
    /// when no restore could be written: the record could not be read
    /// first, or storage is degraded. Without it the cancel still holds,
    /// and nothing offers an undo that would fail.
    ///
    /// # Errors
    /// [`RowError::NoSuchRow`] for a row that is not pending, or
    /// [`RowError::StorageUnavailable`] if the store could not remove it
    /// (the row stays pending).
    pub fn cancel(&mut self, row_id: RowId) -> Result<Option<CancelledSend>, RowError> {
        let row = self.rows.get(&row_id).ok_or(RowError::NoSuchRow)?;
        // A row on the wire may have reached: its attempt lands after the
        // cancel and is then ignored (`land`).
        let may_have_reached = row.may_have_reached || self.flying.contains_key(&row_id);
        // Read before the delete: after it nothing holds the bytes.
        let record = self.store.pending_outbound_row(row_id).ok().flatten();
        self.store
            .transport_terminal(row_id, TerminalCause::Cancelled)
            .map_err(|_| RowError::StorageUnavailable)?;
        self.finish(row_id, OutboundStatus::Cancelled { may_have_reached });
        Ok(record
            .filter(|_| self.store.health() != StorageHealth::Degraded)
            .map(|record| CancelledSend {
                record,
                may_have_reached,
            }))
    }

    /// Take back a cancel: commit the cancelled record again, unchanged
    /// but for a new row id and its place in its conversation (its
    /// `created_at`), due at once: the next [`Self::tick`] attempts it as
    /// a retry if the session is ready and no earlier row of its
    /// conversation is pending (`Order`) (`RETENTION.md` §2, case 16). The same message, never a new
    /// one: a receiver that admitted the cancelled attempt answers this
    /// one from its dedup entry while it holds it.
    ///
    /// # Errors
    /// [`SendError::NotConfigured`] if this session cannot send there,
    /// [`SendError::AlreadyPending`] if a pending row holds the same
    /// application id, or [`SendError::StorageUnavailable`] if the store
    /// cannot commit it: nothing is sent and no row exists.
    pub async fn restore(
        &mut self,
        cancelled: CancelledSend,
        now: u64,
    ) -> Result<RowId, SendError> {
        let CancelledSend {
            record,
            may_have_reached,
        } = cancelled;
        if !self.allows(&record.destination) {
            return Err(SendError::NotConfigured);
        }
        let (order, created_at) = (Order::of(&record.destination), record.created_at);
        let row_id = match self.store.restore_pending_outbound(&record) {
            Ok(row_id) => row_id,
            Err(e) if e.is_duplicate() => return Err(SendError::AlreadyPending),
            Err(_) => {
                if self.store.health() == StorageHealth::Degraded {
                    self.enter_degraded(now).await;
                }
                return Err(SendError::StorageUnavailable);
            }
        };
        self.rows.insert(
            row_id,
            Row {
                app_message_id: record.app_message_id,
                order,
                created_at,
                attempts: record.attempts,
                attention: None,
                next_at: Some(now),
                last_problem: None,
                last_code: None,
                // What the cancelled row said: an attempt that may have
                // reached the remote still may have.
                may_have_reached,
                gone: false,
            },
        );
        self.report(row_id);
        Ok(row_id)
    }

    /// Take up to `max` inbound messages: each is committed as unread
    /// BEFORE it is returned (`STATE.md`), so a message the caller shows
    /// is one the store holds. The session is asked for at most `max`
    /// events, and a notice, a duplicate or an undecodable payload takes
    /// a slot, so fewer than `max` -- none, even -- can come back while
    /// more wait: an empty return is not "nothing left" while notices
    /// can fill `max`.
    ///
    /// A message whose commit meets one already held is not returned (a
    /// duplicate is one message); one that cannot be decoded is
    /// discarded and counted, never stored (`HUMAN-CHAT.md` §Consumers);
    /// and if the store cannot commit, nothing more is returned and the
    /// session goes [`SessionState::StorageDegraded`]. Whenever the facade
    /// closes a session, what the close hands back is committed unread
    /// before the session counts as closed; up to [`HELD_CAP`] of it is
    /// handed over on this and later calls, and the rest stays unread in
    /// the store ([`ClientEvent::UnreadInStore`]).
    pub async fn drain_inbound(&mut self, max: usize, now: u64) -> Vec<Inbound> {
        let mut received: Vec<Inbound> = Vec::new();
        while received.len() < max {
            let Some(r) = self.held.pop() else {
                break;
            };
            received.push(r);
        }
        let room = max - received.len();
        if room == 0 {
            return received;
        }
        let Some(session) = self.session.as_ref() else {
            return received;
        };
        let events = match session.events(room).await {
            Ok(events) => events,
            Err(e) => {
                if ends_session(e) {
                    self.lose_session(now).await;
                }
                return received;
            }
        };
        let (got, lease_lost, degraded) = self.take(events);
        received.extend(got);
        if degraded {
            self.enter_degraded(now).await;
        } else if lease_lost {
            // What the session holds is committed as it is closed, from
            // what the close hands back (`lose_session`): closing releases
            // its queues, and what is in them was already accepted (agreed
            // item 4b re-claims after).
            self.lose_session(now).await;
        }
        received
    }

    /// [`Self::drain_inbound`], messages only: for a caller that shows no
    /// card proposals. A card handed over here is committed unread in the
    /// store all the same, so it is not lost: a card-aware root lists it.
    pub async fn drain(&mut self, max: usize, now: u64) -> Vec<Received> {
        Box::pin(self.drain_inbound(max, now))
            .await
            .into_iter()
            .filter_map(|inbound| match inbound {
                Inbound::Message(received) => Some(received),
                Inbound::Card(_) => None,
            })
            .collect()
    }

    /// Leave [`SessionState::Refused`]: the person's "try again", or an
    /// identity turned on. Re-open at the next tick. Asked while an open
    /// or an assertion is on its way, a refusal it brings back re-opens
    /// once instead of standing: it was asked before what this answers.
    /// Asked while the store is degraded from `Refused`, the refusal is
    /// forgotten, so the store's recovery re-opens rather than returning
    /// to it (`a_reopen_while_degraded_from_refused_reopens_at_the_recovery`).
    pub fn reopen(&mut self, now: u64) {
        if matches!(self.state, SessionState::Refused { .. }) {
            self.reopen_attempt = 0;
            self.set_state(SessionState::Reconnecting {
                attempt: 0,
                next_at: now,
            });
        } else if self.state == SessionState::StorageDegraded {
            self.refused_before_degrade = None;
        } else if self.opening.is_some() || self.asserting.is_some() {
            self.reopen_owed = true;
        }
    }

    /// Re-check a degraded store now, as well as on the tick's schedule.
    pub fn recheck(&mut self, now: u64) {
        if self.state == SessionState::StorageDegraded {
            self.next_recheck_at = now;
            self.tick_storage(now);
        }
    }

    /// The trust of the identity this client speaks as (`human-client-ui.md`
    /// §8): the peers both members of its own set hold, read on an
    /// administrative connection of its own holding `admin.trust` alone
    /// and closing with the call -- the standing status connection never
    /// holds trust authority, and nothing holds it between a person's
    /// settings actions -- never the operator's list, which no call of
    /// this facade reads or writes
    /// (`no_trust_call_reads_or_writes_the_operators_list`). With
    /// [`seeding`](Self::seeding), the first identity's seed is asked on
    /// that connection before the read.
    ///
    /// # Errors
    /// The failure's class; an identity the daemon holds no entry for,
    /// or a page that is not one direction of one identity's set, is
    /// `Internal`.
    pub async fn identity_trust(&self) -> Result<TrustList, TrustProblem> {
        let port = self.identity_trust_port().await?;
        let (port, rows) = port.read().await;
        port.close().await;
        Ok(self.trust_list(rows.map_err(classify_trust)?))
    }

    /// Allow `peer` for the identity this client speaks as, or revoke it
    /// -- written into both members of its set -- then read the set back
    /// on the same connection. A revoke closes nothing while another set
    /// (another identity's, or the operator's list) still holds the peer:
    /// it takes effect at this identity's route, and no session is told
    /// `PeerDisconnected` (`LOCAL-IPC.md`, A 2026-11-19).
    ///
    /// # Errors
    /// Whether the change was made, as for the address writes: not made
    /// when the connection or the set failed before anything left;
    /// unconfirmed when the set failed after it may have reached the
    /// daemon (`may_have_reached`); made when only the read-back failed.
    pub async fn set_identity_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustList, TrustSetFailure> {
        let port = self
            .identity_trust_port()
            .await
            .map_err(TrustSetFailure::NotMade)?;
        let (port, change) = port.set(peer, allowed).await;
        if let Err(failure) = trust_set_answer(change) {
            port.close().await;
            return Err(failure);
        }
        let (port, rows) = port.read().await;
        port.close().await;
        let rows = rows.map_err(|error| TrustSetFailure::MadeNotReadBack(classify_trust(error)))?;
        Ok(self.trust_list(rows))
    }

    /// The identity's trust connection: the store's identity, the one
    /// every act of this client is made as.
    async fn identity_trust_port(&self) -> Result<IdentityTrustPort<A::Admin>, TrustProblem> {
        IdentityTrustPort::open(
            &*self.admin_binding,
            self.store.identity().clone(),
            self.seed.as_ref(),
        )
        .await
        .map_err(classify_trust)
    }

    fn trust_list(&self, rows: Vec<interweave_local_client_api::TrustedPeer>) -> TrustList {
        TrustList {
            local_peer: self.local_peer().cloned().or_else(|| self.node_peer.get()),
            allowed: rows.into_iter().map(trust_row).collect(),
        }
    }

    /// The addresses this device holds for reaching peers (ADR-0062,
    /// `admin.peers.list_addresses`), over an administrative connection of
    /// its own holding `admin.peers` alone and closing with the call, as
    /// trust's does.
    ///
    /// # Errors
    /// The failure's class.
    pub async fn addresses(&self) -> Result<AddressList, AddressProblem> {
        let admin = self.peers_port().await?;
        let answer = admin.bootstrap_addresses().await;
        closed(admin, address_list(answer)).await
    }

    /// Add `address` as typed, then read the list back. The runtime
    /// judges it: the grammar, the special-use floor and the bound are
    /// the method's, and a refusal is an answer. Adding grants no trust.
    ///
    /// # Errors
    /// Whether the change was made, as [`Self::set_identity_trust`] says
    /// it.
    pub async fn add_address(
        &self,
        address: String,
    ) -> Result<AddressAnswer, AddressChangeFailure> {
        let peer = PeerAddress::peer_of(&address);
        self.change_address(address, true)
            .await
            .map(|answer| AddressAnswer {
                outcome: added_with_peer(answer.outcome, peer),
                list: answer.list,
            })
    }

    /// Add `lines` as one add, all or none (ADR-0062 decision 4), then
    /// read the list back: one line as [`Self::add_address`] adds it,
    /// which any runtime with the methods serves; several through IPC
    /// 2.9's `admin.peers.add_addresses`, which checks every line before
    /// it writes any. Several lines are never one call per line, since a
    /// split add can stop half done: below 2.9 the port sends nothing and
    /// the add is not made, its problem `Incompatible`.
    ///
    /// # Errors
    /// As [`Self::add_address`].
    pub async fn add_addresses(
        &self,
        lines: Vec<String>,
    ) -> Result<AddressAnswer, AddressChangeFailure> {
        let mut lines = lines;
        if lines.len() == 1 {
            let line = lines.pop().unwrap_or_default();
            return self.add_address(line).await;
        }
        let admin = self
            .peers_port()
            .await
            .map_err(AddressChangeFailure::NotMade)?;
        let answer = async {
            let change = admin
                .add_bootstrap_addresses(lines.clone())
                .await
                .map_err(change_failure)?;
            let outcome = lines_outcome(change, &lines);
            let list = address_list(admin.bootstrap_addresses().await);
            Ok(AddressAnswer { outcome, list })
        }
        .await;
        closed(admin, answer).await
    }

    /// This device's own addresses for the show screen (ADR-0062 decision
    /// 4, `admin.peers.own_addresses`, IPC 2.8), as the runtime chose,
    /// ordered and floored them; reading them causes nothing.
    ///
    /// # Errors
    /// The failure's class: `Incompatible` below 2.8, nothing sent.
    pub async fn own_addresses(&self) -> Result<ShowAddresses, AddressProblem> {
        let admin = self.peers_port().await?;
        let answer = admin.own_addresses().await;
        closed(admin, own_address_list(answer)).await
    }

    /// Remove `address`, then read the list back. A configuration entry
    /// is refused by name.
    ///
    /// # Errors
    /// As [`Self::add_address`].
    pub async fn remove_address(
        &self,
        address: String,
    ) -> Result<AddressAnswer, AddressChangeFailure> {
        self.change_address(address, false).await
    }

    async fn change_address(
        &self,
        address: String,
        add: bool,
    ) -> Result<AddressAnswer, AddressChangeFailure> {
        let admin = self
            .peers_port()
            .await
            .map_err(AddressChangeFailure::NotMade)?;
        let answer = async {
            let change = if add {
                admin.add_bootstrap_address(address).await
            } else {
                admin.remove_bootstrap_address(address).await
            };
            let outcome = line_outcome(&change.map_err(change_failure)?);
            let list = address_list(admin.bootstrap_addresses().await);
            Ok(AddressAnswer { outcome, list })
        }
        .await;
        closed(admin, answer).await
    }

    /// [`Self::identity_trust`] as an owned act, held across the caller's
    /// turns and polled with [`Self::poll_identity_trust`], never
    /// awaited: on a connection of its own, the seed asked first as there,
    /// and ended at [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) from `now`
    /// (`settings_acts.rs`). Nothing is sent until its first poll.
    #[must_use]
    pub fn start_identity_trust(&self, now: u64) -> ReadingTrust {
        ReadingTrust::start(
            &*self.acts,
            self.store.identity().clone(),
            self.seed.clone(),
            now,
        )
    }

    /// What [`Self::identity_trust`] answers, once `act` has its answer;
    /// at its bound `Unavailable`
    /// (`a_trust_read_never_answered_holds_no_poll_and_is_unavailable_at_its_bound`).
    /// `None` while it is waited for, and at every poll after it ended.
    pub fn poll_identity_trust(
        &self,
        act: &mut ReadingTrust,
        now: u64,
    ) -> Option<Result<TrustList, TrustProblem>> {
        act.poll(now)
            .map(|rows| rows.map(|rows| self.trust_list(rows)))
    }

    /// [`Self::set_identity_trust`] as an owned act, polled with
    /// [`Self::poll_set_identity_trust`], as [`Self::start_identity_trust`]
    /// is.
    #[must_use]
    pub fn start_set_identity_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
        now: u64,
    ) -> SettingTrust {
        SettingTrust::start(
            &*self.acts,
            self.store.identity().clone(),
            self.seed.clone(),
            (peer, allowed),
            now,
        )
    }

    /// What [`Self::set_identity_trust`] answers, once `act` has its
    /// answer. At its bound, what the stage it stopped in leaves known:
    /// not open, `NotMade(Unavailable)`; the set sent and unanswered,
    /// `Unconfirmed(Unavailable)`; the set made and its read-back
    /// unanswered, `MadeNotReadBack(Unavailable)`
    /// (`a_trust_change_never_answered_says_the_stage_it_stopped_in`).
    /// `None` while it is waited for, and at every poll after it ended.
    pub fn poll_set_identity_trust(
        &self,
        act: &mut SettingTrust,
        now: u64,
    ) -> Option<Result<TrustList, TrustSetFailure>> {
        act.poll(now)
            .map(|rows| rows.map(|rows| self.trust_list(rows)))
    }

    /// [`Self::addresses`] as an owned act, polled with
    /// [`ReadingAddresses::poll`], as [`Self::start_identity_trust`] is.
    #[must_use]
    pub fn start_addresses(&self, now: u64) -> ReadingAddresses {
        ReadingAddresses::start(&*self.acts, now)
    }

    /// [`Self::own_addresses`] as an owned act, polled with
    /// [`ReadingOwnAddresses::poll`], as [`Self::start_identity_trust`]
    /// is.
    #[must_use]
    pub fn start_own_addresses(&self, now: u64) -> ReadingOwnAddresses {
        ReadingOwnAddresses::start(&*self.acts, now)
    }

    /// [`Self::add_addresses`] as an owned act, polled with
    /// [`ChangingAddresses::poll`], as [`Self::start_identity_trust`] is:
    /// one line as [`Self::add_address`] adds it, its outcome naming the
    /// line's peer, several in one call. At its bound, what the stage it
    /// stopped in leaves known: not open, `NotMade(Unavailable)`; the add
    /// sent and unanswered, `Unconfirmed(Unavailable)`; the add answered
    /// and its read-back unanswered, its outcome with the list
    /// `Err(Unavailable)`
    /// (`an_address_change_never_answered_says_the_stage_it_stopped_in`).
    #[must_use]
    pub fn start_add_addresses(&self, lines: Vec<String>, now: u64) -> ChangingAddresses {
        let mut lines = lines;
        let ask = if lines.len() == 1 {
            AddressAsk::AddOne(lines.pop().unwrap_or_default())
        } else {
            AddressAsk::AddLines(lines)
        };
        ChangingAddresses::start(&*self.acts, ask, now)
    }

    /// [`Self::remove_address`] as an owned act, as
    /// [`Self::start_add_addresses`] is.
    #[must_use]
    pub fn start_remove_address(&self, address: String, now: u64) -> ChangingAddresses {
        ChangingAddresses::start(&*self.acts, AddressAsk::Remove(address), now)
    }

    async fn peers_port(&self) -> Result<A::Admin, AddressProblem> {
        self.admin_binding
            .admin(BTreeSet::from([AdminCapability::Peers]))
            .await
            .map_err(classify_address)
    }

    /// A client that reads no status: it never opens the standing admin
    /// connection for `admin.status` and never polls it, and it takes no
    /// connectivity from the session's pushed server state either, so its
    /// [`connectivity`](Self::connectivity) stays `Unknown` and it queues
    /// no [`ClientEvent::Connectivity`] beyond the `Unknown` of
    /// construction.
    ///
    /// The daemon allows a few admin connections by default
    /// (`LOCAL-IPC.md`) and one process reads status once: with several
    /// identities, one client per identity, only the first is left as it
    /// is and the rest are built with this, so N identities hold one
    /// standing admin connection, not N. The composition root takes
    /// connectivity from the status-reading client. Trust and peer-address
    /// calls, and the advertise assertion before each lease, still open
    /// their own short admin connection when made, as before; only the
    /// standing status one is dropped.
    #[must_use]
    pub fn without_status(mut self) -> Self {
        self.reads_status = false;
        self
    }

    /// A facade whose final close waits at most `wait` for an open on its
    /// way, rather than [`OPEN_WAIT_MS`]: for a test of that bound, which
    /// is real time ([`Self::close`]).
    #[doc(hidden)]
    #[must_use]
    pub const fn waiting_at_close(mut self, wait: Duration) -> Self {
        self.close_open_wait = wait;
        self
    }

    /// A facade that asks `seed` -- the authored first identity's -- on
    /// each trust connection it opens, before that connection's first
    /// read or write, whichever identity this client speaks as
    /// (ADR-0067 decision 6; [`FirstSeed`]). A composition root gives
    /// every client it holds a clone of one seed, so the record of
    /// whether one was answered is the process run's.
    #[must_use]
    pub fn seeding(mut self, seed: FirstSeed) -> Self {
        self.seed = Some(seed);
        self
    }

    /// The identity's rows at the client's start, read by the caller from
    /// its store: every open joins them, beside the configuration's
    /// channels, as the set stands at that open (`STATE.md`, "An
    /// identity's joined channels").
    #[must_use]
    pub fn joining(mut self, rows: impl IntoIterator<Item = ChannelId>) -> Self {
        self.channels.set_rows(rows);
        self
    }

    /// The person's Join of `channel`, after the caller's own checks (the
    /// 65th row is refused before this is asked). Nothing waits: a join
    /// asked of the session is held across ticks and answered through
    /// [`Self::take_join_answers`]; an answer `Ok` is the caller's to
    /// commit as a row and to settle with [`Self::join_committed`] or
    /// [`Self::join_not_committed`]. Until it is settled the channel
    /// counts as a row: its posts are committed.
    ///
    /// # Errors
    /// [`JoinError::NoSession`] with no ready session: the session is not
    /// asked.
    pub fn join(&mut self, channel: ChannelId, now: u64) -> Result<JoinStarted, JoinError> {
        if let Some(held) = self.channels.held(&channel) {
            return Ok(held);
        }
        let (Some(session), SessionState::Ready { .. }) = (self.session.as_ref(), &self.state)
        else {
            return Err(JoinError::NoSession);
        };
        let join = membership(session, channel.clone(), true);
        self.channels.ask(channel, join, now);
        Ok(JoinStarted::Asked)
    }

    /// The person's Try again of a row whose join was refused
    /// ([`Self::refused_rows`]): the session is asked to join that one
    /// channel again, and the answer comes through
    /// [`Self::take_join_answers`]. Joined, the channel leaves
    /// `refused_rows` and owes no [`Self::join_committed`]: its row is
    /// committed already. Refused or lost, it stays refused, to be tried
    /// again by the next open or the next Try again.
    ///
    /// Answers [`JoinStarted::Held`] for a row not refused now (an open
    /// joined it since), [`JoinStarted::Configured`] for a configured
    /// channel, and [`JoinStarted::Asked`] without asking again while a
    /// Try again of it is on its way.
    ///
    /// # Errors
    /// [`JoinError::NotARow`] for a channel no row holds, and
    /// [`JoinError::NoSession`] with no ready session: the session is not
    /// asked.
    pub fn join_again(&mut self, channel: &ChannelId, now: u64) -> Result<JoinStarted, JoinError> {
        if let Some(answer) = self.channels.again(channel)? {
            return Ok(answer);
        }
        let (Some(session), SessionState::Ready { .. }) = (self.session.as_ref(), &self.state)
        else {
            return Err(JoinError::NoSession);
        };
        let join = membership(session, channel.clone(), true);
        self.channels.ask_again(channel.clone(), join, now);
        Ok(JoinStarted::Asked)
    }

    /// The answers to the person's Joins and Try agains since the last
    /// call, oldest first.
    pub fn take_join_answers(&mut self) -> Vec<(ChannelId, Result<(), JoinRefusal>)> {
        self.channels.take_answers()
    }

    /// The caller committed the row of a Join answered joined: the
    /// channel is a row from now, joined by every later open. If the
    /// session that answered the Join has ended since, the session held
    /// now, which no open asked to join it, is asked here; a refusal of
    /// it is a refused row (`refused_rows`), as an open's is
    /// (`a_join_committed_after_a_reopen_is_joined_by_the_new_session`).
    pub fn join_committed(&mut self, channel: &ChannelId, now: u64) {
        if self.channels.committed(channel)
            && let Some(session) = self.session.as_ref()
        {
            self.channels
                .ask_rows(vec![channel.clone()], |c| membership(session, c, true), now);
        }
    }

    /// The caller could not commit the row of a Join answered joined: the
    /// client ends that join, so no session holds a join no row stands
    /// for (`a_join_whose_row_did_not_commit_is_left`).
    pub fn join_not_committed(&mut self, channel: &ChannelId, now: u64) {
        if self.channels.not_committed(channel) {
            self.ask_leave(channel.clone(), now);
        }
    }

    /// The person's Leave of `channel`, after the caller deleted its row:
    /// no post of it is committed from now, and the session is asked to
    /// leave it. A leave that fails is not answered: the posts are
    /// dropped all the same, and no later open joins the channel.
    ///
    /// # Errors
    /// [`LeaveError::Configured`] for a channel the configuration names,
    /// [`LeaveError::NotHeld`] for one no row holds, a Join on its way
    /// included.
    pub fn leave(&mut self, channel: &ChannelId, now: u64) -> Result<(), LeaveError> {
        self.channels.remove_row(channel)?;
        self.ask_leave(channel.clone(), now);
        Ok(())
    }

    /// The identity's rows the current session's open, or a join it made
    /// for a row committed meanwhile, was refused: each stays a row, the
    /// refusal shown. Made anew at each open.
    #[must_use]
    pub const fn refused_rows(&self) -> &BTreeSet<ChannelId> {
        self.channels.refused()
    }

    /// Posts dropped uncommitted because no row, configuration or Join
    /// held their channel, since the client started.
    #[must_use]
    pub const fn dropped_not_joined(&self) -> u64 {
        self.channels.dropped_not_joined()
    }

    /// A facade that records the node's `PeerId` in `node_peer`, and
    /// names what any client sharing it learned as the local peer of its
    /// trust list ([`NodePeer`]). A composition root gives every client
    /// it holds a clone of one cell: they are one node's identities.
    #[must_use]
    pub fn sharing_node_peer(mut self, node_peer: NodePeer) -> Self {
        if let Some(own) = self.node_peer.get() {
            node_peer.learn(own);
        }
        self.node_peer = node_peer;
        self
    }

    /// End the session; the facade does nothing more until dropped. What
    /// the session's queue still held is what the close hands back, and
    /// it is committed unread before the session counts as closed, as for
    /// a session lost: it was accepted (`RETENTION.md` §4;
    /// `a_close_commits_what_the_session_still_held_unread`). A caller
    /// that stops the runtime puts it into its drain before this, so the
    /// close's hand-over is the queue's last.
    ///
    /// An open on its way is waited for first, for what is left of
    /// [`OPEN_WAIT_MS`] since it was asked -- never a fresh wait at the
    /// close -- and the session it yields closed as a held one is. The
    /// daemon may have granted its lease already -- anyone asking sees it
    /// the moment it is granted, and the facade reads the answer only at
    /// its next tick -- so dropping the open would end a leased session
    /// with no release asked and none waited for. Waited for here and
    /// nowhere else: a tick never waits for the daemon
    /// (`an_open_answered_unread_at_the_close_is_read_and_its_session_closed`,
    /// `an_open_never_answered_at_the_close_is_dropped_at_its_bound`,
    /// `an_open_asked_long_ago_is_waited_for_only_what_is_left_of_its_bound`).
    pub async fn close(&mut self) {
        self.close_finally(Remainder::Commit).await;
    }

    /// End the session for an identity's Remove, committing NONE of what
    /// the close hands back: the Remove deletes this identity's messages
    /// on the person's confirmed choice, and the client admits nothing to
    /// its store for that identity from the deletion until the Remove
    /// completes (ADR-0061 decision 7; `RETENTION.md` §4: the one orderly
    /// close that commits none;
    /// `a_close_for_remove_commits_none_of_what_it_is_handed`). Otherwise
    /// as [`Self::close`], an open on its way included: it is waited for
    /// within the same bound, so a session it leased is closed and its
    /// lease released before the Remove goes on, and what that session's
    /// close -- or a failed join's, inside the open -- hands back is
    /// discarded as the rest is.
    pub async fn close_for_remove(&mut self) {
        self.close_finally(Remainder::Discard).await;
    }

    /// The final close, both kinds: the open on its way finished within
    /// its bound, then the session closed with `remainder`, then the
    /// standing status connection closed. That last close is awaited, and
    /// the facade gives it no bound of its own: it waits as long as the
    /// port's own close waits for the daemon to end the stream -- over IPC
    /// `interweave_ipc_client::CLOSE_WAIT` -- as the session's close does.
    async fn close_finally(&mut self, remainder: Remainder) {
        // A store that fails taking it counted the rest unstored; the
        // facade is closing, so there is nothing more to degrade.
        let _ = self.finish_opening(remainder).await;
        let _ = self.close_session(None, remainder).await;
        self.reading = None;
        if let Some(admin) = self.admin.take() {
            let _ = admin.close().await;
        }
        self.set_state(SessionState::Closed);
    }

    /// The open on its way, if any, waited for until `close_open_wait`
    /// after it was asked: the session it yields is held, as a tick holds
    /// it, for the close to release and commit or discard what it hands
    /// back; one past its bound is dropped, as [`Opening`] says of a
    /// session dropped unclosed. An open whose join failed closed its
    /// session itself, and what that close handed back is committed here
    /// unless `remainder` is [`Remainder::Discard`]. Counted from the
    /// asking, so a close after a long silence waits only for the rest of
    /// the bound, and one past it not at all.
    async fn finish_opening(&mut self, remainder: Remainder) -> StoreFailed {
        let Some((_, asked, opening)) = self.opening.take() else {
            return StoreFailed::No;
        };
        let left = self.close_open_wait.saturating_sub(asked.elapsed());
        let bound = Box::pin(deadline(left));
        match select(opening, bound).await {
            Either::Left((Ok(opened), _)) => {
                // Closed next, by the final close: a join or leave this
                // starts is dropped with the session, so its clock is moot.
                self.opened(opened, 0);
                StoreFailed::No
            }
            Either::Left((Err((_, handed)), _)) => match remainder {
                Remainder::Commit => self.hold(handed),
                Remainder::Discard => StoreFailed::No,
            },
            Either::Right(((), _)) => StoreFailed::No,
        }
    }

    // --- the tick's parts ------------------------------------------------

    fn tick_storage(&mut self, now: u64) {
        if self.state != SessionState::StorageDegraded || now < self.next_recheck_at {
            return;
        }
        match self.store.recheck_health() {
            Ok(StorageHealth::Healthy) => {
                self.recheck_attempt = 0;
                self.reopen_attempt = 0;
                match self.refused_before_degrade.take() {
                    Some((problem, cause)) => {
                        self.set_state(SessionState::Refused { problem });
                        // After the state: setting one clears the cause.
                        self.cause = cause;
                    }
                    None => self.set_state(SessionState::Reconnecting {
                        attempt: 0,
                        next_at: now,
                    }),
                }
            }
            Ok(StorageHealth::Degraded) | Err(_) => {
                self.recheck_attempt = self.recheck_attempt.saturating_add(1);
                self.next_recheck_at = now + RECHECK.delay(self.recheck_attempt, 0);
            }
        }
    }

    /// Re-open a session on its timer. Nothing here waits for the
    /// daemon: the assertion and the open are each held across ticks,
    /// polled at each, and dropped at [`OPEN_WAIT_MS`]
    /// (`an_open_never_answered_holds_no_tick_and_reopens_at_its_bound`).
    /// The answer says whether the store failed committing what a failed
    /// join's close handed back, for the tick to degrade: degrading closes
    /// the session, and this part awaits nothing.
    fn tick_session(&mut self, now: u64) -> StoreFailed {
        let SessionState::Reconnecting { next_at, .. } = self.state else {
            return StoreFailed::No;
        };
        if self.asserting.is_none() && self.opening.is_none() {
            if now < next_at {
                return StoreFailed::No;
            }
            let endpoint = match self.lease_target() {
                Ok(endpoint) => endpoint,
                Err(e) => {
                    self.open_failed(e, classify_open(e), now);
                    return StoreFailed::No;
                }
            };
            match (endpoint, &self.hiding) {
                (Some(endpoint), Hiding::BeforeEveryLease(assert)) => {
                    let asserting = assert(endpoint.clone());
                    self.asserting = Some((endpoint, now, asserting));
                }
                (endpoint, _) => self.start_open(endpoint, now),
            }
        }
        // THE LEASE WAITS FOR THE ANSWER: an assertion still unanswered
        // leaves the session `Reconnecting` and asks nothing more this
        // tick; only `Ok` reaches the open below
        // (`an_assertion_that_blocks_takes_no_lease_until_it_answers`).
        if let Some((_, since, asserting)) = self.asserting.as_mut() {
            // At the bound, the answer it kept is its answer: a close that
            // outlasts the bound does not undo it. Dropped then, with its
            // connection; with no answer the next acquisition asserts
            // again.
            let answered = match asserting.poll_now() {
                Some(answered) => answered,
                None if now.saturating_sub(*since) >= OPEN_WAIT_MS => asserting.at_bound(),
                None => return StoreFailed::No,
            };
            let Some((endpoint, _, _)) = self.asserting.take() else {
                return StoreFailed::No;
            };
            match answered {
                Answered::Answer(Ok(())) => self.start_open(Some(endpoint), now),
                Answered::Answer(Err(e)) => {
                    self.open_failed(e, classify_assertion(e), now);
                    return StoreFailed::No;
                }
                Answered::NoAnswer => {
                    let e = TransportError::Timeout;
                    self.open_failed(e, classify_assertion(e), now);
                    return StoreFailed::No;
                }
            }
        }
        let Some((since, _, opening)) = self.opening.as_mut() else {
            return StoreFailed::No;
        };
        let Some(answer) = opening.as_mut().now_or_never() else {
            if now.saturating_sub(*since) >= OPEN_WAIT_MS {
                // Dropped with whatever it had opened: a session dropped
                // before it is closed ends at once.
                self.opening = None;
                let e = TransportError::Timeout;
                self.open_failed(e, classify_open(e), now);
            }
            return StoreFailed::No;
        };
        self.opening = None;
        match answer {
            Ok(opened) => {
                let endpoint = opened.1.clone();
                self.opened(opened, now);
                self.reopen_attempt = 0;
                self.set_state(SessionState::Ready { endpoint });
                StoreFailed::No
            }
            // A failed join's session was closed inside the open, and what
            // that close handed back is committed unread here, the open
            // reaching no store. One the store could not commit degrades,
            // as for any other inbound, not the join's retry: the answer
            // tells the tick, which degrades
            // (`a_failed_join_whose_remainder_meets_a_full_store_degrades_at_once`).
            Err((e, handed)) => match self.hold(handed) {
                StoreFailed::Yes => StoreFailed::Yes,
                StoreFailed::No => {
                    self.open_failed(e, classify_open(e), now);
                    StoreFailed::No
                }
            },
        }
    }

    /// Ask for a session leasing `endpoint`: held as the open on its way,
    /// polled by this tick and the next ones.
    fn start_open(&mut self, endpoint: Option<EndpointId>, now: u64) {
        match self.opening(endpoint) {
            Ok(opening) => self.opening = Some((now, Instant::now(), opening)),
            Err(e) => self.open_failed(e, classify_open(e), now),
        }
    }

    fn open_failed(&mut self, error: TransportError, failure: OpenFailure, now: u64) {
        match failure {
            OpenFailure::Refused(_) if self.reopen_owed => {
                self.reopen_attempt = 0;
                self.set_state(SessionState::Reconnecting {
                    attempt: 0,
                    next_at: now,
                });
            }
            OpenFailure::Refused(problem) => {
                self.set_state(SessionState::Refused { problem });
                // After the state: setting one clears the cause.
                self.cause = Some(error);
            }
            OpenFailure::Retry => {
                self.reopen_attempt = self.reopen_attempt.saturating_add(1);
                let attempt = self.reopen_attempt;
                self.set_state(SessionState::Reconnecting {
                    attempt,
                    next_at: now + REOPEN.delay(attempt, 1),
                });
                // After the state: setting one clears the cause.
                self.cause = Some(error);
            }
        }
    }

    /// The endpoint an open leases: the identity the store speaks as, or
    /// none for a broadcast-only configuration.
    ///
    /// THE ONE CANDIDATE IS THE STORE'S IDENTITY, never another endpoint
    /// the configuration lists. The rows the client reads and writes are
    /// that identity's (STATE.md schema v14), so a lease of any other
    /// would send one identity's pending rows as another and commit what
    /// the other receives into the first's rows. A refusal of it -- one
    /// disabled, by an administrator's change kept across restarts, or in
    /// use -- is therefore the session's refusal and not a reason to try
    /// the next: `human-client-ui.md` §13 lists a disabled identity as
    /// off, its conversations and contacts readable, nothing sending as
    /// it; and an endpoint authored by hand for this client kind is a
    /// route, not an identity, though `leasable_endpoints` lists it
    /// (ADR-0061 decision 1), and no action may take an identity implied
    /// by state the person cannot see (decision 9)
    /// (`a_disabled_store_identity_is_refused_and_no_other_is_leased`).
    ///
    /// A store identity the configuration does not list is a composition
    /// fault, not the runtime's refusal: answered `Internal` before the
    /// runtime is asked -- the advertise assertion included -- so nothing
    /// is leased for it.
    fn lease_target(&self) -> Result<Option<EndpointId>, TransportError> {
        if self.config.endpoints.is_empty() {
            return Ok(None);
        }
        let identity = self.store.identity();
        if !self.config.endpoints.contains(identity) {
            return Err(TransportError::Internal);
        }
        Ok(Some(identity.clone()))
    }

    /// The open of a session leasing `endpoint`, with its joins: the
    /// configuration's channels, a failure of any closing it, then the
    /// identity's rows, a refusal of one leaving it open and naming the
    /// row ([`Opened`]); only a row's answer that the session ended closes
    /// it. Owned, so it is held across ticks rather than awaited.
    ///
    /// A session closed on a failed join had leased the endpoint and made
    /// the joins before it, so its queue can hold a message accepted in
    /// between: what that close hands back rides out with the error
    /// ([`OpenFailed`]), and the facade commits it unread where it reads
    /// the answer.
    fn opening(&self, endpoint: Option<EndpointId>) -> Result<Opening<B::Session>, TransportError> {
        let request = SessionRequest::new(
            self.config.client_kind.clone(),
            endpoint.clone(),
            [DataCapability::Commands, DataCapability::Events],
        )
        .map_err(|_| TransportError::InvalidArgument)?;
        let binding = Arc::clone(&self.binding);
        let (configured, rows) = self.channels.to_open();
        Ok(Box::pin(async move {
            let session = binding.open(request).await.map_err(|e| (e, Vec::new()))?;
            let mut joined = BTreeSet::new();
            for channel in configured {
                if let Err(e) = session.join(channel.clone()).await {
                    return Err((e, handed_back(session.close().await)));
                }
                joined.insert(channel);
            }
            // A ROW'S REFUSAL LEAVES THE SESSION OPEN: the row stays the
            // person's and the refusal is shown (`refused_rows`). Only an
            // answer that the session itself ended fails the open, as a
            // configured channel's refusal still does
            // (`a_refused_row_leaves_the_session_open_and_is_named`).
            let mut refused = BTreeSet::new();
            for channel in rows {
                match session.join(channel.clone()).await {
                    Ok(()) => {
                        joined.insert(channel);
                    }
                    Err(e) if ends_session(e) => {
                        return Err((e, handed_back(session.close().await)));
                    }
                    Err(_) => {
                        refused.insert(channel);
                    }
                }
            }
            Ok((session, endpoint, joined, refused))
        }))
    }

    /// Read status on its timer. Nothing here waits for the daemon: the
    /// read is held across ticks, polled at each, and dropped at
    /// [`STATUS_WAIT_MS`] with the connection it was asked on, so the
    /// next read opens a fresh one.
    fn tick_connectivity(&mut self, now: u64) {
        if !self.reads_status || self.state == SessionState::Closed {
            return;
        }
        if self.reading.is_none() {
            if now < self.next_status_at {
                return;
            }
            let reading = (self.read_status)(self.admin.take());
            self.reading = Some((now, reading));
        }
        let Some((since, reading)) = self.reading.as_mut() else {
            return;
        };
        let Some((admin, answer)) = reading.as_mut().now_or_never() else {
            if now.saturating_sub(*since) >= STATUS_WAIT_MS {
                self.reading = None;
                self.admin_failed(now);
            }
            return;
        };
        self.reading = None;
        // A read that failed closed its connection; the next opens anew.
        let Ok(status) = answer else {
            self.admin_failed(now);
            return;
        };
        self.admin = admin;
        self.admin_attempt = 0;
        self.next_status_at = now + STATUS_INTERVAL_MS;
        self.node_peer.learn(status.peer);
        if let Some(normalized) = connectivity_of(status.health, Some(&status.connectivity)) {
            self.set_connectivity(normalized);
        }
    }

    fn admin_failed(&mut self, now: u64) {
        self.admin_attempt = self.admin_attempt.saturating_add(1);
        self.next_status_at = now + REOPEN.delay(self.admin_attempt, 2);
        self.set_connectivity(Connectivity::Unknown);
    }

    /// Attempt each conversation's head that can go, oldest first, reading
    /// from the store only the heads it is about to attempt. A
    /// conversation whose head this pass did not attempt -- on the wire,
    /// waiting out its backoff, or its peer's slot taken -- takes no later
    /// row of its own (`Order`): only heads are attempted. A row held for
    /// the person's attention waits for the person, not the transport,
    /// and is neither a head nor read.
    async fn retry_due(&mut self, now: u64) {
        #[cfg(feature = "test-hooks")]
        if self.attempts_held() {
            return;
        }
        if !attemptable(&self.rows, &self.flying, now) {
            return;
        }
        let heads: Vec<(RowId, Order)> = heads(&self.rows)
            .into_iter()
            .map(|(row_id, order)| (row_id, order.clone()))
            .collect();
        for (row_id, order) in heads {
            if !matches!(self.state, SessionState::Ready { .. }) {
                return;
            }
            if self.flying.len() >= FLIGHT_CAP {
                return;
            }
            // Asked again after each attempt: one attempt on the wire
            // per slot.
            if !goes(&self.rows, &self.flying, row_id, &order, now) {
                continue;
            }
            let pending = match self.store.pending_outbound_row(row_id) {
                Ok(Some(pending)) => pending,
                // Removed from the store behind the facade: nothing to
                // send, and its conversation's next row is the head.
                Ok(None) => {
                    if let Some(row) = self.rows.get_mut(&row_id) {
                        row.gone = true;
                    }
                    continue;
                }
                // Its conversation waits, counted; the other heads go on
                // (`a_head_that_no_longer_reads_holds_only_its_conversation`).
                Err(_) => {
                    self.diagnostics.pending_unreadable += 1;
                    continue;
                }
            };
            self.attempt(&pending, order.flight(), now).await;
        }
    }

    // --- one attempt -------------------------------------------------------

    /// Put one row's attempt on the wire: it lands in a later tick
    /// ([`Self::land_ready`]), so nothing waits on its exchange.
    async fn attempt(&mut self, pending: &PendingOutbound, flight: Flight, now: u64) {
        let row_id = pending.row_id;
        // A row that survived a restart into a configuration that cannot
        // send it: the person's to decide, and no session is touched.
        if !self.allows(&pending.destination) {
            if let Some(row) = self.rows.get_mut(&row_id) {
                row.attention = Some(SendProblem::NotConfigured);
                row.next_at = None;
            }
            self.report(row_id);
            return;
        }
        if self.store.record_attempt(row_id, (self.wall)()).is_err()
            && self.store.health() == StorageHealth::Degraded
        {
            self.enter_degraded(now).await;
            return;
        }
        if let Some(row) = self.rows.get_mut(&row_id) {
            row.attempts = row.attempts.saturating_add(1);
            row.next_at = None;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let Ok(payload) = Payload::new(
            pending.media_type.clone(),
            pending.payload.clone(),
            self.payload_limit(),
        ) else {
            self.failed(row_id, TransportError::PayloadTooLarge, now);
            return;
        };
        let message_id = pending.transport_message_id;
        let flying: InFlight = match pending.destination.clone() {
            OutboundDestination::Direct(destination) => Box::pin(async move {
                let landing = session
                    .send_direct(destination, message_id, payload)
                    .await
                    .map(|endpoint| (TerminalCause::Accepted, Some(endpoint)));
                (row_id, landing)
            }),
            OutboundDestination::Broadcast(channel) => {
                let message = BroadcastMessageV1 {
                    message_id,
                    sent_at_ms: (self.wall)(),
                    payload,
                };
                Box::pin(async move {
                    let landing = session
                        .broadcast(channel, message)
                        .await
                        .map(|()| (TerminalCause::Published, None));
                    (row_id, landing)
                })
            }
        };
        self.flying.insert(row_id, flight);
        self.in_flight.push(flying);
    }

    /// Land every attempt that has answered, without waiting for one that
    /// has not.
    async fn land_ready(&mut self, now: u64) {
        while let Some(Some((row_id, landing))) = self.in_flight.next().now_or_never() {
            self.flying.remove(&row_id);
            self.land(row_id, landing, now).await;
        }
    }

    /// Take the closing session's attempts off the wire: each row's
    /// outcome is unknown, as for a call pending when a session ends, and
    /// it is retried on the next session. `None` on the final close, which
    /// reports nothing more. What the close hands back -- the session
    /// queue's remainder, from its `Ok` or carried in its error -- is
    /// committed unread unless `remainder` is [`Remainder::Discard`]
    /// (`RETENTION.md` §4); the answer says whether the store failed
    /// taking it.
    async fn close_session(&mut self, now: Option<u64>, remainder: Remainder) -> StoreFailed {
        // An assertion or an open not yet answered belongs to an
        // acquisition this close ends; the next one asserts again. The
        // open is dropped, not finished: a session it had already opened
        // ends unclosed, handing nothing back (`Opening`). Either final
        // close finishes it first, within its bound (`finish_opening`),
        // so only a close that ends an acquisition mid-way drops one.
        self.asserting = None;
        self.opening = None;
        // What has answered is settled first, an acceptance included: only
        // what is still on the wire is taken off it. Settled, not landed --
        // the session is closing already.
        if let Some(now) = now {
            while let Some(Some((row_id, landing))) = self.in_flight.next().now_or_never() {
                self.flying.remove(&row_id);
                // Boxed: a settle that degrades the store closes the session
                // again, which drains this same set, so it ends.
                let _ = Box::pin(self.settle(row_id, landing, now)).await;
            }
        }
        self.in_flight = FuturesUnordered::new();
        let rows: Vec<RowId> = std::mem::take(&mut self.flying).into_keys().collect();
        if let Some(now) = now {
            for row_id in rows {
                self.failed(row_id, TransportError::CancellationRaced, now);
            }
        }
        // The joins and leaves on their way hold the session too: dropped
        // with it, a person's Join among them answered `Lost`. Before the
        // hold below, deliberately: a post the Lost Join's channel left in
        // the handback is then dropped and counted, as `JoinRefusal::Lost`
        // says (`a_post_of_a_join_unanswered_at_the_close_is_dropped`).
        self.channels.session_ended();
        let Some(session) = self.session.take() else {
            return StoreFailed::No;
        };
        // The attempts that held it are gone, so it is the only owner;
        // a debug build says so loudly if that stops holding, since the
        // lease would then be released only when the last holder drops.
        // A close that fails leaves nothing to undo -- the binding ends
        // the session either way -- but its error carries what it was
        // handed, kept as an `Ok`'s is.
        match Arc::try_unwrap(session) {
            Ok(session) => {
                let handed = handed_back(session.close().await);
                match remainder {
                    Remainder::Commit => self.hold(handed),
                    Remainder::Discard => StoreFailed::No,
                }
            }
            Err(shared) => {
                debug_assert_eq!(
                    Arc::strong_count(&shared),
                    1,
                    "a session shared at its close"
                );
                StoreFailed::No
            }
        }
    }

    /// What an attempt answered, applied to its row. A row cancelled while
    /// its attempt was on the wire is gone, and the answer with it.
    async fn land(&mut self, row_id: RowId, landing: Landing, now: u64) {
        if let Err(e) = self.settle(row_id, landing, now).await
            && self.send_ended_session(e).await
        {
            self.lose_session(now).await;
        }
    }

    /// Apply an attempt's answer to its row, and return the error it
    /// answered, if any, for the caller to ask whether the session ended.
    /// A row cancelled while its attempt was on the wire is gone, and the
    /// answer with it
    /// (`a_row_cancelled_on_the_wire_is_cancelled_as_may_have_reached`).
    async fn settle(
        &mut self,
        row_id: RowId,
        landing: Landing,
        now: u64,
    ) -> Result<(), TransportError> {
        if !self.rows.contains_key(&row_id) {
            return Ok(());
        }
        match landing {
            Ok((cause, endpoint)) => {
                // Terminal whether or not the store can delete the copy
                // now: if it cannot, the row is sent again after a
                // restart, under the same transport id, and the
                // receiver's dedup absorbs it.
                if self.store.transport_terminal(row_id, cause).is_err()
                    && self.store.health() == StorageHealth::Degraded
                {
                    self.enter_degraded(now).await;
                }
                let status = endpoint.map_or(OutboundStatus::Published, |endpoint| {
                    OutboundStatus::Accepted { endpoint }
                });
                self.finish(row_id, status);
                Ok(())
            }
            Err(e) => {
                self.failed(row_id, e, now);
                Err(e)
            }
        }
    }

    /// Whether a send's `error` says the SESSION ended, not the exchange.
    /// A `BackendUnavailable` is also a remote `ShuttingDown` refusal
    /// mapped back (`TRANSPORT.md` §Error model) over a live connection:
    /// the peer is going, and closing this session for it would drop the
    /// lease every other peer sends to. So the session is asked:
    /// `events(0)` takes nothing, answers an ended session's end and a
    /// live one's empty list (`DataSessionPort::events`). The other codes
    /// `ends_session` counts are this session's own -- a lost lease or
    /// join, a local shutdown -- and end it as they are.
    /// `a_remote_shutdown_keeps_the_session_and_retries_the_send` and
    /// `a_send_on_an_ended_session_re_opens_it` pin both sides.
    async fn send_ended_session(&self, error: TransportError) -> bool {
        if !ends_session(error) {
            return false;
        }
        if error != TransportError::BackendUnavailable {
            return true;
        }
        match self.session.as_ref() {
            Some(session) => session.events(0).await.is_err(),
            None => true,
        }
    }

    fn failed(&mut self, row_id: RowId, error: TransportError, now: u64) {
        let Some(row) = self.rows.get_mut(&row_id) else {
            return;
        };
        row.last_code = Some(error);
        if may_have_reached(error) {
            row.may_have_reached = true;
        }
        let key = u64::from_ne_bytes(row_id.get().to_ne_bytes());
        match classify_send(error) {
            AttemptFailure::Retry(problem) => {
                if problem.is_some() {
                    row.last_problem = problem;
                }
                row.next_at = Some(now + SEND.delay(row.attempts, key));
            }
            AttemptFailure::NeedsAttention(problem) => {
                row.attention = Some(problem);
                row.next_at = None;
            }
        }
        self.report(row_id);
    }

    fn finish(&mut self, row_id: RowId, status: OutboundStatus) {
        if let Some(row) = self.rows.remove(&row_id) {
            self.queue.push(ClientEvent::Outbound(OutboundUpdate {
                row: row_id,
                app_message_id: row.app_message_id,
                status,
                last_code: row.last_code,
            }));
        }
    }

    fn report(&mut self, row_id: RowId) {
        let Some(row) = self.rows.get(&row_id) else {
            return;
        };
        self.queue.push(ClientEvent::Outbound(OutboundUpdate {
            row: row_id,
            app_message_id: row.app_message_id.clone(),
            status: row.status(),
            last_code: row.last_code,
        }));
    }

    // --- inbound -----------------------------------------------------------

    /// Commit what `events` carries, in order. Returns what was committed,
    /// whether the lease was lost, and whether the store failed (after
    /// which the rest is dropped and counted: the handoff window).
    fn take(&mut self, events: Vec<SessionEvent>) -> (Vec<Inbound>, bool, bool) {
        let mut received = Vec::new();
        let mut lease_lost = false;
        let mut degraded = false;
        for event in events {
            if degraded {
                if !matches!(event, SessionEvent::Local(_)) {
                    self.diagnostics.dropped_unstored += 1;
                }
                continue;
            }
            match event {
                SessionEvent::Local(LocalSessionEvent::EndpointLeaseChanged { .. }) => {
                    lease_lost = true;
                }
                SessionEvent::Local(LocalSessionEvent::PeerDisconnected { peer, .. }) => {
                    self.queue.push(ClientEvent::PeerDisconnected { peer });
                }
                // The runtime's state, pushed as it changes: the same
                // connectivity the admin port's status gives, sooner. One
                // with no summary says only whether the runtime is there.
                // Past a store failure it is skipped with the other
                // session notices, uncounted.
                SessionEvent::Local(LocalSessionEvent::ServerState {
                    health,
                    connectivity,
                }) => {
                    if let Some(normalized) = connectivity_of(health, connectivity.as_ref()) {
                        self.set_connectivity(normalized);
                    }
                }
                // The route indicator's (`human-client-ui.md` §7): the
                // path now, never a message. A notice with no `previous`
                // -- the route's begin or the routed peer's return -- sets
                // it just as a change does.
                SessionEvent::Local(LocalSessionEvent::PeerPathChanged {
                    peer, current, ..
                }) => {
                    self.queue.push(ClientEvent::PeerPath {
                        peer,
                        path: current,
                    });
                }
                SessionEvent::Direct(direct) => {
                    let origin = Origin::Direct {
                        peer: direct.source_peer.clone(),
                        endpoint: direct.source_endpoint.clone(),
                    };
                    let stored = InboundOrigin {
                        peer: direct.source_peer,
                        endpoint: Some(direct.source_endpoint),
                        channel: None,
                    };
                    match self.commit(&direct.payload, origin, stored) {
                        Committed::Yes(r) => received.push(*r),
                        Committed::Skipped => {}
                        Committed::StoreFailed => degraded = true,
                    }
                }
                // A POST OF A CHANNEL NO ROW, CONFIGURATION OR JOIN ON ITS
                // WAY HOLDS IS DROPPED UNCOMMITTED: one queued before a
                // Leave was answered, or reaching the session because the
                // leave failed (`a_post_after_a_leave_is_dropped_uncommitted`).
                SessionEvent::Broadcast(broadcast) if !self.channels.admits(&broadcast.channel) => {
                }
                SessionEvent::Broadcast(broadcast) => {
                    let origin = Origin::Channel {
                        channel: broadcast.channel.clone(),
                        publisher: broadcast.source_peer.clone(),
                    };
                    let stored = InboundOrigin {
                        peer: broadcast.source_peer,
                        endpoint: None,
                        channel: Some(broadcast.channel),
                    };
                    match self.commit(&broadcast.payload, origin, stored) {
                        Committed::Yes(r) => received.push(*r),
                        Committed::Skipped => {}
                        Committed::StoreFailed => degraded = true,
                    }
                }
            }
        }
        (received, lease_lost, degraded)
    }

    /// Commit what a session's close handed back into `held`, so nothing
    /// already accepted is lost with the session: the close took the
    /// queue in the same step as the lease's end, so this is all of it
    /// (`LOCAL-CLIENT.md`). A store that fails part way counts the rest
    /// unstored, and the answer says so: the caller degrades, as for any
    /// other inbound.
    fn hold(&mut self, events: Vec<SessionEvent>) -> StoreFailed {
        let (got, _, degraded) = self.take(events);
        let mut overflowed = false;
        for received in got {
            if !self.held.push(received) {
                self.diagnostics.held_overflow += 1;
                overflowed = true;
            }
        }
        if overflowed {
            self.queue.push(ClientEvent::UnreadInStore {
                not_handed_over: self.diagnostics.held_overflow,
            });
        }
        if degraded {
            StoreFailed::Yes
        } else {
            StoreFailed::No
        }
    }

    fn commit(&mut self, payload: &Payload, origin: Origin, stored: InboundOrigin) -> Committed {
        let Some(decoded) = self.decode(payload, &origin) else {
            return Committed::Skipped;
        };
        // A peer's 65th distinct source endpoint: malformed, stored
        // nothing, counted under its one reason (HUMAN-CHAT.md). A read the
        // check needs that fails is a commit failure (RETENTION.md).
        if let Origin::Direct { peer, endpoint } = &origin {
            match self.admits_endpoint(peer, endpoint) {
                Ok(true) => {}
                Ok(false) => {
                    self.diagnostics.malformed_endpoint_bound += 1;
                    return Committed::Skipped;
                }
                Err(_) => {
                    self.diagnostics.dropped_unstored += 1;
                    return Committed::StoreFailed;
                }
            }
        }
        let id = match &decoded {
            Decoded::Message(envelope) => envelope.app_message_id.clone(),
            Decoded::Card(card) => card.app_message_id.clone(),
        };
        let Ok(app_message_id) = AppMessageId::parse(id) else {
            self.diagnostics.malformed_invalid_envelope += 1;
            return Committed::Skipped;
        };
        let received_at = (self.wall)();
        // Classified as the listing classifies a stored row (STATE.md
        // schema v10): what is committed here decoded, as a message or a
        // card, and a row this build cannot read is never committed.
        let kind = match &decoded {
            Decoded::Message(_) => interweave_human_store::InboundKind::Text,
            Decoded::Card(_) => interweave_human_store::InboundKind::Card,
        };
        let new = NewInbound {
            app_message_id,
            origin: stored,
            media_type: payload.media_type().cloned(),
            payload: payload.bytes().to_vec(),
            received_at,
            kind,
        };
        match self.store.commit_unread_inbound(&new) {
            Ok(row) => Committed::Yes(Box::new(match decoded {
                Decoded::Message(envelope) => Inbound::Message(Received {
                    row,
                    origin,
                    envelope,
                    received_at,
                }),
                Decoded::Card(card) => {
                    // A card is decoded only from a direct origin.
                    let Origin::Direct { peer, endpoint } = origin else {
                        return Committed::Skipped;
                    };
                    Inbound::Card(ReceivedCard {
                        row,
                        peer,
                        endpoint,
                        card,
                        received_at,
                    })
                }
            })),
            Err(e) if e.is_duplicate() => Committed::Skipped,
            Err(_) => {
                self.diagnostics.dropped_unstored += 1;
                Committed::StoreFailed
            }
        }
    }

    /// The envelope or the card, or `None` having counted why
    /// (`HUMAN-CHAT.md` §Consumers: store nothing, present nothing,
    /// count it).
    ///
    /// A direct text is asked first whether it is a card: any top-level
    /// `kind` of `contact_card` makes it one, so a card that is malformed
    /// is counted as a card and never reaches the message parser, which
    /// would refuse it as an unknown kind. A card over broadcast is
    /// ignored: broadcast is not the channel a card is sent on, and its
    /// route has no endpoint to verify the signature over.
    fn decode(&mut self, payload: &Payload, origin: &Origin) -> Option<Decoded> {
        let Some(info) = payload
            .media_type()
            .and_then(|m| parse_media_type(m.as_str()).ok())
        else {
            self.diagnostics.malformed_unknown_media_type += 1;
            return None;
        };
        let Ok(text) = decode_envelope_bytes(payload.bytes(), info.encoding) else {
            self.diagnostics.malformed_undecodable += 1;
            return None;
        };
        match origin {
            Origin::Direct { peer, endpoint } => match classify(
                &text,
                CardRoute {
                    source_peer: peer,
                    source_endpoint: endpoint,
                },
            ) {
                Classified::Card(card) => return Some(Decoded::Card(card)),
                Classified::MalformedCard(_) => {
                    self.diagnostics.malformed_card += 1;
                    return None;
                }
                Classified::NotCard => {}
            },
            Origin::Channel { .. } => {
                if is_card(&text) {
                    self.diagnostics.card_over_broadcast += 1;
                    return None;
                }
            }
        }
        let Ok(envelope) = HumanChatV2::parse(&text) else {
            self.diagnostics.malformed_invalid_envelope += 1;
            return None;
        };
        Some(Decoded::Message(envelope))
    }

    // --- session transitions -----------------------------------------------

    /// Whether a session opened from this configuration can make a send
    /// to `destination` at all (agreed amendment A2): a broadcast to a
    /// channel the configuration names or a row of the identity holds.
    fn allows(&self, destination: &OutboundDestination) -> bool {
        match destination {
            OutboundDestination::Direct(_) => !self.config.endpoints.is_empty(),
            OutboundDestination::Broadcast(channel) => self.channels.may_send(channel),
        }
    }

    /// Hold a session an open made, and make on it the changes to the
    /// identity's rows made while the open was on its way.
    fn opened(&mut self, (session, endpoint, joined, refused): Opened<B::Session>, now: u64) {
        self.node_peer.learn(session.session().local_peer().clone());
        let session = Arc::new(session);
        self.session = Some(Arc::clone(&session));
        self.leased = endpoint;
        let (to_leave, to_join) = self.channels.opened(&joined, refused);
        for channel in to_leave {
            self.ask_leave(channel, now);
        }
        self.channels
            .ask_rows(to_join, |channel| membership(&session, channel, true), now);
    }

    /// Ask the session, if one is held, to leave `channel`.
    fn ask_leave(&mut self, channel: ChannelId, now: u64) {
        if let Some(session) = self.session.as_ref() {
            let leave = membership(session, channel, false);
            self.channels.leave_asked(leave, now);
        }
    }

    /// Read the joins and leaves that have answered, end the joins the
    /// client has no answer for, and re-open a session a join found
    /// ended.
    async fn tick_channels(&mut self, now: u64) {
        let polled = self.channels.poll(now);
        for channel in polled.to_leave {
            self.ask_leave(channel, now);
        }
        if polled.session_ended && self.session.is_some() {
            self.lose_session(now).await;
        }
    }

    /// The session ended under us, or lost its lease or a join: re-open
    /// with backoff. What it still held is committed by the close -- a
    /// session that lost its lease is alive and may hold accepted inbound;
    /// a dead one's close hands back what it had read.
    async fn lose_session(&mut self, now: u64) {
        let failed = self.close_session(Some(now), Remainder::Commit).await;
        // The close committed what it was handed and settled what had
        // answered, and either can meet a full store: degraded then, not
        // merely reconnecting
        // (`a_close_whose_take_meets_a_full_store_degrades_rather_than_reconnects`).
        // A commit that failed degrades whatever the store's health says,
        // as `drain_inbound` does
        // (`a_lost_session_whose_remainder_fails_its_commit_degrades_on_a_healthy_store`).
        // A settle's failure is not answered here: it degrades through the
        // health it leaves, and no test reaches a settle that fails, since
        // the store's test seams make none.
        if failed == StoreFailed::Yes || self.store.health() == StorageHealth::Degraded {
            self.enter_degraded(now).await;
            return;
        }
        self.reopen_attempt = self.reopen_attempt.saturating_add(1);
        let attempt = self.reopen_attempt;
        self.set_state(SessionState::Reconnecting {
            attempt,
            next_at: now + REOPEN.delay(attempt, 1),
        });
    }

    /// The store cannot hold unread content: release the lease and the
    /// joins by closing the session, and re-check on a schedule
    /// (ADR-0044, `STATE.md` "Store health"). Never leaves `Closed`, and
    /// remembers `Refused` so a recovery returns there.
    async fn enter_degraded(&mut self, now: u64) {
        match &self.state {
            SessionState::Closed | SessionState::StorageDegraded => return,
            SessionState::Refused { problem } => {
                self.refused_before_degrade = Some((*problem, self.cause));
            }
            SessionState::Ready { .. } | SessionState::Reconnecting { .. } => {}
        }
        // What the close hands back is committed as any inbound: a store
        // that cannot take it counts it unstored (`RETENTION.md` §4); the
        // facade is degrading already.
        let _ = self.close_session(Some(now), Remainder::Commit).await;
        self.recheck_attempt = 0;
        self.next_recheck_at = now + RECHECK.delay(1, 0);
        self.set_state(SessionState::StorageDegraded);
    }

    fn set_state(&mut self, state: SessionState) {
        self.reopen_owed = false;
        if self.state != state {
            self.cause = None;
            self.state = state.clone();
            self.queue.push(ClientEvent::Session(state));
        }
    }

    fn set_connectivity(&mut self, connectivity: Connectivity) {
        if !self.reads_status {
            return;
        }
        if self.connectivity != connectivity {
            self.connectivity = connectivity;
            self.queue.push(ClientEvent::Connectivity(connectivity));
        }
    }
}

/// What a decoded inbound text is.
enum Decoded {
    Message(HumanChatV2),
    Card(interweave_human_chat_protocol::Card),
}

enum Committed {
    // Boxed: a card is far larger than the other two answers.
    Yes(Box<Inbound>),
    Skipped,
    StoreFailed,
}

/// The connectivity a person is shown for the runtime's `health` and
/// `summary`, or `None` when they do not say: a runtime that is there but
/// gave no summary leaves the indicator as it was.
fn connectivity_of(health: Health, summary: Option<&ConnectivitySummary>) -> Option<Connectivity> {
    match (health, summary) {
        (Health::Unavailable, _) => Some(Connectivity::Offline),
        (Health::Healthy | Health::Degraded, Some(summary)) => {
            Some(match (summary.direct_inbound, summary.relay_inbound) {
                (DirectInboundState::VerifiedPublic, _) => Connectivity::OnlineDirect,
                (_, PathReadiness::Ready) => Connectivity::OnlineRelay,
                _ => Connectivity::OnlinePartial,
            })
        }
        (Health::Healthy | Health::Degraded, None) => None,
    }
}

/// Whether a failed address change was made. The methods' `Internal` is
/// their failed write of the list, which changed nothing
/// (`AdminPort::add_bootstrap_address`); only an answer lost after the
/// request left is unknown.
pub(crate) fn change_failure(error: TransportError) -> AddressChangeFailure {
    if may_have_reached(error) && error != TransportError::Internal {
        AddressChangeFailure::Unconfirmed(classify_address(error))
    } else {
        AddressChangeFailure::NotMade(classify_address(error))
    }
}

const fn refused(reason: AddressRefusal) -> AddressRefused {
    match reason {
        AddressRefusal::Grammar => AddressRefused::Grammar,
        AddressRefusal::SpecialUse => AddressRefused::SpecialUse,
        AddressRefusal::Bound => AddressRefused::Bound,
        AddressRefusal::ProviderDisabled => AddressRefused::ListOff,
        AddressRefusal::Authored => AddressRefused::Configured,
        AddressRefusal::OwnPeer => AddressRefused::OwnPeer,
        AddressRefusal::Superseded => AddressRefused::Superseded,
    }
}

/// Whether a trust set's answer lets the list be read back: a refusal
/// wrote nothing, so no list is read back as this change's
/// (`a_trust_failure_says_whether_the_change_was_made`), and a failure
/// says whether the set may have reached the daemon.
pub(crate) fn trust_set_answer(
    change: Result<TrustChange, TransportError>,
) -> Result<(), TrustSetFailure> {
    match change {
        Ok(TrustChange::Set) => Ok(()),
        Ok(TrustChange::Refused(TrustRefusal::Superseded)) => Err(TrustSetFailure::Superseded),
        Err(error) if may_have_reached(error) => {
            Err(TrustSetFailure::Unconfirmed(classify_trust(error)))
        }
        Err(error) => Err(TrustSetFailure::NotMade(classify_trust(error))),
    }
}

/// What a one-address change did, as the runtime answered it.
pub(crate) const fn line_outcome(change: &AddressChange) -> AddressOutcome {
    match change {
        AddressChange::Added => AddressOutcome::Added { peer: None },
        AddressChange::Removed => AddressOutcome::Removed,
        AddressChange::Unchanged => AddressOutcome::Unchanged,
        AddressChange::Refused { reason, .. } => AddressOutcome::Refused(refused(*reason)),
    }
}

/// A one-line add's outcome naming the peer its line ends in: the
/// runtime's answer names none.
pub(crate) fn added_with_peer(
    outcome: AddressOutcome,
    peer: Option<TransportIdentity>,
) -> AddressOutcome {
    if outcome == (AddressOutcome::Added { peer: None }) {
        AddressOutcome::Added { peer }
    } else {
        outcome
    }
}

/// What an add of several `lines` did, line by line.
pub(crate) fn lines_outcome(change: AddressesChange, lines: &[String]) -> AddressOutcome {
    match change {
        AddressesChange::Added(rows) if rows.iter().all(|r| *r == LineChange::Unchanged) => {
            AddressOutcome::Unchanged
        }
        AddressesChange::Added(rows) => AddressOutcome::AddedLines(
            rows.into_iter()
                .zip(lines)
                .map(|(row, line)| LineAdded {
                    added: row == LineChange::Added,
                    peer: PeerAddress::peer_of(line),
                })
                .collect(),
        ),
        AddressesChange::Refused {
            reason,
            line: Some(line),
            ..
        } => AddressOutcome::RefusedLine {
            why: refused(reason),
            line,
        },
        AddressesChange::Refused { reason, .. } => AddressOutcome::Refused(refused(reason)),
    }
}

/// This device's own addresses as the show screen takes them.
pub(crate) fn own_address_list(
    own: Result<interweave_local_client_api::OwnAddresses, TransportError>,
) -> Result<ShowAddresses, AddressProblem> {
    let own = own.map_err(classify_address)?;
    Ok(ShowAddresses {
        peer: own.peer,
        addresses: own.addresses.into_iter().map(|a| a.address).collect(),
        truncated: own.truncated,
    })
}

/// The list in the daemon's order; an address authored in the
/// configuration is `Configured`, one added at runtime `AddedHere`.
pub(crate) fn address_list(
    rows: Result<Vec<interweave_local_client_api::BootstrapAddress>, TransportError>,
) -> Result<AddressList, AddressProblem> {
    let rows = rows.map_err(classify_address)?;
    Ok(AddressList {
        addresses: rows
            .into_iter()
            .map(|row| PeerAddress {
                peer: PeerAddress::peer_of(&row.address),
                origin: match row.source {
                    AddressSource::Authored => AddressOrigin::Configured,
                    AddressSource::Added => AddressOrigin::AddedHere,
                },
                dialled: row.dialled,
                address: row.address,
            })
            .collect(),
    })
}

/// The neutral row in the client's words: a peer both configured and
/// administered is already `Configured` (the daemon normalises it).
fn trust_row(row: interweave_local_client_api::TrustedPeer) -> TrustRow {
    TrustRow {
        peer: row.peer,
        origin: match row.source {
            interweave_local_client_api::TrustSource::Configured => TrustOrigin::Configured,
            interweave_local_client_api::TrustSource::Administered => TrustOrigin::AddedHere,
        },
    }
}

#[cfg(test)]
mod tests {
    /// A close that fails hands back what its error carries, as an `Ok`
    /// does its list (`RETENTION.md` §4: committed "whether the close
    /// returns it or, failing, carries it in its error"). Mutation:
    /// `unwrap_or_default()` -- the failed close's event is lost.
    #[test]
    fn a_failed_close_hands_back_what_its_error_carries() {
        use super::{CloseError, SessionEvent, handed_back};
        use interweave_local_client_api::LocalSessionEvent;
        use interweave_transport_api::{Health, TransportError};
        let event = SessionEvent::Local(LocalSessionEvent::ServerState {
            health: Health::Healthy,
            connectivity: None,
        });
        assert_eq!(
            handed_back(Err(CloseError {
                code: TransportError::Timeout,
                remainder: vec![event.clone()],
            })),
            vec![event.clone()]
        );
        assert_eq!(handed_back(Ok(vec![event.clone()])), vec![event]);
    }

    use interweave_human_client_api::Connectivity;
    use interweave_test_support::endpoint_keys::endpoint_id;
    use interweave_transport_api::Health;

    use std::collections::BTreeMap;

    use interweave_human_store::{AppMessageId, RowId};
    use interweave_transport_api::TransportIdentity;

    use super::{Flight, Order, Row, attemptable, connectivity_of, heads};

    fn peer(seed: u8) -> TransportIdentity {
        // A fixed Ed25519 public key's PeerId per seed is not needed: any
        // valid identity does, and the three are told apart by value.
        let ids = [
            "12D3KooWB1qCTb256cso59NZaR4Wcq5k1aP7N1MprmBNnhj7YNQv",
            "12D3KooWLKJUH4yb3jMugHU2EmwxiF3FAtAE5vdBwrfgwe5Lpsra",
            "12D3KooWJpdARiNPgpq2nSS7KMY4iW9Ba8fA8rKggFJjgPjNqe5t",
        ];
        TransportIdentity::parse(ids[usize::from(seed)]).expect("a peer id")
    }

    fn row(order: &Order, created_at: u64, next_at: Option<u64>) -> Row {
        Row {
            app_message_id: AppMessageId::parse(format!("{created_at:032x}")).expect("an id"),
            order: order.clone(),
            created_at,
            attempts: 0,
            attention: None,
            next_at,
            last_problem: None,
            last_code: None,
            may_have_reached: false,
            gone: false,
        }
    }

    /// A pass is due only when a conversation's head can go: rows due
    /// behind a head waiting out its backoff, or behind one on the wire,
    /// or whose peer's slot is taken, or with the flights at the cap, make
    /// no pass. Mutation: the guard asking only whether any row is due --
    /// the first two cases pass; the guard without the cap -- the last.
    #[test]
    fn a_pass_is_due_only_for_a_head() {
        let human = endpoint_id("human");
        let a = Order::Conversation(peer(0), Some(human.clone()));
        let other_of_a = Order::Conversation(peer(0), None);
        let mut rows = BTreeMap::new();
        let mut flying = BTreeMap::new();
        // The head backs off; the row behind it is due.
        rows.insert(RowId::from_stored(1), row(&a, 10, Some(500)));
        rows.insert(RowId::from_stored(2), row(&a, 11, Some(0)));
        assert!(!attemptable(&rows, &flying, 100), "behind a backoff");
        assert!(attemptable(&rows, &flying, 500), "the head is due");
        // The head is on the wire.
        rows.insert(RowId::from_stored(1), row(&a, 10, None));
        flying.insert(RowId::from_stored(1), Flight::Peer(peer(0)));
        assert!(!attemptable(&rows, &flying, 100), "behind the wire");
        // Another conversation with the peer is due, but its slot is taken.
        rows.insert(RowId::from_stored(3), row(&other_of_a, 12, Some(0)));
        assert!(!attemptable(&rows, &flying, 100), "the peer's slot");
        // Another peer's row goes.
        let b = Order::Conversation(peer(1), Some(human));
        rows.insert(RowId::from_stored(4), row(&b, 13, Some(0)));
        assert!(attemptable(&rows, &flying, 100), "another peer");
        // A head held for attention blocks nothing.
        let mut held = BTreeMap::new();
        let mut attention = row(&a, 10, None);
        attention.attention = Some(interweave_human_client_api::SendProblem::PeerUntrusted);
        held.insert(RowId::from_stored(1), attention);
        held.insert(RowId::from_stored(2), row(&a, 11, Some(0)));
        assert!(
            attemptable(&held, &BTreeMap::new(), 100),
            "attention holds nothing"
        );
        // The flights full: another peer's due head waits for a slot.
        let full: BTreeMap<RowId, Flight> = (0..super::FLIGHT_CAP)
            .map(|n| {
                let n = i64::try_from(n).expect("small");
                let channel =
                    interweave_transport_api::ChannelId::parse(format!("c{n}")).expect("valid");
                (RowId::from_stored(1_000 + n), Flight::Channel(channel))
            })
            .collect();
        let mut one = BTreeMap::new();
        one.insert(
            RowId::from_stored(4),
            row(&Order::Conversation(peer(2), None), 13, Some(0)),
        );
        assert!(attemptable(&one, &BTreeMap::new(), 100), "the control");
        assert!(!attemptable(&one, &full, 100), "the cap");
    }

    /// Heads come oldest first across conversations, not in `Order`'s own
    /// order: a peer's named endpoint written first goes before its
    /// default, whose `Order` sorts first and whose row id is lower.
    /// Mutations: the sort in `heads` removed, or its key the row id
    /// alone -- the default comes first.
    #[test]
    fn heads_come_in_the_stores_order_across_conversations() {
        let named = Order::Conversation(peer(0), Some(endpoint_id("human")));
        let default = Order::Conversation(peer(0), None);
        assert!(default < named, "the case needs the map's order reversed");
        let mut rows = BTreeMap::new();
        // The older row has the higher id, as a restored row does.
        rows.insert(RowId::from_stored(1), row(&default, 11, Some(0)));
        rows.insert(RowId::from_stored(2), row(&named, 10, Some(0)));
        let order: Vec<RowId> = heads(&rows).into_iter().map(|(id, _)| id).collect();
        assert_eq!(order, vec![RowId::from_stored(2), RowId::from_stored(1)]);
    }

    /// A runtime that is there and gave no summary leaves the indicator as
    /// it was; one that is not is offline whatever it summarised.
    #[test]
    fn no_summary_says_only_whether_the_runtime_is_there() {
        assert_eq!(connectivity_of(Health::Healthy, None), None);
        assert_eq!(connectivity_of(Health::Degraded, None), None);
        assert_eq!(
            connectivity_of(Health::Unavailable, None),
            Some(Connectivity::Offline)
        );
    }
}
