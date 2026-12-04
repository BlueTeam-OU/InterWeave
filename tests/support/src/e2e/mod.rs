// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The desktop processes the end-to-end suites drive (plan §17 (7), the
//! harness extraction): a daemon's own XDG tree, the daemon and
//! `transportctl` started in it, the shipped examples made concrete, the
//! schema tree, and the test relay. Lifted out of `tests/desktop-e2e`'s
//! `daemon.rs` when `human_chat.rs` became its second user, and out of
//! that package when `tests/android-e2e` became its second consumer
//! (plan §20 gate (c)), rather than copied -- two copies of `Home` would
//! be two definitions of where a daemon lives.
//!
//! The daemon and `transportctl` binaries are the workspace's own build,
//! found beside the running test's executable -- a workspace test run
//! builds them, and a missing one fails by name rather than skipping --
//! unless [`PACKAGE_BIN`] names a released package, whose programs are
//! then started instead.

// A harness helper panics when the case cannot be set up -- that is its
// failure, by name -- and its value is always used by the case.
#![allow(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "test harness: every helper panics on a broken setup"
)]

use std::fs::DirBuilder;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

use interweave_ipc_client::{IpcBinding, SocketPaths};
use interweave_local_client_api::{DataCapability, DataSessionBinding as _, SessionRequest};
use interweave_profile_config::{ProfilePaths, XdgRoots};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

#[cfg(feature = "desktop-identities")]
pub mod identities;
pub mod netns;
pub mod relay;
#[cfg(feature = "served-runtime")]
pub mod served;

/// How long a harness waits for a daemon, a socket or an event before it
/// fails the case.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// The variable naming a released package's executables: one directory
/// holding them under their own names, as the Linux archive's `bin/` and
/// `install.sh`'s `~/.local/bin` do. Set, every case that starts a daemon,
/// `transportctl` or a client through this module runs the package's
/// build -- the release run's check of a published archive (ADR-0065,
/// ADR-0066); unset, the workspace's build beside the test, as always.
/// A suite that also starts a program the archive's `bin/` does not
/// hold from the workspace (`tests/desktop-e2e`'s `claude_channel.rs`
/// and `user_units.rs`) would pair it with the package's daemon, so
/// [`workspace_binary`] refuses while it is set, and the release check
/// sets it for `tests/automated-client` alone
/// (`packaging/linux/evidence/2026-10-28-v0.2.0-release-check.md`).
pub const PACKAGE_BIN: &str = "INTERWEAVE_PACKAGE_BIN";

/// `name` from the package [`PACKAGE_BIN`] names, else the workspace's
/// build of `package`.
///
/// # Panics
/// When the package lacks `name`: it fails by name and never falls back
/// to the workspace, which would test a build the package does not ship.
#[must_use]
pub fn package_binary(name: &str, package: &str) -> PathBuf {
    binary_in(std::env::var_os(PACKAGE_BIN).as_deref(), name, package)
}

/// [`package_binary`] with the variable's value given: `dir`, when there
/// is one, must hold `name`.
fn binary_in(dir: Option<&std::ffi::OsStr>, name: &str, package: &str) -> PathBuf {
    match dir {
        Some(dir) => {
            let bin = Path::new(&dir).join(name);
            assert!(
                bin.is_file(),
                "{PACKAGE_BIN} names {}, which holds no {name}",
                Path::new(&dir).display()
            );
            bin
        }
        None => beside_this_test(name, package),
    }
}

/// `transport-daemon`: the package's when [`PACKAGE_BIN`] names one, else
/// the workspace's own beside this test's build.
pub fn daemon_binary() -> PathBuf {
    package_binary("transport-daemon", "interweave-transport-daemon")
}

/// `transportctl`: the package's when [`PACKAGE_BIN`] names one, else the
/// workspace's own beside this test's build.
pub fn transportctl_binary() -> PathBuf {
    package_binary("transportctl", "interweave-transportctl")
}

/// A workspace binary beside this test's own: cargo builds each package's
/// binary for its integration tests, so a workspace test run leaves both
/// there.
///
/// # Panics
/// While [`PACKAGE_BIN`] names a package: a run against a package that
/// started a workspace program beside it would test neither build.
pub fn workspace_binary(name: &str, package: &str) -> PathBuf {
    refuse_beside_a_package(std::env::var_os(PACKAGE_BIN).as_deref(), name);
    beside_this_test(name, package)
}

/// [`workspace_binary`]'s refusal, with the variable's value given.
fn refuse_beside_a_package(package_bin: Option<&std::ffi::OsStr>, name: &str) {
    if let Some(dir) = package_bin {
        panic!(
            "{PACKAGE_BIN} names {}, so this run tests that package, and {name} would be the \
             workspace's build beside it: run this suite with {PACKAGE_BIN} unset",
            Path::new(dir).display()
        );
    }
}

/// The workspace's `name` beside the running test, the variable unread.
fn beside_this_test(name: &str, package: &str) -> PathBuf {
    let exe = std::env::current_exe().expect("this test's path");
    // target/<profile>/deps/<test> -> target/<profile>/<name>
    let bin = exe
        .parent()
        .and_then(Path::parent)
        .expect("a target directory")
        .join(name);
    assert!(
        bin.exists(),
        "{} is missing: build it first (cargo build -p {package})",
        bin.display()
    );
    bin
}

/// A temporary directory made `0700` at creation, whatever the umask:
/// the daemon judges it as an ancestor of the profile, and
/// `tempfile::tempdir()` under umask `002` with a shared primary group is
/// `0775`, refused (j37).
pub fn private_tempdir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt as _;
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("tempdir")
}

/// `path` and its missing parents, created `0700`.
pub fn private_dir(path: &Path) {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .expect("a private directory");
}

/// A daemon log in `dir` no other start in this process has named, created
/// exclusively. A name from the clock repeats within one tick or after a
/// step back, and opening it truncating would cut the log a daemon still
/// running there writes; a counter cannot repeat, and `create_new` makes a
/// name that exists anyway a panic rather than a truncation.
fn new_daemon_log(dir: &Path) -> (PathBuf, std::fs::File) {
    static STARTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = STARTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let log = dir.join(format!("daemon-{}-{n}.log", std::process::id()));
    let file = create_fresh(&log);
    (log, file)
}

fn create_fresh(log: &Path) -> std::fs::File {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(log)
        .unwrap_or_else(|e| panic!("a fresh daemon log at {}: {e}", log.display()))
}

/// One daemon's world: its own XDG tree, and the paths the daemon itself
/// resolves in it.
pub struct Home {
    /// The scratch directory the home lives under, removed with it.
    pub root: tempfile::TempDir,
    /// The XDG roots the daemon is started with.
    pub roots: XdgRoots,
    /// The profile's paths, as the daemon resolves them in `roots`.
    pub paths: ProfilePaths,
}

impl Home {
    /// A home of its own for `profile`, under a fresh private scratch
    /// directory.
    pub fn new(profile: &str) -> Self {
        let root = private_tempdir();
        let mut home = Self::within(root.path(), profile);
        home.root = root;
        home
    }

    /// A home sharing `base`'s XDG tree -- two profiles of one user.
    pub fn within(base: &Path, profile: &str) -> Self {
        let root = tempfile::tempdir_in(base).expect("tempdir");
        let at = |name: &str| base.join(name);
        let roots = XdgRoots {
            config_home: at("config"),
            data_home: at("data"),
            state_home: at("state"),
            cache_home: at("cache"),
            runtime_dir: Some(at("run")),
        };
        private_dir(&at("run"));
        let paths = ProfilePaths::resolve(profile, &roots).expect("paths");
        Self { root, roots, paths }
    }

    /// The profile's `config.yaml`, written `0644` where the daemon reads it.
    pub fn write_config(&self, yaml: &str) {
        let file = self.paths.config_file();
        private_dir(file.parent().expect("a config directory"));
        std::fs::write(&file, yaml).expect("the profile written");
        // 0644 whatever the umask: under 002 in a shared group a 0664
        // document is refused (j37).
        std::fs::set_permissions(
            &file,
            <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o644),
        )
        .expect("chmod");
    }

    /// An identity key where the profile's default names it.
    pub fn write_key(&self) -> TransportIdentity {
        let identity = ProfileIdentity::generate();
        let file = self.paths.identity_file();
        private_dir(file.parent().expect("an identity directory"));
        identity.save(&file).expect("the key saved");
        identity.transport_identity().expect("a peer id")
    }

    /// The data socket the daemon listens on.
    pub fn data_socket(&self) -> PathBuf {
        self.paths.data_socket().expect("a data socket path")
    }

    /// The admin socket the daemon listens on.
    pub fn admin_socket(&self) -> PathBuf {
        self.paths.admin_socket().expect("an admin socket path")
    }

    /// The IPC binding on this home's two sockets: data and admin.
    pub fn binding(&self) -> IpcBinding {
        IpcBinding::new(
            SocketPaths {
                data: self.data_socket(),
                admin: self.admin_socket(),
            },
            "e2e-admin",
        )
    }

    /// Run `transportctl` in this home's environment, `input` on stdin.
    pub fn transportctl(&self, args: &[&str], input: &str) -> std::process::Output {
        let mut command = Command::new(transportctl_binary());
        command.args(["--profile", self.paths.profile()]).args(args);
        self.run(command, input)
    }

    /// [`transportctl`](Self::transportctl), with `preamble` run first
    /// by the shell that then execs it, as [`start_after`](Self::start_after)
    /// does for the daemon.
    pub fn transportctl_after(
        &self,
        preamble: &str,
        args: &[&str],
        input: &str,
    ) -> std::process::Output {
        // By path: the environment is cleared, PATH with it.
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(format!("{preamble}\nexec \"$0\" \"$@\""))
            .arg(transportctl_binary())
            .args(["--profile", self.paths.profile()])
            .args(args);
        self.run(command, input)
    }

    /// `command` in this home's environment and nothing else, `input` on
    /// its stdin, to its end.
    fn run(&self, mut command: Command, input: &str) -> std::process::Output {
        use std::io::Write as _;
        let mut child = self
            .environment(&mut command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("transportctl runs");
        // A refusal before the read closes stdin unread.
        let _ = child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes());
        child.wait_with_output().expect("transportctl ends")
    }

    /// `command` with its environment cleared and this home's XDG roots
    /// set: where a daemon lives is these five variables and nothing else.
    fn environment<'c>(&self, command: &'c mut Command) -> &'c mut Command {
        let env = |p: &Path| p.as_os_str().to_owned();
        command
            .env_clear()
            .env("XDG_CONFIG_HOME", env(&self.roots.config_home))
            .env("XDG_DATA_HOME", env(&self.roots.data_home))
            .env("XDG_STATE_HOME", env(&self.roots.state_home))
            .env("XDG_CACHE_HOME", env(&self.roots.cache_home))
            .env(
                "XDG_RUNTIME_DIR",
                env(self.roots.runtime_dir.as_deref().expect("a runtime dir")),
            )
    }

    /// Start the daemon for this home's profile, its stderr to a file.
    pub fn start(&self, extra: &[&str]) -> Daemon {
        let mut command = Command::new(daemon_binary());
        command
            .args(["--profile", self.paths.profile()])
            .args(extra);
        self.spawn(command)
    }

    /// [`start`](Self::start), the daemon placed in `net` of the second
    /// network ([`netns`]) by `nsenter`, which execs it in its place: its
    /// sockets are `net`'s, its IPC sockets this home's as ever.
    pub fn start_in(&self, net: netns::Net, extra: &[&str]) -> Daemon {
        let mut command = Command::new("nsenter");
        command
            .arg(format!("--net={}", net.path().display()))
            .arg("--")
            .arg(daemon_binary())
            .args(["--profile", self.paths.profile()])
            .args(extra);
        self.spawn(command)
    }

    /// [`start`](Self::start), with `preamble` run first by the shell that
    /// then execs the daemon in its place: a hostile umask, a resource
    /// limit -- process state the daemon inherits and `Command` cannot
    /// set. The child is the daemon itself, so signals and the reap reach
    /// it and not a shell.
    pub fn start_after(&self, preamble: &str, extra: &[&str]) -> Daemon {
        // By path: the environment is cleared, PATH with it.
        let mut command = Command::new("/bin/sh");
        command
            .arg("-c")
            .arg(format!("{preamble}\nexec \"$0\" \"$@\""))
            .arg(daemon_binary())
            .args(["--profile", self.paths.profile()])
            .args(extra);
        self.spawn(command)
    }

    /// `command` in this home's environment and nothing else, its stderr
    /// to a fresh log.
    fn spawn(&self, mut command: Command) -> Daemon {
        let (log, stderr) = new_daemon_log(self.root.path());
        let child = self
            .environment(&mut command)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .expect("the daemon starts");
        Daemon { child, log }
    }
}

/// A running daemon, killed and reaped when dropped.
pub struct Daemon {
    /// The daemon's process.
    pub child: Child,
    log: PathBuf,
}

impl Daemon {
    /// What the daemon wrote to stderr so far.
    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Until the daemon's IPC server ANSWERS a hello on the data socket --
    /// or the daemon exits, which fails the test with its log.
    ///
    /// An answer, not a connect. The daemon binds both sockets before its
    /// runtime starts (`lifecycle.md` steps 4 then 5), and its server is
    /// built from `runtime.sessions()`, which exists once
    /// `ComposedRuntime::start` has returned with every listen address
    /// bound (transport-daemon `daemon.rs`; no test pins that order, the
    /// data dependency is what holds it). A connect is taken by
    /// the kernel's backlog all that while, so a wait on the connect alone
    /// returned while the runtime was still starting, and a peer that
    /// dialled this daemon at once met no listener and a 30 s backoff
    /// (`two_hosts`, 2026-12-03). The admin socket is accepted by the same
    /// server task (`serve_handing_over`), so it is not probed apart: a
    /// connect to it would hold an admin slot until the server read its
    /// end, against a budget a caller may measure next
    /// (`serving_waits_for_an_answer_not_a_connect`).
    ///
    /// What counts as an answer: the hello's response, or the server's
    /// `close` with any code but the two below. What does not:
    /// `BackendUnavailable` (no socket, or one nothing serves -- a killed
    /// daemon leaves its stale ones behind) and `Timeout`, which is the
    /// client's own hello bound (twice `HELLO_TIMEOUT`) and also a code the
    /// server may close with; either way the probe is opened again. The
    /// probe asks for no endpoint and no capability, so it takes no lease
    /// (`serving_waits_for_an_answer_not_a_connect` reads its hello).
    pub async fn serving(&mut self, home: &Home) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let binding = home.binding();
        loop {
            let request = SessionRequest::new("e2e-serving", None, []).expect("a probe's request");
            // Boxed: inline, the client's open future made every caller's
            // future large (`clippy::large_futures`).
            let mut open = Box::pin(binding.open(request));
            // One connection waited on until the client's own bound, the
            // daemon's exit and the deadline read while it waits: a probe
            // given up on each poll and opened again would leave one
            // connection per poll in the backlog for the server to meet
            // once it starts.
            let answered = loop {
                if let Ok(outcome) =
                    tokio::time::timeout(Duration::from_millis(50), &mut open).await
                {
                    break outcome;
                }
                self.still_starting(deadline);
            };
            if !matches!(
                answered,
                Err(TransportError::BackendUnavailable | TransportError::Timeout)
            ) {
                return;
            }
            self.still_starting(deadline);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Fails the test if the daemon exited, or if `deadline` passed.
    fn still_starting(&mut self, deadline: tokio::time::Instant) {
        if let Some(status) = self.child.try_wait().expect("a status") {
            panic!(
                "the daemon exited ({status}) instead of serving:\n{}",
                self.log()
            );
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "not serving in time:\n{}",
            self.log()
        );
    }

    /// Its exit, within `PATIENCE`.
    pub async fn exit(&mut self) -> ExitStatus {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.child.try_wait().expect("a status") {
                return status;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "did not exit in time:\n{}",
                self.log()
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// `SIGTERM`, then its exit within `PATIENCE`.
    pub async fn terminate(&mut self) -> ExitStatus {
        let status = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(status.success(), "SIGTERM sent");
        self.exit().await
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A `PeerId` no peer in the case holds.
pub fn stranger() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer id")
}

/// The derived id of the endpoint the shipped examples configure with the
/// alias `human` (a TEST-ONLY key, `endpoint_keys`).
pub fn human() -> EndpointId {
    crate::endpoint_keys::endpoint_id("human")
}

/// A human client's session on the `human` endpoint, with events and
/// commands.
pub fn lease_request() -> SessionRequest {
    SessionRequest::new(
        "human-client",
        Some(human()),
        [DataCapability::Events, DataCapability::Commands],
    )
    .expect("a request")
}

/// `name` from the shipped examples as a daemon runs it: placeholders made
/// concrete (the allowlist's is `other`), the fixed listen port replaced
/// by `listen`, debug logging, and -- when given -- a static entry.
pub fn example(name: &str, other: &TransportIdentity, listen: &str, route: Option<&str>) -> String {
    concrete(
        &example_text(name).replace("<PEER_A>", other.as_str()),
        listen,
        route,
    )
}

/// The shipped desktop example as a daemon behind `relay` runs it: the
/// relay its one static relay and its one infrastructure peer, no
/// AutoNAT server (the client is `literal[true]` in the schema, so it is
/// left on with nothing to dial), `allow` the data-plane allowlist,
/// listening on `listen` and given `route`, when given, as its one
/// static entry.
///
/// Listen on LOOPBACK to make a circuit the only route a peer learns:
/// ADR-0052's floor refuses a peer-advertised loopback address at the
/// address book's door, and DCUtR's own boundary refuses a loopback
/// candidate before any socket, while the operator's door -- this
/// profile's static relay and static entry -- admits it. So a `route`
/// through the relay is the only path, and a direct `route` (the
/// control) is the operator's own address.
pub fn relayed_example(
    allow: &[&TransportIdentity],
    listen: &str,
    relay: &relay::Relay,
    route: Option<&str>,
) -> String {
    relayed_example_of("human-desktop.yaml", allow, listen, relay, route)
}

/// [`relayed_example`] for the shipped example `name`: the Android one
/// (`human-android.yaml`) carries the same relay block, and listens on an
/// ephemeral port that `listen` replaces as the desktop's fixed one is.
pub fn relayed_example_of(
    name: &str,
    allow: &[&TransportIdentity],
    listen: &str,
    relay: &relay::Relay,
    route: Option<&str>,
) -> String {
    let mut raw = example_text(name);
    // The Android example's ephemeral listener, which `concrete` does not
    // know; asserted, so a changed example fails here rather than
    // listening somewhere `listen` did not say.
    let ephemeral = "\"/ip4/0.0.0.0/tcp/0\"";
    if name == "human-android.yaml" {
        assert_eq!(
            raw.matches(ephemeral).count(),
            1,
            "the example still listens on {ephemeral}"
        );
        raw = raw.replace(ephemeral, &format!("\"{listen}\""));
    }
    let allowed = allow
        .iter()
        .map(|p| format!("\"{}\"", p.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    for (from, to) in [
        (
            r#"infrastructure: { allowed_peers: ["<INFRA_A>", "<INFRA_B>"] }"#.to_owned(),
            format!(r#"infrastructure: {{ allowed_peers: ["{}"] }}"#, relay.peer.as_str()),
        ),
        (
            r#"static_servers: ["/dns4/infra-a.example/tcp/4001/p2p/<INFRA_A>", "/dns4/infra-b.example/tcp/4001/p2p/<INFRA_B>"]"#
                .to_owned(),
            "static_servers: []".to_owned(),
        ),
        (
            r#"static_relays: ["/dns4/infra-a.example/tcp/4001/p2p/<INFRA_A>", "/dns4/infra-b.example/tcp/4001/p2p/<INFRA_B>"]"#
                .to_owned(),
            format!(r#"static_relays: ["{}"]"#, relay.address),
        ),
        (
            r#"allowed_peers: ["<PEER_A>"]"#.to_owned(),
            format!("allowed_peers: [{allowed}]"),
        ),
    ] {
        // A changed example fails here by name, rather than shipping a
        // profile whose relay block silently kept the placeholders.
        assert_eq!(raw.matches(&from).count(), 1, "the example still says {from}");
        raw = raw.replace(&from, &to);
    }
    concrete(&raw, listen, route)
}

fn example_text(name: &str) -> String {
    let path = crate::repo_root()
        .join("architecture/config/examples")
        .join(name);
    std::fs::read_to_string(&path).expect("the example is readable")
}

/// An example's text made concrete: the fixed listen port replaced by
/// `listen`, every remaining placeholder a stranger, the static entry
/// `route` when given, and debug logging.
fn concrete(raw: &str, listen: &str, route: Option<&str>) -> String {
    let mut raw = raw.replace("/ip4/0.0.0.0/tcp/4001", listen);
    while let Some(start) = raw.find('<') {
        let Some(len) = raw[start..].find('>') else {
            break;
        };
        let token = raw[start..=start + len].to_owned();
        raw = raw.replace(&token, stranger().as_str());
    }
    if let Some(route) = route {
        assert_eq!(
            raw.matches("discovery:\n  providers:\n").count(),
            1,
            "the example has one providers list for the static entry"
        );
        raw = raw.replacen(
            "discovery:\n  providers:\n",
            &format!(
                "discovery:\n  providers:\n    - {{ type: static-bootstrap, enabled: true, \
                 priority: 5, config: {{ peers: [\"{route}\"] }} }}\n"
            ),
            1,
        );
    }
    raw.push_str("observability: { log_level: debug }\n");
    raw
}

/// Where every end-to-end suite takes its listen ports: never the same
/// one twice in a process
/// (`net::tests::free_port_never_answers_the_same_port_twice`).
pub use crate::net::free_port;

/// `relative` under `architecture/contracts/schemas`, its `urn:`
/// references resolved against the whole tree.
pub fn schema_validator(relative: &str) -> jsonschema::Validator {
    let root = crate::repo_root().join("architecture/contracts/schemas");
    let mut docs = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("a schema directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "json")
                && path.file_name().is_some_and(|n| n != "manifest.json")
            {
                let text = std::fs::read_to_string(&path).expect("read");
                docs.push(serde_json::from_str::<serde_json::Value>(&text).expect("json"));
            }
        }
    }
    let pairs: Vec<(String, jsonschema::Resource)> = docs
        .into_iter()
        .filter_map(|doc| {
            let id = doc.get("$id")?.as_str()?.to_owned();
            Some((id, jsonschema::Resource::from_contents(doc)))
        })
        .collect();
    let registry = jsonschema::Registry::new()
        .extend(pairs)
        .expect("register")
        .prepare()
        .expect("prepare");
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join(relative)).expect("the schema"))
            .expect("json");
    jsonschema::options()
        .with_registry(&registry)
        .build(&schema)
        .expect("compiles")
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::{
        binary_in, create_fresh, new_daemon_log, private_tempdir, refuse_beside_a_package,
    };

    /// `serving` waits for the server's answer, not the socket's connect.
    /// Both sockets bound and never served -- what the daemon holds while
    /// its runtime starts -- keep it waiting; the same probe answered with
    /// one `close` ends the wait (the positive control). The answer goes
    /// to the connection already in the backlog, so the wait opened one
    /// probe and not one per poll, and none on the admin socket; and that
    /// probe's hello claims no endpoint and asks for no capability.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn serving_waits_for_an_answer_not_a_connect() {
        use std::io::Read as _;
        use std::os::unix::net::UnixListener;

        let home = super::Home::new("serving-probe");
        let data = home.data_socket();
        super::private_dir(data.parent().expect("a directory"));
        let data = UnixListener::bind(&data).expect("the data socket");
        let admin = UnixListener::bind(home.admin_socket()).expect("the admin socket");
        let (log, stderr) = new_daemon_log(home.root.path());
        let child = std::process::Command::new("sleep")
            .arg("60")
            .stderr(stderr)
            .spawn()
            .expect("a stand-in process");
        let mut daemon = super::Daemon { child, log };

        let mut waiting = std::pin::pin!(daemon.serving(&home));
        assert!(
            tokio::time::timeout(std::time::Duration::from_secs(2), &mut waiting)
                .await
                .is_err(),
            "serving returned on sockets that accept and never answer"
        );

        let answer = std::thread::spawn(move || {
            let (mut probe, _) = data.accept().expect("the probe, from the backlog");
            // The whole hello, read and checked: the probe claims no
            // endpoint and asks for no capability, so it takes no lease.
            let mut length = [0_u8; interweave_ipc_protocol::LENGTH_PREFIX_BYTES];
            probe.read_exact(&mut length).expect("the hello's length");
            let mut body = vec![0_u8; u32::from_be_bytes(length) as usize];
            probe.read_exact(&mut body).expect("the hello's body");
            let hello: serde_json::Value = serde_json::from_slice(&body).expect("a JSON hello");
            assert_eq!(hello["type"], "hello", "{hello}");
            assert!(
                hello.get("endpoint").is_none_or(serde_json::Value::is_null),
                "{hello}"
            );
            assert!(
                hello
                    .get("requested_capabilities")
                    .is_none_or(|c| c.as_array().is_some_and(Vec::is_empty)),
                "{hello}"
            );
            let close =
                interweave_ipc_protocol::encode_frame(r#"{"type":"close","code":"Overloaded"}"#)
                    .expect("a close frame");
            probe.write_all(&close).expect("the close written");
            // Nothing else in the backlog: the two seconds of polling
            // above opened no second probe.
            data.set_nonblocking(true).expect("non-blocking");
            let next = data.accept().map(|_| ());
            assert!(
                next.as_ref()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock),
                "a second probe was waiting: {next:?}"
            );
            // And nothing on the admin socket: the wait never connects to
            // it, so it holds no admin slot.
            admin.set_nonblocking(true).expect("non-blocking");
            let held = admin.accept().map(|_| ());
            assert!(
                held.as_ref()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock),
                "the wait connected to the admin socket: {held:?}"
            );
        });
        tokio::time::timeout(std::time::Duration::from_secs(10), waiting)
            .await
            .expect("serving once the server answered");
        answer.join().expect("answered");
    }

    /// With no package named, a workspace program is not refused.
    #[test]
    fn a_workspace_program_is_allowed_with_no_package_named() {
        refuse_beside_a_package(None, "claude-channel");
    }

    /// The helper [`workspace_binary_refuses_under_a_package`] runs in a
    /// child process of its own, the variable set there and nowhere else.
    #[test]
    #[ignore = "run by workspace_binary_refuses_under_a_package, never alone"]
    fn workspace_binary_under_a_package_helper() {
        assert!(
            std::env::var_os(super::PACKAGE_BIN).is_some(),
            "run only by workspace_binary_refuses_under_a_package"
        );
        let _ = super::workspace_binary("claude-channel", "interweave-claude-channel");
    }

    /// `workspace_binary` itself, not only its helper, refuses while the
    /// variable names a package: this test binary is run again with it set,
    /// the helper case alone, and its failure must be the refusal.
    #[test]
    fn workspace_binary_refuses_under_a_package() {
        let out = std::process::Command::new(std::env::current_exe().expect("this binary"))
            .args([
                "--exact",
                "e2e::tests::workspace_binary_under_a_package_helper",
                "--ignored",
                "--nocapture",
            ])
            .env(super::PACKAGE_BIN, "/opt/interweave-package/bin")
            .output()
            .expect("the helper runs");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "the helper passed: {said}");
        assert!(
            said.contains("so this run tests that package, and claude-channel would be"),
            "the helper failed, but not on the refusal: {said}"
        );
    }

    /// A run against a package never starts a workspace program beside it.
    #[test]
    #[should_panic(expected = "run this suite with INTERWEAVE_PACKAGE_BIN unset")]
    fn a_workspace_program_is_refused_while_a_package_is_named() {
        refuse_beside_a_package(
            Some(std::ffi::OsStr::new("/opt/interweave/bin")),
            "claude-channel",
        );
    }

    /// A package that holds the program is where it is taken from.
    #[test]
    fn a_named_package_holding_the_program_supplies_it() {
        let dir = private_tempdir();
        let bin = dir.path().join("transportctl");
        std::fs::write(&bin, b"").expect("a file");
        assert_eq!(
            binary_in(Some(dir.path().as_os_str()), "transportctl", "unused"),
            bin
        );
    }

    /// A package that lacks it fails by name, never the workspace's build:
    /// the package is the build under test.
    #[test]
    #[should_panic(expected = "INTERWEAVE_PACKAGE_BIN names")]
    fn a_named_package_without_the_program_fails_rather_than_falls_back() {
        let dir = private_tempdir();
        let _ = binary_in(Some(dir.path().as_os_str()), "transportctl", "unused");
    }

    /// Starts in one home, back to back, each get their own log, and none
    /// cuts a log an earlier start is still writing.
    #[test]
    fn every_start_gets_its_own_log_and_none_truncates_another() {
        let home = private_tempdir();
        let mut logs = Vec::new();
        for i in 0..64 {
            let (path, mut file) = new_daemon_log(home.path());
            writeln!(file, "start {i}").expect("write");
            logs.push(path);
        }
        let distinct: std::collections::HashSet<_> = logs.iter().collect();
        assert_eq!(distinct.len(), logs.len(), "no name repeats");
        for (i, path) in logs.iter().enumerate() {
            assert_eq!(
                std::fs::read_to_string(path).expect("read"),
                format!("start {i}\n"),
                "a later start left this log whole"
            );
        }
    }

    /// The control on the exclusive open: a name that exists is refused,
    /// and the file under it keeps what it held.
    #[test]
    fn an_existing_log_name_is_refused_not_truncated() {
        let home = private_tempdir();
        let path = home.path().join("daemon.log");
        std::fs::write(&path, "still writing\n").expect("write");
        let refused = std::panic::catch_unwind(|| create_fresh(&path));
        assert!(refused.is_err(), "an existing name is refused");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "still writing\n",
            "and left whole"
        );
    }
}
