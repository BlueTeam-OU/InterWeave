// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A [`Home`]'s profile run as the daemon runs it -- the composed runtime
//! behind `interweave-ipc-server` on the home's data and admin sockets --
//! but in the test's own process, with the composition's `test-hooks` on
//! (plan §30, exit gate (b), the desktop half, note of 2026-11-29). A
//! desktop client reaches it exactly as it reaches a daemon: the home's
//! sockets, [`Home::binding`], the home's XDG variables. What the case
//! gains over the daemon program is the runtime's side: making the next
//! publish fail, holding it, and reading whether an endpoint is leased.
//!
//! The shipped daemon's graph never has `test-hooks`
//! (`tools/checks/check_shipped_test_hooks.sh`); that is why this is not
//! the daemon binary. It is the daemon's start and stop order, followed
//! here step by step, not a copy of its argument handling, signals or
//! `admin.shutdown`: an `admin.shutdown` over the admin socket is
//! answered and then waits for [`ServedRuntime::stop`], which nothing
//! here calls on its own.

use std::path::PathBuf;
use std::time::Duration;

use interweave_ipc_server::{
    Counters, KeepalivePolicy, Limits, ServerConfig, SocketPaths, WRITE_STALL,
    bind_replacing_stale, serve_handing_over,
};
use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, EndpointAdminView,
};
use interweave_profile_config::endpoint_overlay::EndpointOverlay;
use interweave_profile_config::{DAEMON_LOCK_WAIT, ProfileConfig, ProfileLock, profile_format};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportError};
use interweave_transport_composition::{ComposedRuntime, CompositionOptions, SHUTDOWN_GRACE};
pub use interweave_transport_composition::{OverlayFault, PublishHold};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::Home;

/// The daemon's request deadline when a request names none
/// (`TRANSPORT.md`: 10 s), as `apps/transport-daemon` sets it.
const COMMAND_DEADLINE: Duration = Duration::from_secs(10);

/// A home's profile served in this process. Dropped unstopped, the
/// server task is aborted and the runtime dropped, which ends its driver
/// without the stop order; a case that restarts calls [`Self::stop`].
pub struct ServedRuntime {
    runtime: ComposedRuntime,
    stop_server: oneshot::Sender<Duration>,
    server: JoinHandle<std::sync::Arc<Counters>>,
    sockets: SocketPaths,
    // Held for its flock, as the daemon holds it: a second start on the
    // same home while this one serves is refused, as a second daemon is.
    lock: ProfileLock,
}

impl ServedRuntime {
    /// Start `home`'s profile as the daemon does: the profile loaded, its
    /// lock taken, the format marker read again under it, the identity
    /// key already in the home loaded ([`Home::write_key`]; a missing one
    /// is a panic, not a new key), the sockets bound BEFORE the runtime starts, the runtime
    /// composed with [`CompositionOptions::from_profile`] -- the same
    /// overlays under the same state directory, so a second start on the
    /// same home is the restart -- the marker raised, and the server
    /// given the profile's IPC limits and keepalive.
    ///
    /// # Panics
    /// At the first step that refuses, naming it: a held lock (the home
    /// is served already), a missing key, a socket that will not bind.
    pub async fn start(home: &Home) -> Self {
        let paths = &home.paths;
        let profile = ProfileConfig::load(paths)
            .unwrap_or_else(|e| panic!("the profile {}: {e}", paths.config_file().display()));
        let lock = ProfileLock::acquire(paths, DAEMON_LOCK_WAIT)
            .unwrap_or_else(|e| panic!("the profile lock (is it served already?): {e}"));
        profile_format::require_supported(paths).expect("the profile format, under the lock");
        let identity = ProfileIdentity::load(&profile.identity.key_file_in(paths))
            .expect("the home's identity key (Home::write_key)");
        let peer = identity.transport_identity().expect("a peer id");
        let sockets = socket_paths(home);
        let listeners = bind_replacing_stale(&sockets)
            .await
            .expect("the home's IPC sockets bind");
        assert!(
            listeners.admin_error().is_none(),
            "the admin socket binds: {:?}",
            listeners.admin_error()
        );
        let runtime = ComposedRuntime::start(
            &identity,
            &profile,
            CompositionOptions::from_profile(&profile, paths),
        )
        .await
        .expect("the runtime composes");
        profile_format::raise(paths).expect("the profile-format marker");
        let config = ServerConfig {
            peer,
            limits: Limits {
                max_clients: usize::try_from(profile.ipc.max_clients).unwrap_or(usize::MAX),
                max_admin_clients: usize::try_from(profile.ipc.max_admin_clients)
                    .unwrap_or(usize::MAX),
            },
            keepalive: KeepalivePolicy {
                enabled: profile.ipc.keepalive.enabled,
                required_for_lease: profile.ipc.keepalive.require_for_endpoint_lease,
                interval: Duration::from_millis(u64::from(profile.ipc.keepalive.interval_ms)),
                response_timeout: Duration::from_millis(u64::from(
                    profile.ipc.keepalive.response_timeout_ms,
                )),
                max_missed: profile.ipc.keepalive.max_missed,
            },
            shutdown_grace: SHUTDOWN_GRACE,
            command_deadline: COMMAND_DEADLINE,
            write_stall: WRITE_STALL,
        };
        let (stop_server, stopped) = oneshot::channel::<Duration>();
        let server = tokio::spawn(serve_handing_over(
            listeners,
            runtime.sessions(),
            config,
            async { stopped.await.unwrap_or(Duration::ZERO) },
        ));
        Self {
            runtime,
            stop_server,
            server,
            sockets,
            lock,
        }
    }

    /// Make the next `count` trust or endpoint publishes fail as if the
    /// substrate were gone, after their overlay was written
    /// ([`ComposedRuntime::fail_publishes`]): an `admin.endpoints.set_advertise`
    /// that changes the value is then answered with an error over the
    /// admin socket. A set to the value already in effect writes and
    /// publishes nothing, so it takes no failure.
    pub async fn fail_publishes(&self, count: usize) {
        self.runtime
            .fail_publishes(count)
            .await
            .expect("the runtime takes the failure");
    }

    /// Make the next overlay writes, trust or endpoint, meet `faults`,
    /// one each, in order ([`ComposedRuntime::fail_overlay_writes`]):
    /// the failed write a publish failure cannot reach. What a changing
    /// `admin.endpoints.set_advertise` is answered for each fault over
    /// the admin socket is `served_runtime`'s
    /// `a_failed_overlay_write_answers_set_advertise_over_the_admin_socket`.
    pub async fn fail_overlay_writes(&self, faults: Vec<OverlayFault>) {
        self.runtime
            .fail_overlay_writes(faults)
            .await
            .expect("the runtime takes the faults");
    }

    /// Hold the publish of the next endpoint-set write -- a changing
    /// `set_advertise` among them -- after its overlay is written and
    /// before its answer, until the hold is released or dropped
    /// ([`ComposedRuntime::hold_next_endpoint_publish`]).
    /// [`PublishHold::reached`] says the write is held.
    pub async fn hold_next_endpoint_publish(&self) -> PublishHold {
        self.runtime
            .hold_next_endpoint_publish()
            .await
            .expect("the runtime takes the hold")
    }

    /// Whether `endpoint` is leased, read on the runtime's side: its own
    /// in-process admin port's `leases()` row, not the sockets the client
    /// uses. The row comes from the substrate's endpoint registry
    /// through its commander, not from the composition's driver, so it
    /// answers while a publish is held
    /// (`served_runtime::a_held_publish_holds_the_answer_and_the_lease_is_read_during_it`).
    ///
    /// # Panics
    /// When `endpoint` is not in the runtime's list.
    pub async fn lease_held(&self, endpoint: &EndpointId) -> bool {
        self.try_lease_held(endpoint)
            .await
            .expect("the runtime lists its endpoints")
    }

    /// [`Self::lease_held`], the runtime's refusal returned rather than a
    /// panic.
    ///
    /// # Errors
    /// The admin port's or the list's.
    pub async fn try_lease_held(&self, endpoint: &EndpointId) -> Result<bool, TransportError> {
        Ok(self.try_row(endpoint).await?.lease.is_some())
    }

    /// Whether `endpoint` is advertised in force, read on the runtime's
    /// side as [`Self::lease_held`] is: what a set, a failed publish's
    /// restore, a restart or [`reset_advertise`] left in effect.
    ///
    /// # Panics
    /// As [`Self::lease_held`].
    pub async fn advertised(&self, endpoint: &EndpointId) -> bool {
        self.try_row(endpoint)
            .await
            .expect("the runtime lists its endpoints")
            .advertise
    }

    /// `endpoint`'s row in the runtime's own list.
    async fn try_row(&self, endpoint: &EndpointId) -> Result<EndpointAdminView, TransportError> {
        let port = self
            .runtime
            .sessions()
            .admin([AdminCapability::Endpoints].into())
            .await?;
        Ok(port
            .leases()
            .await?
            .into_iter()
            .find(|r| &r.endpoint == endpoint)
            .unwrap_or_else(|| panic!("{} is not in the runtime's list", endpoint.as_str())))
    }

    /// The runtime itself, for a hook this helper does not wrap.
    pub fn runtime(&self) -> &ComposedRuntime {
        &self.runtime
    }

    /// Stop in the daemon's order (`LOCAL-IPC.md`'s shutdown order): the
    /// runtime drains, the server hands each session over and closes it,
    /// the runtime stops, the sockets are unlinked, the lock released.
    /// [`Self::start`] on the same home afterwards is a restart over the
    /// same overlays and key.
    ///
    /// # Panics
    /// When the server task panicked or the runtime's stop failed.
    pub async fn stop(self) {
        let Self {
            runtime,
            stop_server,
            server,
            sockets,
            lock,
        } = self;
        // A runtime that ended on its own cannot drain; the stop below
        // still runs, as the daemon's does.
        let _ = runtime.drain().await;
        let _ = stop_server.send(SHUTDOWN_GRACE);
        server.await.expect("the IPC server stops");
        runtime.stop().await.expect("the runtime stops");
        for socket in [&sockets.data, &sockets.admin] {
            let _ = std::fs::remove_file(socket);
        }
        drop(lock);
    }
}

/// Drop `endpoint`'s `advertise` delta from `home`'s endpoint overlay, so
/// the next start composes its authored value: the writer the runtime
/// itself uses (`EndpointOverlay::set_advertise` to the authored value,
/// then `write_within`), not a hand edit. Run between a
/// [`ServedRuntime::stop`] and the next start: it takes the profile's
/// lock, so it refuses while the home is served.
///
/// # Panics
/// While the home is served, or when `endpoint` is not an AUTHORED
/// entry of the profile (an added one has no delta to drop).
pub fn reset_advertise(home: &Home, endpoint: &EndpointId) {
    let paths = &home.paths;
    let _lock = ProfileLock::acquire(paths, DAEMON_LOCK_WAIT)
        .unwrap_or_else(|e| panic!("the profile lock (is it still served?): {e}"));
    let profile = ProfileConfig::load(paths).expect("the profile");
    let authored = profile
        .endpoints
        .entries
        .iter()
        .find(|e| &e.id == endpoint)
        .unwrap_or_else(|| panic!("{} is not an authored entry", endpoint.as_str()))
        .advertise;
    let file = EndpointOverlay::path_for(paths);
    let (overlay, _) = EndpointOverlay::read_within(&file, &profile.endpoints, paths.boundary())
        .expect("the endpoint overlay reads");
    if let Some(next) = overlay
        .set_advertise(&profile.endpoints, endpoint, authored)
        .expect("an authored endpoint")
    {
        next.write_within(&file, paths.boundary())
            .expect("the endpoint overlay written");
    }
}

/// The shipped desktop example ([`super::example`]) with the `human`
/// entry authored `advertise: true` -- the example authors it `false` --
/// so a client's `set_advertise(human, false)` is a change the runtime
/// writes and publishes, which a failure or a hold can then reach.
///
/// # Panics
/// When the example no longer authors `human` exactly as this replaces.
pub fn example_human_advertised(
    other: &interweave_transport_api::TransportIdentity,
    listen: &str,
) -> String {
    let text = super::example("human-desktop.yaml", other, listen, None);
    let from = "alias: human, enabled: true, advertise: false,";
    assert_eq!(
        text.matches(from).count(),
        1,
        "the desktop example still authors `{from}`"
    );
    text.replacen(from, "alias: human, enabled: true, advertise: true,", 1)
}

/// The two sockets and their directory, where the daemon resolves them
/// for this home.
fn socket_paths(home: &Home) -> SocketPaths {
    let data = home.data_socket();
    let run_dir: PathBuf = data.parent().expect("a run directory").to_path_buf();
    SocketPaths {
        run_dir,
        data,
        admin: home.admin_socket(),
    }
}
