// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The human client's caller-facing vocabulary: what the transport facade
//! (`crates/human/transport-client`) says and what the UI model
//! (`crates/human/ui-model`) reads. Types only -- no I/O, no store, no
//! transport (plan §17 P2: it reaches no `rusqlite`, so the UI model can
//! name it). The contract is the facade's README, "The contract", agreed
//! with the client's role (relay seqs 10522, 10534, 10540, amended 10561,
//! 10567, 10570, A5 10582, 10585); architect-cto placed it here (10633).
//!
//! Nothing here claims more than the transport proved: `Accepted` is
//! bounded remote queue admission, `Published` is local publication, and
//! neither is read, seen or delivered (`human-client-ui.md` §5).

#![forbid(unsafe_code)]

use interweave_human_chat_protocol::{Card, HumanChatV2};
use interweave_human_core::{AppMessageId, RowId};
use interweave_transport_api::{
    ChannelId, EndpointId, PeerPath, TransportError, TransportIdentity,
};

/// Why a send has not (yet) reached a terminal state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SendProblem {
    /// The peer is not trusted for this profile (`UnauthorizedPeer`).
    PeerUntrusted,
    /// The remote answered with the coarse no-route class: the selected
    /// route is currently unavailable. Kept coarse on purpose (ADR-0030).
    RouteUnavailable,
    /// No usable network path to the peer, or no address known for it yet.
    NoNetworkPath,
    /// The remote or the local transport is temporarily busy.
    Busy,
    /// The local transport is unavailable or shutting down, or this
    /// session lost its endpoint lease or a channel join: the facade
    /// re-opens and retries.
    ServiceUnavailable,
    /// The two sides do not speak a common protocol version.
    Incompatible,
    /// The message is over the transport's payload limit.
    TooLarge,
    /// The route or channel is no longer configured for this client: a
    /// row that survived a restart into a configuration that cannot send
    /// it (agreed amendment A2). The person can cancel it.
    NotConfigured,
    /// Anything else: a defect, carried with its raw code for diagnostics.
    Internal,
}

impl SendProblem {
    /// Whether the facade retries on its own after this problem.
    ///
    /// The four that can clear without anyone acting. The rest stay
    /// pending and durable as `NeedsAttention` until the person retries
    /// or cancels: retention has no "failed" terminal state.
    #[must_use]
    pub const fn is_transient(self) -> bool {
        matches!(
            self,
            Self::NoNetworkPath | Self::Busy | Self::ServiceUnavailable | Self::RouteUnavailable
        )
    }
}

/// Why a session could not be opened, when re-trying on a timer would
/// not help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionProblem {
    /// The endpoint is already owned by another client or session
    /// (`human-client-ui.md` §12 names it).
    EndpointInUse,
    /// The endpoint is unknown, disabled, refuses this client kind, or
    /// the connection lacks a capability: not available to this client.
    NotAvailableToThisClient,
    /// The daemon answered the advertise assertion made before the lease
    /// (`admin.endpoints.set_advertise` to false, ADR-0061 decision 5)
    /// with anything but success or `EndpointUnknown` (which is
    /// `NotAvailableToThisClient`: no endpoint is left to keep unlisted),
    /// so no lease was taken: the identity could be listed in the
    /// endpoint directory (`identities` design §5.2,
    /// `IdentityNotHidden`). Try again asserts again.
    NotHidden,
    /// Anything else.
    Internal,
}

/// Where a new message is going.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// One remote endpoint, or the peer's configured default.
    Direct {
        /// The peer.
        peer: TransportIdentity,
        /// The endpoint, or `None` for the peer's default.
        endpoint: Option<EndpointId>,
    },
    /// A channel this client joined.
    Broadcast(ChannelId),
}

/// Why `send` committed nothing. The composer keeps the text (agreed
/// item 1a): no row exists for any of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// The envelope is over the decoded ceiling, or does not fit the
    /// payload limit even compressed.
    TooLarge,
    /// The envelope is not one a receiver would accept (`HumanChatV2`'s
    /// own validation).
    InvalidEnvelope,
    /// This client cannot send there: a broadcast to a channel it is not
    /// configured to join, or a direct send from a client with no
    /// endpoint (agreed amendment A2).
    NotConfigured,
    /// The store cannot hold the pending copy: storage is degraded.
    StorageUnavailable,
    /// A pending row with this application id already exists.
    AlreadyPending,
    /// A direct send to an endpoint of a peer the store already holds 64
    /// endpoints of: the 65th is refused before its pending row is written
    /// (HUMAN-CHAT.md's malformed rule, its send side).
    EndpointBound,
}

/// Why a row operation was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowError {
    /// No pending row with that id.
    NoSuchRow,
    /// The store could not record it.
    StorageUnavailable,
}

/// Where one pending outbound row is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundStatus {
    /// The facade is sending it and retries on its own, and nothing that
    /// went out for it may have reached the remote.
    Sending {
        /// Attempts made so far.
        attempts: u32,
        /// When the next attempt is due, if one is scheduled.
        next_retry_at: Option<u64>,
        /// Why the last attempt did not finish it, if one failed.
        last_problem: Option<SendProblem>,
    },
    /// Retried on its own, and an earlier attempt MAY have reached the
    /// remote: one failed in a way that does not say the request never
    /// left (agreed amendment A1). Once a row is here it never returns to
    /// `Sending`. Retried under the same transport id, which the
    /// receiver's dedup makes safe. Show "not confirmed", never "failed".
    Unconfirmed {
        /// When the next attempt is due.
        next_retry_at: Option<u64>,
        /// The last problem the transport named, if any.
        last_problem: Option<SendProblem>,
    },
    /// The facade will not retry it on its own. It stays pending and
    /// durable until the person calls `retry` or `cancel`.
    NeedsAttention {
        /// Why.
        problem: SendProblem,
        /// Whether an earlier attempt may have reached the remote.
        may_have_reached: bool,
    },
    /// Terminal: the remote endpoint's bounded queue admitted it
    /// (`AcceptedV2`). Not read, not seen, not processed.
    Accepted {
        /// The endpoint that admitted it.
        endpoint: EndpointId,
    },
    /// Terminal: published locally. Not delivered to anyone in particular.
    Published,
    /// Terminal: the person cancelled it.
    Cancelled {
        /// Whether an earlier attempt may have reached the remote: one
        /// failed in a way that does not say the request never left, or
        /// the row was attempted before a restart. That last is derived
        /// as `attempts > 0` on load, and the store records an attempt
        /// BEFORE the transport call, so it errs only toward "may"
        /// (agreed amendment A1b).
        may_have_reached: bool,
    },
}

impl OutboundStatus {
    /// Whether transport will do no more with the row.
    #[must_use]
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Accepted { .. } | Self::Published | Self::Cancelled { .. }
        )
    }
}

/// One row's status, as it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundUpdate {
    /// The row.
    pub row: RowId,
    /// Its application id.
    pub app_message_id: AppMessageId,
    /// Where it is now.
    pub status: OutboundStatus,
    /// The raw code of the last failure, for a diagnostics view only.
    pub last_code: Option<TransportError>,
}

/// The data session, as one value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    /// Open, its lease (if it asked for one) held and its joins active.
    Ready {
        /// The endpoint it holds.
        endpoint: Option<EndpointId>,
    },
    /// The binding ended, or none is open yet; the facade re-opens on
    /// its own. A graphical client stays here while the advertise
    /// assertion made before its lease is unanswered.
    Reconnecting {
        /// Re-open attempts so far.
        attempt: u32,
        /// When the next is due.
        next_at: u64,
    },
    /// Opening was refused, and a timer would only repeat the refusal:
    /// only `reopen` leaves this state.
    Refused {
        /// Why.
        problem: SessionProblem,
    },
    /// The store cannot hold unread content: the lease is released and
    /// the joins suspended (ADR-0044) until a re-check finds it healthy.
    StorageDegraded,
    /// Closed by the caller.
    Closed,
}

/// The transport's reachability, normalized (`human-client-ui.md` §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connectivity {
    /// Online, with verified direct inbound reachability.
    OnlineDirect,
    /// Online, reachable inbound through a relay.
    OnlineRelay,
    /// Online, outbound or partial reachability only.
    OnlinePartial,
    /// The transport reports itself unavailable.
    Offline,
    /// Not known: no status read yet, or the status connection is down.
    /// Never shown as `Offline`.
    Unknown,
}

/// Who a received message came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// A direct message.
    Direct {
        /// The authenticated sender.
        peer: TransportIdentity,
        /// The endpoint the sender ASSERTS it came from: a route label,
        /// never an identity.
        endpoint: EndpointId,
    },
    /// A broadcast.
    Channel {
        /// The channel it arrived on.
        channel: ChannelId,
        /// The authenticated publisher.
        publisher: TransportIdentity,
    },
}

/// A message committed as unread, ready to present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Received {
    /// Its unread row.
    pub row: RowId,
    /// Who sent it.
    pub origin: Origin,
    /// The parsed envelope. Its `sent_at_ms` is PEER-ASSERTED: shown as
    /// "sent", never an order (agreed amendment A3).
    pub envelope: HumanChatV2,
    /// When it was committed, on the caller's WALL clock in Unix ms: the
    /// order inbound is shown in.
    pub received_at: u64,
}

/// A contact card committed as unread, ready to show as a proposal
/// (plan §29 step 2, `human-client-ui.md` §3): it verified under its
/// identity key over the route it arrived on, which is this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedCard {
    /// Its unread row.
    pub row: RowId,
    /// The authenticated source peer of the direct message it came in.
    pub peer: TransportIdentity,
    /// The source endpoint it came from: the remote identity it presents.
    pub endpoint: EndpointId,
    /// The parsed card. Its photo is bytes, not decoded before Accept.
    pub card: Card,
    /// When it was committed, on the caller's wall clock in Unix ms.
    pub received_at: u64,
}

/// What one inbound commit gives the caller: a message, or a card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inbound {
    /// A text message.
    Message(Received),
    /// A contact card.
    Card(ReceivedCard),
}

/// Something the caller should re-render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientEvent {
    /// A pending row's status changed.
    Outbound(OutboundUpdate),
    /// The session's state changed.
    Session(SessionState),
    /// Connectivity changed.
    Connectivity(Connectivity),
    /// A peer's connection ended.
    PeerDisconnected {
        /// The peer.
        peer: TransportIdentity,
    },
    /// The path to a peer this session has a route to: changed, or said
    /// when the route began or the peer returned after a disconnection.
    /// The route indicator's, never a message (`human-client-ui.md` §7).
    /// Its newest value only, per peer; one queued before the same peer's
    /// [`ClientEvent::PeerDisconnected`] is dropped by it.
    PeerPath {
        /// The peer.
        peer: TransportIdentity,
        /// The path now.
        path: PeerPath,
    },
    /// Messages were committed as unread but will never come out of
    /// `drain`: a session the facade closed held more than the hand-over
    /// queue's cap. They are in the store; re-list `unread_inbound` to
    /// show them (agreed amendment A5).
    UnreadInStore {
        /// How many, cumulative since the facade started.
        not_handed_over: u64,
    },
}

/// Counts of what was discarded, for a diagnostics view. Counts only:
/// no payload, no identifier (`observability.md`,
/// `human_inbound_malformed_total{reason}`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Diagnostics {
    /// Inbound with no human-chat media type, or one this build does not
    /// read.
    pub malformed_unknown_media_type: u64,
    /// Inbound whose bytes would not decode: a failed `ce` decode, not
    /// UTF-8, or past the decoded ceiling.
    pub malformed_undecodable: u64,
    /// Inbound that decoded and is not a valid envelope.
    pub malformed_invalid_envelope: u64,
    /// Inbound taken from the binding and lost because the store could
    /// not hold it: the bounded handoff window `STATE.md` names.
    pub dropped_unstored: u64,
    /// Reads of a pending row a retry was about to send that failed: that
    /// row's conversation was skipped that time, and is counted rather
    /// than stalling silently.
    pub pending_unreadable: u64,
    /// Committed inbound past the hand-over queue's cap: unread in the
    /// store, shown from there rather than from `drain`.
    pub held_overflow: u64,
    /// Contact cards discarded as malformed: any fault of HUMAN-CHAT.md
    /// §Contact card, a signature that does not verify included.
    pub malformed_card: u64,
    /// Direct inbound from a peer's 65th distinct source endpoint,
    /// discarded unstored (HUMAN-CHAT.md's malformed rule,
    /// `human_inbound_malformed_total{reason="endpoint_bound"}`).
    pub malformed_endpoint_bound: u64,
    /// Contact cards received over broadcast: ignored, never shown, since
    /// broadcast is not the channel a card is sent on (ADR-0059 decision 2).
    pub card_over_broadcast: u64,
}

/// The trust of the identity the client speaks as, as the daemon holds
/// it now (`human-client-ui.md` §8): that identity's own set, the peers
/// BOTH its members hold -- who may reach it and whom it may address
/// (`LOCAL-IPC.md`, the endpoint dimension; ADR-0067 decision 6) -- and
/// never the operator's list. Every peer not listed is denied to that
/// identity; a peer one member alone holds is not listed. A change made
/// in the settings lasts until it is changed again (ADR-0028 A
/// 2026-11-22: the daemon keeps it in its endpoint overlay).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustList {
    /// This profile's own node identity, never a peer to trust: the
    /// identity's set carries none, so it is the one the last session or
    /// status read of any identity of this node learned (they share one
    /// node, so one `PeerId`); `None` before any did.
    pub local_peer: Option<TransportIdentity>,
    /// The allowed remote peers, in the daemon's order.
    pub allowed: Vec<TrustRow>,
}

impl TrustList {
    /// Whether `peer` is allowed.
    #[must_use]
    pub fn allows(&self, peer: &TransportIdentity) -> bool {
        self.allowed.iter().any(|row| &row.peer == peer)
    }

    /// The allowed peers, in the daemon's order.
    pub fn peers(&self) -> impl Iterator<Item = &TransportIdentity> {
        self.allowed.iter().map(|row| &row.peer)
    }
}

/// One allowed peer. Whether it survives a restart is not carried: over
/// IPC 3.0 `ipc-client` refuses a row that is not persisted, so every row
/// the desktop client reads is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustRow {
    /// The peer.
    pub peer: TransportIdentity,
    /// Where the row comes from, as the daemon's row says it: kept as
    /// data and shown by no view, since an identity's own set is every
    /// row administered, the seeded ones included, and carries no origin
    /// of them (`LOCAL-IPC.md`; design/2026-11-04-identities.md §16 Q5).
    pub origin: TrustOrigin,
}

impl TrustRow {
    /// A row from the profile's configuration.
    #[must_use]
    pub const fn configured(peer: TransportIdentity) -> Self {
        Self {
            peer,
            origin: TrustOrigin::Configured,
        }
    }

    /// A row added in the settings.
    #[must_use]
    pub const fn added_here(peer: TransportIdentity) -> Self {
        Self {
            peer,
            origin: TrustOrigin::AddedHere,
        }
    }
}

/// Where an allowed peer comes from. A peer both configured and added is
/// `Configured`: the daemon drops the added entry when it loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrustOrigin {
    /// The profile's configuration lists it.
    Configured,
    /// Added in the trust settings.
    AddedHere,
}

/// Why reading or changing trust failed. A class, for a settings view;
/// the raw code is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrustProblem {
    /// The daemon cannot be reached, or is stopping.
    Unavailable,
    /// This client may not administer trust on this daemon.
    NotPermitted,
    /// The daemon refused the change: this profile's own identity, a new
    /// peer past the allowlist's ceiling, or a write that would put the
    /// identities' sets past their row bound.
    Refused,
    /// The daemon and this client do not speak a common version of what
    /// trust needs: a mixed install, where the daemon is not the app's own
    /// release (older, below IPC 3.0, or of another major). Bringing both
    /// to one release is what helps.
    Incompatible,
    /// Anything else -- an identity no entry of the daemon holds, or an
    /// answer that is not one direction of one identity's set.
    Internal,
}

/// Why a trust change's answer is not the allowlist after it: whether the
/// change was made is what a person must be told truly, and the transport
/// says it only for some failures (`TRANSPORT.md` §Error model, dispatch
/// state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrustSetFailure {
    /// Not made: refused, or never sent.
    NotMade(TrustProblem),
    /// May have been made: the request may have reached the daemon before
    /// the failure, which does not say whether it took effect.
    Unconfirmed(TrustProblem),
    /// Made, and the allowlist could not be read back after it.
    MadeNotReadBack(TrustProblem),
    /// Not made: a later admin connection's change of the same peer for
    /// the same identity stands, and the list is that change's -- read it
    /// again to show it (IPC 2.10, `superseded`; LOCAL-IPC.md).
    Superseded,
}

/// The addresses this device holds for reaching peers (ADR-0062): the
/// configuration's entries first, then those added here, each in the
/// order the runtime holds them. An address grants no trust; whether a
/// peer is trusted is the [`TrustList`]'s to say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressList {
    /// Every address, at most the runtime's bound of them.
    pub addresses: Vec<PeerAddress>,
}

impl AddressList {
    /// Whether the list holds nothing: half of ADR-0062 decision 8's
    /// no-reach condition.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.addresses.is_empty()
    }
}

/// One address, as the runtime listed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerAddress {
    /// A `multiaddr-with-peer-id`, as the runtime holds it.
    pub address: String,
    /// The peer it reaches: its last `/p2p/` component, the destination
    /// of a circuit route. `None` only for an address whose last
    /// component is not a canonical `PeerId`, which the runtime's grammar
    /// does not admit.
    pub peer: Option<TransportIdentity>,
    /// Where it comes from.
    pub origin: AddressOrigin,
    /// Whether this device dials it once its peer is trusted: `false`
    /// exactly when the configuration turns the list off.
    pub dialled: bool,
}

impl PeerAddress {
    /// The peer `address` reaches: its last `/p2p/` component, which for
    /// a circuit route is the destination and not the relay. Read, never
    /// judged: the runtime's grammar is the judge, so a string it would
    /// refuse may still name a peer here.
    #[must_use]
    pub fn peer_of(address: &str) -> Option<TransportIdentity> {
        let (_, peer) = address.rsplit_once("/p2p/")?;
        TransportIdentity::parse(peer).ok()
    }
}

/// Where an address comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddressOrigin {
    /// The device's configuration: the operator's, not removable here.
    Configured,
    /// Added here.
    AddedHere,
}

/// What an add or a removal did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressOutcome {
    /// Added: in force, and dialled once `peer` is trusted.
    Added {
        /// The peer the address reaches.
        peer: Option<TransportIdentity>,
    },
    /// Removed: dialled no more.
    Removed,
    /// Nothing to do: the address was already there, or was not.
    Unchanged,
    /// Refused by name; nothing was written.
    Refused(AddressRefused),
    /// Several lines added as one, all or none (IPC 2.9's
    /// `admin.peers.add_addresses`): one row per line sent, in its order,
    /// at least one of them added. Every line already there is
    /// [`Self::Unchanged`].
    AddedLines(Vec<LineAdded>),
    /// An add of several lines refused for one of them, by name; nothing
    /// was written.
    RefusedLine {
        /// Why.
        why: AddressRefused,
        /// The line refused: its 0-based position among the lines sent.
        line: usize,
    },
}

/// One line of an add of several, as the runtime answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineAdded {
    /// Whether the line is new: `false` for one already there, or
    /// repeated earlier in the same add, which cost nothing.
    pub added: bool,
    /// The peer the line reaches, as [`PeerAddress::peer_of`] reads it.
    pub peer: Option<TransportIdentity>,
}

/// Why the runtime refused an address change, by its rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddressRefused {
    /// Not an InterWeave address (the grammar).
    Grammar,
    /// A class no other device can reach (ADR-0052 rule 2's floor).
    SpecialUse,
    /// The list is at its bound.
    Bound,
    /// The configuration turns the list off: an add only.
    ListOff,
    /// The configuration's own entry: a removal only.
    Configured,
    /// The address names this node's own `PeerId`: an add only, from IPC
    /// 2.9 (`own_peer`); below it the runtime answers the grammar. The
    /// client refuses such a line itself before sending (add-a-peer §5.3).
    OwnPeer,
    /// Not made: a later admin connection's change of the same address
    /// stands (IPC 2.10, `superseded`; LOCAL-IPC.md).
    Superseded,
}

/// An address change's answer: what it did, and the list read back
/// after it, which is what the runtime holds and not what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressAnswer {
    /// What the change did: known whenever the runtime answered, so a
    /// failed read-back never hides it.
    pub outcome: AddressOutcome,
    /// The list afterwards, or why it could not be read back: then the
    /// list on show may not include the change, and is read again.
    pub list: Result<AddressList, AddressProblem>,
}

/// Why reading or changing the addresses failed: a class, for the view;
/// the raw code is not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddressProblem {
    /// The runtime cannot be reached, or is stopping.
    Unavailable,
    /// This client may not administer the addresses here.
    NotPermitted,
    /// The runtime predates the addresses' methods (a mixed install).
    Incompatible,
    /// Anything else, a failed write of the list included.
    Internal,
}

/// Why an address change has no answer, kept apart as
/// [`TrustSetFailure`] keeps them: whether the change was made is what a
/// person must be told truly. A change the runtime answered is an
/// [`AddressAnswer`], its list read back or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AddressChangeFailure {
    /// Not made: never sent, or failed with nothing written.
    NotMade(AddressProblem),
    /// May have been made: the request may have reached the runtime
    /// before the failure.
    Unconfirmed(AddressProblem),
}

/// This device's own addresses, for the show screen (ADR-0062 decision 4,
/// `admin.peers.own_addresses`): chosen, ordered and floored by the
/// runtime, so the client draws them in this order and filters nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowAddresses {
    /// This device's `PeerId`, the one every address ends in.
    pub peer: TransportIdentity,
    /// Each address as another device's add takes it; empty when this
    /// device has none another device can reach.
    pub addresses: Vec<String>,
    /// Whether the runtime dropped addresses past its bound.
    pub truncated: bool,
}
