// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The binding surface (`contracts/LOCAL-CLIENT.md` §2, §5, §7): what a
//! platform binding offers a local application and its local control
//! code, in neutral types.
//!
//! One surface for every binding. The in-process one (Stage 12, the
//! Android embedded adapter's core) and the desktop IPC one (Stage 13)
//! implement the same traits -- two for the data plane, two for
//! administration (plan §16 (2)) -- and `tests/local-client-conformance`
//! runs one suite against each, which is what LOCAL-CLIENT.md §7 means by
//! "shared conformance tests".
//!
//! No backend type crosses: the received events are this crate's, and a
//! direct send names a destination and never a source -- the source is
//! the session's lease (§2: "No application API accepts a caller-supplied
//! source endpoint"), so the trait has no parameter to supply one.

use std::collections::BTreeSet;
use std::future::Future;
use std::time::Duration;

use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, ConnectivitySummary, DirectDestination, EndpointDirectoryV1,
    EndpointId, Health, MessageId, Payload, TransportError, TransportIdentity,
};

use crate::{
    AdminCapability, DataCapability, Generation, LocalAdminPort, LocalDataSession,
    LocalSessionEvent, MAX_CLIENT_KIND_CHARS, MAX_GRANTED_CAPABILITIES, SessionError,
};

/// What a local application asks for when it opens a session.
///
/// The runtime decides the rest -- the session id, the lease's epoch, the
/// event queue's bound -- so none of those is a field here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRequest {
    client_kind: String,
    endpoint: Option<EndpointId>,
    capabilities: BTreeSet<DataCapability>,
}

impl SessionRequest {
    /// A request for a session, direct-capable when `endpoint` names the
    /// configured endpoint to lease.
    ///
    /// # Errors
    /// [`SessionError`] for an out-of-range client kind or more than
    /// [`MAX_GRANTED_CAPABILITIES`] -- the bounds [`LocalDataSession::new`]
    /// enforces, refused here before anything is claimed.
    pub fn new(
        client_kind: impl Into<String>,
        endpoint: Option<EndpointId>,
        capabilities: impl IntoIterator<Item = DataCapability>,
    ) -> Result<Self, SessionError> {
        let client_kind = client_kind.into();
        let chars = client_kind.chars().count();
        if chars == 0 || chars > MAX_CLIENT_KIND_CHARS {
            return Err(SessionError::InvalidClientKind { got: chars });
        }
        let capabilities: BTreeSet<_> = capabilities.into_iter().collect();
        if capabilities.len() > MAX_GRANTED_CAPABILITIES {
            return Err(SessionError::TooManyCapabilities {
                got: capabilities.len(),
            });
        }
        Ok(Self {
            client_kind,
            endpoint,
            capabilities,
        })
    }

    /// The local label, a hygiene label and never authority.
    #[must_use]
    pub fn client_kind(&self) -> &str {
        &self.client_kind
    }

    /// The configured endpoint to lease, if any.
    #[must_use]
    pub const fn endpoint(&self) -> Option<&EndpointId> {
        self.endpoint.as_ref()
    }

    /// The capabilities asked for.
    #[must_use]
    pub const fn capabilities(&self) -> &BTreeSet<DataCapability> {
        &self.capabilities
    }
}

/// A direct message admitted to this session's endpoint queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedDirect {
    /// The authenticated remote peer: Noise proved it.
    pub source_peer: TransportIdentity,
    /// The endpoint the remote says produced it. PEER-ASSERTED metadata,
    /// never authorization (ADR-0030).
    pub source_endpoint: EndpointId,
    /// The local endpoint it resolved to.
    pub destination_endpoint: EndpointId,
    /// The sender's idempotency key.
    pub message_id: MessageId,
    /// The application bytes and their advisory media type.
    pub payload: Payload,
    /// Local receipt time, taken at admission, in Unix-epoch milliseconds.
    pub received_at_ms: u64,
}

/// A broadcast admitted to this session's queue on a joined channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedBroadcast {
    /// The authenticated original publisher: the signature proved it.
    pub source_peer: TransportIdentity,
    /// The channel it arrived on, from the topic rather than the envelope.
    pub channel: ChannelId,
    /// The publisher's application identity for this message.
    pub message_id: MessageId,
    /// The application bytes and their advisory media type.
    pub payload: Payload,
    /// Local admission time, in Unix-epoch milliseconds.
    pub received_at_ms: u64,
}

/// One event delivered to exactly one session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    /// A direct message for this session's leased endpoint.
    Direct(ReceivedDirect),
    /// A broadcast on a channel this session joined.
    Broadcast(ReceivedBroadcast),
    /// A session-scoped notice (lease revoked, the runtime's state, peer
    /// disconnected).
    Local(LocalSessionEvent),
}

/// A platform binding: opens data-plane sessions.
pub trait DataSessionBinding {
    /// The session this binding opens.
    type Session: DataSessionPort;

    /// Open a session, claiming the requested endpoint's lease if one is
    /// named. A refused claim opens nothing.
    ///
    /// # Errors
    /// The lease refusal mapped as `ENDPOINTS.md` says
    /// (`EndpointUnknown`, `EndpointDisabled`, `EndpointClientKindDenied`,
    /// `EndpointInUse`), or `BackendUnavailable` once the runtime has stopped.
    fn open(
        &self,
        request: SessionRequest,
    ) -> impl Future<Output = Result<Self::Session, TransportError>> + Send;
}

/// The broadcasts one data session lost, since it opened
/// (`session.losses`, IPC 2.11).
///
/// Both counts are monotonic for the session's life, and neither counts
/// what the mesh dropped before admission (GossipSub validation, mesh,
/// the backend's queue) or a conflicting body, so zero means none
/// counted, never none lost. They promise different things: an
/// overflowed broadcast was admitted and its dedup entry recorded, so
/// within the dedup window a republish of the same id is a duplicate and
/// `queue_overflow` is a lower bound on broadcasts lost; a refused
/// broadcast has no dedup entry, so a republish may still arrive and
/// each refused copy counts -- `ingress_refused` is a signal, not a
/// count of distinct losses. No peer and no channel is named.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionLosses {
    /// Copies this session's own queue dropped (its oldest, to take a
    /// newer one) or could not queue.
    pub queue_overflow: u64,
    /// Copies the ingress gate refused -- over the publisher's rate or
    /// the profile's shared ingress rate, or while draining -- on a
    /// channel this session held at the time; a
    /// republish of a refused id may still be delivered.
    pub ingress_refused: u64,
}

/// One open data-plane session.
///
/// There is no method that yields administrative authority, and no
/// parameter through which a caller could name a source endpoint.
pub trait DataSessionPort {
    /// The session's immutable creation context.
    fn session(&self) -> &LocalDataSession;

    /// Take this session's join reference on `channel`.
    ///
    /// # Errors
    /// `CapabilityDenied` without `commands`, or the runtime's refusal.
    fn join(&self, channel: ChannelId) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Release this session's join reference on `channel`; idempotent.
    ///
    /// # Errors
    /// `CapabilityDenied` without `commands`, or `BackendUnavailable`.
    fn leave(&self, channel: ChannelId) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Publish on a channel this session joined. Success is local
    /// acceptance only (`PUBSUB.md`).
    ///
    /// # Errors
    /// `CapabilityDenied`, `ChannelNotJoined`, or the runtime's refusal.
    fn broadcast(
        &self,
        channel: ChannelId,
        message: BroadcastMessageV1,
    ) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Send one direct message from this session's lease. Returns the
    /// remote endpoint that accepted it (`AcceptedV2`: bounded remote
    /// queue admission, not processing).
    ///
    /// # Errors
    /// `EndpointNotRegistered` without a lease, `CapabilityDenied`
    /// without `commands`, or the exchange's own outcome.
    fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> impl Future<Output = Result<EndpointId, TransportError>> + Send;

    /// Take what waits for this session: the session notices first, then
    /// the direct messages, then the broadcasts, each group oldest first.
    /// Grouped, not interleaved: the three come from separate bounded
    /// queues. A direct message and a broadcast carry their own receipt
    /// time for a caller that wants one order; a session notice carries
    /// none, and precedes both because it changes how they are read.
    ///
    /// At most `max` are taken, in that order, and the rest stay with the
    /// binding for the next call, still under their queues' bounds: a
    /// caller with room for `max` never holds more than it can pass on,
    /// so none is taken and then lost (architect-cto's ruling, relay seq
    /// 9709). `max == 0` takes nothing: on a live session it returns an
    /// empty list, and it answers the end as soon as the session has
    /// ended, whatever remains buffered; a positive `max` delivers the
    /// buffered events first, then the end (architect-cto's ruling
    /// 01a11be2; the conformance suite's
    /// `an_ended_session_delivers_what_waited_then_its_end`).
    ///
    /// # Errors
    /// `CapabilityDenied` without `events`, or `BackendUnavailable`.
    fn events(
        &self,
        max: usize,
    ) -> impl Future<Output = Result<Vec<SessionEvent>, TransportError>> + Send;

    /// Wait until something is owed to this session, without taking it:
    /// resolves once at least one event waits for [`events`](Self::events),
    /// or once the session has ended (the next `events` then answers how).
    /// A caller loops `ready` then `events` and never polls.
    ///
    /// Taking nothing, it moves nothing out of the queues' bounds and
    /// adds no delivery guarantee (`LOCAL-CLIENT.md`, A 2026-10-03; §7
    /// item 9).
    ///
    /// # Errors
    /// `CapabilityDenied` without `events`.
    fn ready(&self) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Ask `peer` which endpoints it advertises to this profile
    /// (`endpoints.query`). Advisory and peer-asserted (ADR-0031): a
    /// listed endpoint may still answer `no_route`, and a send needs no
    /// prior query. `ttl_ms` is what remains of the clamped freshness,
    /// counted from this answer.
    ///
    /// # Errors
    /// `CapabilityDenied` without `endpoints.query`, the query's own
    /// refusal, or `BackendUnavailable`.
    fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> impl Future<Output = Result<EndpointDirectoryV1, TransportError>> + Send;

    /// The broadcasts this session has lost since it opened: two
    /// monotonic counts, never falling while the session lives, the
    /// overflow a lower bound on losses and the refusals a signal
    /// ([`SessionLosses`]; `session.losses`, IPC 2.11).
    ///
    /// The default answers `ProtocolUnsupported`, never zeros: a binding
    /// that does not count must not report a count it did not make, and
    /// it is what an IPC connection below 2.11 answers. Every platform
    /// binding overrides it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `commands`, `ProtocolUnsupported` where
    /// the binding does not count, or `BackendUnavailable`.
    fn losses(&self) -> impl Future<Output = Result<SessionLosses, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// End the session: its lease is released and its joins dropped (§3:
    /// "session closure/revocation releases the lease immediately"), and
    /// what still waited for it is RETURNED -- the remainder, in the order
    /// [`events`](Self::events) takes it: session notices, then direct
    /// messages, then broadcasts, then path notices (`LOCAL-CLIENT.md`,
    /// A 2026-11-28).
    ///
    /// The lease's end and the taking of its endpoint queue are one step
    /// of the runtime: nothing is admitted to that queue after it, a
    /// sender after it is answered the coarse `no_route` of an unleased
    /// endpoint, and every message answered `AcceptedV2` before it is in
    /// the remainder or was already taken by `events`. The lease is free
    /// before this resolves. A broadcast is in the remainder as far as the
    /// session's queue held it when the close took it: one arriving after
    /// carries no acceptance and is not handed over. A session without
    /// `events` is handed nothing, since it could never read it.
    ///
    /// Over a connection (IPC) the remainder is what the server writes
    /// after the client shuts its write half, read until the server ends
    /// the stream. The server ends it within its hand-over's bounds -- its
    /// shutdown grace from the client's end of stream (the daemon's is
    /// 5 s, not configurable), then at most its writer's one-second flush
    /// -- and a client waits longer than that before it gives up. A clean
    /// end of stream says the remainder is complete; a hand-over its
    /// bounds cut short ends with `close{Timeout}` instead, one whose
    /// session close failed on the server ends with `close` carrying that
    /// failure's code after what that close had been handed, and what the
    /// client did not read the server counts as dropped
    /// (`LOCAL-IPC.md` §Disconnect/reconnect). A session dropped without
    /// `close` is handed nothing.
    ///
    /// # Errors
    /// A [`CloseError`], whose `remainder` is every event this close had
    /// already been handed when it failed -- so an error never drops one
    /// (over IPC `ipc-client`'s `a_close_ended_another_way_carries_what_it_read`,
    /// `a_close_that_times_out_carries_what_it_read` and
    /// `closing_an_ended_connection_hands_back_its_buffer`; in process the
    /// close fails only before it has taken anything) -- and whose `code` is: `BackendUnavailable` once the runtime has
    /// stopped. A binding over a connection (IPC) answers with the code
    /// the connection ended with when it had already ended or when the
    /// server ended it some other way (`ShuttingDown` for a stop racing
    /// the close, after the stop's own hand-over; `BackendUnavailable`
    /// when the server's own close of the session failed, the runtime
    /// gone, as in process), `Timeout` when the
    /// server's hand-over was cut short by its bounds, and `Timeout` when
    /// the server did not end the stream in time.
    fn close(self) -> impl Future<Output = Result<Vec<SessionEvent>, CloseError>> + Send;
}

/// A [`DataSessionPort::close`] that failed, with what it had already
/// been handed: an error never drops an event the closer received.
///
/// There is deliberately no `From<CloseError> for TransportError`: a `?`
/// that converted would drop `remainder` without a word, which is the
/// loss this type exists to make visible. A caller that wants the code
/// alone takes `.code`, and so says it discards the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseError {
    /// Why the close failed (the codes [`DataSessionPort::close`] names).
    pub code: TransportError,
    /// What the close had been handed before it failed, in the order
    /// [`DataSessionPort::events`] takes it: possibly part of the
    /// remainder, possibly none of it.
    pub remainder: Vec<SessionEvent>,
}

impl CloseError {
    /// A close that failed `code` having been handed nothing.
    #[must_use]
    pub const fn empty(code: TransportError) -> Self {
        Self {
            code,
            remainder: Vec::new(),
        }
    }
}

impl core::fmt::Display for CloseError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "the close failed with {:?}, {} event(s) received",
            self.code,
            self.remainder.len()
        )
    }
}

impl core::error::Error for CloseError {}

/// One live lease, as administration sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaseRecord {
    /// The leased endpoint.
    pub endpoint: EndpointId,
    /// The lease's epoch: the value a revocation notice names.
    pub epoch: Generation,
    /// The label the holder claimed under: hygiene, never authority
    /// (ADR-0037).
    pub client_kind: String,
    /// The holding session's opaque id, for correlating with the binding's
    /// own session records: BINDING-LOCAL (`LOCAL-CLIENT.md`, A
    /// 2026-09-30). The in-process binding knows it; over IPC it never
    /// crosses the wire and is `None`. Across bindings a grant is named by
    /// its `epoch`. A string, not a [`Generation`]: a generation's bounds
    /// are for values that cross a wire opaque to the other side, and this
    /// one never does (architect-cto, relay seq 9772).
    pub session_id: Option<String>,
}

/// One configured endpoint and its runtime state
/// (`ipc/endpoint-list.schema.json`'s row).
///
/// `enabled` and `default` are the effective state: `config.yaml` with
/// the endpoint overlay composed over it (ADR-0028 A 2026-10-11).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one member per flag of the endpoint-list row the schema fixes"
)]
pub struct EndpointAdminView {
    /// The endpoint.
    pub endpoint: EndpointId,
    /// Whether it accepts traffic and may be claimed.
    pub enabled: bool,
    /// Whether it receives directed sends that name no endpoint.
    pub default: bool,
    /// The row's `enabled` and `default` survive a restart: what an
    /// administrator set is kept by the endpoint overlay. False only
    /// where the runtime keeps no overlay, which no production binding
    /// is (a test construction), and on a row read over IPC below 2.5,
    /// whose row says nothing else.
    pub persisted: bool,
    /// Its live lease, if one is held.
    pub lease: Option<LeaseRecord>,
    /// The entry's local alias (`ENDPOINTS.md`: a peer is sent the id,
    /// not the alias); `None` for an authored entry that has none (IPC
    /// 3.0).
    pub alias: Option<String>,
    /// Whether `config.yaml` authored the entry or the administrative add
    /// did: what `admin.endpoints.remove` accepts (IPC 3.0).
    pub source: EndpointSource,
    /// The effective `advertise` (IPC 3.0).
    pub advertise: bool,
}

/// Where a configured endpoint comes from (`endpoint-list`'s `source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum EndpointSource {
    /// A `config.yaml` entry.
    #[default]
    Authored,
    /// Added over `admin.endpoints.add` and kept in the endpoint overlay.
    Added,
}

impl EndpointSource {
    /// Both, in the wire's order.
    pub const ALL: [Self; 2] = [Self::Authored, Self::Added];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authored => "authored",
            Self::Added => "added",
        }
    }
}

/// Why an `admin.endpoints.add` was refused, in the order the runtime
/// checks them (`LOCAL-IPC.md` §The endpoint set's methods).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointAddRefusal {
    /// The `key` value is not `<EndpointId>.key`.
    IdNotDerived,
    /// The alias is outside the alias grammar.
    AliasInvalid,
    /// The key file is absent or unreadable.
    KeyMissing,
    /// The key file's header derives another id than its name's stem, or
    /// names an id its own key does not derive.
    KeyMismatch,
    /// Another entry holds the id.
    Exists,
    /// Another entry holds the alias.
    AliasTaken,
    /// Sixty-four endpoints are configured.
    Bound,
}

impl EndpointAddRefusal {
    /// Every reason, in the order they are checked.
    /// `every_endpoint_refusal_is_in_all` keeps it whole.
    pub const ALL: [Self; 7] = [
        Self::IdNotDerived,
        Self::AliasInvalid,
        Self::KeyMissing,
        Self::KeyMismatch,
        Self::Exists,
        Self::AliasTaken,
        Self::Bound,
    ];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IdNotDerived => "id_not_derived",
            Self::AliasInvalid => "alias_invalid",
            Self::KeyMissing => "key_missing",
            Self::KeyMismatch => "key_mismatch",
            Self::Exists => "exists",
            Self::AliasTaken => "alias_taken",
            Self::Bound => "bound",
        }
    }
}

/// What an `admin.endpoints.add` did (`endpoint-add-result`). A refusal is
/// an answer, not an error.
#[must_use = "a refused add created no endpoint"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointAddChange {
    /// The endpoint is registered and leasable, its two sets empty.
    Added(EndpointId),
    /// The overlay already holds it with the same alias and kinds:
    /// nothing written.
    Unchanged(EndpointId),
    /// Refused, nothing written.
    Refused {
        /// Why.
        reason: EndpointAddRefusal,
        /// For a log.
        detail: String,
    },
}

/// Why an `admin.endpoints.remove` was refused, in the order checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointRemoveRefusal {
    /// A `config.yaml` entry: turned off, never removed.
    Authored,
    /// The default endpoint: the client moves the default first.
    Default,
}

impl EndpointRemoveRefusal {
    /// Every reason, in the order they are checked.
    pub const ALL: [Self; 2] = [Self::Authored, Self::Default];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authored => "authored",
            Self::Default => "default",
        }
    }
}

/// What an `admin.endpoints.remove` did (`endpoint-remove-result`).
#[must_use = "a refused remove removed nothing"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointRemoveChange {
    /// Removed; the epoch of the lease it revoked, when one was live.
    Removed {
        /// The revoked lease's epoch.
        revoked_epoch: Option<Generation>,
    },
    /// Refused, nothing written.
    Refused {
        /// Why.
        reason: EndpointRemoveRefusal,
        /// For a log.
        detail: String,
    },
}

/// Why an `admin.endpoints.set_alias` was refused, in the order checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasRefusal {
    /// An authored entry, whose alias is `config.yaml`'s.
    Authored,
    /// Outside the alias grammar.
    AliasInvalid,
    /// Another entry holds the alias.
    AliasTaken,
}

impl AliasRefusal {
    /// Every reason, in the order they are checked.
    pub const ALL: [Self; 3] = [Self::Authored, Self::AliasInvalid, Self::AliasTaken];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authored => "authored",
            Self::AliasInvalid => "alias_invalid",
            Self::AliasTaken => "alias_taken",
        }
    }
}

/// What an `admin.endpoints.set_alias` did (`set-alias-result`).
#[must_use = "a refused rename changed nothing"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasChange {
    /// The added entry carries the new alias.
    Renamed,
    /// It already had it: nothing written.
    Unchanged,
    /// Refused, nothing written.
    Refused {
        /// Why.
        reason: AliasRefusal,
        /// For a log.
        detail: String,
    },
}

/// The profile's peer trust policy as it stands (`ipc/trust-list`): the
/// allowed remote peers and this profile's own identity.
///
/// Deny-by-default is the policy's shape, not a setting, so there is no
/// default here to report; and no per-peer decision, which is a local
/// diagnostic (ADR-0032). What `admin.trust.set` changed is kept in the
/// state directory's trust overlay and survives a restart (ADR-0028 A
/// 2026-10-07); each row says where it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustAdminView {
    /// This profile's identity, which is never a remote to trust; `None`
    /// for a policy that was never bound to one.
    pub local_peer: Option<TransportIdentity>,
    /// The allowlisted remote peers, in order; every other peer is denied.
    pub allowed: Vec<TrustedPeer>,
}

impl TrustAdminView {
    /// The allowlisted peers' identities, in the rows' order.
    pub fn peers(&self) -> impl ExactSizeIterator<Item = &TransportIdentity> {
        self.allowed.iter().map(|row| &row.peer)
    }
}

/// One allowlisted peer (`ipc/trust-list`'s row): the peer, whether the
/// row survives a restart, and where it comes from. Ordered by peer.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrustedPeer {
    /// The allowed peer.
    pub peer: TransportIdentity,
    /// The row survives a restart: configured rows by `config.yaml`,
    /// administered rows by the trust overlay. False only where the
    /// runtime keeps no overlay, which no production binding is (a test
    /// construction, `LOCAL-CLIENT.md` §7 item 11).
    pub persisted: bool,
    /// Where the row comes from.
    pub source: TrustSource,
}

/// Where an allowlisted peer comes from (ADR-0028 A 2026-10-07).
///
/// A peer is never both: an administered peer that `config.yaml` comes
/// to list is dropped from the overlay when it is next loaded, so it
/// reports `Configured` -- and revoking it adds it to the overlay's
/// revocations rather than removing an administered entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrustSource {
    /// `config.yaml`'s `trust.allowed_peers`, not revoked.
    Configured,
    /// Added over `admin.trust.set` and kept in the trust overlay.
    Administered,
}

/// What an `admin.trust.set` did (`trust-set-result`, IPC 2.10). A
/// refusal is an answer, not an error; MUST be used, since a caller that
/// discards it would show a refused set as made.
#[must_use = "a refused set changed nothing; a caller that ignores it shows it as made"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustChange {
    /// The policy is as asked: changed by the set, or already so.
    Set,
    /// Refused; nothing was written.
    Refused(TrustRefusal),
}

/// Why an `admin.trust.set` was refused, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustRefusal {
    /// The set came from an admin port opened before the one whose set
    /// for the same peer the runtime last applied: the later port's set
    /// stands (LOCAL-IPC.md §Cancellation mapping and request
    /// concurrency).
    Superseded,
}

impl TrustRefusal {
    /// Every reason; what a decoder matches a name against.
    /// `every_trust_refusal_is_in_all` keeps it whole.
    pub const ALL: [Self; 1] = [Self::Superseded];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Superseded => "superseded",
        }
    }
}

/// One direction of an endpoint's trust (`admin.trust.list`'s
/// `direction`, IPC 3.0, ADR-0067 decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrustDirection {
    /// Who may reach the endpoint.
    Inbound,
    /// Whom the endpoint may address.
    Outbound,
}

impl TrustDirection {
    /// Both directions, in the wire's order.
    pub const ALL: [Self; 2] = [Self::Inbound, Self::Outbound];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inbound => "inbound",
            Self::Outbound => "outbound",
        }
    }
}

/// Which of the three an endpoint's effective set is (`trust-list`'s
/// `set` member, ADR-0067 decision 6): its own, in the endpoint overlay;
/// an authored `static_subset` narrowing the operator's list; or the
/// operator's list it inherits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointSetKind {
    /// The endpoint's own set: every row `administered`, persisted.
    Own,
    /// An authored `static_subset`: every row `configured`.
    Authored,
    /// The operator's list, its rows with their own sources.
    Inherited,
}

impl EndpointSetKind {
    /// Every kind; what a decoder matches a name against.
    pub const ALL: [Self; 3] = [Self::Own, Self::Authored, Self::Inherited];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Authored => "authored",
            Self::Inherited => "inherited",
        }
    }
}

/// One direction of one endpoint's effective set, as `admin.trust.list
/// {endpoint, direction}` answers it. Carries no `local_peer`: the
/// endpoint answer has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointTrustView {
    /// Which set this is.
    pub set: EndpointSetKind,
    /// The peers it admits, in order.
    pub allowed: Vec<TrustedPeer>,
}

/// What an `admin.trust.seed` did (`trust-seed-result`, IPC 3.0).
#[must_use = "a seed on a present set wrote nothing"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustSeed {
    /// The endpoint had no own set; it now holds a copy of what it
    /// admitted, per direction.
    Seeded,
    /// The endpoint already had an own set, an empty one included;
    /// nothing was written.
    Present,
}

impl TrustSeed {
    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Seeded => "seeded",
            Self::Present => "present",
        }
    }
}

/// How the last dial to, or connection with, a peer ended
/// (`CONNECTIVITY.md` §19's `last_outcome`): a bounded class, never an
/// address. Every refusal folds to `Denied`; the connectivity log line
/// names the finer class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerOutcome {
    /// A connection to it came up.
    Connected,
    /// A dial to it failed in the network.
    DialFailed,
    /// An address answered with another identity.
    IdentityMismatch,
    /// The dial gate, or this node's own handler, refused the dial.
    Denied,
}

impl PeerOutcome {
    /// The class as the wire names it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::DialFailed => "dial_failed",
            Self::IdentityMismatch => "identity_mismatch",
            Self::Denied => "denied",
        }
    }
}

/// The dial gate's state for one allowlisted peer (`admin.peers.list`,
/// `CONNECTIVITY.md` §19): what the operator reads to answer "why can B
/// not reach A". Times are milliseconds since the Unix epoch. Never an
/// address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerGateView {
    /// The peer.
    pub peer: TransportIdentity,
    /// Whether any connection to it is open.
    pub connected: bool,
    /// The last moment a retained connection to it was open.
    pub last_seen: PeerLastSeen,
    /// Dials to it are refused until then.
    pub backoff_until: Option<u64>,
    /// Every known address of it is quarantined until then, the earliest
    /// release; absent while any is dialable (`CONNECTIVITY.md` §19).
    pub quarantined_until: Option<u64>,
    /// The latest hold among its circuit routes, whose relay was not
    /// reached (ADR-0011 A 2026-10-21); absent with none held. Apart from
    /// the quarantine, and set while another route is dialable.
    pub route_held_until: Option<u64>,
    /// How the last dial or connection ended; `None` until the first one
    /// since the runtime started.
    pub last_outcome: Option<PeerOutcome>,
}

/// When a peer was last seen, as the port reports it (`peer-list`
/// 1.2.0's `last_seen_ms`). Three states, kept apart because the two
/// without a time mean different things: a daemon that never saw the
/// peer, and one that does not say (#503 review F3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerLastSeen {
    /// The port does not report it: a daemon below IPC 2.12.
    Unreported,
    /// No retained connection to the peer since the runtime started,
    /// which keeps no record of it across a restart.
    Never,
    /// At this time, milliseconds since the Unix epoch: the reading's
    /// own while a connection is open, else when the last one closed.
    At(u64),
}

/// Where a bootstrap address comes from (ADR-0062,
/// `peers-address-list`'s `source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressSource {
    /// `config.yaml`'s static-bootstrap entries: the operator's, which the
    /// overlay cannot remove.
    Authored,
    /// Added through `admin.peers.add_address` or the embedded host's
    /// function, kept in the bootstrap-peers overlay.
    Added,
}

/// One bootstrap address the static-bootstrap provider holds or would
/// hold (`admin.peers.list_addresses`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootstrapAddress {
    /// A `multiaddr-with-peer-id` in the configuration's grammar.
    pub address: String,
    /// Authored or added.
    pub source: AddressSource,
    /// Whether the provider emits it: `false` exactly when the profile
    /// authors the static-bootstrap provider `enabled: false`.
    pub dialled: bool,
}

/// The most rows [`AdminPort::own_addresses`] answers: the
/// `peers-own-addresses` schema's bound, so one answer and no paging.
pub const MAX_OWN_ADDRESSES: usize = 64;

/// What one of this node's own addresses is (`peers-own-addresses`'s
/// `kind`), in the order the list carries them (ADR-0062 decision 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnAddressKind {
    /// Verified reachable by AutoNAT (ADR-0035).
    ConfirmedExternal,
    /// A circuit route through a reservation this node holds, listed
    /// only when no address is confirmed external.
    RelayCircuit,
    /// Bound on an interface the host still holds.
    Listen,
}

impl OwnAddressKind {
    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConfirmedExternal => "confirmed_external",
            Self::RelayCircuit => "relay_circuit",
            Self::Listen => "listen",
        }
    }
}

/// One of this node's own addresses: a `multiaddr-with-peer-id` in the
/// configuration's grammar, ending in this node's `/p2p/<peer>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnAddress {
    /// The address, as an add would take it.
    pub address: String,
    /// What it is.
    pub kind: OwnAddressKind,
}

/// This node's own addresses for the show screen
/// (`admin.peers.own_addresses`), selected and floored by the transport:
/// a client renders them in this order and filters nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnAddresses {
    /// This node's `PeerId`, the one every address ends in.
    pub peer: TransportIdentity,
    /// Confirmed external first, in confirmation order; then the circuit
    /// routes, only when there is none; then listen addresses in bind
    /// order. At most [`MAX_OWN_ADDRESSES`].
    pub addresses: Vec<OwnAddress>,
    /// Whether rows past the bound were dropped.
    pub truncated: bool,
}

/// Why an address change was refused, by name: the closed set
/// `peers-address-result`'s `refused` carries, so a client says why in its
/// own words without parsing a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressRefusal {
    /// Not a `multiaddr-with-peer-id` in the configuration's grammar.
    Grammar,
    /// An add of an address whose `PeerId` -- the node it reaches -- is
    /// this profile's own: a row nothing can dial (ADR-0062 decision 1).
    OwnPeer,
    /// A component in a class ADR-0052 rule 2 refuses.
    SpecialUse,
    /// Authored and added entries would pass 64.
    Bound,
    /// An add while the profile authors the provider `enabled: false`.
    ProviderDisabled,
    /// A removal of an entry `config.yaml` authors.
    Authored,
    /// A write every other rule admits, from an admin port opened before
    /// the one whose write for the same address the runtime last applied
    /// (LOCAL-IPC.md §Cancellation mapping and request concurrency): the
    /// later port's write stands. Checked last, so it names a write that
    /// would otherwise have taken effect; from minor 2.10.
    Superseded,
}

impl AddressRefusal {
    /// Every reason, in the order the methods check them; what a decoder
    /// matches a name against. `every_refusal_is_in_all` keeps it whole.
    pub const ALL: [Self; 7] = [
        Self::Grammar,
        Self::OwnPeer,
        Self::ProviderDisabled,
        Self::SpecialUse,
        Self::Bound,
        Self::Authored,
        Self::Superseded,
    ];

    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Grammar => "grammar",
            Self::OwnPeer => "own_peer",
            Self::SpecialUse => "special_use",
            Self::Bound => "bound",
            Self::ProviderDisabled => "provider_disabled",
            Self::Authored => "authored",
            Self::Superseded => "superseded",
        }
    }
}

/// What an add or a removal of a bootstrap address did
/// (`peers-address-result`). A refusal is an answer, not an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressChange {
    /// The address was added and is in force.
    Added,
    /// The address was removed and is dialled no more.
    Removed,
    /// An add of an address already present, or a removal of one the
    /// overlay does not hold.
    Unchanged,
    /// Refused; nothing was written.
    Refused {
        /// The rule, by name.
        reason: AddressRefusal,
        /// For a log, never parsed.
        detail: String,
    },
}

/// The most lines one [`AdminPort::add_bootstrap_addresses`] takes: the
/// QR's cut (ADR-0062 decision 4), the `peers-addresses-params` bound.
pub const MAX_ADDRESSES_PER_ADD: usize = 16;

/// What an all-or-none add did with one of its lines
/// (`peers-addresses-result`'s row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChange {
    /// Added and in force.
    Added,
    /// Already present, authored or added, or repeated earlier in the
    /// list; it cost nothing against the bound.
    Unchanged,
}

impl LineChange {
    /// The name the wire carries.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Unchanged => "unchanged",
        }
    }
}

/// What an all-or-none add of bootstrap addresses did
/// (`peers-addresses-result`). A refusal is an answer, not an error, and
/// refuses the whole list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressesChange {
    /// Every line is in force: one row per line, in the order given.
    Added(Vec<LineChange>),
    /// Refused; nothing was written.
    Refused {
        /// The rule, by name: never [`AddressRefusal::Authored`], which
        /// only a removal answers.
        reason: AddressRefusal,
        /// The 0-based position of the line refused; `None` exactly for
        /// [`AddressRefusal::ProviderDisabled`], which refuses the list
        /// whole.
        line: Option<usize>,
        /// For a log, never parsed.
        detail: String,
    },
}

/// The read-only administrative view (`admin.status`): the raw detail a
/// data session never sees (ADR-0036). A binding adds its own counters
/// -- connections, cross-domain refusals -- beside these, since only it
/// can count them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminStatus {
    /// The runtime's aggregate health.
    pub health: Health,
    /// This profile's identity.
    pub peer: TransportIdentity,
    /// The full connectivity summary.
    pub connectivity: ConnectivitySummary,
    /// Endpoints currently leased.
    pub active_leases: usize,
    /// The pre-authentication funnel's counters, when the binding's
    /// runtime has one to read.
    pub pre_auth: Option<PreAuthCounts>,
    /// The post-authentication ingress limiters' state, when the
    /// binding's runtime has them to read.
    pub ingress: Option<IngressCounts>,
    /// Broadcast copies the binding's session queues dropped or could not
    /// queue, every session's since the runtime started, the ended ones
    /// included: monotonic (`ipc.events_dropped_total`, `LOCAL-IPC.md`
    /// A 2026-11-04). `None` for a binding that keeps no such count,
    /// which is absent on the wire, never `0`.
    pub events_dropped: Option<u64>,
    /// Inbound broadcasts the binding's ingress gate refused (over the
    /// publisher's rate or the profile's shared ingress rate, or while
    /// draining), one per refused message, on
    /// any channel, joined or not, since the runtime started: monotonic
    /// (`ipc.events_refused_total`, IPC 2.13). A signal like a session's
    /// `ingress_refused`: a republished refused copy counts again. `None`
    /// for a binding that keeps no such count, or one read over a
    /// connection below 2.13, which is absent on the wire, never `0`.
    pub events_refused: Option<u64>,
    /// The relay server role's served addresses (`ipc/admin-status`
    /// 1.4.0's `relay_server`, ADR-0035's operator-declared relay
    /// address): `None` while the profile's relay server role is off,
    /// which is absent on the wire.
    pub relay_server: Option<RelayServerView>,
    /// The Kademlia driver's diagnostic block (`admin.status`'s
    /// `kademlia`, IPC 3.1; ADR-0009 A 2026-12-11): `None` while
    /// Kademlia is off. A binding that serializes it serves it only on a
    /// connection that negotiated 3.1 or later (the IPC binding's
    /// `the_kademlia_block_is_served_at_three_one_only`). Its
    /// `active_queries_by_class` is exact for commanded queries and a
    /// floor for the ones the library starts by itself.
    pub kademlia: Option<interweave_kademlia_control_api::KademliaStatus>,
}

/// The relay server's hop gate at one instant (`RELAY.md` §8): whether
/// it offers the hop protocol, and every direct address a reservation it
/// grants may carry. Addresses as text: this contract names no backend
/// type, and none of them is a peer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayServerView {
    /// Whether the hop protocol is offered now: some row of `served` is
    /// not withheld.
    pub hop_offered: bool,
    /// The verified addresses, then the declared ones not also verified,
    /// in declaration order.
    pub served: Vec<ServedAddress>,
}

/// One direct address of the relay server's served set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedAddress {
    /// The multiaddr, as text.
    pub address: String,
    /// Where the address came from.
    pub source: ServedSource,
    /// A declared address with fresh failure evidence of its own that is
    /// not verified: listed, and not served (ADR-0035 rule 4). Always
    /// `false` for a verified one.
    pub withheld: bool,
}

/// Where a served address came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServedSource {
    /// The operator's declaration, never verified-public evidence.
    Declared,
    /// AutoNAT-verified, the verdict's own.
    Verified,
}

/// The pre-authentication funnel at one instant (`resource-limits.md`
/// §pre-auth): what an unauthenticated party is holding of it. Counts
/// only -- never a source, which is a remote address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreAuthCounts {
    /// Sources with pre-authentication state accounted.
    pub tracked_sources: usize,
    /// Handshakes in flight.
    pub pending: usize,
}

/// The post-authentication ingress rate limiters at one instant
/// (`resource-limits.md`): how many authenticated peers each lane's
/// limiter holds state for. Counts only -- never a peer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IngressCounts {
    /// Peers the direct lane's limiter tracks.
    pub direct_tracked_peers: usize,
    /// Peers the broadcast lane's limiter tracks.
    pub broadcast_tracked_peers: usize,
}

/// A platform binding's administrative side: opens admin ports.
///
/// A separate trait from [`DataSessionBinding`], and a port is never built
/// from a session (`LOCAL-CLIENT.md` §5): the two authorities meet only in
/// the local control code that holds both bindings.
pub trait AdminBinding {
    /// The port this binding opens.
    type Admin: AdminPort;

    /// Open an admin port holding exactly `capabilities`. It never holds
    /// an endpoint lease.
    ///
    /// # Errors
    /// `CapabilityDenied` if the binding refuses a capability, or
    /// `BackendUnavailable` once the runtime has stopped.
    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Self::Admin, TransportError>> + Send;
}

/// One open administrative port.
///
/// No mutation is written to the profile. A trust change is kept in the
/// state directory's trust overlay (ADR-0028 A 2026-10-07), and an
/// endpoint's enabled state and the default in its endpoint overlay
/// (ADR-0028 A 2026-10-11); both survive a restart. Revoking a lease
/// is a session's matter and does not.
pub trait AdminPort {
    /// The port's identity and authorities.
    fn port(&self) -> &LocalAdminPort;

    /// The administrative status.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.status`, or `BackendUnavailable`.
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send;

    /// Every configured endpoint, in id order, with its live lease.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, or `BackendUnavailable`.
    fn leases(&self)
    -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send;

    /// End `endpoint`'s lease: its holder is told the epoch that ended,
    /// and what waited on its queue is discarded. Idempotent.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, or `BackendUnavailable`.
    fn revoke_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Enable or disable `endpoint`. Disabling revokes a live lease at once
    /// -- the holder told, as by [`AdminPort::revoke_endpoint`] -- and
    /// never rebinds it: the next claim is a client's own. Disabling the
    /// endpoint that receives omitted destinations clears that default,
    /// and enabling it again restores nothing. Returns the epoch disabling
    /// revoked, if one was live.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `EndpointUnknown` for
    /// an endpoint the profile does not configure, or `BackendUnavailable`.
    fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send;

    /// Set the endpoint that receives directed sends naming none, or
    /// clear it with `None`.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `EndpointUnknown` or
    /// `EndpointDisabled` for an endpoint that could not receive, or
    /// `BackendUnavailable`.
    fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Add an endpoint (`admin.endpoints.add`, IPC 3.0): `key` the name
    /// of the key file the client sealed under `endpoint-keys/`, `alias`
    /// and `allowed_client_kinds` the entry's. Checked in
    /// [`EndpointAddRefusal::ALL`]'s order; an accepted add is written to
    /// the endpoint overlay -- enabled, not advertised, its two own sets
    /// empty -- before it reaches the runtime and before the answer, and
    /// is leasable from the answer on. Not implemented by a port that
    /// predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `InvalidArgument` for
    /// a result the composed profile would refuse, `Internal` when the
    /// overlay could not be written (nothing changed),
    /// `ProtocolUnsupported`, or `BackendUnavailable`.
    fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        let _ = (key, alias, allowed_client_kinds);
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Remove an ADDED endpoint (`admin.endpoints.remove`, IPC 3.0):
    /// refused `authored`, then `default`; removed, its overlay members go
    /// in one write, a live lease is revoked, and a peer the removal took
    /// from the last set that held it is disconnected. Not implemented by
    /// a port that predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `EndpointUnknown` for
    /// an id no entry holds, `Internal` when the overlay could not be
    /// written or was left ahead of the runtime, `ProtocolUnsupported`, or
    /// `BackendUnavailable`.
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        let _ = endpoint;
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Set whether `endpoint` may appear in the directory
    /// (`admin.endpoints.set_advertise`, IPC 3.0), written to the overlay
    /// and in force in the directory's answers before the answer. Not
    /// implemented by a port that predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `EndpointUnknown`,
    /// `InvalidArgument` past `directory.max_advertised`, `Internal`,
    /// `ProtocolUnsupported`, or `BackendUnavailable`.
    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        let _ = (endpoint, advertise);
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Rename an ADDED endpoint's alias (`admin.endpoints.set_alias`, IPC
    /// 3.0): refused `authored`, `alias_invalid`, `alias_taken` in that
    /// order. Not implemented by a port that predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.endpoints`, `EndpointUnknown`,
    /// `Internal`, `ProtocolUnsupported`, or `BackendUnavailable`.
    fn set_endpoint_alias(
        &self,
        endpoint: EndpointId,
        alias: String,
    ) -> impl Future<Output = Result<AliasChange, TransportError>> + Send {
        let _ = (endpoint, alias);
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// The profile's peer trust policy.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.trust`, or `BackendUnavailable`.
    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send;

    /// The dial gate's state for each allowlisted peer, one row each
    /// (`admin.peers.list`, IPC 2.2, under `admin.status`).
    ///
    /// Answered `ProtocolUnsupported` by a port that does not serve the
    /// 2.2 read -- which is what the method is for a daemon that does
    /// not speak it -- unless the port implements it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.status`, `ProtocolUnsupported`,
    /// or `BackendUnavailable`.
    fn peers(&self) -> impl Future<Output = Result<Vec<PeerGateView>, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Add `address` to the profile's bootstrap addresses (ADR-0062,
    /// `admin.peers.add_address`): checked in [`AddressRefusal::ALL`]'s
    /// order, the configuration's grammar, then this node's own `PeerId`
    /// (`own_peer`), then an authored `enabled: false` provider, then
    /// ADR-0052 rule 2's special-use floor, then the provider's bound of
    /// 64, then -- an add every other rule admits -- `superseded`, for a
    /// port opened before the one whose write for the same address was
    /// last applied (from 2.10), each refusing by name whoever the
    /// caller; an accepted address is written to the bootstrap-peers
    /// overlay before it reaches the running provider and before the
    /// answer. Adding an address grants no trust. Not implemented by a
    /// port that predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.peers`, `ProtocolUnsupported`,
    /// `Internal` when the overlay could not be written (nothing
    /// changed), or `BackendUnavailable`.
    fn add_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        let _ = address;
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Add every line of `addresses` to the profile's bootstrap
    /// addresses or none of them (`admin.peers.add_addresses`, IPC 2.9;
    /// ADR-0062 decision 4: a scan, or a pasted list of lines). The whole
    /// list is checked before anything is written, in
    /// [`Self::add_bootstrap_address`]'s order -- every line's grammar,
    /// every line's `PeerId` against this node's own, the provider, every
    /// line's special-use floor, then the bound
    /// counting only new lines, then every line's `superseded` -- so a one-line list is answered as that
    /// method answers its line; the accepted lines are written in one
    /// overlay write before the running provider is told and before the
    /// answer. Adding an address grants no trust. Not implemented by a
    /// port that predates it.
    ///
    /// # Errors
    /// `InvalidArgument` for an empty list or one longer than
    /// [`MAX_ADDRESSES_PER_ADD`] (nothing sent), `CapabilityDenied`
    /// without `admin.peers`, `ProtocolUnsupported` (below 2.9, nothing
    /// sent), `Internal` when the overlay could not be written (nothing
    /// changed), or `BackendUnavailable`.
    fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> impl Future<Output = Result<AddressesChange, TransportError>> + Send {
        let _ = addresses;
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Remove `address` from the profile's bootstrap addresses
    /// (`admin.peers.remove_address`): out of the overlay, the running
    /// provider and the operator's door, dialled no more without a
    /// restart; an authored entry is refused by name, and then a removal
    /// from a port opened before the one whose write for the address was
    /// last applied is refused `superseded` (from 2.10).
    ///
    /// # Errors
    /// As [`Self::add_bootstrap_address`].
    fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        let _ = address;
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Every bootstrap address, authored first, then added
    /// (`admin.peers.list_addresses`).
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.peers`, `ProtocolUnsupported`,
    /// or `BackendUnavailable`.
    fn bootstrap_addresses(
        &self,
    ) -> impl Future<Output = Result<Vec<BootstrapAddress>, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// This node's own addresses for the show screen (ADR-0062 decision
    /// 4, `admin.peers.own_addresses`, IPC 2.8): one ordered list in the
    /// classes the add admits, the floor applied by the port. Reading it
    /// causes nothing. Not implemented by a port that predates it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.peers`, `ProtocolUnsupported`
    /// (below 2.8, nothing sent), or `BackendUnavailable`.
    fn own_addresses(&self) -> impl Future<Output = Result<OwnAddresses, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Allow `peer` on the data plane, or revoke it. Revoking closes every
    /// connection the peer holds at once, drops its cached endpoint
    /// directory, and each session holding `events` is told
    /// `PeerDisconnected` with the `policy` reason (ADR-0012). Allowing a
    /// listed peer or revoking an unlisted one changes nothing and
    /// answers [`TrustChange::Set`]. A set from a port opened before the
    /// one whose set for `peer` was last applied is answered
    /// [`TrustRefusal::Superseded`] with nothing written.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.trust`; `InvalidArgument` for
    /// this profile's own identity, for a new peer once the allowlist
    /// holds its ceiling (4096), or -- while the trust overlay is ahead of
    /// the runtime -- for a new peer that would put the overlay past that
    /// ceiling at the next start; `Internal` when the trust overlay could
    /// not be written (nothing changed) or was left ahead of the runtime
    /// (it takes effect at the next start); or `BackendUnavailable`.
    fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send;

    /// One direction of `endpoint`'s effective set (`admin.trust.list
    /// {endpoint, direction}`, IPC 3.0, ADR-0067 decision 6). Answered
    /// `ProtocolUnsupported` by a port that does not serve the endpoint
    /// dimension, unless the port implements it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.trust`, `EndpointUnknown` for an
    /// id no entry holds, `ProtocolUnsupported`, or `BackendUnavailable`.
    fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> impl Future<Output = Result<EndpointTrustView, TransportError>> + Send {
        let _ = (endpoint, direction);
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Write `peer` into, or out of, both members of `endpoint`'s own set
    /// (`admin.trust.set {endpoint, peer, allowed}`), the first write
    /// creating the set from what the endpoint admitted. Answered
    /// `ProtocolUnsupported` by a port that does not serve the endpoint
    /// dimension.
    ///
    /// # Errors
    /// As [`Self::set_trust`], plus `EndpointUnknown`; `InvalidArgument`
    /// also when the write would put the sets past their row bound.
    fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        let _ = (endpoint, peer, allowed);
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Give `endpoint` its own set from what it admits, if it has none
    /// (`admin.trust.seed`, IPC 3.0). Answered `ProtocolUnsupported` by a
    /// port that does not serve it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.trust`, `EndpointUnknown`,
    /// `InvalidArgument` past the row bound, `Internal` when the overlay
    /// could not be written, `ProtocolUnsupported`, or `BackendUnavailable`.
    fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        let _ = endpoint;
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }

    /// Ask the runtime's owner to shut down within `grace`. A REQUEST: the
    /// port does not own the runtime, and the owner -- the composition
    /// root -- stops it.
    ///
    /// # Errors
    /// `CapabilityDenied` without `admin.shutdown`, or `BackendUnavailable`.
    fn shutdown(&self, grace: Duration) -> impl Future<Output = Result<(), TransportError>> + Send;

    /// Close the port, answering once the binding has released everything
    /// the port counted against (`LOCAL-CLIENT.md` §5, A 2026-12-02). Over
    /// IPC that is the connection's place under `ipc.max_admin_clients`
    /// and the total: the client shuts its write half and reads to the
    /// server's end of stream, and the server frees the place before it
    /// ends the stream, so an open that follows a close that answered `Ok`
    /// is not refused for this connection. The port is taken by value, so
    /// no call of it is outstanding when the close begins; it hands
    /// nothing back, an admin port holding no events.
    ///
    /// The default answers `Ok` at once, which is true only of a port that
    /// holds nothing a binding counts: the in-process port, and a double
    /// that wraps no other port. A port that wraps another -- a budget or
    /// a test holder over an IPC port -- answers what the wrapped port's
    /// close answers, so it writes this method and awaits that close; on
    /// the default its `Ok` would come before the daemon freed the place.
    /// A port dropped without `close` ends as before, nothing awaited.
    ///
    /// # Errors
    /// Over IPC: `Timeout` when the server did not end the stream within
    /// the client's wait, or the connection's end code when it had
    /// already ended or the server ended it another way (`ShuttingDown`
    /// for a stop racing the close). After an error the place is not
    /// known to be free.
    fn close(self) -> impl Future<Output = Result<(), TransportError>> + Send
    where
        Self: Sized,
    {
        drop(self);
        std::future::ready(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::{AddressRefusal, SessionRequest, TrustRefusal};
    use crate::{DataCapability, MAX_CLIENT_KIND_CHARS, SessionError};

    #[test]
    fn a_request_enforces_the_session_bounds_before_anything_is_claimed() {
        assert!(matches!(
            SessionRequest::new("", None, []),
            Err(SessionError::InvalidClientKind { got: 0 })
        ));
        assert!(matches!(
            SessionRequest::new("k".repeat(MAX_CLIENT_KIND_CHARS + 1), None, []),
            Err(SessionError::InvalidClientKind { .. })
        ));
        // Characters, not bytes: 64 two-byte characters (128 bytes) is
        // at the bound and admitted; one more is not.
        assert!(SessionRequest::new("é".repeat(MAX_CLIENT_KIND_CHARS), None, []).is_ok());
        assert!(matches!(
            SessionRequest::new("é".repeat(MAX_CLIENT_KIND_CHARS + 1), None, []),
            Err(SessionError::InvalidClientKind { got: 65 })
        ));
        let ok = SessionRequest::new("human", None, [DataCapability::Events]).expect("in bounds");
        assert_eq!(ok.client_kind(), "human");
        assert!(ok.endpoint().is_none());
    }

    /// A reason added to the enum and not to `ALL` would decode as no
    /// reason at all: the match makes a new variant a compile error here,
    /// where `ALL` is in view, and the loop that `ALL` holds each once.
    /// As `every_refusal_is_in_all`, for the trust set's reasons.
    #[test]
    fn every_trust_refusal_is_in_all() {
        let position = |reason| match reason {
            TrustRefusal::Superseded => 0,
        };
        for (i, reason) in TrustRefusal::ALL.into_iter().enumerate() {
            assert_eq!(position(reason), i, "{reason:?}");
        }
    }

    /// As `every_refusal_is_in_all`, for the endpoint set's reasons: each
    /// `ALL` holds every variant once, in the order the contract checks.
    #[test]
    fn every_endpoint_refusal_is_in_all() {
        use super::{AliasRefusal, EndpointAddRefusal, EndpointRemoveRefusal, EndpointSource};
        let add = |reason| match reason {
            EndpointAddRefusal::IdNotDerived => 0,
            EndpointAddRefusal::AliasInvalid => 1,
            EndpointAddRefusal::KeyMissing => 2,
            EndpointAddRefusal::KeyMismatch => 3,
            EndpointAddRefusal::Exists => 4,
            EndpointAddRefusal::AliasTaken => 5,
            EndpointAddRefusal::Bound => 6,
        };
        for (i, reason) in EndpointAddRefusal::ALL.into_iter().enumerate() {
            assert_eq!(add(reason), i, "{reason:?}");
        }
        let remove = |reason| match reason {
            EndpointRemoveRefusal::Authored => 0,
            EndpointRemoveRefusal::Default => 1,
        };
        for (i, reason) in EndpointRemoveRefusal::ALL.into_iter().enumerate() {
            assert_eq!(remove(reason), i, "{reason:?}");
        }
        let alias = |reason| match reason {
            AliasRefusal::Authored => 0,
            AliasRefusal::AliasInvalid => 1,
            AliasRefusal::AliasTaken => 2,
        };
        for (i, reason) in AliasRefusal::ALL.into_iter().enumerate() {
            assert_eq!(alias(reason), i, "{reason:?}");
        }
        let source = |s| match s {
            EndpointSource::Authored => 0,
            EndpointSource::Added => 1,
        };
        for (i, s) in EndpointSource::ALL.into_iter().enumerate() {
            assert_eq!(source(s), i, "{s:?}");
        }
    }

    #[test]
    fn every_refusal_is_in_all() {
        let position = |reason| match reason {
            AddressRefusal::Grammar => 0,
            AddressRefusal::OwnPeer => 1,
            AddressRefusal::ProviderDisabled => 2,
            AddressRefusal::SpecialUse => 3,
            AddressRefusal::Bound => 4,
            AddressRefusal::Authored => 5,
            AddressRefusal::Superseded => 6,
        };
        for (i, reason) in AddressRefusal::ALL.into_iter().enumerate() {
            assert_eq!(position(reason), i, "{reason:?}");
        }
    }
}
