// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The transport runtime hosted in-process (plan §20 step 1): what the
//! Android app's foreground service starts, binds its clients to, and
//! stops -- the Stage 12 composition and its in-process
//! `LocalDataSession`/`LocalAdminPort` binding, not a second adapter
//! (§15 (3)), under the trust boundary the platform supplies (ADR-0028
//! A 2026-10-08).
//!
//! The Service owns the lifecycle and calls in from its own threads:
//! [`EmbeddedHost::start`], [`EmbeddedHost::wait_shutdown_requested`]
//! and [`EmbeddedHost::stop`] BLOCK, and must be called off any async
//! context -- a tokio runtime refuses to be driven from inside one.
//! What the Service's clients need to run the binding's futures is
//! [`EmbeddedHost::runtime`], so the process runs one executor, not two.
//!
//! ON DISK everything lies under one root the host creates owner-only,
//! `<app data dir>/interweave` ([`ProfilePaths::resolve_embedded`]), and
//! [`EmbeddedHost::paths`] carries that root and the boundary to every
//! caller that opens a private directory -- the human store's opener
//! included -- so a directory outside the root, the platform's `files/`
//! among them, is refused whoever asks.
//!
//! A PERSON'S BOOTSTRAP ADDRESS (ADR-0062) is added, removed and listed
//! through the binding, as a trust change is: an admin port holding
//! `AdminCapability::Peers` reaches the very function the daemon's
//! `admin.peers.*` methods serve, its special-use floor included, and
//! the overlay it writes lies under this root
//! (`the_host_adds_an_address_through_its_binding_and_keeps_it_under_its_root`).
//! The show side, `admin.peers.own_addresses`, is reached the same way,
//! selected and floored by the substrate, so the app filters nothing
//! (`the_host_shows_its_own_addresses_through_its_binding`).
//! A scan's all-or-none add, `admin.peers.add_addresses`, is the same
//! function's list form, refusing the whole list by its line with
//! nothing under the root written
//! (`the_host_adds_a_scan_all_or_none_through_its_binding`).

use std::path::PathBuf;
use std::time::Duration;

pub mod custody;

use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
pub use interweave_profile_config::availability_overlay::StayReachable;
use interweave_profile_config::availability_overlay::{self, AvailabilityError};
use interweave_profile_config::endpoint_overlay::{EndpointOverlay, EndpointOverlayError};
use interweave_profile_config::profile_format::{self, ProfileFormatError};
use interweave_profile_config::provision::{embedded_document, provision_identity};
pub use interweave_profile_config::runtime::AvailabilityMode;
use interweave_profile_config::sections::LogLevel;
use interweave_profile_config::trust_overlay::OverlayError;
use interweave_profile_config::{
    ConfigError, LoadError, PersistError, ProfileConfig, ProfileLock, ProfilePaths, TrustBoundary,
    endpoint_key, runtime::Deployment,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_composition::Ended as ComposedEnded;
use interweave_transport_composition::{
    AUDIT_TARGET, ComposedRuntime, CompositionError, CompositionOptions, InProcessBinding,
    SubstrateError,
};
pub use interweave_transport_composition::{NetworkView, ShutdownRequest};

/// Why [`EmbeddedHost::wait_shutdown_requested`] returned. The Service
/// answers each by stopping the host, and after
/// [`AvailabilityChanged`](Self::AvailabilityChanged) by starting it
/// again in the mode it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// An admin port, or the owner's own
    /// [`request_shutdown`](EmbeddedHost::request_shutdown), asked for a
    /// stop.
    ShutdownRequested(ShutdownRequest),
    /// The runtime stopped without being asked, its substrate gone.
    RuntimeEnded,
    /// The effective availability mode is no longer the one the host
    /// started in: the person's choice changed it
    /// ([`EmbeddedHost::set_availability`]), and the Service restarts in
    /// this mode rather than waiting for the next start (ADR-0041 A
    /// 2026-10-10).
    AvailabilityChanged(AvailabilityMode),
}

/// What the Service starts a host with.
pub struct EmbeddedLaunch {
    /// The app's data directory as the platform reports it -- on Android
    /// `Context.getDataDir()` -- never a hard-coded path: the trust
    /// boundary, resolved here once.
    pub app_data_dir: PathBuf,
    /// The profile's name; its `config.yaml` must already be in place
    /// under the host's configuration root, provisioned before the first
    /// start.
    pub profile: String,
    /// The profile's identity, supplied rather than read: on a device it
    /// is what [`custody::unlock`] gave back from the Keystore-wrapped
    /// record (plan §20 step 6), so the seed never rests in a file the
    /// host could read.
    pub identity: ProfileIdentity,
}

/// Why a host did not start or stop: one variant per cause a person can
/// act on, closed, so the Service maps each to its own stable message
/// and a new cause is a compile error there. The text is for the log
/// only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbeddedRefused {
    /// Another host holds the profile -- in another process, or in this
    /// one: a second [`EmbeddedHost::start`] while one runs is refused
    /// here, and the first keeps serving.
    LockHeld(String),
    /// The profile's `runtime.deployment` is not `embedded-android`.
    NotEmbedded,
    /// The profile has no identity yet -- the first-run document with no
    /// sealed key beside it, onboarding not having made one: always
    /// [`ConfigError::AndroidNoIdentity`], carried so the cause is the
    /// configuration's own by name. The person's remedy is onboarding.
    NoIdentity(ConfigError),
    /// The first-run document stands beside key files the start cannot
    /// finish the first identity from (ENDPOINTS.md M3): more than one
    /// `<id>.key`, or the one whose header does not read, names a custody
    /// this build does not know, or names another id than its file's, or
    /// a key directory that is not private. Nothing was written and the
    /// text names the fault, never anything read from a key file.
    EndpointKeys(String),
    /// `config.yaml` is missing, unreadable or fails validation, or it
    /// fails validation with the endpoint overlay composed over it (the
    /// text names the overlay).
    ProfileInvalid(String),
    /// The trust boundary, a private directory under it, or a private
    /// file in one (an overlay), is refused by ADR-0028's rules or lies
    /// outside the host's root.
    DirectoryRefused(String),
    /// The supplied identity carries no transport identity.
    IdentityRejected,
    /// The platform refused the runtime a listening socket: the socket,
    /// the bind or the listen answered `PermissionDenied` (EPERM or
    /// EACCES). On Android 17 an ungranted INTERNET runtime permission
    /// reads this way -- measured on a Pixel 9a, API 37 -- and so does a
    /// listener on a port below 1024 without the privilege, which this
    /// variant does not tell apart: a caller that shows the person a
    /// cause must check the permission itself to know which (agreed with
    /// the Android client's owner for its Service, plan §20). The text
    /// is for the log only.
    NetworkDenied(String),
    /// The runtime failed to start or to stop.
    Internal(String),
}

impl std::fmt::Display for EmbeddedRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::LockHeld(detail) => write!(f, "the profile is held by another host: {detail}"),
            Self::NotEmbedded => f.write_str("the profile's deployment is not embedded-android"),
            Self::NoIdentity(e) => write!(f, "the profile cannot start: {e}"),
            Self::EndpointKeys(detail) => write!(f, "the endpoint keys are refused: {detail}"),
            Self::ProfileInvalid(detail) => write!(f, "the profile cannot be used: {detail}"),
            Self::DirectoryRefused(detail) => write!(f, "a directory is refused: {detail}"),
            Self::IdentityRejected => f.write_str("the identity has no transport identity"),
            Self::NetworkDenied(detail) => {
                write!(f, "the platform refused a network socket: {detail}")
            }
            Self::Internal(detail) => write!(f, "the runtime failed: {detail}"),
        }
    }
}

impl std::error::Error for EmbeddedRefused {}

impl From<PersistError> for EmbeddedRefused {
    fn from(e: PersistError) -> Self {
        match e {
            PersistError::ProfileLocked { .. } => Self::LockHeld(e.to_string()),
            PersistError::DirectoryNotPrivate { .. } | PersistError::FileNotPrivate { .. } => {
                Self::DirectoryRefused(e.to_string())
            }
            // A directory absent or closed to this app is a directory a
            // person can act on; a full disk or an I/O error is not
            // (#241 review part 2 F2).
            PersistError::Io(ref io)
                if matches!(
                    io.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                Self::DirectoryRefused(e.to_string())
            }
            PersistError::InvalidProfileName { .. } => Self::ProfileInvalid(e.to_string()),
            _ => Self::Internal(e.to_string()),
        }
    }
}

impl From<LoadError> for EmbeddedRefused {
    fn from(e: LoadError) -> Self {
        match e {
            LoadError::ConfigDirUnguarded(_) | LoadError::ConfigFileUnguarded { .. } => {
                Self::DirectoryRefused(e.to_string())
            }
            LoadError::ProfileFormat(e) => Self::from(e),
            _ => Self::ProfileInvalid(e.to_string()),
        }
    }
}

impl From<ProfileFormatError> for EmbeddedRefused {
    fn from(e: ProfileFormatError) -> Self {
        match e {
            // A file the person cannot have written is the directory's
            // fault, as an overlay's is.
            ProfileFormatError::NotPrivate { .. } => Self::DirectoryRefused(e.to_string()),
            ProfileFormatError::Read(io) => Self::from(PersistError::Io(io)),
            ProfileFormatError::Write(persist) => Self::from(persist),
            // A newer app's profile: the message names the file and both
            // formats, and the person's remedy is that newer app.
            ProfileFormatError::Newer { .. }
            | ProfileFormatError::TooLarge
            | ProfileFormatError::Parse(_) => Self::ProfileInvalid(e.to_string()),
        }
    }
}

impl From<AvailabilityError> for EmbeddedRefused {
    fn from(e: AvailabilityError) -> Self {
        match e {
            AvailabilityError::NotPrivate { .. } => Self::DirectoryRefused(e.to_string()),
            AvailabilityError::Read(io) => Self::from(PersistError::Io(io)),
            AvailabilityError::Write(persist) => Self::from(persist),
            AvailabilityError::Config(load) => Self::from(load),
            AvailabilityError::TooLarge | AvailabilityError::Parse(_) => {
                Self::ProfileInvalid(e.to_string())
            }
        }
    }
}

impl From<CompositionError> for EmbeddedRefused {
    fn from(e: CompositionError) -> Self {
        match e {
            CompositionError::Substrate(SubstrateError::ListenDenied(_)) => {
                Self::NetworkDenied(e.to_string())
            }
            CompositionError::InvalidProfile(_)
            | CompositionError::Unhonoured { .. }
            | CompositionError::EndpointOverlayConflicts(_) => Self::ProfileInvalid(e.to_string()),
            CompositionError::TrustOverlay(OverlayError::NotPrivate { .. })
            | CompositionError::EndpointOverlay(EndpointOverlayError::NotPrivate { .. }) => {
                Self::DirectoryRefused(e.to_string())
            }
            _ => Self::Internal(e.to_string()),
        }
    }
}

/// THE START'S HALF OF M3 (ENDPOINTS.md, form 1 to form 2): when
/// `config.yaml` is form 1 and `endpoint-keys/` holds exactly one sealed
/// first key, write form 2 for it and say so. Under the profile lock, which
/// the caller holds: [`EmbeddedHost::start`] calls it under its own, and the
/// app's start without network, which reaches no host, under one it takes.
///
/// The key is whatever `<id>.key` stands there, judged by its HEADER alone
/// ([`endpoint_key::read_header`]: a custody this build knows, the id its
/// public key derives) and by its name being that id; the host reads no
/// body and mints nothing -- onboarding made and sealed the key. No key
/// leaves form 1 for the caller's `AndroidNoIdentity`; more than one, or
/// a key that fails its header or its name, refuses by name
/// ([`EmbeddedRefused::EndpointKeys`]); a refusal writes nothing
/// (`a_start_finishes_m3_beside_one_sealed_key`,
/// `a_start_on_form_1_refuses_what_it_cannot_finish`). Other
/// names in the directory (a writer's temporary, a pending key) are not
/// keys (`endpoint_key::list_key_ids`).
///
/// # Errors
/// [`EmbeddedRefused::EndpointKeys`] for a key directory or key file it
/// cannot finish on, [`EmbeddedRefused::ProfileInvalid`] when form 2 cannot
/// be written; each writes nothing.
pub fn finish_first_identity(paths: &ProfilePaths) -> Result<bool, EmbeddedRefused> {
    // Form 1 is the document's exact text, as `provision_identity`
    // recognises it; any other document is the person's or form 2, and
    // is judged as it always was. The text is read plainly: `load` has
    // already judged the file's place and size, and a read that fails
    // here is no form 1 for the start to finish.
    let is_form_1 = std::fs::read_to_string(paths.config_file())
        .is_ok_and(|text| text == embedded_document(paths.profile()));
    if !is_form_1 {
        return Ok(false);
    }
    let fault = |e: endpoint_key::KeyFileError| EmbeddedRefused::EndpointKeys(e.to_string());
    let ids = endpoint_key::list_key_ids(paths).map_err(fault)?;
    let id = match ids.as_slice() {
        [] => return Ok(false),
        [id] => id,
        many => {
            return Err(EmbeddedRefused::EndpointKeys(format!(
                "{} key files stand beside the first-run document, and the first identity is one",
                many.len()
            )));
        }
    };
    match endpoint_key::read_header(paths, id).map_err(fault)? {
        Some(header) if header.endpoint() == id => {}
        Some(_) => {
            return Err(EmbeddedRefused::EndpointKeys(
                "the key file's header names another id than its file".to_owned(),
            ));
        }
        None => return Ok(false),
    }
    provision_identity(paths, id).map_err(|e| EmbeddedRefused::ProfileInvalid(e.to_string()))?;
    Ok(true)
}

/// The prefix every first-party target begins with: the crates' module
/// paths (`interweave_*`) and the named targets (`interweave::audit`,
/// `interweave::connectivity`).
const FIRST_PARTY: &str = "interweave";

/// Whether the embedded host's log sink admits a record of `target` at
/// `level` under the profile's `observability.log_level`: what the
/// daemon's log admits, so the platform's writer -- logcat, the app's to
/// choose -- carries the same lines (plan §20, carried from §18).
///
/// THE AUDIT TARGET ([`AUDIT_TARGET`]) at INFO WHATEVER THE LEVEL: each
/// trust change's record is the contract's, not a diagnostic
/// (`LOCAL-CLIENT.md` §5, A 2026-10-04). First-party targets at the
/// profile's level; every other crate's at it, capped at WARN.
/// `the_filter_admits_what_the_daemons_does` holds it to a copy of the
/// daemon's filter construction, and
/// `the_copy_is_the_daemons_construction` finds each of the daemon's
/// filter lines in the daemon's source and its counterpart in the copy,
/// so a change to either side of one of those lines fails there.
#[must_use]
pub fn log_admits(target: &str, level: tracing::Level, profile: LogLevel) -> bool {
    let configured = match profile {
        LogLevel::Error => tracing::Level::ERROR,
        LogLevel::Warn => tracing::Level::WARN,
        LogLevel::Info => tracing::Level::INFO,
        LogLevel::Debug => tracing::Level::DEBUG,
    };
    // `tracing` orders the more verbose level as the greater.
    let ceiling = if target.starts_with(AUDIT_TARGET) {
        tracing::Level::INFO
    } else if target.starts_with(FIRST_PARTY) {
        configured
    } else {
        std::cmp::min(configured, tracing::Level::WARN)
    };
    level <= ceiling
}

/// How long [`EmbeddedHost::start`] waits for the profile lock: not at
/// all. Two hosts of one profile in one process is the Service starting
/// twice, which is refused at once; a host that died with its process
/// left no holder, since the kernel releases the lock with it.
const LOCK_WAIT: Duration = Duration::ZERO;

/// The executor's worker threads: a fixed two rather than the daemon's
/// one per CPU, so a phone's runtime keeps a bounded thread count beside
/// the app's UI -- one for the substrate's driver and one for the
/// sessions' work. A choice, not a measurement: no device run has
/// shown whether two is too few or more than needed.
const WORKERS: usize = 2;

/// A running embedded transport runtime and what it holds.
pub struct EmbeddedHost {
    // DROPPED IN THIS ORDER (`Drop` below, `stop`): the runtime's tasks
    // first, then the executor, then the lock -- a lock released while
    // the runtime still writes its state would let a second host write
    // beside it. `kill_for_test` cancels the driver first, while the
    // request channel is open, so it begins no shutdown of its own.
    composed: Option<ComposedRuntime>,
    executor: Option<tokio::runtime::Runtime>,
    handle: tokio::runtime::Handle,
    sessions: InProcessBinding,
    paths: ProfilePaths,
    log_level: LogLevel,
    // THE AVAILABILITY CHOICE. `authored` is `config.yaml`'s field,
    // `started_in` the effective mode at start, and `availability` the
    // effective mode now, published so a waiter sees it move; writes are
    // serialised by `availability_writes`, so the file and the published
    // mode change together.
    authored: AvailabilityMode,
    started_in: AvailabilityMode,
    availability: tokio::sync::watch::Sender<AvailabilityMode>,
    availability_writes: std::sync::Mutex<()>,
    lock: Option<ProfileLock>,
}

impl EmbeddedHost {
    /// Resolve the profile under `launch.app_data_dir`, load and check
    /// it, take the profile lock, and start the composed runtime on an
    /// executor of the host's own.
    ///
    /// BLOCKS; call it off any async context.
    ///
    /// # Errors
    /// [`EmbeddedRefused`], naming the cause; nothing is left running.
    pub fn start(launch: EmbeddedLaunch) -> Result<Self, EmbeddedRefused> {
        let EmbeddedLaunch {
            app_data_dir,
            profile,
            identity,
        } = launch;
        identity
            .transport_identity()
            .map_err(|_| EmbeddedRefused::IdentityRejected)?;
        let boundary = TrustBoundary::new(&app_data_dir)?;
        let paths = ProfilePaths::resolve_embedded(&profile, boundary)?;
        let mut config = ProfileConfig::load(&paths)?;
        if config.runtime.deployment != Deployment::EmbeddedAndroid {
            return Err(EmbeddedRefused::NotEmbedded);
        }
        let lock = ProfileLock::acquire(&paths, LOCK_WAIT)?;
        // The marker read again under the lock (ADR-0028 A 2026-10-20),
        // since the runtime's start below writes the profile. What it
        // catches is narrower here than in the daemon: LOCK_WAIT is zero,
        // so a newer build holding the lock refuses this start `LockHeld`
        // (`a_second_start_is_refused_while_the_first_serves`), and only
        // one that raised the marker and let go between `load`'s
        // read and the acquire above reaches this line. No test reaches
        // that window (the daemon's lock wait is what lets its
        // `a_marker_raised_while_the_daemon_waits_for_the_lock_refuses_it_there`
        // reach its own), and on Android no second build runs against the
        // app's private profile at once; it is kept as the ruling's
        // under-lock read, not as a tested path.
        profile_format::require_supported(&paths)?;
        if finish_first_identity(&paths)? {
            config = ProfileConfig::load(&paths)?;
        }
        // THE START'S HALF OF THE LEASE RULE (architect-cto's ruling for
        // j185): the first-run document loads without an identity, and
        // a start on it that finds no sealed first key beside it (M3 above
        // finishes one that does) is refused by name before anything is
        // written,
        // judged on the endpoints the runtime would compose -- the
        // overlay read under the lock, in memory, as composition reads
        // it below (`a_start_on_form_1_is_refused_no_identity`).
        let overlay_file = EndpointOverlay::path_for(&paths);
        let (overlay, _) =
            EndpointOverlay::read_within(&overlay_file, &config.endpoints, paths.boundary())
                .map_err(CompositionError::EndpointOverlay)?;
        config
            .runtime
            .require_android_identity(&overlay.apply(&config.endpoints))
            .map_err(EmbeddedRefused::NoIdentity)?;
        // Read under the lock, so no other host is writing it. A present
        // overlay that cannot be trusted refuses the start, as the trust
        // overlay's does: read as absent, it would turn the person's
        // explicit opt-in off without their knowing.
        let authored = config.runtime.android.availability_mode;
        let started_in = availability_overlay::effective(
            authored,
            availability_overlay::read_within(
                &availability_overlay::path_for(&paths),
                paths.boundary(),
            )?,
        );
        let executor = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .thread_name("interweave-embedded")
            .enable_all()
            .build()
            .map_err(|e| EmbeddedRefused::Internal(e.to_string()))?;
        let composed = executor.block_on(ComposedRuntime::start(
            &identity,
            &config,
            CompositionOptions::from_profile(&config, &paths),
        ))?;
        // The profile-format marker raised to this build's (ADR-0028 A
        // 2026-10-20): the embedded host is the profile's state writer on
        // Android. Under the lock, once the runtime has started and before
        // the binding is handed out, as the daemon raises it: a start
        // refused before here writes nothing
        // (`a_listener_the_platform_refuses_is_network_denied`). A marker
        // above this build's was refused by `load` and again under the
        // lock.
        if let Err(e) = profile_format::raise(&paths) {
            let _ = executor.block_on(composed.stop());
            return Err(e.into());
        }
        Ok(Self {
            sessions: composed.sessions(),
            composed: Some(composed),
            handle: executor.handle().clone(),
            executor: Some(executor),
            paths,
            log_level: config.observability.log_level,
            authored,
            started_in,
            availability: tokio::sync::watch::Sender::new(started_in),
            availability_writes: std::sync::Mutex::new(()),
            lock: Some(lock),
        })
    }

    /// The in-process binding: `LocalDataSession` and `LocalAdminPort`,
    /// what the app's clients open their sessions on.
    #[must_use]
    pub fn binding(&self) -> InProcessBinding {
        self.sessions.clone()
    }

    /// The executor the binding's futures are driven on.
    #[must_use]
    pub fn runtime(&self) -> tokio::runtime::Handle {
        self.handle.clone()
    }

    /// The addresses the runtime bound at start, as the substrate
    /// reported them: for the Service's diagnostics, and for a peer
    /// that must be told where this one listens.
    #[must_use]
    pub fn listening(&self) -> Vec<String> {
        self.composed
            .as_ref()
            .map(|composed| composed.listening().to_vec())
            .unwrap_or_default()
    }

    /// What the platform's network callbacks hand in
    /// (`human-client-android.md` "network callbacks", §20 step 5): a
    /// SNAPSHOT of every usable address the platform reports, never a
    /// delta, and an empty view when it reports none -- offline, with the
    /// active network's DNS facts (`dns_servers`, `private_dns`). Pass a
    /// view when the addresses or the DNS facts change; a DNS-only change
    /// rebuilds the resolver unless the view carries no DNS facts and no
    /// strict Private DNS (unobserved: the resolver in use is kept), and
    /// is no network change. DNS facts naming no nameserver are not
    /// unobserved: the active network names none, and the empty resolver
    /// replaces the one in use (`CONNECTIVITY.md` §14, A 2026-10-20). A new network whose addresses equal the old ones
    /// is no change, and the connections that survived it prove
    /// themselves by their own keepalives. Until the first view the
    /// runtime knows the host's addresses from its wildcard listeners
    /// alone, which on Android poll every 10 s and may see nothing at
    /// all; with a view, a hand-over is seen at once.
    ///
    /// Callable from any thread, and does not wait: it is
    /// `ComposedRuntime::network_changed`, a snapshot slot where the
    /// latest view replaces one the runtime has not yet read
    /// (`the_latest_view_replaces_one_not_yet_read` pins the slot). After
    /// [`stop`](Self::stop) there is no
    /// host to call it on; while the runtime is stopping, a view goes
    /// nowhere.
    pub fn network_changed(&self, view: NetworkView) {
        if let Some(composed) = self.composed.as_ref() {
            composed.network_changed(view);
        }
    }

    /// The effective availability mode now: the person's choice when
    /// there is one, else `config.yaml`'s authored mode. What
    /// `interweave_profile_config::runtime::background_restart_requires_user_authentication`
    /// and the diagnostic take. Before a host starts, the same reading is
    /// `availability_overlay::effective_availability_mode`.
    #[must_use]
    pub fn availability(&self) -> AvailabilityMode {
        *self.availability.borrow()
    }

    /// Record the person's Stay-reachable choice: `Some` writes the
    /// overlay entry, `None` REMOVES it -- off is the entry's absence,
    /// never `foreground-only` written down (ADR-0041 A 2026-10-10), and
    /// [`StayReachable`] is the only value there is to write. The one
    /// write path; `config.yaml` is never written. When the effective
    /// mode moves away from the one the host started in,
    /// [`wait_shutdown_requested`](Self::wait_shutdown_requested) returns
    /// [`Ended::AvailabilityChanged`]; a choice that leaves it where it
    /// was -- on, over an authored `stay-reachable` -- changes nothing a
    /// waiter sees.
    ///
    /// BLOCKS on the file write; callable from any thread.
    ///
    /// # Errors
    /// [`EmbeddedRefused`] when the write or the removal failed. What is
    /// then on disk is read back and is what
    /// [`availability`](Self::availability) answers: a failure before the rename or the
    /// unlink leaves the previous choice, one after it (the directory
    /// sync) leaves the new one, its name perhaps not durable.
    pub fn set_availability(&self, choice: Option<StayReachable>) -> Result<(), EmbeddedRefused> {
        let _serial = self
            .availability_writes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let path = availability_overlay::path_for(&self.paths);
        let written = availability_overlay::write_within(&path, choice, self.paths.boundary());
        let on_disk = match &written {
            Ok(()) => Ok(choice),
            Err(_) => availability_overlay::read_within(&path, self.paths.boundary()),
        };
        if let Ok(chosen) = on_disk {
            let mode = availability_overlay::effective(self.authored, chosen);
            self.availability.send_if_modified(|current| {
                let moved = *current != mode;
                *current = mode;
                moved
            });
        }
        written.map_err(EmbeddedRefused::from)
    }

    /// The profile's `observability.log_level`, for [`log_admits`].
    #[must_use]
    pub fn log_level(&self) -> LogLevel {
        self.log_level
    }

    /// The profile's paths: the boundary and the root every private
    /// directory of this host must lie under -- for the human store's
    /// opener, which opens under them.
    #[must_use]
    pub fn paths(&self) -> &ProfilePaths {
        &self.paths
    }

    /// Wait until the Service should stop the host:
    /// [`Ended::ShutdownRequested`] for a request -- an admin port's
    /// (`AdminPort::shutdown`), or the owner's own
    /// [`request_shutdown`](Self::request_shutdown) from another thread,
    /// the way out for a Service the platform stops while a thread of it
    /// waits here, since [`stop`](Self::stop) cannot be called while the
    /// host is borrowed -- or [`Ended::RuntimeEnded`] when the runtime
    /// ended on its own, its substrate gone, so a Service does not keep a
    /// dead runtime in the foreground (`ComposedRuntime::wait_end`) -- or
    /// [`Ended::AvailabilityChanged`] once the effective availability
    /// mode differs from the one the host started in, at once if it
    /// already does. A request wins over the other two, and a runtime's
    /// end over a changed mode, when more than one holds. The Service
    /// answers any of them by calling `stop`, with the grace asked for or
    /// its own. `RuntimeEnded` IS the failure's report: `stop` after it
    /// releases the lock and answers the dropped count as after any other
    /// end (`a_runtime_that_ends_on_its_own_releases_the_waiter`), and a
    /// fresh host may be started, in the new mode after an
    /// `AvailabilityChanged`.
    ///
    /// BLOCKS; call it off any async context.
    #[must_use]
    pub fn wait_shutdown_requested(&self) -> Ended {
        match (self.executor.as_ref(), self.composed.as_ref()) {
            (Some(executor), Some(composed)) => {
                let mut availability = self.availability.subscribe();
                let started_in = self.started_in;
                executor.block_on(async {
                    tokio::select! {
                        biased;
                        ended = composed.wait_end() => match ended {
                            ComposedEnded::ShutdownRequested(request) => {
                                Ended::ShutdownRequested(request)
                            }
                            ComposedEnded::RuntimeEnded => Ended::RuntimeEnded,
                        },
                        // The sender is the host's own, alive while this
                        // borrow is: `Err` cannot arrive.
                        Ok(mode) = availability.wait_for(|mode| *mode != started_in) => {
                            Ended::AvailabilityChanged(*mode)
                        }
                    }
                })
            }
            // Only `stop` and `Drop` take them, and both consume the host.
            _ => Ended::RuntimeEnded,
        }
    }

    /// End the runtime's driver as if its substrate had gone, so a test
    /// reaches [`Ended::RuntimeEnded`] through the host. TEST BUILDS
    /// ONLY.
    #[cfg(feature = "test-hooks")]
    pub fn end_runtime_for_test(&self) {
        if let (Some(executor), Some(composed)) = (self.executor.as_ref(), self.composed.as_ref()) {
            let _ = executor.block_on(composed.end_driver());
        }
    }

    /// The composed runtime this host serves, for its own test hooks
    /// (`fail_publishes`, `hold_next_endpoint_publish`,
    /// `fail_overlay_writes`): how a case reaches the runtime the app's
    /// clients lease from, on the profile directory the app's start
    /// resolved, rather than a runtime composed beside it without its
    /// overlay files (android-e2e's `advertise_assertion.rs`). Only the
    /// methods that consume the host take the runtime, so a caller
    /// holding the host is given it. TEST BUILDS ONLY:
    /// `tools/checks/check_shipped_test_hooks.sh`.
    #[cfg(feature = "test-hooks")]
    #[must_use]
    pub fn composed_for_test(&self) -> Option<&ComposedRuntime> {
        self.composed.as_ref()
    }

    /// End the host as a process death does, for a host standing in for
    /// a device's process: the driver cancelled where it waits, with
    /// none of its shutdown run, then every other task, and nothing of
    /// the runtime still running when this returns. TEST BUILDS ONLY:
    /// `tools/checks/check_shipped_test_hooks.sh`.
    ///
    /// Not [`Drop`]: dropping `composed` closes the driver's request
    /// channel, so the driver begins its own shutdown -- which writes
    /// the peer cache whatever its debounce says -- while
    /// `shutdown_background` returns without waiting, and that write
    /// could land after the caller removed the file (the android-e2e
    /// neither-source row, CI run 44887404062, and 3 kills in 40 on
    /// this host, j128). Nor the executor's shutdown alone: its workers
    /// cancel tasks one at a time, and a driver polled after the
    /// substrate's task was cancelled sees the substrate end and runs
    /// that shutdown too (#740 review F1). So the driver is aborted
    /// while the channel and the substrate are both up, and awaited;
    /// then the executor is dropped, which waits for its threads as
    /// [`stop`](Self::stop) does; then `composed`, onto a runtime that
    /// runs nothing; then the lock.
    /// `a_killed_host_writes_no_peer_cache_after_it_returns` holds the
    /// outcome -- no file at the kill's return, nor after -- and fails
    /// with a drop in this method's place. It does not reach the abort's
    /// place before the executor: that interleaving needs a busy worker,
    /// and the test passed with the abort removed (measured, j128).
    ///
    /// BLOCKS; call it off any async context.
    #[cfg(feature = "test-hooks")]
    pub fn kill_for_test(mut self) {
        if let (Some(executor), Some(composed)) = (self.executor.as_ref(), self.composed.as_mut()) {
            executor.block_on(composed.abort_driver());
        }
        drop(self.executor.take());
        drop(self.composed.take());
        drop(self.lock.take());
    }

    /// Ask, as the runtime's owner, that it stop within `grace`: what an
    /// admin port's shutdown does, through a port the host opens with
    /// that one capability. A thread waiting in
    /// [`wait_shutdown_requested`](Self::wait_shutdown_requested)
    /// returns with it (`a_platform_stop_releases_the_waiter`). The FIRST
    /// request stands: if an admin port asked already, the waiter sees
    /// that request's grace, not this one's.
    ///
    /// BLOCKS; call it off any async context.
    ///
    /// # Errors
    /// [`EmbeddedRefused::Internal`] if the binding cannot open the port.
    pub fn request_shutdown(&self, grace: Duration) -> Result<(), EmbeddedRefused> {
        let capabilities = std::collections::BTreeSet::from([AdminCapability::Shutdown]);
        self.handle
            .block_on(async {
                let port = self.sessions.admin(capabilities).await?;
                port.shutdown(grace).await
            })
            .map_err(|e| EmbeddedRefused::Internal(format!("{e:?}")))
    }

    /// The stop's first act (`DIRECT.md` §Graceful shutdown, A
    /// 2026-11-17, binding both bindings): from the answer on, an inbound
    /// direct request is answered `shutting_down` and enters no endpoint
    /// queue, and no new connection is admitted, while every open
    /// in-process session can still take what its queue holds. The
    /// owner's stop is three steps, the daemon's order: `drain`, then
    /// each session reads its queue and closes, then
    /// [`stop`](Self::stop) inside what is left of the grace. The host
    /// cannot take the middle step for its owner: the sessions are the
    /// owner's, read on the owner's threads, and a stop that waited for
    /// them could wait on the thread that called it. Draining twice is
    /// draining once.
    /// `the_embedded_stop_refuses_first_and_hands_over` holds the order
    /// between two hosts.
    ///
    /// BLOCKS; call it off any async context.
    ///
    /// # Errors
    /// [`EmbeddedRefused::Internal`] if the runtime has stopped or did not
    /// answer.
    pub fn drain(&self) -> Result<(), EmbeddedRefused> {
        match (self.executor.as_ref(), self.composed.as_ref()) {
            (Some(executor), Some(composed)) => executor
                .block_on(composed.drain())
                .map_err(|e| EmbeddedRefused::Internal(format!("{e:?}"))),
            _ => Err(EmbeddedRefused::Internal("the host has stopped".into())),
        }
    }

    /// Stop the runtime, letting exchanges in flight settle for `grace`,
    /// then release the profile lock. Answers the neutral events the
    /// runtime dropped over its whole life, its shutdown backlog
    /// included: a diagnostic count, nothing a person acts on.
    ///
    /// Drain and stop are one command here, which ends at once when no
    /// exchange is in flight: a stop called alone refuses from its start
    /// but hands no session anything, and what a session had not taken
    /// goes with the host, counted. The owner that hands its sessions
    /// their queues calls [`drain`](Self::drain) before them and this
    /// after.
    ///
    /// BLOCKS; call it off any async context.
    ///
    /// # Errors
    /// [`EmbeddedRefused::Internal`] if the runtime's driver failed; the
    /// lock is released all the same.
    pub fn stop(mut self, grace: Duration) -> Result<u64, EmbeddedRefused> {
        let stopped = match (self.executor.as_ref(), self.composed.take()) {
            (Some(executor), Some(composed)) => executor
                .block_on(composed.stop_within(grace))
                .map_err(|e| EmbeddedRefused::Internal(format!("{e:?}"))),
            _ => Ok(0),
        };
        drop(self.executor.take());
        drop(self.lock.take());
        stopped
    }
}

impl Drop for EmbeddedHost {
    /// Dropped without [`stop`](EmbeddedHost::stop): the runtime's tasks
    /// are cancelled WITHOUT WAITING -- a drop may happen anywhere, inside
    /// an async context included, where blocking would panic -- and the
    /// lock released after. A worker mid-write when the drop came may
    /// finish that write after the release, so the Service stops a host
    /// with `stop`, which waits, and a drop is the fallback.
    fn drop(&mut self) {
        drop(self.composed.take());
        if let Some(executor) = self.executor.take() {
            executor.shutdown_background();
        }
        drop(self.lock.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory absent or closed is the person's to act on; any other
    /// I/O failure is not a directory's fault.
    #[test]
    fn an_io_failure_is_a_directory_only_when_absent_or_closed() {
        let io = |kind| EmbeddedRefused::from(PersistError::Io(std::io::Error::from(kind)));
        assert!(matches!(
            io(std::io::ErrorKind::NotFound),
            EmbeddedRefused::DirectoryRefused(_)
        ));
        assert!(matches!(
            io(std::io::ErrorKind::PermissionDenied),
            EmbeddedRefused::DirectoryRefused(_)
        ));
        assert!(matches!(
            io(std::io::ErrorKind::StorageFull),
            EmbeddedRefused::Internal(_)
        ));
    }
}
