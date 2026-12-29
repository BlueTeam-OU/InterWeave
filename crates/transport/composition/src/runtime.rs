// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The composed runtime: the substrate and the discovery providers driven
//! by one task, behind the neutral [`TransportRuntime`] surface.
//!
//! ONE TASK OWNS THE SUBSTRATE, because its event stream has one reader:
//! a Kademlia event is the provider's, an mDNS event the mDNS provider's,
//! a peer event the consumer's, and whichever reads the stream must hand
//! each to its owner. The handle talks to that task over a bounded
//! request channel; a request the task can no longer answer is answered
//! `BackendUnavailable`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use interweave_local_client_api::{
    AddressChange, AddressRefusal, AddressSource, AddressesChange, BootstrapAddress, Generation,
    LineChange, MAX_ADDRESSES_PER_ADD, OwnAddresses, TrustAdminView, TrustChange, TrustRefusal,
    TrustSource, TrustedPeer,
};
#[cfg(feature = "test-hooks")]
use interweave_profile_config::PersistError;
use interweave_profile_config::bootstrap_overlay::{
    BootstrapOverlay, BootstrapOverlayError, MoveRefusal, entry_grammar,
};
use interweave_profile_config::endpoint_overlay::{EndpointOverlay, EndpointOverlayError};
use interweave_profile_config::trust_overlay::{OverlayError, TrustOverlay};
use interweave_profile_config::{ProfileConfig, ProfilePaths, TrustBoundary};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{
    Component, ComponentHealth, ConnectivitySummary, EndpointId, HealthReport, LocalIdentity,
    PathChangeReason, PeerPath, PeerSummary, TransportCapabilities, TransportError, TransportEvent,
    TransportIdentity, TransportRuntime,
};
use interweave_transport_libp2p::{
    NetworkMonitor, NetworkView, PathChange, RuntimeStatus, SwarmEvent, SwarmRuntime,
};
use interweave_transport_runtime::TrustSources;
use interweave_trust_api::{EndpointTrustPolicy, InfrastructureSet, PeerTrustPolicy};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::discovery::{Discovery, DiscoveryDiagnostics};
use crate::gate::{LastOutcome, LastOutcomes, PeerGateRow, ReconnectRefusals, Who};
use crate::notices::{PeerNoticeDiagnostics, SessionNotices};
use crate::pending_forget::PendingForgets;
use crate::session::InProcessBinding;
use crate::translate::{
    CompositionError, StaticAuthoring, static_authoring, static_entry, translate,
};
use crate::write_order::{Admission, AdmissionOrder, LastWrites, WriteKey};

mod endpoint_set;

/// How a runtime is composed beyond what the profile says.
///
/// [`CompositionOptions::from_profile`] is the production construction:
/// the listen addresses, the peer cache and the client queue bound come
/// from the profile and its paths. The fields stay public for tests,
/// which override them (a port 0 listener, a scratch cache).
#[derive(Debug, Clone)]
pub struct CompositionOptions {
    /// Addresses to listen on at start (`transport.listen.addresses`).
    pub listen: Vec<String>,
    /// The peer cache's file (`ProfilePaths::peer_cache_file`), required
    /// when the profile enables `peer-cache`.
    pub peer_cache_file: Option<PathBuf>,
    /// The trust overlay's file (`TrustOverlay::path_for`): what
    /// `admin.trust.set` changed, kept across restarts (ADR-0028 A
    /// 2026-10-07). Every production binding supplies one; without one
    /// -- a test construction -- a set lasts until the runtime stops and
    /// every row reads `persisted: false` (`LOCAL-CLIENT.md` §7 item 11).
    pub trust_overlay_file: Option<PathBuf>,
    /// The endpoint overlay's file (`EndpointOverlay::path_for`): what
    /// `admin.endpoints.set_enabled` and `set_default` changed, kept
    /// across restarts (ADR-0028 A 2026-10-11). Every production binding
    /// supplies one; without one -- a test construction -- a set lasts
    /// until the runtime stops and every row reads `persisted: false`.
    pub endpoint_overlay_file: Option<PathBuf>,
    /// The bootstrap-peers overlay's file (`BootstrapOverlay::path_for`):
    /// the addresses `admin.peers.add_address` added, kept across
    /// restarts (ADR-0062, ADR-0028 A 2026-10-21 (ii)). Every production
    /// binding supplies one; without one -- a test construction -- an add
    /// lasts until the runtime stops.
    pub bootstrap_overlay_file: Option<PathBuf>,
    /// The profile's paths, where `admin.endpoints.add` reads the header
    /// of the key file it names (`<state_dir>/endpoint-keys/`), and where
    /// the start reads the overlay's added entries' headers for the
    /// key-missing line (`endpoint_key_missing.rs`). Every production
    /// binding supplies them; without them -- a test construction -- no
    /// key file is read, so an add that passes the checks before the
    /// key's is refused `key_missing`, in the same order
    /// (`without_a_state_directory_the_order_is_the_same`), and an added
    /// entry starts `NotRead`.
    pub profile_paths: Option<ProfilePaths>,
    /// Where the overlay files' directory walk stops (ADR-0028 A
    /// 2026-10-08): the profile paths' boundary -- `/` on the desktop,
    /// the app's data directory with its runtime root for an embedded
    /// runtime, whose overlay is kept under it (ADR-0028 A 2026-10-07).
    pub trust_boundary: TrustBoundary,
    /// Each endpoint's and each channel's delivery queue bound
    /// (`TRANSPORT.md` §Backpressure: 256 per client).
    pub queue_bound: usize,
    /// The runtime-to-consumer event queue (`TRANSPORT.md`: 1024).
    pub event_capacity: usize,
    /// How often the discovery providers are drained and swept.
    pub discovery_interval: Duration,
}

impl CompositionOptions {
    /// The options a profile states (plan §16 (13)): its listen addresses,
    /// its peer cache under its own paths, and `ipc.client_event_queue`
    /// as each client's delivery queue bound; the rest are the defaults.
    #[must_use]
    pub fn from_profile(profile: &ProfileConfig, paths: &ProfilePaths) -> Self {
        Self {
            listen: profile.transport.listen.addresses.clone(),
            peer_cache_file: Some(paths.peer_cache_file()),
            trust_overlay_file: Some(TrustOverlay::path_for(paths)),
            endpoint_overlay_file: Some(EndpointOverlay::path_for(paths)),
            bootstrap_overlay_file: Some(BootstrapOverlay::path_for(paths)),
            profile_paths: Some(paths.clone()),
            trust_boundary: paths.boundary().clone(),
            queue_bound: usize::try_from(profile.ipc.client_event_queue).unwrap_or(usize::MAX),
            ..Self::default()
        }
    }
}

impl Default for CompositionOptions {
    fn default() -> Self {
        Self {
            listen: Vec::new(),
            peer_cache_file: None,
            trust_overlay_file: None,
            endpoint_overlay_file: None,
            bootstrap_overlay_file: None,
            profile_paths: None,
            trust_boundary: TrustBoundary::root(),
            queue_bound: 256,
            event_capacity: 1024,
            discovery_interval: Duration::from_secs(1),
        }
    }
}

/// Diagnostics for a local operator: the substrate's status surface and
/// discovery's state. Outside the neutral contract, so it names backend
/// types; `TransportRuntime` does not.
#[derive(Debug, Clone)]
pub struct Diagnostics {
    /// The substrate's status surface (plan §15).
    pub substrate: RuntimeStatus,
    /// The discovery providers and the manager.
    pub discovery: DiscoveryDiagnostics,
    /// Neutral events dropped: the consumer's queue was full, or -- at
    /// shutdown -- the substrate's unread backlog ran past its bound.
    pub events_dropped: u64,
    /// The in-process sessions' notice registry: its sessions, and the
    /// peer notices its bound dropped.
    pub peer_notices: PeerNoticeDiagnostics,
    /// The dial gate's state for each allowlisted peer, in the
    /// allowlist's order (`CONNECTIVITY.md` §19): never an address.
    pub peers: Vec<PeerGateRow>,
}

/// An admin port's request that the runtime's owner shut it down
/// (`AdminPort::shutdown`): the runtime never stops itself on one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShutdownRequest {
    /// The asking port's id: which authority asked, for the owner's log.
    pub port: Generation,
    /// The grace the port asked for.
    pub grace: Duration,
}

/// Why the runtime's owner should act: an admin port asked it to stop,
/// or the runtime ENDED ON ITS OWN -- its driver returned, panicked or
/// was aborted, the substrate under it gone -- which nothing asked for
/// and which a waiter must hear of, or a platform Service would keep a
/// dead runtime in the foreground ([`ComposedRuntime::wait_end`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// An admin port, or the owner's own request, asked for a stop.
    ShutdownRequested(ShutdownRequest),
    /// The runtime stopped without being asked.
    RuntimeEnded,
}

/// The audit record of an `admin.peers` write refused as superseded, on
/// the trust record's target (LOCAL-IPC.md §Cancellation mapping and
/// request concurrency): the address, which is the change, and what came
/// of it. The other `admin.peers` answers are not audited.
fn audit_superseded(method: &'static str, address: &str) {
    tracing::info!(
        target: AUDIT_TARGET,
        address,
        outcome = "superseded",
        "{method}"
    );
}

/// A path change's class as the session notice and the wire name it:
/// `PathChangeReason`'s own serialized names.
const fn reason_class(reason: PathChangeReason) -> &'static str {
    match reason {
        PathChangeReason::DirectEstablished => "direct_established",
        PathChangeReason::Dcutr => "dcutr",
        PathChangeReason::DirectLost => "direct_lost",
    }
}

pub(crate) enum Request {
    Health(oneshot::Sender<HealthReport>),
    Connectivity(oneshot::Sender<Option<ConnectivitySummary>>),
    Peers(oneshot::Sender<Vec<PeerSummary>>),
    Diagnostics(oneshot::Sender<Option<Diagnostics>>),
    /// Answered once the substrate has stopped, with the events dropped
    /// over the runtime's whole life -- the last value, which nothing can
    /// read from the runtime afterwards (#139 review N1).
    Shutdown(Duration, oneshot::Sender<u64>),
    /// Put the substrate into its drain: answered once it refuses new
    /// work, `false` when the substrate did not answer.
    Drain(oneshot::Sender<bool>),
    /// The data-plane trust policy as the driver holds it.
    Trust(oneshot::Sender<TrustAdminView>),
    /// Allow a peer, or revoke it (`admin.trust.set`), for the asking
    /// port's write admission.
    SetTrust(
        Admission,
        TransportIdentity,
        bool,
        oneshot::Sender<Result<TrustChange, TransportError>>,
    ),
    /// One direction of an endpoint's effective set (`admin.trust.list
    /// {endpoint, direction}`, ADR-0067 decision 6).
    EndpointTrust(
        EndpointId,
        interweave_local_client_api::TrustDirection,
        oneshot::Sender<Result<interweave_local_client_api::EndpointTrustView, TransportError>>,
    ),
    /// A peer into or out of an endpoint's own set (`admin.trust.set
    /// {endpoint}`), for the asking port's write admission.
    SetEndpointTrust(
        Admission,
        EndpointId,
        TransportIdentity,
        bool,
        oneshot::Sender<Result<TrustChange, TransportError>>,
    ),
    /// An endpoint's own set from what it admits (`admin.trust.seed`).
    SeedEndpointTrust(
        EndpointId,
        oneshot::Sender<Result<interweave_local_client_api::TrustSeed, TransportError>>,
    ),
    /// Enable or disable an endpoint (`admin.endpoints.set_enabled`),
    /// answered with the epoch disabling revoked.
    SetEndpointEnabled(
        EndpointId,
        bool,
        oneshot::Sender<Result<Option<Generation>, TransportError>>,
    ),
    /// Point omitted destinations at an endpoint, or at none
    /// (`admin.endpoints.set_default`).
    SetDefaultEndpoint(
        Option<EndpointId>,
        oneshot::Sender<Result<(), TransportError>>,
    ),
    /// Add an endpoint by its key file's name (`admin.endpoints.add`).
    AddEndpoint(
        String,
        String,
        Vec<String>,
        oneshot::Sender<Result<interweave_local_client_api::EndpointAddChange, TransportError>>,
    ),
    /// Remove an added endpoint (`admin.endpoints.remove`).
    RemoveEndpoint(
        EndpointId,
        oneshot::Sender<Result<interweave_local_client_api::EndpointRemoveChange, TransportError>>,
    ),
    /// Set whether an endpoint is advertised
    /// (`admin.endpoints.set_advertise`).
    SetEndpointAdvertise(
        EndpointId,
        bool,
        oneshot::Sender<Result<(), TransportError>>,
    ),
    /// Rename an added endpoint (`admin.endpoints.set_alias`).
    SetEndpointAlias(
        EndpointId,
        String,
        oneshot::Sender<Result<interweave_local_client_api::AliasChange, TransportError>>,
    ),
    /// Add a bootstrap address (`admin.peers.add_address`).
    AddBootstrap(
        Admission,
        String,
        oneshot::Sender<Result<AddressChange, TransportError>>,
    ),
    /// Add bootstrap addresses all or none (`admin.peers.add_addresses`).
    AddBootstraps(
        Admission,
        Vec<String>,
        oneshot::Sender<Result<AddressesChange, TransportError>>,
    ),
    /// Remove a bootstrap address (`admin.peers.remove_address`).
    RemoveBootstrap(
        Admission,
        String,
        oneshot::Sender<Result<AddressChange, TransportError>>,
    ),
    /// Every bootstrap address (`admin.peers.list_addresses`).
    Bootstrap(oneshot::Sender<Vec<BootstrapAddress>>),
    /// This node's own addresses (`admin.peers.own_addresses`), as the
    /// substrate selected them.
    OwnAddresses(oneshot::Sender<Result<OwnAddresses, TransportError>>),
    /// A path change posted as if the substrate had reported it, through
    /// the same handling (`Driver::post_path_change`): how a test between
    /// real runtimes reaches it without a relay. Test builds only.
    #[cfg(feature = "test-hooks")]
    InjectPathChange(TransportIdentity, PeerPath, PeerPath, oneshot::Sender<()>),
    /// The failures the next overlay writes meet, trust or endpoint.
    /// Test builds only.
    #[cfg(feature = "test-hooks")]
    FailOverlayWrites(Vec<OverlayFault>, oneshot::Sender<()>),
    /// The next trust or endpoint publishes fail as if the substrate
    /// were gone. Test builds only.
    #[cfg(feature = "test-hooks")]
    FailPublishes(usize, oneshot::Sender<()>),
    /// The next endpoint-set write's publish waits, after telling the
    /// first sender it started, until the receiver resolves. Test builds
    /// only.
    #[cfg(feature = "test-hooks")]
    HoldEndpointPublish(
        oneshot::Sender<()>,
        oneshot::Receiver<()>,
        oneshot::Sender<()>,
    ),
    /// Whether the operator's door holds a bootstrap address. Test
    /// builds only.
    #[cfg(feature = "test-hooks")]
    OperatorHolds(String, oneshot::Sender<bool>),
    /// The next book removals answer "kept" without reaching the
    /// substrate. Test builds only.
    #[cfg(feature = "test-hooks")]
    KeepForgets(usize, oneshot::Sender<()>),
    /// How many removals are held for the next round. Test builds only.
    #[cfg(feature = "test-hooks")]
    HeldForgets(oneshot::Sender<usize>),
    /// Run the tick's discovery round now, without the state publish a
    /// tick runs after it. Test builds only.
    #[cfg(feature = "test-hooks")]
    DiscoveryRound(oneshot::Sender<()>),
    /// Whether the event-driven connectivity announce is skipped, as if
    /// the substrate had dropped every event that runs it. Test builds
    /// only.
    #[cfg(feature = "test-hooks")]
    WithholdConnectivityAnnouncements(bool, oneshot::Sender<()>),
    /// End the driver as if its substrate had gone: how a test reaches
    /// a runtime that ends on its own. Test builds only.
    #[cfg(feature = "test-hooks")]
    EndDriver(oneshot::Sender<()>),
}

/// An endpoint-set write's publish held open
/// (`ComposedRuntime::hold_next_endpoint_publish`). Dropping it releases
/// the publish as [`Self::release`] does
/// (`a_second_hold_replaces_an_untaken_first`).
#[cfg(feature = "test-hooks")]
#[derive(Debug)]
pub struct PublishHold {
    /// `None` once it has resolved `Ok`: a oneshot receiver polled again
    /// after completing panics, and `reached` may be asked twice
    /// (`a_hold_is_taken_by_the_first_write_that_reaches_its_publish`).
    reached: Option<oneshot::Receiver<()>>,
    release: oneshot::Sender<()>,
}

#[cfg(feature = "test-hooks")]
impl PublishHold {
    /// Resolves once the held write has reached its publish: the driver
    /// is inside that write's answer, its overlay written, and waits
    /// there.
    ///
    /// # Errors
    /// `BackendUnavailable` when the hold was dropped unreached: the
    /// driver ended, or a later `hold_next_endpoint_publish` replaced it
    /// (`a_second_hold_replaces_an_untaken_first`).
    /// Asked again after it resolved, `Ok` at once
    /// (`a_hold_is_taken_by_the_first_write_that_reaches_its_publish`).
    pub async fn reached(&mut self) -> Result<(), TransportError> {
        let Some(reached) = self.reached.as_mut() else {
            return Ok(());
        };
        reached
            .await
            .map_err(|_| TransportError::BackendUnavailable)?;
        self.reached = None;
        Ok(())
    }

    /// Let the held publish go on.
    pub fn release(self) {
        let _ = self.release.send(());
    }
}

/// A failure a test makes the next overlay write meet, on either
/// side of its rename (`ComposedRuntime::fail_overlay_writes`).
#[cfg(feature = "test-hooks")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayFault {
    /// The write goes through as normal: how a test reaches a later
    /// write, such as the restore after a failed publish.
    Clean,
    /// Nothing is written: the previous overlay stays.
    BeforeRename,
    /// The overlay is written in place, then syncing its directory fails.
    AfterRename,
}

/// The `tracing` target of the record each trust change leaves in the
/// host's log. A host that filters its log by level admits this target
/// at INFO whatever its level, since the record is the contract's, not a
/// diagnostic (the daemon's `init_logging`).
pub const AUDIT_TARGET: &str = "interweave::audit";

/// Ask the driver over `requests`; a driver that has gone answers
/// `BackendUnavailable`.
pub(crate) async fn ask_driver<T>(
    requests: &mpsc::Sender<Request>,
    request: impl FnOnce(oneshot::Sender<T>) -> Request,
) -> Result<T, TransportError> {
    let (reply, answer) = oneshot::channel();
    requests
        .send(request(reply))
        .await
        .map_err(|_| TransportError::BackendUnavailable)?;
    answer.await.map_err(|_| TransportError::BackendUnavailable)
}

/// A transport runtime composed from one validated profile.
pub struct ComposedRuntime {
    identity: LocalIdentity,
    capabilities: TransportCapabilities,
    listening: Vec<String>,
    requests: mpsc::Sender<Request>,
    events: mpsc::Receiver<TransportEvent>,
    task: Option<JoinHandle<()>>,
    /// Closed once the driver has ended, however it ended: the driver
    /// holds the only sender, and nothing is ever sent on it.
    ended: watch::Receiver<()>,
    dropped: Arc<AtomicU64>,
    sessions: InProcessBinding,
    shutdown_requests: watch::Receiver<Option<ShutdownRequest>>,
    network: NetworkMonitor,
}

/// Discovery's clock: wall-clock milliseconds read once, at start, then
/// advanced by the monotonic clock.
struct AnchoredClock {
    wall_at_start: u64,
    started: tokio::time::Instant,
}

impl AnchoredClock {
    fn start() -> Self {
        Self {
            wall_at_start: wall_ms(),
            started: tokio::time::Instant::now(),
        }
    }

    fn now_ms(&self) -> u64 {
        anchored(self.wall_at_start, self.started.elapsed())
    }
}

/// Fold the substrate's shutdown backlog overflow into the runtime's
/// dropped-event counter (`the_shutdown_backlog_is_added_to_the_dropped_total`
/// tests the addition). That `Driver::run` calls it before answering
/// `stop()` is read in the code, not tested: overflowing the backlog takes
/// more than four times the event capacity left unread at shutdown, which
/// no test here produces (#144 re-review, finding 1).
fn count_backlog(dropped: &AtomicU64, backlog_dropped: usize) {
    let added = u64::try_from(backlog_dropped).unwrap_or(u64::MAX);
    dropped.fetch_add(added, Ordering::Relaxed);
}

/// The anchor plus the monotonic time since it was read.
fn anchored(wall_at_start: u64, elapsed: Duration) -> u64 {
    wall_at_start.saturating_add(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
}

/// Wall-clock milliseconds, for `observed_at` and the summary's stamp.
pub(crate) fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl ComposedRuntime {
    /// Validate and translate `profile`, start the substrate with its
    /// blocks switched on, install its endpoints and channels, listen,
    /// compose its discovery providers, and start driving them.
    ///
    /// # Errors
    /// The profile's violations, a translator's refusal, the substrate's,
    /// or a provider's.
    pub async fn start(
        identity: &ProfileIdentity,
        profile: &ProfileConfig,
        options: CompositionOptions,
    ) -> Result<Self, CompositionError> {
        let local = identity
            .transport_identity()
            .map_err(|_| CompositionError::Translation("the identity has no transport identity"))?;
        // REFUSED HERE, not in the driver: `tokio::time::interval` panics on
        // a zero period, and inside the spawned task that panic would
        // leave the caller holding a runtime whose driver is already gone.
        if options.discovery_interval.is_zero() {
            return Err(CompositionError::Translation(
                "discovery_interval must be greater than zero",
            ));
        }
        // THE OVERLAY BEFORE THE FIRST ADMISSION: loaded, normalised
        // against the configuration and bounded here, before the
        // substrate starts, so no connection is admitted under the
        // configuration alone. A present overlay that cannot be trusted
        // stops the start (ADR-0028 A 2026-10-07).
        // The configuration WITHOUT this profile's own identity, which a
        // shared list copied into every profile names: the live policy
        // drops it (`with_local_peer`), so the overlay's bound and its
        // moves are judged against the same set -- counted, it let an
        // allow answered `ok` make the next start fatal (#215 review F5).
        let configured_peers: BTreeSet<TransportIdentity> = profile
            .trust
            .allowed_peers
            .iter()
            .filter(|peer| **peer != local)
            .cloned()
            .collect();
        let (overlay, allowed) = match &options.trust_overlay_file {
            Some(path) => {
                TrustOverlay::load_within(path, &configured_peers, &options.trust_boundary)
                    .map_err(CompositionError::TrustOverlay)?
            }
            None => (TrustOverlay::default(), configured_peers.clone()),
        };
        // THE ENDPOINT OVERLAY BEFORE THE SUBSTRATE, for the same reason:
        // composed over `config.yaml`'s endpoints here, so the substrate
        // starts with what an administrator set and no claim is ever
        // admitted to an endpoint they disabled. A present overlay that
        // cannot be trusted stops the start (ADR-0028 A 2026-10-11);
        // what normalising it changed is warned, naming each entry.
        let endpoints_configured = profile.endpoints.clone();
        let endpoint_overlay = load_endpoint_overlay(&options, &endpoints_configured)?;
        // THE COMPOSED PROFILE IS VALIDATED AS ITS OWN: `config.yaml`
        // validated alone, and an overlay can break a rule that reads the
        // enabled set (`directory.max_advertised`) -- refused naming the
        // overlay, never as a `config.yaml` the operator cannot find fault
        // with. The Android rule that some identity is enabled is the
        // start's (`require_android_identity`), which the embedded host
        // asks of `config.yaml`'s set and the overlay before it composes.
        let authored = profile.clone();
        let mut profile = profile.clone();
        profile.endpoints = warn_key_missing(endpoint_overlay.apply(&endpoints_configured));
        let conflicts = profile.validate();
        if !conflicts.is_empty() && authored.validate().is_empty() {
            return Err(CompositionError::EndpointOverlayConflicts(conflicts));
        }
        let profile = &profile;
        // THE BOOTSTRAP OVERLAY BEFORE THE SUBSTRATE, as its siblings:
        // its entries are emitted by the static-bootstrap provider and
        // put through the operator's door at start, and a present
        // overlay that cannot be trusted, holds an entry outside the
        // grammar or composes past 64 stops the start naming it
        // (ADR-0062, ADR-0028 A 2026-10-21 (ii)).
        let (static_how, static_authored) = static_authoring(profile);
        let bootstrap = match &options.bootstrap_overlay_file {
            Some(path) => {
                BootstrapOverlay::load_within(path, &static_authored, &options.trust_boundary)
                    .map_err(CompositionError::BootstrapOverlay)?
            }
            None => BootstrapOverlay::default(),
        };
        // THE LOAD-TIME DIAGNOSTIC (ADR-0062 decision 2): entries an
        // authored `enabled: false` provider emits to nobody load, are
        // listed as not dialled, and are named here.
        if let (StaticAuthoring::Disabled, Some(path)) =
            (static_how, options.bootstrap_overlay_file.as_ref())
            && !bootstrap.peers().is_empty()
        {
            tracing::warn!(
                overlay = %path.display(),
                "the bootstrap overlay holds {} address(es) that nothing dials: config.yaml \
                 authors the static-bootstrap provider enabled: false",
                bootstrap.peers().len()
            );
        }
        let mut composition = translate(profile, &local, options.queue_bound)?
            .with_allowed(allowed.clone(), &local)?
            .with_own_sets(crate::translate::own_sets(
                &endpoint_overlay,
                &profile.endpoints,
            ))?
            .with_added_bootstrap(static_how, bootstrap.peers())?;
        // The registry says which entries the add created: what
        // `admin.endpoints.list` reports, and what it keeps reporting for
        // an endpoint a removal left ahead of the runtime.
        composition.direct = composition
            .direct
            .with_added(endpoint_overlay.added().map(|e| &e.id));
        // Discovery offers the admission set: who may connect (ADR-0067 d.6).
        let admitted = composition.peer_trust.allowed_peers().cloned().collect();
        let operator_inputs = operator_inputs(&composition.substrate);
        // A WALL-CLOCK ANCHOR ADVANCED BY THE MONOTONIC CLOCK. The peer
        // cache persists these timestamps and compares them against its
        // TTL after a restart, so the origin must survive the process:
        // a process-relative one made a month-old record fresh on every
        // start (#137 review R1). And it must keep advancing: holding
        // back after a system clock step froze every expiry and schedule
        // for the step's length (#137 re-review N2). One wall reading
        // at start, then `Instant` time, gives both. The whole discovery
        // layer shares it, since the cache's stamps reach the manager.
        let clock = AnchoredClock::start();
        let clock = move || clock.now_ms();
        let discovery = Discovery::new(
            composition.discovery,
            options.peer_cache_file.as_deref(),
            composition.peer_trust,
            admitted,
            &local,
            clock(),
        )?;
        // The driver holds the policy the substrate was started with, the
        // local peer bound: every later change is made to this copy and
        // published to the substrate and discovery as one.
        // The operator's list: what the operator form of the trust methods
        // writes; the admission set is derived from it and the endpoint
        // overlay at every publish (`publish`).
        let trust = composition.trust.operator().clone();
        let infrastructure = composition.trust.infrastructure.clone();
        let swarm = SwarmRuntime::start(identity, composition.substrate, composition.trust)
            .map_err(CompositionError::Substrate)?;
        let configured = async {
            swarm
                .configure_direct(composition.direct)
                .await
                .map_err(CompositionError::Substrate)?;
            swarm
                .configure_broadcast(composition.broadcast)
                .await
                .map_err(CompositionError::Substrate)?;
            let mut listening = Vec::with_capacity(options.listen.len());
            for address in &options.listen {
                let address = address.parse().map_err(|_| {
                    CompositionError::Translation("a listen address is not a multiaddr")
                })?;
                let bound = swarm
                    .listen(address)
                    .await
                    .map_err(CompositionError::Substrate)?;
                listening.push(bound.to_string());
            }
            Ok(listening)
        }
        .await;
        // A START THAT FAILS AFTER THE SUBSTRATE STARTED STOPS IT before
        // returning. Dropped instead, the substrate's task is only
        // scheduled for abort, so a listener already bound here could
        // still hold its port when the caller retries
        // (`a_failed_start_has_released_its_listeners_when_it_returns`).
        let listening = match configured {
            Ok(listening) => listening,
            Err(e) => {
                let _ = swarm.shutdown().await;
                return Err(e);
            }
        };

        // The session binding talks to the substrate directly, before the
        // driver takes it: a session's exchange is never the driver's to
        // wait on.
        let (requests, request_rx) = mpsc::channel(64);
        let (shutdown_tx, shutdown_requests) = watch::channel(None);
        let notices = SessionNotices::default();
        let order = Arc::new(AdmissionOrder::default());
        let sessions = InProcessBinding::new(
            swarm.commander(),
            // `start` is async, so this is the runtime the substrate runs
            // on: where a session's teardown goes when it cannot be queued.
            tokio::runtime::Handle::current(),
            options.queue_bound,
            requests.downgrade(),
            local.clone(),
            Arc::new(shutdown_tx),
            notices.clone(),
            options.endpoint_overlay_file.is_some(),
            Arc::clone(&order),
        );
        let (event_tx, events) = mpsc::channel(options.event_capacity.max(1));
        let dropped = Arc::new(AtomicU64::new(0));
        // Taken before the driver takes the substrate: a view is handed
        // straight to the substrate's snapshot slot, not through the
        // driver's request queue.
        let network = swarm.network_monitor();
        let (ended_tx, ended) = watch::channel(());
        let mut driver = Driver {
            _ended_on_drop: ended_tx,
            local: local.clone(),
            swarm,
            notices,
            discovery,
            requests: request_rx,
            events: event_tx,
            dropped: Arc::clone(&dropped),
            paths: BTreeMap::new(),
            last_summary: None,
            clock: Box::new(clock),
            // Refreshed from the sources below before the driver runs.
            admitted: trust.clone(),
            trust,
            infrastructure,
            configured: configured_peers,
            overlay,
            overlay_file: options.trust_overlay_file.clone(),
            authored,
            endpoint_overlay,
            endpoint_overlay_file: options.endpoint_overlay_file.clone(),
            profile_paths: options.profile_paths.clone(),
            bootstrap,
            bootstrap_file: options.bootstrap_overlay_file.clone(),
            static_how,
            static_authored,
            operator_inputs,
            pending_forget: PendingForgets::default(),
            trust_boundary: options.trust_boundary.clone(),
            #[cfg(feature = "test-hooks")]
            overlay_faults: std::collections::VecDeque::new(),
            #[cfg(feature = "test-hooks")]
            publish_faults: 0,
            #[cfg(feature = "test-hooks")]
            endpoint_publish_hold: None,
            #[cfg(feature = "test-hooks")]
            kept_forgets: 0,
            #[cfg(feature = "test-hooks")]
            withhold_announcements: false,
            outcomes: LastOutcomes::default(),
            refusals: ReconnectRefusals::default(),
            writes: LastWrites::new(order),
        };
        driver.refresh_admitted();
        // THE FIRST ROUND RUNS HERE, BEFORE START RETURNS, not in the
        // driver: a session's send reads the substrate's book directly
        // (`swarm.commander()` above), not through the driver, so a
        // round the spawned driver had not yet run -- starved under load
        // -- answered a configured peer `PeerUnknown`, a not-dispatched
        // category (`contracts/TRANSPORT.md` §send, ruled 2026-11-26).
        // The configured providers are drained whole first; the driver's
        // interval then starts one period on.
        driver.first_round().await;
        let task = tokio::spawn(driver.run(options.discovery_interval));
        Ok(Self {
            identity: LocalIdentity {
                peer: local,
                // No rotation exists in this build: the one identity a
                // runtime starts with is its first epoch.
                identity_epoch: 1,
            },
            capabilities: composition.capabilities,
            listening,
            sessions,
            requests,
            events,
            task: Some(task),
            dropped,
            shutdown_requests,
            ended,
            network,
        })
    }

    /// The direct in-process `LocalDataSession` binding (plan §15 (3)):
    /// every session opened through it, and its admin facade, share this
    /// runtime's substrate.
    #[must_use]
    pub fn sessions(&self) -> InProcessBinding {
        self.sessions.clone()
    }

    /// The addresses bound at start, as the substrate reported them.
    #[must_use]
    pub fn listening(&self) -> &[String] {
        &self.listening
    }

    /// Hand the substrate the platform's view of this host's addresses
    /// (§20 step 5; `transport/libp2p/CONNECTIVITY.md` §14's second
    /// source): a snapshot, never a delta, empty when offline. It is
    /// `NetworkMonitor::report`, a `watch` slot that replaces a view not
    /// yet read and so does not wait (`tests/connectivity/tests/
    /// network_change.rs`'s `the_latest_view_replaces_one_not_yet_read`).
    /// A view that moves the host's known IP set is a network change --
    /// what ran from a departed IP closes, and an addition makes the
    /// peers held off by their dial backoff dialable, once per lift floor
    /// (ADR-0011 A 2026-10-09); the same addresses again are no change.
    /// The view's DNS facts (`dns_servers`, `private_dns`, §14 A
    /// 2026-10-14) rebuild the resolver when they differ from the last
    /// applied ones, and are no network change.
    pub fn network_changed(&self, view: NetworkView) {
        self.network.report(view);
    }

    /// Neutral events dropped so far because the consumer's queue was
    /// full. The shutdown backlog's count is added by [`stop`](Self::stop),
    /// which returns the total.
    #[must_use]
    pub fn events_dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// The operator's diagnostics.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    pub async fn diagnostics(&self) -> Result<Diagnostics, TransportError> {
        self.ask(Request::Diagnostics)
            .await?
            .ok_or(TransportError::BackendUnavailable)
    }

    /// Resolves with the first shutdown an admin port asked for. The
    /// runtime does not act on it: its owner -- the composition root --
    /// awaits this beside its own signals and calls [`stop`](Self::stop).
    /// `None` only if nothing remains that could ask.
    pub async fn shutdown_requested(&self) -> Option<ShutdownRequest> {
        let mut requests = self.shutdown_requests.clone();
        requests
            .wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|pending| pending.clone())
    }

    /// Resolves when the runtime's owner should act: on the first
    /// shutdown an admin port asked for, as [`Self::shutdown_requested`],
    /// or when the runtime ended on its own. A request wins when both
    /// hold. The owner answers either with [`Self::stop`].
    pub async fn wait_end(&self) -> Ended {
        let mut requests = self.shutdown_requests.clone();
        let mut ended = self.ended.clone();
        tokio::select! {
            biased;
            Ok(request) = requests.wait_for(Option::is_some) => {
                request.clone().map_or(Ended::RuntimeEnded, Ended::ShutdownRequested)
            }
            // Nothing is ever sent: this resolves only when the driver's
            // sender is dropped.
            _ = ended.changed() => Ended::RuntimeEnded,
        }
    }

    /// End the driver as if its substrate had gone, so a test reaches
    /// [`Ended::RuntimeEnded`]. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn end_driver(&self) -> Result<(), TransportError> {
        self.ask(Request::EndDriver).await
    }

    /// Cancel the driver where it waits and return once its future is
    /// gone, with none of its shutdown run: the driver's half of a
    /// process death (`EmbeddedHost::kill_for_test`). The request
    /// channel stays open and the substrate stays up while it is
    /// cancelled, so the driver cannot be in its shutdown when the abort
    /// lands. TEST BUILDS ONLY: `tools/checks/check_shipped_test_hooks.sh`.
    #[cfg(feature = "test-hooks")]
    pub async fn abort_driver(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            // Cancelled, or ended on its own before the abort: either
            // way its future has been dropped once this resolves.
            let _ = task.await;
        }
    }

    /// Stop the runtime, returning the neutral events it dropped over its
    /// whole life, the substrate's shutdown backlog included: the one
    /// reading of that count nothing can take afterwards.
    ///
    /// # Errors
    /// `Internal` if the driver task panicked.
    pub async fn stop(self) -> Result<u64, TransportError> {
        self.stop_within(interweave_transport_libp2p::runtime::SHUTDOWN_GRACE)
            .await
    }

    /// The stop's first act (`DIRECT.md` §Graceful shutdown, A 2026-11-17):
    /// from the answer on, an inbound direct request is answered
    /// `shutting_down` and enters no endpoint queue, a new local exchange
    /// is refused `ShuttingDown`, and no new connection is admitted;
    /// what is already queued stays readable by the sessions holding it,
    /// and the connections already up stay up, until [`stop`](Self::stop).
    /// The composition root drains BEFORE it closes any session, so a
    /// sender meets a refusal it can retry on rather than an admission
    /// whose reader is about to go (`tests/automated-client`'s
    /// `an_inbound_direct_after_the_stop_began_is_refused_shutting_down`).
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped, or when the
    /// substrate did not answer.
    pub async fn drain(&self) -> Result<(), TransportError> {
        if self.ask(Request::Drain).await? {
            Ok(())
        } else {
            Err(TransportError::BackendUnavailable)
        }
    }

    /// [`stop`](Self::stop), letting exchanges already in flight settle for
    /// `grace` -- the grace an admin port's shutdown named
    /// ([`ShutdownRequest::grace`]).
    ///
    /// # Errors
    /// As [`stop`](Self::stop).
    pub async fn stop_within(mut self, grace: Duration) -> Result<u64, TransportError> {
        let answered = self.ask(|reply| Request::Shutdown(grace, reply)).await;
        if let Some(task) = self.task.take() {
            task.await.map_err(|_| TransportError::Internal)?;
        }
        // A driver that ended before answering has still counted into the
        // shared counter; read it rather than report nothing.
        Ok(answered.unwrap_or_else(|_| self.dropped.load(Ordering::Relaxed)))
    }

    async fn ask<T>(
        &self,
        request: impl FnOnce(oneshot::Sender<T>) -> Request,
    ) -> Result<T, TransportError> {
        ask_driver(&self.requests, request).await
    }

    /// Post `peer`'s path change from `previous` to `current` (class
    /// `dcutr`) as if the substrate had reported it, through the driver's
    /// own handling: a test between real runtimes, without a relay.
    /// TEST BUILDS ONLY, behind the `test-hooks` feature.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn inject_path_change(
        &self,
        peer: TransportIdentity,
        previous: PeerPath,
        current: PeerPath,
    ) -> Result<(), TransportError> {
        self.ask(|reply| Request::InjectPathChange(peer, previous, current, reply))
            .await
    }

    /// Whether the operator's door holds `address` (a bootstrap entry, as
    /// typed): what a removal left at the door. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn operator_holds(&self, address: &str) -> Result<bool, TransportError> {
        self.ask(|reply| Request::OperatorHolds(address.to_owned(), reply))
            .await
    }

    /// Make the next `count` book removals answer "kept" without reaching
    /// the substrate, the address left in the book and at the door: the
    /// answer a live quarantine the table has no room for gives, which a
    /// composed runtime cannot fill its table to reach. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn keep_forgets(&self, count: usize) -> Result<(), TransportError> {
        self.ask(|reply| Request::KeepForgets(count, reply)).await
    }

    /// How many removals the book kept are held for the next discovery
    /// round (`PendingForgets`). TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn held_forgets(&self) -> Result<usize, TransportError> {
        self.ask(Request::HeldForgets).await
    }

    /// Run one discovery round now, the round a tick runs, but not the
    /// `publish_state` a tick follows it with: how a test under a long
    /// `discovery_interval` says when a round runs. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn discovery_round(&self) -> Result<(), TransportError> {
        self.ask(Request::DiscoveryRound).await
    }

    /// Skip the driver's event-driven connectivity announce from now on
    /// -- the summary it emits, Kademlia's evidence it feeds and the state
    /// publish it ends with, on every event that runs it (a connectivity
    /// edge, a connect, a disconnect, a path change) -- or stop skipping
    /// it: how a test reaches a driver that no event told of a summary
    /// change, as when the substrate dropped an informational edge under
    /// a full outbox. The discovery round's state publish still runs.
    /// TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn withhold_connectivity_announcements(
        &self,
        withhold: bool,
    ) -> Result<(), TransportError> {
        self.ask(|reply| Request::WithholdConnectivityAnnouncements(withhold, reply))
            .await
    }

    /// Make the next `count` trust or endpoint publishes fail as if the
    /// substrate were gone, after their overlay was written: how a test reaches the
    /// restore after a failed publish. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn fail_publishes(&self, count: usize) -> Result<(), TransportError> {
        self.ask(|reply| Request::FailPublishes(count, reply)).await
    }

    /// Hold the substrate publish of the next write that goes through
    /// `Driver::set_endpoints_noting` -- the endpoint set's methods, and
    /// `admin.trust.set` with an endpoint and `admin.trust.seed`; the
    /// tests hold an add, a remove and an endpoint `admin.trust.set` --
    /// once its overlay is written and before its answer
    /// (`a_remove_beside_a_held_add_answers_removed_after_the_add`), until the returned
    /// [`PublishHold`] is released or dropped: how a test puts another
    /// request beside a write in flight. A move refused before its write
    /// does not take the hold
    /// (`a_hold_is_taken_by_the_first_write_that_reaches_its_publish`); a
    /// second call before the first hold is taken replaces it
    /// (`a_second_hold_replaces_an_untaken_first`). TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn hold_next_endpoint_publish(&self) -> Result<PublishHold, TransportError> {
        let (reached_tx, reached) = oneshot::channel();
        let (release, release_rx) = oneshot::channel();
        self.ask(|reply| Request::HoldEndpointPublish(reached_tx, release_rx, reply))
            .await?;
        Ok(PublishHold {
            reached: Some(reached),
            release,
        })
    }

    /// Make the next overlay writes, trust or endpoint, meet `faults`, one each, in
    /// order: how a test reaches a write that fails after its rename,
    /// which no permission can produce. TEST BUILDS ONLY.
    ///
    /// # Errors
    /// `BackendUnavailable` once the runtime has stopped.
    #[cfg(feature = "test-hooks")]
    pub async fn fail_overlay_writes(
        &self,
        faults: Vec<OverlayFault>,
    ) -> Result<(), TransportError> {
        self.ask(|reply| Request::FailOverlayWrites(faults, reply))
            .await
    }
}

impl TransportRuntime for ComposedRuntime {
    fn local_identity(&self) -> LocalIdentity {
        self.identity.clone()
    }

    fn capabilities(&self) -> TransportCapabilities {
        self.capabilities.clone()
    }

    async fn health(&self) -> Result<HealthReport, TransportError> {
        self.ask(Request::Health).await
    }

    async fn connectivity(&self) -> Result<ConnectivitySummary, TransportError> {
        self.ask(Request::Connectivity)
            .await?
            .ok_or(TransportError::BackendUnavailable)
    }

    async fn peers(&self) -> Result<Vec<PeerSummary>, TransportError> {
        self.ask(Request::Peers).await
    }

    async fn next_event(&mut self) -> Option<TransportEvent> {
        self.events.recv().await
    }

    async fn shutdown(self) -> Result<(), TransportError> {
        self.stop().await.map(drop)
    }
}

struct Driver {
    /// This profile's own `PeerId`, which no bootstrap address may name
    /// (ADR-0062 decision 1, `own_peer`).
    local: TransportIdentity,
    swarm: SwarmRuntime,
    /// Every in-process session holding `events` is owed each disconnect
    /// and the runtime's state, and is woken by what is queued for it.
    notices: SessionNotices,
    discovery: Discovery,
    requests: mpsc::Receiver<Request>,
    events: mpsc::Sender<TransportEvent>,
    dropped: Arc<AtomicU64>,
    /// Each connected logical peer's path, from the substrate's per-peer
    /// events; bounded by the substrate's connection ceiling.
    paths: BTreeMap<TransportIdentity, PeerPath>,
    /// The summary last announced, compared without its timestamp.
    last_summary: Option<ConnectivitySummary>,
    clock: Box<dyn Fn() -> u64 + Send>,
    /// The OPERATOR'S list in force, the local peer bound: the ONE copy
    /// the operator form of `admin.trust.set` is made to (ADR-0032). Who
    /// may connect is the admission set, this list united with every
    /// endpoint's own sets (ADR-0067 decision 6): read it through
    /// [`Driver::admitted`], never from this field, and replace it only
    /// through [`Driver::put_trust`], which refreshes that cache.
    trust: PeerTrustPolicy,
    /// The infrastructure set the profile configured, republished
    /// unchanged with every trust change: `admin.trust` does not reach it.
    infrastructure: InfrastructureSet,
    /// `config.yaml`'s `trust.allowed_peers` as the runtime started with
    /// it: what the overlay is a delta against.
    configured: BTreeSet<TransportIdentity>,
    /// The trust overlay as last written, normalised: `trust` is
    /// (configured ∪ added) ∖ revoked of it.
    overlay: TrustOverlay,
    /// Where the overlay is kept; `None` in a test construction.
    overlay_file: Option<PathBuf>,
    /// `config.yaml` as the runtime started with it: its endpoints are
    /// what the endpoint overlay is a delta against, and the whole
    /// profile is what a moved overlay is composed over and validated.
    authored: ProfileConfig,
    /// The endpoint overlay as last written, normalised: the substrate's
    /// endpoints are `authored`'s with it composed over them. Replaced
    /// only through [`Driver::put_endpoint_overlay`], which refreshes
    /// [`Driver::admitted`].
    endpoint_overlay: EndpointOverlay,
    /// The admission set as a policy, the ONE reader of who the gate has
    /// state for (`CONNECTIVITY.md` section 19): the peer rows, the
    /// recorded outcomes, the refusals' de-duplication and the class a
    /// connectivity line names a peer by all read it. CACHED, since it is
    /// read on every swarm event and every refused reconnect target and
    /// derived from `trust`, `endpoint_overlay` and `authored`; set at
    /// the start and by [`Driver::refresh_admitted`] wherever `trust` or
    /// `endpoint_overlay` is replaced (`authored` never is), so it is
    /// never older than its sources
    /// (`tests/endpoint_set.rs`, `every_trust_write_is_in_the_next_peer_list`).
    admitted: PeerTrustPolicy,
    /// Where the endpoint overlay is kept; `None` in a test construction.
    endpoint_overlay_file: Option<PathBuf>,
    /// The profile's paths, where an add reads its key file's header;
    /// `None` in a test construction.
    profile_paths: Option<ProfilePaths>,
    /// Where both overlay files' directory walk stops.
    trust_boundary: TrustBoundary,
    /// The failures the next overlay writes meet, in order (test builds).
    #[cfg(feature = "test-hooks")]
    overlay_faults: std::collections::VecDeque<OverlayFault>,
    /// How many of the next publishes fail as if the substrate were gone
    /// (test builds).
    #[cfg(feature = "test-hooks")]
    publish_faults: usize,
    /// The hold the next endpoint-set write's publish waits on (test
    /// builds).
    #[cfg(feature = "test-hooks")]
    endpoint_publish_hold: Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>,
    /// How many of the next book removals answer "kept" (test builds).
    #[cfg(feature = "test-hooks")]
    kept_forgets: usize,
    /// Whether the event-driven connectivity announce is skipped (test
    /// builds).
    #[cfg(feature = "test-hooks")]
    withhold_announcements: bool,
    /// The bootstrap-peers overlay as it is in force (ADR-0062).
    bootstrap: BootstrapOverlay,
    bootstrap_file: Option<PathBuf>,
    /// Whether and how `config.yaml` authors the static-bootstrap
    /// provider, and its entries.
    static_how: StaticAuthoring,
    static_authored: Vec<String>,
    /// The static relays' and AutoNAT servers' addresses: with the
    /// authored and the overlay's entries, every operator input a removal
    /// is checked against.
    operator_inputs: Vec<String>,
    /// Removed addresses the book could not let go yet (a live quarantine
    /// the table had no room for), asked again each round.
    pending_forget: PendingForgets,
    /// Each allowlisted peer's last dial outcome (`CONNECTIVITY.md` §19).
    outcomes: LastOutcomes,
    /// Each allowlisted peer's last reconnect refusal, logged on change.
    refusals: ReconnectRefusals,
    /// Per key, the write admission whose write was last applied: what
    /// refuses an older port's late write (`write_order`).
    writes: LastWrites,
    /// Held for its drop alone: the driver's loop returning, a panic
    /// unwinding or the task aborted each drops the driver, and with it
    /// this sender, which closes the owner's `ended` channel.
    _ended_on_drop: watch::Sender<()>,
}

impl Driver {
    /// The round `start` runs before the runtime serves: every address
    /// the profile configures offered to the book, then the round a tick
    /// runs (`a_configured_peer_is_not_unknown_before_the_first_tick`).
    async fn first_round(&mut self) {
        // The summary the substrate starts with reaches Kademlia before
        // any edge does, so its evidence is the substrate's word from the
        // first round and not only the provider's default. Nothing is
        // announced: an edge is a change, and none has happened.
        if let Ok(status) = self.swarm.status(None).await {
            self.discovery.set_connectivity(&status.connectivity);
        }
        let now = (self.clock)();
        self.discovery.pump_configured_whole(now);
        self.discovery_round().await;
    }

    async fn run(mut self, interval: Duration) {
        let mut tick = tokio::time::interval(interval);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // ONE PERIOD ON, not at once: `start` ran the first round. An
        // interval's first tick completes at once; taken here, it is not
        // a second round (and no `now + interval` can overflow).
        tick.tick().await;
        let mut shutdown_reply = None;
        // The default, until a shutdown request names its own.
        let mut shutdown_grace = interweave_transport_libp2p::runtime::SHUTDOWN_GRACE;
        // The state a session opened before anything changed is owed.
        self.publish_state().await;
        loop {
            tokio::select! {
                event = self.swarm.next_event() => match event {
                    Some(event) => self.on_swarm_event(event).await,
                    None => break,
                },
                request = self.requests.recv() => match request {
                    Some(Request::Shutdown(grace, reply)) => {
                        shutdown_grace = grace;
                        shutdown_reply = Some(reply);
                        break;
                    }
                    #[cfg(feature = "test-hooks")]
                    Some(Request::EndDriver(reply)) => {
                        let _ = reply.send(());
                        break;
                    }
                    Some(request) => self.answer(request).await,
                    None => break,
                },
                _ = tick.tick() => {
                    self.discovery_round().await;
                    // Discovery's health has no event of its own: the
                    // round is where it is re-read.
                    self.publish_state().await;
                }
            }
        }
        // THE SUBSTRATE STOPS FIRST, AND WHAT IT SAID IS READ BEFORE THE
        // LAST WRITE. `select!` picks among ready branches at random, so a
        // shutdown asked right after `PeerConnected` could win over the
        // `RouteConfirmed` queued behind it, and the final flush then
        // wrote a cache that never saw the route (#137 re-review N1).
        // Draining what was ready and THEN stopping still lost what the
        // substrate emitted in between; `SwarmRuntime::shutdown` returns
        // what nobody read -- the backlog whole, oldest first, up to four
        // times the event capacity, counting anything past that -- so
        // discovery sees it before its final flush (`shutdown_returns_the_events_nobody_read` in the
        // libp2p crate; end to end,
        // `a_reached_peer_survives_a_restart_through_the_peer_cache`).
        // Only discovery reads them: the consumer is told nothing more
        // once the runtime is shutting down.
        let unread = match self.swarm.shutdown_within(shutdown_grace).await {
            Ok(report) => {
                // What the report could not keep is counted with the
                // other events this runtime dropped, not discarded
                // unsaid (#139 review F10).
                count_backlog(&self.dropped, report.dropped);
                report.events
            }
            Err(_) => Vec::new(),
        };
        // Every session's wait is ended HERE, after the substrate's
        // shutdown grace above: during the grace, sessions' commands are
        // still answered `Ok`, so a `ready` resolved then would hand its
        // caller an `events` with nothing to say and a loop of the two
        // would spin (#180 review F5). From here each `ready` resolves and
        // its `events` answers `BackendUnavailable`
        // (`in_process_ready_is_woken_well_inside_its_recheck`). THE
        // ORDERING ITSELF IS NOT PINNED: that test reads the wait after
        // the stop returns, and holding a substrate inside its grace needs
        // an exchange in flight; a move of this line above the shutdown
        // fails nothing.
        self.notices.end();
        let now = (self.clock)();
        for event in &unread {
            let _ = self.discovery.on_swarm_event(event, now);
        }
        self.discovery.shutdown(now);
        if let Some(reply) = shutdown_reply {
            let _ = reply.send(self.dropped.load(Ordering::Relaxed));
        }
    }

    fn emit(&self, event: TransportEvent) {
        if self.events.try_send(event).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    async fn on_swarm_event(&mut self, event: SwarmEvent) {
        let now = (self.clock)();
        if self.discovery.on_swarm_event(&event, now) {
            return;
        }
        let observed_at = wall_ms();
        match event {
            SwarmEvent::Connected { peer, path } => {
                crate::gate::connected(Who::of(&peer, &self.admitted, &self.infrastructure), path);
                self.refusals.forget(&peer);
                self.outcomes
                    .record(&self.admitted, &peer, LastOutcome::Connected);
                self.paths.insert(peer.clone(), path);
                self.notices.connected(&peer, path, observed_at);
                self.emit(TransportEvent::PeerConnected {
                    peer,
                    path,
                    observed_at,
                });
                // A first connection can move the summary -- a relayed one
                // adds to `active_relayed_peer_paths` -- so it is announced
                // here as a path change and a disconnect are, not left to
                // the next discovery round.
                self.announce_connectivity().await;
            }
            SwarmEvent::PeerPathChanged {
                peer,
                previous,
                current,
                reason,
            } => self.post_path_change(peer, previous, current, reason).await,
            SwarmEvent::Disconnected { peer, reason } => {
                crate::gate::disconnected(
                    Who::of(&peer, &self.admitted, &self.infrastructure),
                    reason,
                );
                self.paths.remove(&peer);
                self.notices.disconnected(&peer, reason);
                self.emit(TransportEvent::PeerDisconnected {
                    peer,
                    reason_class: reason,
                    observed_at,
                });
                self.announce_connectivity().await;
            }
            // Wake-ups only: what was queued is the substrate's, taken by
            // the session's `events`, which records the route from what
            // it drains (`SessionNotices::drained_from`).
            SwarmEvent::DirectDelivered { endpoint, .. } => self.notices.delivered_to(&endpoint),
            SwarmEvent::BroadcastDelivered { session, .. }
            | SwarmEvent::LeaseNoticeOwed { session } => self.notices.wake(&session),
            SwarmEvent::DialFailed {
                peer: Some(peer),
                class,
                ..
            } => {
                crate::gate::dial_failed(
                    Who::of(&peer, &self.admitted, &self.infrastructure),
                    class,
                );
                self.outcomes
                    .record(&self.admitted, &peer, LastOutcome::of_class(class));
            }
            SwarmEvent::DialFailed {
                peer: None, class, ..
            } => crate::gate::dial_failed(Who::Class("unidentified"), class),
            SwarmEvent::RetryScheduled {
                peer,
                origin,
                attempt,
                delay_ms,
                peer_backoff,
            } => crate::gate::retry_scheduled(
                Who::of(&peer, &self.admitted, &self.infrastructure),
                origin,
                attempt,
                delay_ms,
                peer_backoff,
            ),
            SwarmEvent::AddressQuarantined { peer, for_ms } => {
                crate::gate::quarantined(
                    Who::of(&peer, &self.admitted, &self.infrastructure),
                    for_ms,
                );
                self.outcomes
                    .record(&self.admitted, &peer, LastOutcome::IdentityMismatch);
            }
            SwarmEvent::ConnectivityChanged { .. }
            | SwarmEvent::RelayReservationChanged { .. }
            | SwarmEvent::RelayStandingChanged { .. }
            | SwarmEvent::HolePunch { .. }
            | SwarmEvent::NetworkChanged { .. } => self.announce_connectivity().await,
            _ => {}
        }
    }

    /// A peer's path changed: recorded, owed to the sessions with a route
    /// to it, emitted to the consumer, and the summary re-announced.
    async fn post_path_change(
        &mut self,
        peer: TransportIdentity,
        previous: PeerPath,
        current: PeerPath,
        reason: PathChange,
    ) {
        let observed_at = wall_ms();
        self.paths.insert(peer.clone(), current);
        let reason = match reason {
            PathChange::DirectEstablished => PathChangeReason::DirectEstablished,
            PathChange::HolePunched => PathChangeReason::Dcutr,
            PathChange::DirectLost => PathChangeReason::DirectLost,
        };
        self.notices
            .path_changed(&peer, previous, current, reason_class(reason), observed_at);
        self.emit(TransportEvent::PeerPathChanged {
            peer,
            previous,
            current,
            reason,
            observed_at,
        });
        self.announce_connectivity().await;
    }

    /// `ConnectivityChanged` when the summary moved: an edge
    /// notification, not a history (`CONNECTIVITY.md` §5), so a summary
    /// equal to the last one but for its timestamp is not announced.
    async fn announce_connectivity(&mut self) {
        if self.announcements_withheld() {
            return;
        }
        let Ok(status) = self.swarm.status(None).await else {
            return;
        };
        let summary = status.connectivity;
        // Kademlia's reachability evidence is fed by the `publish_state`
        // this announce ends with, from its own status read, not here.
        let unchanged = self.last_summary.as_ref().is_some_and(|last| {
            ConnectivitySummary {
                updated_at: summary.updated_at,
                ..last.clone()
            } == summary
        });
        if !unchanged {
            self.last_summary = Some(summary.clone());
            self.emit(TransportEvent::ConnectivityChanged { summary });
        }
        self.publish_state().await;
    }

    /// The aggregate health, from whether the substrate answered its
    /// status and from discovery's own.
    fn health_report(&self, transport_answers: bool) -> HealthReport {
        let transport = if transport_answers {
            interweave_transport_api::Health::Healthy
        } else {
            interweave_transport_api::Health::Unavailable
        };
        HealthReport::from_components(vec![
            ComponentHealth {
                component: Component::Transport,
                health: transport,
            },
            ComponentHealth {
                component: Component::Discovery,
                health: self.discovery.health(),
            },
        ])
    }

    /// Owe the sessions the runtime's state when it changed: the health
    /// an admin port reads and the summary, normalized.
    async fn publish_state(&mut self) {
        let status = self.swarm.status(None).await.ok();
        // KADEMLIA'S REACHABILITY EVIDENCE IS FED HERE, from this status
        // read, and the provider takes each summary whole
        // (`a_relay_reservation_makes_a_server_mode_kademlia_healthy_and_its_loss_degraded`).
        // Its callers are the driver's loop as it opens, the end of every
        // connectivity announce, and every round the tick runs (a round
        // asked for through the test hook `ComposedRuntime::discovery_round`
        // publishes nothing, and `first_round` feeds from its own read
        // before its round); the tick's round is what moves the
        // provider when the libp2p runtime dropped a relay event under its
        // base-capacity rule (`buffer_informational`) and no announce ran
        // (`a_lost_reservation_edge_degrades_server_mode_kademlia_from_the_round_read`).
        // The health read just below is the manager's, which learns the
        // provider's change from a later round's drain, so the published
        // aggregate trails the provider's own health rather than moving
        // with it.
        if let Some(status) = status.as_ref() {
            self.discovery.set_connectivity(&status.connectivity);
        }
        let health = self.health_report(status.is_some()).aggregate;
        self.notices
            .server_state(health, status.map(|status| status.connectivity));
    }

    async fn answer(&mut self, request: Request) {
        match request {
            // THE TRANSPORT COMPONENT IS ASKED, not assumed: healthy when
            // the substrate answers its status, unavailable when it cannot.
            // This driver answering proved only that the DRIVER runs; a
            // substrate that had ended could still be reported healthy in
            // the window before the driver saw its event stream close
            // (the owner's review of c283e375, P3-1). A task that has
            // stopped cannot answer at all -- the caller then gets
            // `BackendUnavailable`. No test reaches the window itself: the
            // substrate cannot be ended under a live driver from outside.
            Request::Health(reply) => {
                let answers = self.swarm.status(None).await.is_ok();
                let _ = reply.send(self.health_report(answers));
            }
            Request::Connectivity(reply) => {
                let summary = self.swarm.status(None).await.ok().map(|s| s.connectivity);
                let _ = reply.send(summary);
            }
            Request::Peers(reply) => {
                let _ = reply.send(
                    self.paths
                        .iter()
                        .map(|(peer, path)| PeerSummary {
                            peer: peer.clone(),
                            path: *path,
                        })
                        .collect(),
                );
            }
            Request::Diagnostics(reply) => {
                let substrate = self.swarm.status(None).await.ok();
                let peers = self.peer_rows().await;
                // Either read failing answers no diagnostics at all, as
                // a substrate that does not answer always has: an empty
                // row set would read as "no allowlisted peer".
                let _ = reply.send(substrate.zip(peers).map(|(substrate, peers)| Diagnostics {
                    substrate,
                    discovery: self.discovery.diagnostics(),
                    events_dropped: self.dropped.load(Ordering::Relaxed),
                    peer_notices: self.notices.diagnostics(),
                    peers,
                }));
            }
            Request::Shutdown(_, reply) => {
                let _ = reply.send(self.dropped.load(Ordering::Relaxed));
            }
            Request::Drain(reply) => {
                let _ = reply.send(self.swarm.drain().await.is_ok());
            }
            // Handled by `run`, which ends the loop on it; answered here
            // only for completeness.
            #[cfg(feature = "test-hooks")]
            Request::EndDriver(reply) => {
                let _ = reply.send(());
            }
            Request::Trust(reply) => {
                let _ = reply.send(TrustAdminView {
                    local_peer: self.trust.local_peer().cloned(),
                    allowed: self.operator_rows(),
                });
            }
            Request::EndpointTrust(endpoint, direction, reply) => {
                let _ = reply.send(self.endpoint_trust(&endpoint, direction));
            }
            Request::SetEndpointTrust(by, endpoint, peer, allowed, reply) => {
                let _ = reply.send(self.set_endpoint_trust(&by, endpoint, peer, allowed).await);
            }
            Request::SeedEndpointTrust(endpoint, reply) => {
                let _ = reply.send(self.seed_endpoint_trust(endpoint).await);
            }
            Request::SetTrust(by, peer, allowed, reply) => {
                let _ = reply.send(self.set_trust(&by, peer, allowed).await);
            }
            Request::SetEndpointEnabled(endpoint, enabled, reply) => {
                let moved =
                    self.endpoint_overlay
                        .set_enabled(&self.authored.endpoints, &endpoint, enabled);
                let fault = self.take_publish_fault();
                let commander = self.swarm.commander();
                let publish = async move {
                    if fault {
                        return Err(TransportError::BackendUnavailable);
                    }
                    // AN ADD LEFT AHEAD is judged by the overlay, which
                    // holds it: the registry's not-registered is
                    // agreement, no lease to revoke (LOCAL-IPC.md
                    // `set_advertise`, ruled 2026-11-26;
                    // `a_set_of_an_add_left_ahead_is_kept_and_registered_by_the_retried_add`).
                    match commander
                        .set_endpoint_enabled(endpoint, enabled)
                        .await
                        .map_err(|_| TransportError::BackendUnavailable)?
                    {
                        Err(TransportError::EndpointUnknown) => Ok(None),
                        answer => answer,
                    }
                };
                let _ = reply.send(self.set_endpoints("set_enabled", moved, publish).await);
            }
            Request::SetDefaultEndpoint(endpoint, reply) => {
                let _ = reply.send(self.set_default_endpoint(endpoint).await);
            }
            Request::AddEndpoint(key, alias, kinds, reply) => {
                let _ = reply.send(self.add_endpoint(key, alias, kinds).await);
            }
            Request::RemoveEndpoint(endpoint, reply) => {
                let _ = reply.send(self.remove_endpoint(endpoint).await);
            }
            Request::SetEndpointAdvertise(endpoint, advertise, reply) => {
                let _ = reply.send(self.set_endpoint_advertise(endpoint, advertise).await);
            }
            Request::SetEndpointAlias(endpoint, alias, reply) => {
                let _ = reply.send(self.set_endpoint_alias(endpoint, alias).await);
            }
            Request::AddBootstrap(by, address, reply) => {
                let _ = reply.send(self.add_bootstrap(&by, address).await);
            }
            Request::AddBootstraps(by, addresses, reply) => {
                let _ = reply.send(self.add_bootstraps(&by, addresses).await);
            }
            Request::RemoveBootstrap(by, address, reply) => {
                let _ = reply.send(self.remove_bootstrap(&by, address).await);
            }
            Request::Bootstrap(reply) => {
                let _ = reply.send(self.bootstrap_rows());
            }
            Request::OwnAddresses(reply) => {
                // Selected and floored in the Swarm task, the one place
                // that does (ADR-0062 decision 4); passed on untouched.
                let own = self
                    .swarm
                    .own_addresses()
                    .await
                    .map_err(|_| TransportError::BackendUnavailable);
                let _ = reply.send(own);
            }
            #[cfg(feature = "test-hooks")]
            Request::InjectPathChange(peer, previous, current, reply) => {
                self.post_path_change(peer, previous, current, PathChange::HolePunched)
                    .await;
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::OperatorHolds(address, reply) => {
                let held = match (
                    interweave_profile_config::split_peer_multiaddr(&address),
                    address.parse(),
                ) {
                    (Ok((_, peer)), Ok(parsed)) => self.swarm.operator_holds(&peer, &parsed),
                    _ => false,
                };
                let _ = reply.send(held);
            }
            #[cfg(feature = "test-hooks")]
            Request::FailOverlayWrites(faults, reply) => {
                self.overlay_faults = faults.into();
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::FailPublishes(count, reply) => {
                self.publish_faults = count;
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::HoldEndpointPublish(reached, release, reply) => {
                self.endpoint_publish_hold = Some((reached, release));
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::KeepForgets(count, reply) => {
                self.kept_forgets = count;
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::HeldForgets(reply) => {
                let _ = reply.send(self.pending_forget.len());
            }
            #[cfg(feature = "test-hooks")]
            Request::DiscoveryRound(reply) => {
                self.discovery_round().await;
                let _ = reply.send(());
            }
            #[cfg(feature = "test-hooks")]
            Request::WithholdConnectivityAnnouncements(withhold, reply) => {
                self.withhold_announcements = withhold;
                let _ = reply.send(());
            }
        }
    }

    /// Publish `next` to the substrate: whether it changed, or
    /// `BackendUnavailable` -- or, test builds only, the failure a test
    /// queued for the next publish.
    async fn publish(&mut self, next: PeerTrustPolicy) -> Result<bool, TransportError> {
        if self.take_publish_fault() {
            return Err(TransportError::BackendUnavailable);
        }
        let sources = self.sources(next, &self.endpoint_overlay)?;
        self.swarm
            .set_trust(sources)
            .await
            .map(|_closed| true)
            .map_err(|_| TransportError::BackendUnavailable)
    }

    /// The trust sources `operator` and `overlay`'s own sets make: the
    /// admission set derived from them (ADR-0067 decision 6).
    /// `InvalidArgument` past the admission set's bound, which every
    /// write refuses before it publishes.
    fn sources(
        &self,
        operator: PeerTrustPolicy,
        overlay: &EndpointOverlay,
    ) -> Result<TrustSources, TransportError> {
        let composed = overlay.apply(&self.authored.endpoints);
        TrustSources::per_endpoint(
            operator,
            crate::translate::own_sets(overlay, &composed),
            self.infrastructure.clone(),
        )
        .map_err(|_| TransportError::InvalidArgument)
    }

    /// Whether the next publish is to fail as if the substrate were gone
    /// (test builds only), counting it off.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            clippy::unused_self,
            clippy::missing_const_for_fn,
            reason = "the test-hooks build reads and counts self.publish_faults"
        )
    )]
    fn take_publish_fault(&mut self) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.publish_faults > 0 {
            self.publish_faults -= 1;
            return true;
        }
        false
    }

    /// Whether the event-driven announce is to be skipped (test builds
    /// only): the driver then holds what it holds when the substrate
    /// dropped every event that would have run it.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            clippy::unused_self,
            clippy::missing_const_for_fn,
            reason = "the test-hooks build reads self.withhold_announcements"
        )
    )]
    fn announcements_withheld(&self) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.withhold_announcements {
            return true;
        }
        false
    }

    /// Whether the next book removal is to answer "kept" (test builds
    /// only), counting it off.
    #[cfg_attr(
        not(feature = "test-hooks"),
        expect(
            clippy::unused_self,
            clippy::missing_const_for_fn,
            reason = "the test-hooks build reads and counts self.kept_forgets"
        )
    )]
    fn take_kept_forget(&mut self) -> bool {
        #[cfg(feature = "test-hooks")]
        if self.kept_forgets > 0 {
            self.kept_forgets -= 1;
            return true;
        }
        false
    }

    /// Write `overlay` to `path`: the endpoint overlay's own write, or --
    /// test builds only -- the next fault a test queued for it.
    fn write_endpoint_overlay(
        &mut self,
        overlay: &EndpointOverlay,
        path: &std::path::Path,
    ) -> Result<(), EndpointOverlayError> {
        #[cfg(feature = "test-hooks")]
        if let Some(fault) = self.overlay_faults.pop_front() {
            return match fault {
                OverlayFault::Clean => overlay.write_within(path, &self.trust_boundary),
                OverlayFault::BeforeRename => Err(EndpointOverlayError::Write(PersistError::Io(
                    std::io::Error::other("an injected failure before the rename"),
                ))),
                OverlayFault::AfterRename => {
                    overlay.write_within(path, &self.trust_boundary)?;
                    Err(EndpointOverlayError::Write(PersistError::Unsynced(
                        std::io::Error::other("an injected failure to sync the directory"),
                    )))
                }
            };
        }
        overlay.write_within(path, &self.trust_boundary)
    }

    /// One endpoint set, `admin.endpoints.<what>`: the overlay's move
    /// `moved` written, then `publish` -- the substrate's own set --
    /// awaited, with the trust overlay's write discipline verbatim
    /// (ADR-0028 A 2026-10-11).
    ///
    /// WRITTEN BEFORE PUBLISHED: a set answered `ok` survives a crash,
    /// and a set whose write fails changes nothing -- not the runtime,
    /// not a lease, not what the next start loads. A move refused by the
    /// overlay (an unknown endpoint, a disabled default) is refused
    /// before anything is written, as the substrate would refuse it. A
    /// set the overlay already records still publishes: the overlay can
    /// be ahead of the runtime (below), and the substrate's set changes
    /// nothing when it already agrees.
    ///
    /// THE PREVIOUS OVERLAY IS PUT BACK whenever the new one may be on
    /// disk and the set is not answered `ok` -- a failed publish, or a
    /// write that installed it and then failed -- so the next start
    /// loads what the runtime holds. A restore that fails before its
    /// rename leaves the overlay AHEAD: answered `Internal`, a warning
    /// logged, taking effect at the next start; every later set is a
    /// move on the overlay kept on disk. The runtime is not stopped on a
    /// disk fault.
    async fn set_endpoints<T>(
        &mut self,
        what: &'static str,
        moved: Result<Option<EndpointOverlay>, EndpointOverlayError>,
        publish: impl Future<Output = Result<T, TransportError>>,
    ) -> Result<T, TransportError> {
        self.set_endpoints_noting(what, moved, publish).await.0
    }

    /// [`Self::set_endpoints`] with what its audit needs beside the
    /// answer: whether the overlay write itself failed and the set was put
    /// back, so nothing changed (`true`: audited `unwritten`), as against
    /// a publish that failed after a write that landed or an overlay left
    /// ahead of the runtime (`false`: audited `failed`), the trust
    /// overlay's distinction (`Driver::set_trust`).
    async fn set_endpoints_noting<T>(
        &mut self,
        what: &'static str,
        moved: Result<Option<EndpointOverlay>, EndpointOverlayError>,
        publish: impl Future<Output = Result<T, TransportError>>,
    ) -> (Result<T, TransportError>, bool) {
        let overlay = match moved {
            Ok(overlay) => overlay,
            Err(EndpointOverlayError::Unknown) => {
                return (Err(TransportError::EndpointUnknown), false);
            }
            Err(EndpointOverlayError::Disabled) => {
                return (Err(TransportError::EndpointDisabled), false);
            }
            Err(_) => return (Err(TransportError::Internal), false),
        };
        // A MOVE THE NEXT START WOULD REFUSE IS REFUSED NOW, nothing
        // written: the composed profile is validated as the start
        // validates it, so a set answered `ok` never makes that start
        // fatal -- the trust overlay's bound, for every rule that reads
        // the enabled set (#261 review F1).
        if let Some(moved) = &overlay {
            let mut composed = self.authored.clone();
            composed.endpoints = moved.apply(&self.authored.endpoints);
            // The Android rule that some identity is enabled is the
            // start's, not `validate`'s (`ENDPOINTS.md`, A 2026-11-21), so
            // it is asked here too, of the same predicate: a set leaving
            // no identity enabled -- only an authored route that is
            // neither the named entry nor an added one -- is refused.
            if !composed.validate().is_empty()
                || composed
                    .runtime
                    .require_android_identity(&self.authored.endpoints, moved)
                    .is_err()
            {
                return (Err(TransportError::InvalidArgument), false);
            }
        }
        let written = match (&overlay, self.endpoint_overlay_file.clone()) {
            (Some(overlay), Some(path)) => self.write_endpoint_overlay(overlay, &path).err(),
            _ => None,
        };
        let unwritten = written.is_some();
        let published = if written.is_some() {
            Err(TransportError::Internal)
        } else {
            // The test hold waits INSIDE the publish, as the substrate's
            // own step does, so a driver that answered beside a write in
            // flight would answer beside a held one too
            // (`a_remove_beside_a_held_add_answers_removed_after_the_add`).
            #[cfg(feature = "test-hooks")]
            let publish = {
                let hold = self.endpoint_publish_hold.take();
                async move {
                    if let Some((reached, release)) = hold {
                        let _ = reached.send(());
                        let _ = release.await;
                    }
                    publish.await
                }
            };
            publish.await
        };
        // A write that failed before its rename left the previous file:
        // nothing to put back.
        let restore = match &written {
            Some(e) => e.installed(),
            None => published.is_err(),
        };
        if let (true, Some(new), Some(path)) =
            (restore, &overlay, self.endpoint_overlay_file.clone())
        {
            let previous = self.endpoint_overlay.clone();
            if let Err(e) = self.write_endpoint_overlay(&previous, &path)
                && !e.installed()
            {
                tracing::warn!(
                    "admin.endpoints.{what}: the endpoint overlay is ahead of the runtime; \
                     the set takes effect at the next start"
                );
                self.put_endpoint_overlay(new.clone());
                return (Err(TransportError::Internal), false);
            }
        }
        let answer = match published {
            Ok(answer) => answer,
            Err(e) => return (Err(e), unwritten),
        };
        if let Some(overlay) = overlay {
            self.put_endpoint_overlay(overlay);
        }
        (Ok(answer), false)
    }

    /// Add a bootstrap address (ADR-0062 decision 1): the all-or-none add
    /// of one line, so the two methods cannot answer one line apart.
    async fn add_bootstrap(
        &mut self,
        by: &Admission,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        Ok(
            match self
                .add_lines(by, vec![address], "admin.peers.add_address")
                .await?
            {
                AddressesChange::Added(lines) => match lines.as_slice() {
                    [LineChange::Added] => AddressChange::Added,
                    [LineChange::Unchanged] => AddressChange::Unchanged,
                    _ => return Err(TransportError::Internal),
                },
                AddressesChange::Refused { reason, detail, .. } => {
                    AddressChange::Refused { reason, detail }
                }
            },
        )
    }

    /// Add every one of `addresses` as a bootstrap address or none
    /// (ADR-0062 decisions 1 and 4). The whole list is checked before
    /// anything is written, and each refusal is an answer naming its rule
    /// and -- but for the provider's -- the line: every line's grammar,
    /// the configuration's whole entry rule; then every line's `PeerId`
    /// against this profile's own, since a row for oneself is one nothing
    /// can dial, whoever the caller; then an authored `enabled:
    /// false` provider; then every line against ADR-0052 rule 2's
    /// special-use floor, applied HERE whoever the caller, since the
    /// operator set an address enters is admitted at every store door
    /// whatever its class; then the provider's bound, counting only new
    /// lines; then, every other rule admitting the list, every line's
    /// address against the last applied write's admission (`write_order`:
    /// `superseded`, audited). A line already present, or repeated,
    /// changes nothing -- and still stands, so it is ordered. The
    /// accepted lines are written to the overlay in ONE write, so a kill
    /// leaves all or none, before they reach the running provider and the
    /// operator's door, and before the answer.
    async fn add_bootstraps(
        &mut self,
        by: &Admission,
        addresses: Vec<String>,
    ) -> Result<AddressesChange, TransportError> {
        self.add_lines(by, addresses, "admin.peers.add_addresses")
            .await
    }

    /// [`Self::add_bootstraps`], audited under `method`'s name.
    async fn add_lines(
        &mut self,
        by: &Admission,
        addresses: Vec<String>,
        method: &'static str,
    ) -> Result<AddressesChange, TransportError> {
        if addresses.is_empty() || addresses.len() > MAX_ADDRESSES_PER_ADD {
            return Err(TransportError::InvalidArgument);
        }
        let refused = |reason, line, detail: String| {
            Ok(AddressesChange::Refused {
                reason,
                line,
                detail,
            })
        };
        for (line, address) in addresses.iter().enumerate() {
            if let Err(why) = entry_grammar(address) {
                return refused(AddressRefusal::Grammar, Some(line), why.to_owned());
            }
        }
        for (line, address) in addresses.iter().enumerate() {
            if interweave_profile_config::split_peer_multiaddr(address)
                .is_ok_and(|(_, peer)| peer == self.local)
            {
                return refused(
                    AddressRefusal::OwnPeer,
                    Some(line),
                    "the address names this node's own PeerId".to_owned(),
                );
            }
        }
        if self.static_how == StaticAuthoring::Disabled {
            return refused(
                AddressRefusal::ProviderDisabled,
                None,
                "config.yaml authors the static-bootstrap provider enabled: false".to_owned(),
            );
        }
        for (line, address) in addresses.iter().enumerate() {
            if let Some(ip) = interweave_transport_runtime::reachability::special_use_host(address)
            {
                return refused(
                    AddressRefusal::SpecialUse,
                    Some(line),
                    format!("{ip} is in a special-use range (ADR-0052 rule 2)"),
                );
            }
        }
        let (moved, added) = match self.bootstrap.add_all(&self.static_authored, &addresses) {
            Ok(moved) => moved,
            Err((MoveRefusal::Grammar(why), line)) => {
                return refused(AddressRefusal::Grammar, Some(line), why.to_owned());
            }
            Err((MoveRefusal::Bound, line)) => {
                return refused(
                    AddressRefusal::Bound,
                    Some(line),
                    "authored and added entries would pass 64".to_owned(),
                );
            }
            Err((MoveRefusal::Authored, _)) => return Err(TransportError::Internal),
        };
        let keys = || addresses.iter().cloned().map(WriteKey::Address);
        if let Some(line) = keys().position(|key| self.writes.superseded(by, &key)) {
            audit_superseded(method, &addresses[line]);
            return refused(
                AddressRefusal::Superseded,
                Some(line),
                "a later admin connection's write for this address stands".to_owned(),
            );
        }
        let lines = added
            .iter()
            .map(|&new| {
                if new {
                    LineChange::Added
                } else {
                    LineChange::Unchanged
                }
            })
            .collect();
        let Some(moved) = moved else {
            self.writes.applied(by, keys());
            return Ok(AddressesChange::Added(lines));
        };
        self.commit_bootstrap(moved)?;
        // Written, so it stands from here, whatever the door says below.
        self.writes.applied(by, keys());
        let new_lines = || {
            addresses
                .iter()
                .zip(&added)
                .filter_map(|(address, &new)| new.then_some(address))
        };
        // A removal still pending for a new line is dropped at its retry,
        // which reads the overlay written above (`PendingForgets::due`).
        for address in new_lines() {
            let (_, peer) = interweave_profile_config::split_peer_multiaddr(address)
                .map_err(|_| TransportError::Internal)?;
            let parsed = address.parse().map_err(|_| TransportError::Internal)?;
            // The operator's door, beside the provider: the book takes the
            // address now, and every store door admits it (ADR-0052 rule 9).
            self.swarm
                .add_address(peer, parsed)
                .await
                .map_err(|_| TransportError::BackendUnavailable)?;
        }
        Ok(AddressesChange::Added(lines))
    }

    /// Remove a bootstrap address: an authored one is refused by name, an
    /// absent one changes nothing, and a removed one leaves the overlay,
    /// the running provider, the operator's door and the book, so it is
    /// dialled no more without a restart (ADR-0062 decision 2).
    async fn remove_bootstrap(
        &mut self,
        by: &Admission,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        let moved = match self.bootstrap.remove(&self.static_authored, &address) {
            Ok(moved) => moved,
            Err(MoveRefusal::Authored) => {
                return Ok(AddressChange::Refused {
                    reason: AddressRefusal::Authored,
                    detail: "the address is config.yaml's; edit config.yaml to remove it"
                        .to_owned(),
                });
            }
            Err(_) => return Err(TransportError::Internal),
        };
        // Superseded after the authored refusal, as the add checks it
        // after every other rule; a removal that changes nothing still
        // stands, so it is ordered.
        let key = WriteKey::Address(address.clone());
        if self.writes.superseded(by, &key) {
            audit_superseded("admin.peers.remove_address", &address);
            return Ok(AddressChange::Refused {
                reason: AddressRefusal::Superseded,
                detail: "a later admin connection's write for this address stands".to_owned(),
            });
        }
        let Some(moved) = moved else {
            self.writes.applied(by, [key]);
            return Ok(AddressChange::Unchanged);
        };
        self.commit_bootstrap(moved)?;
        self.writes.applied(by, [key]);
        // Under an authored `enabled: false` nothing of the overlay reached
        // the door or the book this run (`with_added_bootstrap`), so there
        // is nothing of its to undo; a route another source taught the
        // book stays (#367 re-review F7).
        if self.static_how == StaticAuthoring::Disabled {
            return Ok(AddressChange::Removed);
        }
        if let Ok((_, peer)) = interweave_profile_config::split_peer_multiaddr(&address)
            && !self.forget(&peer, &address).await
        {
            self.pending_forget.hold(peer, address);
        }
        Ok(AddressChange::Removed)
    }

    /// Take `address` out of the operator's door and the book; `false`
    /// while the book keeps it (a live quarantine it cannot hand over).
    async fn forget(&mut self, peer: &TransportIdentity, address: &str) -> bool {
        if self.take_kept_forget() {
            return false;
        }
        let Ok(parsed) = address.parse() else {
            return true;
        };
        // Every operator input that remains, the overlay already without
        // this address: the door closes only if none of them names the
        // route (`OperatorSet::remove_unless_named`).
        let still_named = self.operator_named();
        self.swarm
            .forget_address(peer.clone(), parsed, &still_named)
            .await
            .unwrap_or(true)
    }

    /// Every operator input as it is now: the static relays' and AutoNAT
    /// servers' addresses, the authored entries and the overlay's.
    fn operator_named(&self) -> Vec<String> {
        self.operator_inputs
            .iter()
            .chain(&self.static_authored)
            .chain(self.bootstrap.peers())
            .cloned()
            .collect()
    }

    /// `moved` written, then given to the running provider; on a failed
    /// write -- or a provider that refuses the entries -- the previous
    /// overlay is put back where the new one may be on disk, and the
    /// change is answered `Internal` with nothing changed (written before
    /// published, ADR-0028).
    fn commit_bootstrap(&mut self, moved: BootstrapOverlay) -> Result<(), TransportError> {
        if let Some(path) = self.bootstrap_file.clone()
            && let Err(e) = self.write_bootstrap(&moved, &path)
        {
            if e.installed() {
                let previous = self.bootstrap.clone();
                let _ = self.write_bootstrap(&previous, &path);
            }
            tracing::warn!("admin.peers: the bootstrap overlay could not be written: {e}");
            return Err(TransportError::Internal);
        }
        // NO PROVIDER RUNS under an authored `enabled: false`: the add is
        // refused before this, and a removal of an entry that provider
        // emits to nobody changes the overlay alone (ADR-0062 decision 2;
        // `a_disabled_provider_refuses_the_add_and_lists_the_overlay_as_not_dialled`).
        let published = if self.static_how == StaticAuthoring::Disabled {
            Ok(())
        } else {
            moved
                .composed(&self.static_authored)
                .iter()
                .map(|peer| static_entry(peer))
                .collect::<Result<Vec<_>, _>>()
                .and_then(|entries| self.discovery.set_static_entries(entries, (self.clock)()))
        };
        if let Err(e) = published {
            if let Some(path) = self.bootstrap_file.clone() {
                let previous = self.bootstrap.clone();
                let _ = self.write_bootstrap(&previous, &path);
            }
            tracing::warn!("admin.peers: the static-bootstrap provider refused the change: {e}");
            return Err(TransportError::Internal);
        }
        self.bootstrap = moved;
        Ok(())
    }

    fn write_bootstrap(
        &self,
        overlay: &BootstrapOverlay,
        path: &std::path::Path,
    ) -> Result<(), BootstrapOverlayError> {
        overlay.write_within(path, &self.trust_boundary)
    }

    /// Every bootstrap address, authored first, then added, each marked
    /// dialled unless an authored `enabled: false` provider emits nothing.
    fn bootstrap_rows(&self) -> Vec<BootstrapAddress> {
        let dialled = self.static_how != StaticAuthoring::Disabled;
        self.static_authored
            .iter()
            .map(|a| (a, AddressSource::Authored))
            .chain(
                self.bootstrap
                    .peers()
                    .iter()
                    .map(|a| (a, AddressSource::Added)),
            )
            .map(|(address, source)| BootstrapAddress {
                address: address.clone(),
                source,
                dialled,
            })
            .collect()
    }

    /// Write `overlay` to `path`: the overlay's own write, or -- test
    /// builds only -- the next fault a test queued for it.
    fn write_overlay(
        &mut self,
        overlay: &TrustOverlay,
        path: &std::path::Path,
    ) -> Result<(), OverlayError> {
        #[cfg(feature = "test-hooks")]
        if let Some(fault) = self.overlay_faults.pop_front() {
            return match fault {
                OverlayFault::Clean => overlay.write_within(path, &self.trust_boundary),
                OverlayFault::BeforeRename => Err(OverlayError::Write(PersistError::Io(
                    std::io::Error::other("an injected failure before the rename"),
                ))),
                OverlayFault::AfterRename => {
                    overlay.write_within(path, &self.trust_boundary)?;
                    Err(OverlayError::Write(PersistError::Unsynced(
                        std::io::Error::other("an injected failure to sync the directory"),
                    )))
                }
            };
        }
        overlay.write_within(path, &self.trust_boundary)
    }

    /// The operator's list as `admin.trust.list` rows: every peer with
    /// where it comes from. Exact, not a default: the list is
    /// (configured ∪ added) ∖ revoked, so a listed peer the configuration
    /// does not name is an administered one.
    fn operator_rows(&self) -> Vec<TrustedPeer> {
        self.trust
            .allowed_peers()
            .map(|peer| TrustedPeer {
                peer: peer.clone(),
                persisted: self.overlay_file.is_some(),
                source: if self.configured.contains(peer) {
                    TrustSource::Configured
                } else {
                    TrustSource::Administered
                },
            })
            .collect()
    }

    /// The admission set as it stands: the operator's list united with
    /// the endpoint overlay's own sets. `None` only past its bound, which
    /// every write refuses before it publishes.
    fn admission(&self) -> Option<PeerTrustPolicy> {
        self.sources(self.trust.clone(), &self.endpoint_overlay)
            .ok()
            .map(|sources| sources.peers)
    }

    /// Recompute [`Self::admitted`] from its sources: the admission set,
    /// or the operator's list alone past the set's bound, which every
    /// write refuses before it publishes, so only a start can be there and
    /// it refuses first.
    fn refresh_admitted(&mut self) {
        self.admitted = self.admission().unwrap_or_else(|| self.trust.clone());
    }

    /// Replace the endpoint overlay, and the admission set cached from it.
    fn put_endpoint_overlay(&mut self, overlay: EndpointOverlay) {
        self.endpoint_overlay = overlay;
        self.refresh_admitted();
    }

    /// Replace the operator's list, and the admission set cached from it.
    fn put_trust(&mut self, trust: PeerTrustPolicy) {
        self.trust = trust;
        self.refresh_admitted();
    }

    /// After a change from `before`: discovery offers the admission set,
    /// and a peer that left it -- the last set that held it -- has its
    /// sessions' routes, outcomes and refusals forgotten, as a revoke did
    /// when the node held one list (ADR-0067 decision 6, A 2026-11-19).
    fn trust_changed(&mut self, before: Option<PeerTrustPolicy>) {
        let Some(after) = self.admission() else {
            return;
        };
        if let Some(before) = before {
            for peer in before.allowed_peers() {
                if !after.decide(peer).is_allowed() {
                    self.notices.revoked(peer);
                    self.outcomes.forget(peer);
                    self.refusals.forget(peer);
                }
            }
        }
        self.discovery.set_trust(after);
    }

    /// The configured endpoint `endpoint`, authored or added, composed.
    fn configured_endpoint(
        &self,
        endpoint: &EndpointId,
    ) -> Result<interweave_profile_config::EndpointConfig, TransportError> {
        self.endpoint_overlay
            .apply(&self.authored.endpoints)
            .entries
            .into_iter()
            .find(|entry| &entry.id == endpoint)
            .ok_or(TransportError::EndpointUnknown)
    }

    /// What an authored filter admits now: the operator's list, or an
    /// authored `static_subset` as it narrows that list. The seed of an
    /// endpoint's first own set (LOCAL-IPC.md, the endpoint dimension).
    fn admitted_by(&self, policy: &EndpointTrustPolicy) -> Vec<TransportIdentity> {
        match policy {
            EndpointTrustPolicy::InheritProfileTrust => {
                self.trust.allowed_peers().cloned().collect()
            }
            EndpointTrustPolicy::StaticSubset { allowed_peers } => allowed_peers
                .iter()
                .filter(|peer| self.trust.decide(peer).is_allowed())
                .cloned()
                .collect(),
        }
    }

    /// One direction of `endpoint`'s effective set: its own set when the
    /// overlay carries one, every row administered; else an authored
    /// `static_subset` as it narrows the operator's list, every row
    /// configured; else the operator's list, its rows with their sources.
    fn endpoint_trust(
        &self,
        endpoint: &EndpointId,
        direction: interweave_local_client_api::TrustDirection,
    ) -> Result<interweave_local_client_api::EndpointTrustView, TransportError> {
        use interweave_local_client_api::{EndpointSetKind, EndpointTrustView, TrustDirection};
        let entry = self.configured_endpoint(endpoint)?;
        if let Some((inbound, outbound)) = self.endpoint_overlay.own_sets(endpoint) {
            let set = match direction {
                TrustDirection::Inbound => inbound,
                TrustDirection::Outbound => outbound,
            };
            return Ok(EndpointTrustView {
                set: EndpointSetKind::Own,
                allowed: set
                    .peers()
                    .iter()
                    .map(|peer| TrustedPeer {
                        peer: peer.clone(),
                        persisted: self.endpoint_overlay_file.is_some(),
                        source: TrustSource::Administered,
                    })
                    .collect(),
            });
        }
        let policy = match direction {
            TrustDirection::Inbound => &entry.inbound,
            TrustDirection::Outbound => &entry.outbound,
        };
        Ok(match policy {
            EndpointTrustPolicy::InheritProfileTrust => EndpointTrustView {
                set: EndpointSetKind::Inherited,
                allowed: self.operator_rows(),
            },
            EndpointTrustPolicy::StaticSubset { .. } => EndpointTrustView {
                set: EndpointSetKind::Authored,
                allowed: self
                    .admitted_by(policy)
                    .into_iter()
                    .map(|peer| TrustedPeer {
                        peer,
                        persisted: true,
                        source: TrustSource::Configured,
                    })
                    .collect(),
            },
        })
    }

    /// The audit line of an endpoint-dimension set (LOCAL-IPC.md: it
    /// carries the endpoint).
    fn audit_endpoint_set(
        endpoint: &EndpointId,
        peer: &TransportIdentity,
        allowed: bool,
        outcome: &str,
    ) {
        tracing::info!(
            target: AUDIT_TARGET,
            endpoint = endpoint.as_str(),
            peer = peer.as_str(),
            allowed,
            outcome,
            "admin.trust.set"
        );
    }

    /// Publish `overlay`'s trust sources from a commander, for
    /// [`Self::set_endpoints`]: `Ok(true)` once published, `Ok(false)`
    /// when there is nothing to publish.
    fn publish_sources(
        &mut self,
        sources: Option<TrustSources>,
    ) -> impl Future<Output = Result<bool, TransportError>> + use<> {
        let fault = self.take_publish_fault();
        let commander = self.swarm.commander();
        async move {
            if fault {
                return Err(TransportError::BackendUnavailable);
            }
            match sources {
                Some(sources) => commander
                    .set_trust(sources)
                    .await
                    .map(|_closed| true)
                    .map_err(|_| TransportError::BackendUnavailable),
                None => Ok(false),
            }
        }
    }

    /// `admin.trust.set {endpoint, peer, allowed}`: the peer into or out of
    /// BOTH members of the endpoint's own set, the first write creating it
    /// from what the endpoint admitted. Refused as the operator form is --
    /// an allow of the local peer, the admission set's bound -- and past
    /// the sets' row bound; superseded per (endpoint, peer); written before
    /// published. A REVOKE of the local peer is answered as any revoke, as
    /// the operator form's is: a row for it that reached an own set (a
    /// hand edit, an identity replaced) is removable through the API
    /// (`a_revoke_of_the_local_peer_removes_its_row`).
    async fn set_endpoint_trust(
        &mut self,
        by: &Admission,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        let entry = self.configured_endpoint(&endpoint)?;
        if allowed && self.trust.local_peer() == Some(&peer) {
            Self::audit_endpoint_set(&endpoint, &peer, allowed, "refused");
            return Err(TransportError::InvalidArgument);
        }
        let moved = match self.endpoint_overlay.set_peer(
            &self.authored.endpoints,
            &endpoint,
            self.admitted_by(&entry.inbound),
            self.admitted_by(&entry.outbound),
            &peer,
            allowed,
        ) {
            Ok(moved) => moved,
            Err(EndpointOverlayError::Unknown) => return Err(TransportError::EndpointUnknown),
            Err(_) => {
                Self::audit_endpoint_set(&endpoint, &peer, allowed, "refused");
                return Err(TransportError::InvalidArgument);
            }
        };
        let sources = match &moved {
            Some(moved) => match self.sources(self.trust.clone(), moved) {
                Ok(sources) => Some(sources),
                Err(refused) => {
                    Self::audit_endpoint_set(&endpoint, &peer, allowed, "refused");
                    return Err(refused);
                }
            },
            None => None,
        };
        let key = WriteKey::EndpointPeer(endpoint.clone(), peer.clone());
        if self.writes.superseded(by, &key) {
            Self::audit_endpoint_set(&endpoint, &peer, allowed, "superseded");
            return Ok(TrustChange::Refused(TrustRefusal::Superseded));
        }
        let before = self.admission();
        let publish = self.publish_sources(sources);
        let (published, unwritten) = self
            .set_endpoints_noting("trust.set", Ok(moved), publish)
            .await;
        let outcome = match &published {
            Ok(true) => "changed",
            Ok(false) => "unchanged",
            Err(TransportError::InvalidArgument) => "refused",
            Err(_) if unwritten => "unwritten",
            Err(_) => "failed",
        };
        Self::audit_endpoint_set(&endpoint, &peer, allowed, outcome);
        // APPLIED is what stands, changed or already so; a write that
        // changed nothing on disk or in the runtime orders nothing.
        let changed = published?;
        self.writes.applied(by, [key]);
        if changed {
            self.trust_changed(before);
        }
        Ok(TrustChange::Set)
    }

    /// `admin.trust.seed {endpoint}`: the first write's copy alone --
    /// `present`, nothing written, when the overlay already carries a set
    /// for the endpoint, an empty one included.
    async fn seed_endpoint_trust(
        &mut self,
        endpoint: EndpointId,
    ) -> Result<interweave_local_client_api::TrustSeed, TransportError> {
        use interweave_local_client_api::TrustSeed;
        use interweave_profile_config::endpoint_overlay::Seeded;
        let audit = |outcome: &str| {
            tracing::info!(
                target: AUDIT_TARGET,
                endpoint = endpoint.as_str(),
                outcome,
                "admin.trust.seed"
            );
        };
        let entry = self.configured_endpoint(&endpoint)?;
        let seeded = match self.endpoint_overlay.seed_sets(
            &self.authored.endpoints,
            &endpoint,
            self.admitted_by(&entry.inbound),
            self.admitted_by(&entry.outbound),
        ) {
            Ok(seeded) => seeded,
            Err(EndpointOverlayError::Unknown) => return Err(TransportError::EndpointUnknown),
            Err(_) => {
                audit("refused");
                return Err(TransportError::InvalidArgument);
            }
        };
        let moved = match seeded {
            Seeded::AlreadyPresent => {
                audit("present");
                return Ok(TrustSeed::Present);
            }
            Seeded::Created(moved) => moved,
        };
        let sources = match self.sources(self.trust.clone(), &moved) {
            Ok(sources) => sources,
            Err(refused) => {
                audit("refused");
                return Err(refused);
            }
        };
        let publish = self.publish_sources(Some(sources));
        let (published, unwritten) = self
            .set_endpoints_noting("trust.seed", Ok(Some(moved)), publish)
            .await;
        audit(match &published {
            Ok(_) => "seeded",
            Err(TransportError::InvalidArgument) => "refused",
            Err(_) if unwritten => "unwritten",
            Err(_) => "failed",
        });
        published?;
        Ok(TrustSeed::Seeded)
    }

    /// Allow `peer` or revoke it, and publish the result to the substrate.
    /// When the write removes the peer from the admission set -- the last
    /// set that held it (ADR-0067 decision 6) -- the substrate closes its
    /// connections, forgets its cached directory and reports its
    /// disconnect with the `policy` reason, and every session forgets its
    /// routes, so its path changes are owed to none until a new exchange
    /// makes one (`a_revocation_forgets_the_sessions_routes`); a peer an
    /// endpoint's own set still holds stays connected. A change the policy
    /// refuses, or one that changes nothing, publishes nothing.
    ///
    /// EVERY SET THAT REACHES THE DRIVER IS LOGGED, under
    /// [`AUDIT_TARGET`], whatever came of it (ADR-0012's consequence,
    /// LOCAL-IPC.md `admin.trust.set`): the peer, the request and its
    /// outcome -- changed, unchanged, refused (by the policy, or by the
    /// bound of an overlay left ahead), failed, or
    /// unwritten (the overlay write failed, so nothing changed), or
    /// superseded (a later port's set for the peer stands, nothing
    /// written) -- timestamped by the host's log. A set that never reaches it is not:
    /// one refused at the port for want of `admin.trust`, or by the IPC
    /// server before the port, and one whose driver has gone; none of
    /// them changed anything. Who asked is not known here: every admin
    /// connection is the run-dir owner's (ADR-0037).
    async fn set_trust(
        &mut self,
        by: &Admission,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        let mut next = self.trust.clone();
        let decided = if allowed {
            next.allow(peer.clone())
                .map_err(|_| TransportError::InvalidArgument)
        } else {
            Ok(next.revoke(&peer))
        };
        // WRITTEN BEFORE PUBLISHED (ADR-0028 A 2026-10-07): a set answered
        // `ok` survives a crash, and a set whose write fails changes
        // nothing -- not the policy, not a connection, not a row, and not
        // what the next start loads. The move is asked of EVERY decided
        // set, not only one that changes the policy: the overlay can be
        // ahead of the policy (below), and a set the policy already
        // agrees with must still reach the file the next start loads
        // before it is answered `ok` (#215 review F3). In step, the move
        // is `None` exactly when the policy did not change.
        let overlay = match decided {
            Ok(_) => self.overlay.set(&self.configured, &peer, allowed),
            Err(_) => None,
        };
        // THE OVERLAY'S BOUND, beside the policy's: in step they are one
        // bound, but an overlay left ahead holds a peer the policy does
        // not, and an allow the policy admits could then put the next
        // start past it -- fatal there (#215 review, persistence P3).
        // Refused as the policy refuses at its own bound, nothing written.
        let (decided, overlay) = match (decided, overlay) {
            (Ok(_), Some(moved)) if moved.effective(&self.configured).is_err() => {
                (Err(TransportError::InvalidArgument), None)
            }
            // AND THE ADMISSION SET'S, which the operator's list shares
            // with every endpoint's own set (ADR-0067 decision 6): an
            // allow inside the list's bound can still put the union past
            // it, and is refused by name, nothing written.
            (Ok(true), _)
                if allowed && self.sources(next.clone(), &self.endpoint_overlay).is_err() =>
            {
                (Err(TransportError::InvalidArgument), None)
            }
            (decided, overlay) => (decided, overlay),
        };
        // SUPERSEDED, after every refusal of the policy's and before
        // anything is written: a set from a port admitted before the one
        // whose set for this peer was last applied would undo it
        // (`write_order`). An answer, never an error.
        let key = WriteKey::Peer(peer.clone());
        if decided.is_ok() && self.writes.superseded(by, &key) {
            tracing::info!(
                target: AUDIT_TARGET,
                peer = peer.as_str(),
                allowed,
                outcome = "superseded",
                "admin.trust.set"
            );
            return Ok(TrustChange::Refused(TrustRefusal::Superseded));
        }
        // `None` written, or the write's error: before its rename nothing
        // changed; after it (`installed`) the new overlay is on disk, and
        // is put back below exactly as after a failed publish.
        let written = match (&overlay, self.overlay_file.clone()) {
            (Some(overlay), Some(path)) => self.write_overlay(overlay, &path).err(),
            _ => None,
        };
        let unwritten = written.is_some();
        let published = match decided {
            Ok(_) if unwritten => Err(TransportError::Internal),
            Ok(true) => self.publish(next.clone()).await,
            other => other,
        };
        // THE PREVIOUS OVERLAY IS PUT BACK whenever the new one may be on
        // disk and the set is not answered `ok` -- a failed publish, or a
        // write that installed it and then failed -- so the next start
        // loads what the runtime holds. A restore that itself installs
        // and then fails to sync has put the previous bytes back, and
        // counts as restored. One that fails before its rename leaves the
        // overlay ahead of the runtime: it takes effect at the next start,
        // the answer is `Internal`, and the audit says `failed`, never
        // `unwritten`, since the file was written.
        let restore = matches!(published, Err(TransportError::BackendUnavailable))
            || written.as_ref().is_some_and(OverlayError::installed);
        // AHEAD, THE OVERLAY ON DISK IS THE ONE KEPT: every later set is a
        // move on the lists the next start will load, so this set does
        // take effect then, as the warning says, whatever sets follow it
        // (#215 review F3: kept from the old lists, the next set on any
        // peer rewrote them and the ahead change was lost).
        let mut ahead = false;
        if let (true, Some(new), Some(path)) = (restore, &overlay, self.overlay_file.clone()) {
            let previous = self.overlay.clone();
            if let Err(e) = self.write_overlay(&previous, &path)
                && !e.installed()
            {
                tracing::warn!(
                    "admin.trust.set: the trust overlay is ahead of the runtime; \
                     the set takes effect at the next start"
                );
                ahead = true;
                self.overlay = new.clone();
            }
        }
        let published = if ahead {
            Err(TransportError::Internal)
        } else {
            published
        };
        let outcome = match &published {
            Ok(true) => "changed",
            Ok(false) => "unchanged",
            Err(TransportError::InvalidArgument) => "refused",
            Err(_) if unwritten && !ahead => "unwritten",
            Err(_) => "failed",
        };
        tracing::info!(
            target: AUDIT_TARGET,
            peer = peer.as_str(),
            allowed,
            outcome,
            "admin.trust.set"
        );
        // APPLIED is what stands: the policy as asked, already so or
        // changed, or an overlay left ahead, which takes effect at the
        // next start whatever follows. A set that changed nothing on disk
        // or in the runtime orders nothing.
        if published.is_ok() || ahead {
            self.writes.applied(by, [key]);
        }
        let changed = published?;
        // ANSWERED `ok`, THE OVERLAY WRITTEN IS THE ONE KEPT -- whether or
        // not the policy moved. After a set left ahead, a set the policy
        // already agrees with still writes its move; kept only on a
        // policy change, the next set on any peer wrote the old lists
        // back and undid it (#215 re-review N2).
        if let Some(overlay) = overlay {
            self.overlay = overlay;
        }
        if changed {
            let before = self.admission();
            self.put_trust(next);
            // What a revoke takes away is decided by the admission set:
            // a peer an endpoint's own set still holds stays connected
            // and is forgotten by nothing (ADR-0067 decision 6).
            self.trust_changed(before);
        }
        Ok(TrustChange::Set)
    }

    /// One row per allowlisted peer: the substrate's deadlines beside the
    /// outcome recorded here. `None` when the substrate does not answer:
    /// unknown, never shown as an empty set or a row of unknowns, which
    /// would read as "no peer" or "nothing holds this peer".
    async fn peer_rows(&mut self) -> Option<Vec<PeerGateRow>> {
        let peers: Vec<TransportIdentity> = self.admitted.allowed_peers().cloned().collect();
        let gates = self.swarm.peer_gates(peers).await.ok()?;
        let rows = gates
            .into_iter()
            .map(|gate| PeerGateRow {
                last_outcome: self.outcomes.get(&gate.peer),
                connected: gate.connected,
                last_seen_ms: gate.last_seen_ms,
                backoff_until_ms: gate.backoff_until_ms,
                quarantined_until_ms: gate.quarantined_until_ms,
                route_held_until_ms: gate.route_held_until_ms,
                peer: gate.peer,
            })
            .collect();
        Some(rows)
    }

    /// Drain the providers, run Kademlia's schedule, and hand the book
    /// what changed -- through `learn`, the peer's door.
    async fn discovery_round(&mut self) {
        let now = (self.clock)();
        // A REMOVED ADDRESS IS ASKED AGAIN until the book lets it go: a
        // live quarantine leaves only into room the table can give it
        // (`ConnectionManager::forget_address`); one the operator named
        // again since is dropped (`PendingForgets::due`).
        let named = self.operator_named();
        for (peer, address) in self.pending_forget.due(&named) {
            if !self.forget(&peer, &address).await {
                self.pending_forget.hold(peer, address);
            }
        }
        for command in self.discovery.kademlia_commands(now) {
            let _ = self.swarm.kademlia(command).await;
        }
        self.discovery.pump(now);
        // The widenings count is read BEFORE the offers, so an offer the
        // book judged before a widening is recorded under the older count
        // and made again next round (`Discovery::changed_candidates`).
        let widenings = self.swarm.listener_widenings().count();
        for (peer, addresses) in self.discovery.changed_candidates(now, widenings) {
            let _ = self.swarm.learn(peer, addresses).await;
        }
        // AND DIALS THE PEERS THIS PROFILE WANTS a data-plane connection
        // to and has none with, on discovery's account
        // (`DiscoveryReconnect`); a peer in backoff is the gate's to
        // refuse.
        let paths = &self.paths;
        for peer in self
            .discovery
            .reconnect_targets(now, |p| paths.contains_key(p))
        {
            // A refusal is the peer's last outcome (`CONNECTIVITY.md`
            // §19); an admitted dial reports its own outcome as events,
            // and ends the refusal streak, so the next refusal is logged
            // again -- a hold that follows another names its own end
            // (#329 review F2).
            let refusal = match self.swarm.reconnect(peer.clone()).await {
                Ok(Ok(())) => {
                    self.refusals.admitted(&peer);
                    None
                }
                Ok(Err(refusal)) => Some(refusal),
                Err(_) => None,
            };
            if let Some(refusal) = refusal {
                let class = interweave_transport_libp2p::DialFailureClass::of_refusal(&refusal);
                if self.refusals.changed(&self.admitted, &peer, class) {
                    let who = Who::of(&peer, &self.admitted, &self.infrastructure);
                    // A HELD ROUTE IS NAMED WITH ITS END, read from the
                    // gate that holds it; asked only when the refusal
                    // changes, as the line itself is.
                    let held_until = if class
                        == interweave_transport_libp2p::DialFailureClass::Denied(
                            interweave_transport_runtime::DialDenial::RouteHeld,
                        ) {
                        self.swarm
                            .peer_gates(vec![peer.clone()])
                            .await
                            .ok()
                            .and_then(|rows| rows.into_iter().next())
                            .and_then(|row| row.route_held_until_ms)
                    } else {
                        None
                    };
                    match held_until {
                        Some(until) => crate::gate::reconnect_held(who, until),
                        None => crate::gate::reconnect_refused(who, class),
                    }
                }
                if let Some(outcome) = LastOutcome::of_refusal(&refusal) {
                    self.outcomes.record(&self.admitted, &peer, outcome);
                }
            }
        }
        self.discovery.flush(now);
    }
}

/// The operator inputs besides the bootstrap entries: a removed
/// bootstrap address keeps its place in the operator set while one of
/// these names the same route (ADR-0052 rule 9).
fn operator_inputs(substrate: &interweave_transport_libp2p::SubstrateConfig) -> Vec<String> {
    substrate
        .relay_client
        .iter()
        .flat_map(|c| c.static_relays.iter().map(|r| r.address.clone()))
        .chain(
            substrate
                .autonat_client
                .iter()
                .flat_map(|c| c.static_servers.iter().map(|s| s.address.clone())),
        )
        .collect()
}

/// The endpoint overlay over `configured`, normalised, what normalising
/// changed warned naming each entry; the empty overlay when the
/// composition keeps none. A present overlay that cannot be trusted stops
/// the start (ADR-0028 A 2026-10-11).
fn load_endpoint_overlay(
    options: &CompositionOptions,
    configured: &interweave_profile_config::EndpointsConfig,
) -> Result<EndpointOverlay, CompositionError> {
    let Some(path) = &options.endpoint_overlay_file else {
        return Ok(EndpointOverlay::default());
    };
    let (mut overlay, changes) =
        EndpointOverlay::load_within(path, configured, &options.trust_boundary)
            .map_err(CompositionError::EndpointOverlay)?;
    for change in &changes {
        tracing::warn!("the endpoint overlay was normalised at load: {change}");
    }
    // The added entries' keys read as `ProfileConfig::load` reads the
    // authored entries', so the key-missing line covers both (ADR-0067 A
    // 2026-12-13). A header that derives another id, or names one its own
    // key does not derive, loads key-missing, cause `mismatch`, and
    // refuses nothing (`read_added_keys`).
    if let Some(paths) = &options.profile_paths {
        overlay.read_added_keys(paths);
    }
    Ok(overlay)
}

/// The key-missing line, written where the start composes the endpoint
/// set, `config.yaml`'s entries with the overlay's applied (`ENDPOINTS.md`
/// §Configured endpoint set, ADR-0067 A 2026-12-13): one `warn` per
/// composed entry in the key-missing state, `config.yaml`'s and the
/// overlay's added alike,
/// with its `EndpointId`, its alias and the cause's class. Nothing read
/// from the file and no path: the cause is [`interweave_profile_config::KeyMissing::cause`]'s
/// closed set. It refuses nothing; the entry keeps its lease and routes.
/// An entry no load read (`NotRead`, a profile built in code) is not
/// named: unknown is not missing. Returns `endpoints`, so the start
/// composes and warns in one step.
fn warn_key_missing(
    endpoints: interweave_profile_config::EndpointsConfig,
) -> interweave_profile_config::EndpointsConfig {
    use interweave_profile_config::EndpointKeyState;
    for entry in &endpoints.entries {
        if let EndpointKeyState::Missing(why) = &entry.key_state {
            tracing::warn!(
                endpoint = %entry.id.as_str(),
                alias = entry.alias.as_ref().map_or("(none)", |a| a.as_str()),
                cause = why.cause(),
                "an endpoint loaded in the key-missing state: it keeps its lease and routes, \
                 and nothing signs for it"
            );
        }
    }
    endpoints
}

#[cfg(test)]
mod tests {
    use super::{anchored, count_backlog};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Duration;

    /// The backlog the substrate could not keep is added to what the
    /// consumer's queue already dropped, and the total is what is read.
    #[test]
    fn the_shutdown_backlog_is_added_to_the_dropped_total() {
        let dropped = AtomicU64::new(3);
        count_backlog(&dropped, 5);
        assert_eq!(dropped.load(Ordering::Relaxed), 8);
        count_backlog(&dropped, 0);
        assert_eq!(
            dropped.load(Ordering::Relaxed),
            8,
            "an empty backlog adds nothing"
        );
    }

    /// The clock is the start's wall reading plus monotonic time: it
    /// moves only forward with elapsed time (a system clock step after
    /// start cannot reach it), and a later start's reading continues
    /// from a later anchor, so persisted stamps compare across restarts.
    #[test]
    fn discovery_time_is_the_anchor_plus_monotonic_time() {
        let anchor = 1_790_000_000_000;
        assert_eq!(anchored(anchor, Duration::ZERO), anchor);
        assert_eq!(anchored(anchor, Duration::from_secs(90)), anchor + 90_000);
        assert!(anchored(anchor, Duration::from_millis(1)) > anchored(anchor, Duration::ZERO));
        let restarted_anchor = anchor + 3_600_000;
        assert!(
            anchored(restarted_anchor, Duration::ZERO) > anchored(anchor, Duration::from_secs(90)),
            "a restart an hour later reads later than the old process's last stamp"
        );
    }
}
