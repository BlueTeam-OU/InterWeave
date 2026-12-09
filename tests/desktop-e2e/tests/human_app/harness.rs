// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The shipped desktop client, as a process, for the human cases of this
//! suite (rust-ui-dev's, plan section 18; architect-cto's Q10 ruling).
//! `common/` stays the daemon's harness; this module only adds the app.

use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use interweave_ipc_client::{IpcAdmin, IpcBinding};
use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort, LeaseRecord};
use interweave_transport_api::{EndpointId, TransportError};

use crate::common::{Home, PATIENCE, human};

/// The `human-desktop` these cases run: an installed package's when
/// `tests/support`'s `PACKAGE_BIN` names one, else the workspace's own, beside
/// this test's build.
pub(crate) fn app_binary() -> PathBuf {
    crate::package::client_binary()
}

/// The display a window opens on. Required, not skipped: a test that
/// passes because it could not open a window proves nothing. CI provides
/// one (devex-tooling's display for these cases).
pub(crate) fn display() -> String {
    std::env::var("DISPLAY").unwrap_or_else(|_| {
        panic!("DISPLAY is not set: the desktop client's window cases need a display")
    })
}

/// A running desktop client.
pub(crate) struct App {
    pub(crate) child: Child,
    log: PathBuf,
}

impl App {
    /// What the client wrote to stderr so far.
    pub(crate) fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Send SIGTERM and wait for the exit.
    pub(crate) fn terminate(&mut self) -> ExitStatus {
        self.signal("TERM")
    }

    /// Send `name` (`TERM`, `INT`) and wait for the client to exit.
    pub(crate) fn signal(&mut self, name: &str) -> ExitStatus {
        self.send(name);
        self.exit_within(PATIENCE)
    }

    /// Send `name` and return at once.
    pub(crate) fn send(&self, name: &str) {
        signal(self.child.id(), name);
    }

    /// Its exit, which must come within `patience`.
    pub(crate) fn exit_within(&mut self, patience: Duration) -> ExitStatus {
        let deadline = Instant::now() + patience;
        loop {
            if let Some(status) = self.child.try_wait().expect("a status") {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "the client exits: {}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Kill it outright, as a crash or the OOM killer would: no handler
    /// runs, nothing is closed.
    pub(crate) fn kill(&mut self) -> ExitStatus {
        self.child.kill().expect("SIGKILL is delivered");
        self.child.wait().expect("a status")
    }

    /// Whether it is still running.
    pub(crate) fn running(&mut self) -> bool {
        self.child.try_wait().expect("a status").is_none()
    }

    /// For a failure message: how the client ended, if it has, then its
    /// log -- an early exit and a crash read alike in the log alone.
    pub(crate) fn report(&mut self) -> String {
        let status = match self.child.try_wait() {
            Ok(Some(status)) => format!("exited: {status}"),
            Ok(None) => "still running".to_owned(),
            Err(e) => format!("status unknown: {e}"),
        };
        format!("{status}\n{}", self.log())
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Send signal `name` to process `pid`.
pub(crate) fn signal(pid: u32, name: &str) {
    let sent = Command::new("kill")
        .args([&format!("-{name}"), &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(sent.success(), "SIG{name} was delivered");
}

/// Stop process `pid` and return once every one of its threads is
/// stopped. `kill -STOP` returns before that: the kernel wakes one
/// thread to start the stop, and until it is scheduled the others run
/// on -- under load for milliseconds, long enough to answer a client
/// (seen in CI on InterWeave#298, and reproduced here under load).
pub(crate) fn stop(pid: u32) {
    signal(pid, "STOP");
    let deadline = Instant::now() + PATIENCE;
    let states = || -> String {
        std::fs::read_dir(format!("/proc/{pid}/task"))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|task| {
                // `pid (comm) S ...`: the state follows the last `)`, as
                // the command name may itself hold one.
                std::fs::read_to_string(task.path().join("stat"))
                    .ok()
                    .and_then(|stat| stat.rsplit_once(") ")?.1.chars().next())
                    .unwrap_or('?')
            })
            .collect()
    };
    loop {
        let now = states();
        if !now.is_empty() && now.chars().all(|state| state == 'T') {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "process {pid} stops on SIGSTOP; its threads are in states {now:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Start the client for `home`'s profile on the display.
pub(crate) fn start(home: &Home) -> App {
    start_with(home, &[])
}

/// [`start`], with `extra` after the profile on the command line.
pub(crate) fn start_with(home: &Home, extra: &[&str]) -> App {
    start_binary(&app_binary(), home, extra)
}

/// [`start_with`], running `binary` rather than [`app_binary`]: a test
/// build of the client, such as the traced one `opening.rs` times.
pub(crate) fn start_binary(binary: &std::path::Path, home: &Home, extra: &[&str]) -> App {
    start_binary_env(binary, home, extra, &[])
}

/// [`start_binary`], with `vars` set in the client's environment: a test
/// build's hook named by its variable, such as Move's race
/// (`moving_races.rs`).
pub(crate) fn start_binary_env(
    binary: &std::path::Path,
    home: &Home,
    extra: &[&str],
    vars: &[(&str, &str)],
) -> App {
    // One log per start, never one per home: a case that starts a second
    // client on a home (refused as already open, or a restart) would
    // otherwise truncate the file the first still writes to at its own
    // offset, and either one's lines could be lost. `create_new` makes a
    // reused name a panic rather than that silent truncation.
    static STARTS: AtomicU64 = AtomicU64::new(0);
    let n = STARTS.fetch_add(1, Ordering::Relaxed);
    let log = home.root.path().join(format!("human-desktop-{n}.log"));
    let stderr = std::fs::File::create_new(&log).expect("a log file of its own");
    let env = |p: &std::path::Path| p.as_os_str().to_owned();
    let mut command = Command::new(binary);
    command.env_clear();
    // What the display and the accessibility stack need from the session
    // that started the test, the profile's own XDG tree aside: the X
    // server's cookie, and the session bus the AT-SPI bus is found
    // through. Without the bus address the adapter looks in the
    // profile's runtime directory, finds nothing and exports no tree,
    // silently.
    for name in [
        "XAUTHORITY",
        "DBUS_SESSION_BUS_ADDRESS",
        "AT_SPI_BUS_ADDRESS",
    ] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command.envs(vars.iter().copied());
    let child = command
        .args(["--profile", home.paths.profile()])
        .args(extra)
        .env("HOME", home.root.path())
        .env("XDG_CONFIG_HOME", env(&home.roots.config_home))
        .env("XDG_DATA_HOME", env(&home.roots.data_home))
        .env("XDG_STATE_HOME", env(&home.roots.state_home))
        .env("XDG_CACHE_HOME", env(&home.roots.cache_home))
        .env(
            "XDG_RUNTIME_DIR",
            env(home.roots.runtime_dir.as_deref().expect("a runtime dir")),
        )
        .env("DISPLAY", display())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn()
        .expect("the client starts");
    App { child, log }
}

/// The `human` endpoint's live lease on `home`'s daemon.
pub(crate) async fn human_lease(binding: &IpcBinding) -> Option<LeaseRecord> {
    lease_of(binding, &human()).await
}

/// `endpoint`'s live lease on `home`'s daemon: for a profile whose human
/// endpoint is not the test-only key's `human()`, such as a previous
/// build's tree once `endpoint init` minted its key.
pub(crate) async fn lease_of(binding: &IpcBinding, endpoint: &EndpointId) -> Option<LeaseRecord> {
    lease_on(&endpoints_admin(binding).await, endpoint)
        .await
        .expect("the leases")
}

async fn endpoints_admin(binding: &IpcBinding) -> impl AdminPort {
    binding.admin_port(&[AdminCapability::Endpoints]).await
}

async fn lease_on(
    admin: &impl AdminPort,
    endpoint: &EndpointId,
) -> Result<Option<LeaseRecord>, TransportError> {
    Ok(admin
        .leases()
        .await?
        .into_iter()
        .find(|v| v.endpoint == *endpoint)
        .and_then(|v| v.lease))
}

/// Wait until the `human` lease is held (`true`) or free (`false`).
///
/// One admin port answers every turn, the rule for every poll of the
/// daemon in these cases: the shipped profile admits four admin
/// connections, and a closed one keeps its slot until the daemon's task
/// for it ends (ipc-server's `Slot` moves into that task in `server.rs`;
/// no test pins the window), so a port opened per turn could be refused
/// under the full suite's load (j197). A port whose daemon went away
/// (`BackendUnavailable`, `ShuttingDown`) is dropped and the next turn
/// opens another; any other answer to the read fails the wait with it.
/// An open the daemon refuses for want of room (`Overloaded`) or for
/// being away is a turn too, retried to the deadline ([`held_port`]); a
/// one-shot read opens through [`AdminOpen`], which asks again the same
/// way.
///
/// The wait that ends closes its port, awaited ([`release`]): the client
/// takes three of the profile's four admin places (its budget,
/// transport-client's `budget_for`), and its trust read at a session's
/// start asks the first identity's seed on a connection of its own. A
/// port this wait left to the daemon's end of stream would still hold a
/// place when [`until_seeded`] opens its own; the client's read, refused
/// `Overloaded`, is not asked again in that session, so the seed wait
/// ran out (measured 2026-12-09 with the client's trust open logged:
/// `moving.rs`'s Remove and Move cases).
pub(crate) async fn until_lease(binding: &IpcBinding, held: bool, app: &App) {
    until_lease_of(binding, &human(), held, app).await;
}

/// An admin connection of this test's own holding `Trust`, for reading
/// identities' sets with [`identity_set`]. A case opens one per wait or
/// per read site and asks every read on it, as [`until_lease`] says.
pub(crate) async fn trust_admin(binding: &IpcBinding) -> impl AdminPort + use<> {
    binding.admin_port(&[AdminCapability::Trust]).await
}

/// One direction of `endpoint`'s trust set as the daemon reports it, on
/// `admin` (`admin.trust.list` with the endpoint): the identity's set,
/// never the operator's list.
pub(crate) async fn identity_set(
    admin: &impl AdminPort,
    endpoint: &EndpointId,
    direction: interweave_local_client_api::TrustDirection,
) -> interweave_local_client_api::EndpointTrustView {
    identity_set_on(admin, endpoint, direction)
        .await
        .expect("the identity's set")
}

async fn identity_set_on(
    admin: &impl AdminPort,
    endpoint: &EndpointId,
    direction: interweave_local_client_api::TrustDirection,
) -> Result<interweave_local_client_api::EndpointTrustView, TransportError> {
    admin.endpoint_trust(endpoint.clone(), direction).await
}

/// Wait until `endpoint` holds its own set: the client's seed of the
/// first identity answered. A window's first trust read follows its
/// session's start, so a case that compares what the run wrote waits
/// for it before it stops the window. One admin port answers every
/// turn and is closed when the wait ends, as [`until_lease`] says.
pub(crate) async fn until_seeded(binding: &IpcBinding, endpoint: &EndpointId, app: &App) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut admin = None;
    let mut refused = None;
    loop {
        if let Some(port) = held_port(
            &mut admin,
            &mut refused,
            binding,
            &[AdminCapability::Trust],
            "the trust set",
            app,
        )
        .await
        {
            match identity_set_on(
                &port,
                endpoint,
                interweave_local_client_api::TrustDirection::Inbound,
            )
            .await
            {
                Ok(view) if view.set == interweave_local_client_api::EndpointSetKind::Own => {
                    return release(port).await;
                }
                Ok(_) => admin = Some(port),
                Err(TransportError::BackendUnavailable | TransportError::ShuttingDown) => {}
                Err(e) => panic!("the identity's set: {e:?}\n{}", app.log()),
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first identity was never seeded{}: {}",
            refusal_note(refused.as_ref()),
            app.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Whether an admin open's refusal passes: the daemon has no room for
/// one more connection (`Overloaded`) or is away (`BackendUnavailable`,
/// `ShuttingDown`). A slot a port closed elsewhere keeps frees when its
/// task ends, so such an open is asked again until the deadline.
fn refusal_passes(e: TransportError) -> bool {
    matches!(
        e,
        TransportError::Overloaded
            | TransportError::BackendUnavailable
            | TransportError::ShuttingDown
    )
}

/// What a wait that read nothing says at its deadline: the last open the
/// daemon refused, so a failure names its cause rather than the state
/// it never got to read.
fn refusal_note(refused: Option<&TransportError>) -> String {
    refused.map_or_else(String::new, |e| {
        format!(" (no read: the last admin open was refused {e:?})")
    })
}

/// Close a wait's port and wait for the daemon to free its place: an
/// orderly close frees it before the stream ends (ipc-server's
/// `the_slot_is_released_before_the_stream_is_shut`), where a dropped
/// port keeps it until the daemon reads the end. Whatever the close
/// answers, the wait has its answer already.
async fn release(port: IpcAdmin) {
    let _ = port.close().await;
}

/// The port a wait asks this turn: the one it held, else a new one with
/// `capabilities`. `None` when the open was refused for a reason that
/// passes ([`refusal_passes`]), which is kept in `refused` for the
/// deadline's message; the turn counts against the deadline and the next
/// opens again. Any other refusal fails the wait with the app's log.
async fn held_port(
    held: &mut Option<IpcAdmin>,
    refused: &mut Option<TransportError>,
    binding: &IpcBinding,
    capabilities: &[AdminCapability],
    what: &str,
    app: &App,
) -> Option<IpcAdmin> {
    if let Some(port) = held.take() {
        return Some(port);
    }
    match binding.admin(capabilities.iter().copied().collect()).await {
        Ok(port) => {
            *refused = None;
            Some(port)
        }
        Err(e) if refusal_passes(e) => {
            *refused = Some(e);
            None
        }
        Err(e) => panic!("an admin port for {what}: {e:?}\n{}", app.log()),
    }
}

/// An admin port opened once, for a read that is not a wait: an open
/// refused for a reason that passes ([`refusal_passes`]) is asked again
/// every 100 ms until [`PATIENCE`], and the panic names the last refusal.
pub(crate) trait AdminOpen {
    async fn admin_port(&self, capabilities: &[AdminCapability]) -> IpcAdmin;
}

impl AdminOpen for IpcBinding {
    async fn admin_port(&self, capabilities: &[AdminCapability]) -> IpcAdmin {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            match self.admin(capabilities.iter().copied().collect()).await {
                Ok(port) => return port,
                Err(e) if refusal_passes(e) && tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(e) => panic!("an admin port: {e:?}"),
            }
        }
    }
}

/// [`until_lease`] on `endpoint`'s lease.
pub(crate) async fn until_lease_of(
    binding: &IpcBinding,
    endpoint: &EndpointId,
    held: bool,
    app: &App,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut admin = None;
    let mut refused = None;
    loop {
        if let Some(port) = held_port(
            &mut admin,
            &mut refused,
            binding,
            &[AdminCapability::Endpoints],
            "the leases",
            app,
        )
        .await
        {
            match lease_on(&port, endpoint).await {
                Ok(lease) if lease.is_some() == held => return release(port).await,
                Ok(_) => admin = Some(port),
                Err(TransportError::BackendUnavailable | TransportError::ShuttingDown) => {}
                Err(e) => panic!("the leases: {e:?}\n{}", app.log()),
            }
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the human lease never became {}{}: {}",
            if held { "held" } else { "free" },
            refusal_note(refused.as_ref()),
            app.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
