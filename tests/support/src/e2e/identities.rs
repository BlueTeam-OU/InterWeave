// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The shipped desktop over a profile holding two user identities (plan
//! §30, ADR-0061): A's first identity, [`human()`], and one identity
//! added to A's daemon as the add form adds one, both leased by one
//! `human-desktop`, each reachable by peer B on its own route. B is a
//! person scripted through the human client's own facade ([`Person`]),
//! and the desktop's store is read back for which local identity an
//! inbound row landed under ([`landed`]).
//!
//! Both identities have a key file the desktop opens: without one an
//! identity reads "Key cannot be used" and its cards cannot be signed.
//! The added one's is the human store's own ([`identity_key::create`]);
//! the first one's is planted before A's daemon starts
//! ([`plant_first_key`]), because the shipped example names a key file
//! for `human` that does not exist. Its record is the filesystem-custody
//! IDK1 record, the body the secret itself, which is also what
//! `transportctl endpoint init` writes (`endpoint_key::mint_filesystem`).
//!
//! **TEST-ONLY KEY MATERIAL.** The first identity's secret is
//! [`crate::endpoint_keys::signing_key`]`("human")`, whose seed is public.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ClientConfig, ClientEvent, Destination, Origin, OutboundStatus, Received, SessionState,
    TransportClient,
};
use interweave_ipc_client::{IpcAdmin, IpcBinding};
use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, EndpointAddChange, TrustChange,
};
use interweave_profile_config::endpoint_key::{self, Custody};
use interweave_transport_api::{EndpointId, MAX_PAYLOAD_BYTES, TransportError, TransportIdentity};

use super::{Daemon, Home, PATIENCE, example, free_port, human, package_binary};

/// The added identity's alias: its name until its card says another.
pub const ADDED_ALIAS: &str = "zelinda";

/// A's side, two identities on one daemon, and B's, both serving. No
/// desktop runs until the case starts one ([`Self::desktop`]).
pub struct TwoIdentities {
    /// A's home: the profile the desktop runs on.
    pub a: Home,
    /// A's daemon.
    pub a_daemon: Daemon,
    /// A's node.
    pub a_peer: TransportIdentity,
    /// A's first identity, [`human()`], its key file planted.
    pub first: EndpointId,
    /// A's added identity, its key sealed by the human store, B written
    /// into its own trust set.
    pub added: EndpointId,
    /// B's home.
    pub b: Home,
    /// B's daemon.
    pub b_daemon: Daemon,
    /// B's node.
    pub b_peer: TransportIdentity,
}

impl TwoIdentities {
    /// Two daemons from the shipped desktop example on this host's
    /// private address, each the other's static route; A's first
    /// identity's key planted before its daemon starts, and once it
    /// serves, an identity added with B written into that identity's
    /// own set -- an added identity admits nobody until then. Both key
    /// files are opened here before anything is returned.
    pub async fn start() -> Self {
        let ip = crate::net::require_private_interface_v4();
        let (a, b) = (Home::new("human-desktop"), Home::new("human-desktop"));
        let (a_peer, b_peer) = (a.write_key(), b.write_key());
        let (a_port, b_port) = (free_port(ip), free_port(ip));
        let at = |port: u16| format!("/ip4/{ip}/tcp/{port}");
        let route_to =
            |port: u16, peer: &TransportIdentity| format!("{}/p2p/{}", at(port), peer.as_str());
        a.write_config(&example(
            "human-desktop.yaml",
            &b_peer,
            &at(a_port),
            Some(&route_to(b_port, &b_peer)),
        ));
        b.write_config(&example(
            "human-desktop.yaml",
            &a_peer,
            &at(b_port),
            Some(&route_to(a_port, &a_peer)),
        ));
        let first = plant_first_key(&a);

        // B starts once A's runtime is up, so B's start-up dial of its
        // static route finds A listening and the one connection serves
        // both ways; otherwise either dial can hold the other off for the
        // retry base, 30 s. `serving()` sees the IPC sockets, bound before
        // the runtime starts; the "serving" line follows it.
        let mut a_daemon = a.start(&[]);
        a_daemon.serving(&a).await;
        runtime_up(&mut a_daemon).await;
        let added = add_identity(&a, &a_daemon).await;
        trust(&a, &added, &b_peer, &a_daemon).await;
        for id in [&first, &added] {
            key_opens(&a, id);
        }

        let mut b_daemon = b.start(&[]);
        b_daemon.serving(&b).await;
        runtime_up(&mut b_daemon).await;
        Self {
            a,
            a_daemon,
            a_peer,
            first,
            added,
            b,
            b_daemon,
            b_peer,
        }
    }

    /// Both daemons' logs, for a failure message.
    pub fn logs(&self) -> String {
        format!("A:\n{}\nB:\n{}", self.a_daemon.log(), self.b_daemon.log())
    }

    /// `human-desktop` on A's profile, `extra` after the profile on its
    /// command line.
    ///
    /// # Panics
    /// When `DISPLAY` is unset: a case that passed because no window
    /// could open would prove nothing, so it fails rather than skips.
    pub fn desktop(&self, extra: &[&str]) -> Desktop {
        Desktop::start(&self.a, extra)
    }

    /// Until A's daemon reports a lease on both the first and the added
    /// identity. One admin port answers every turn: the shipped profile
    /// admits four admin connections and a closed one keeps its slot
    /// until the daemon's task for it ends, so a port per turn can be
    /// refused under load. A port whose daemon went away is dropped and
    /// the next turn opens another; an open refused for want of room is a
    /// turn too.
    ///
    /// # Panics
    /// At [`PATIENCE`], naming each identity not leased, with the
    /// desktop's log and both daemons'; at once if the desktop exited.
    pub async fn until_leased(&self, desktop: &mut Desktop) {
        let binding = self.a.binding();
        let deadline = tokio::time::Instant::now() + PATIENCE;
        let mut held: Option<IpcAdmin> = None;
        let mut last = String::from("no read yet");
        loop {
            assert!(
                desktop.running(),
                "the desktop exited before both identities were leased: {}\n{}",
                desktop.report(),
                self.logs()
            );
            let port = match held.take() {
                Some(port) => Some(port),
                None => match binding.admin([AdminCapability::Endpoints].into()).await {
                    Ok(port) => Some(port),
                    Err(e) if refusal_passes(e) => {
                        last = format!("the admin open was refused {e:?}");
                        None
                    }
                    Err(e) => panic!("an admin port for the leases: {e:?}\n{}", self.logs()),
                },
            };
            if let Some(port) = port {
                match port.leases().await {
                    Ok(views) => {
                        let unleased: Vec<&str> = [("first", &self.first), ("added", &self.added)]
                            .into_iter()
                            .filter(|(_, id)| {
                                !views
                                    .iter()
                                    .any(|v| &v.endpoint == *id && v.lease.is_some())
                            })
                            .map(|(name, _)| name)
                            .collect();
                        if unleased.is_empty() {
                            let _ = port.close().await;
                            return;
                        }
                        last = format!("not leased: {unleased:?}");
                        held = Some(port);
                    }
                    Err(TransportError::BackendUnavailable | TransportError::ShuttingDown) => {
                        "the admin port's daemon went away".clone_into(&mut last);
                    }
                    Err(e) => panic!("the leases: {e:?}\n{}", self.logs()),
                }
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "both identities were never leased ({last}; first {}, added {})\ndesktop: {}\n{}",
                self.first.as_str(),
                self.added.as_str(),
                desktop.report(),
                self.logs()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// Plant [`human()`]'s key file in `home`'s `endpoint-keys/`, as
/// profile-config's filesystem mint writes a record: custody
/// filesystem-only, the body the 32-byte secret, owner-only in an
/// owner-only directory, by the exclusive create. TEST-ONLY: the secret
/// is the public-seed key [`crate::endpoint_keys::signing_key`]`("human")`.
pub fn plant_first_key(home: &Home) -> EndpointId {
    let key = crate::endpoint_keys::signing_key("human");
    let public = key.verifying_key().to_bytes();
    let id = EndpointId::from_ed25519_public(&public);
    assert_eq!(id, human(), "the test-only key derives human()");
    let header =
        endpoint_key::header_bytes(Custody::FilesystemOnly, id.as_str().as_bytes(), &public)
            .expect("a header");
    let secret = key.to_bytes();
    let line = endpoint_key::encode_record(&header, &secret);
    interweave_profile_config::create_private_exclusive_within(
        &endpoint_key::key_path(&home.paths, &id),
        line.as_bytes(),
        home.paths.boundary(),
    )
    .expect("the first identity's key file written");
    id
}

/// An identity added to `home`'s serving daemon as the add form's Create
/// adds one: a key the human store seals at `endpoint-keys/<id>.key`,
/// then `admin.endpoints.add` for the human client.
async fn add_identity(home: &Home, daemon: &Daemon) -> EndpointId {
    let id = identity_key::create(&home.paths, &FilesystemCustody)
        .expect("a key sealed")
        .endpoint()
        .clone();
    let admin = admin_port(&home.binding(), AdminCapability::Endpoints).await;
    let change = admin
        .add_endpoint(
            endpoint_key::key_file_name(&id),
            ADDED_ALIAS.to_owned(),
            vec!["human-client".to_owned()],
        )
        .await
        .unwrap_or_else(|e| panic!("admin.endpoints.add: {e:?}\n{}", daemon.log()));
    assert_eq!(change, EndpointAddChange::Added(id.clone()), "added");
    let _ = admin.close().await;
    id
}

/// `peer` written into both directions of `endpoint`'s own set.
async fn trust(home: &Home, endpoint: &EndpointId, peer: &TransportIdentity, daemon: &Daemon) {
    let admin = admin_port(&home.binding(), AdminCapability::Trust).await;
    let change = admin
        .set_endpoint_trust(endpoint.clone(), peer.clone(), true)
        .await
        .unwrap_or_else(|e| panic!("admin.trust.set: {e:?}\n{}", daemon.log()));
    assert_eq!(change, TrustChange::Set, "B trusted by the identity");
    let _ = admin.close().await;
}

/// `id`'s key file opens under filesystem custody to the key `id` names:
/// the desktop's own open of it.
fn key_opens(home: &Home, id: &EndpointId) {
    let key = identity_key::open(&home.paths, id, &FilesystemCustody)
        .unwrap_or_else(|e| panic!("{}'s key file opens: {e:?}", id.as_str()))
        .unwrap_or_else(|| panic!("{} has a key file", id.as_str()));
    assert_eq!(
        key.endpoint(),
        id,
        "the key file holds {}'s key",
        id.as_str()
    );
}

/// Whether an admin open's refusal passes: no room for one more
/// connection yet, or the daemon away for now.
fn refusal_passes(e: TransportError) -> bool {
    matches!(
        e,
        TransportError::Overloaded
            | TransportError::BackendUnavailable
            | TransportError::ShuttingDown
    )
}

/// An admin port with `capability`, its open asked again every 100 ms
/// while the refusal passes, to [`PATIENCE`].
async fn admin_port(binding: &IpcBinding, capability: AdminCapability) -> IpcAdmin {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        match binding.admin([capability].into()).await {
            Ok(port) => return port,
            Err(e) if refusal_passes(e) && tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            Err(e) => panic!("an admin port: {e:?}"),
        }
    }
}

/// Until `daemon` has logged that it serves, which it does once its
/// runtime has started; a daemon that exited instead fails at once.
async fn runtime_up(daemon: &mut Daemon) {
    let deadline = Instant::now() + PATIENCE;
    while !daemon.log().contains("serving") {
        if let Some(status) = daemon.child.try_wait().expect("a status") {
            panic!(
                "the daemon exited ({status}) before its runtime came up:\n{}",
                daemon.log()
            );
        }
        assert!(
            Instant::now() < deadline,
            "the runtime never came up:\n{}",
            daemon.log()
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A running `human-desktop`, killed and reaped when dropped -- on a
/// panic too.
pub struct Desktop {
    child: Child,
    log: PathBuf,
}

impl Desktop {
    fn start(home: &Home, extra: &[&str]) -> Self {
        // One log per start: a second start on a home would otherwise cut
        // the file the first still writes, and `create_new` makes a
        // reused name a panic rather than that truncation.
        static STARTS: AtomicU64 = AtomicU64::new(0);
        let n = STARTS.fetch_add(1, Ordering::Relaxed);
        let log = home
            .root
            .path()
            .join(format!("human-desktop-{}-{n}.log", std::process::id()));
        let stderr = std::fs::File::create_new(&log).expect("a log file of its own");
        let display = std::env::var("DISPLAY")
            .unwrap_or_else(|_| panic!("DISPLAY is not set: the desktop's window needs a display"));
        let env = |p: &std::path::Path| p.as_os_str().to_owned();
        let mut command = Command::new(package_binary("human-desktop", "interweave-human-desktop"));
        command.env_clear();
        // From the session that started the test, the profile's XDG tree
        // aside: the X server's cookie and the bus the accessibility
        // stack is found through.
        for name in [
            "XAUTHORITY",
            "DBUS_SESSION_BUS_ADDRESS",
            "AT_SPI_BUS_ADDRESS",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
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
            .env("DISPLAY", display)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr)
            .spawn()
            .expect("the desktop starts");
        Self { child, log }
    }

    /// What the desktop wrote to stderr so far.
    pub fn log(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }

    /// Whether it is still running.
    pub fn running(&mut self) -> bool {
        self.child.try_wait().expect("a status").is_none()
    }

    /// `SIGTERM`, then its exit within [`PATIENCE`].
    pub fn terminate(&mut self) -> ExitStatus {
        let sent = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(sent.success(), "SIGTERM delivered");
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self.child.try_wait().expect("a status") {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "the desktop exits: {}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// How it ended, if it has, then its log: an early exit and a crash
    /// read alike in the log alone.
    fn report(&mut self) -> String {
        let status = match self.child.try_wait() {
            Ok(Some(status)) => format!("exited: {status}"),
            Ok(None) => "still running".to_owned(),
            Err(e) => format!("status unknown: {e}"),
        };
        format!("{status}\n{}", self.log())
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wall_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("a clock")
            .as_millis(),
    )
    .expect("a Unix time in ms")
}

/// A one-line text envelope from `from`; `serial` makes its application
/// id.
pub fn envelope(serial: u64, text: &str, from: &EndpointId) -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{serial:032x}"),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: Some(wall_ms()),
        from_endpoint: Some(from.clone()),
    }
}

/// The scripted person on B: the human client's facade over B's daemon,
/// leasing B's [`human()`], with a store of its own.
pub struct Person {
    client: TransportClient<IpcBinding, IpcBinding>,
    clock: Instant,
    received: Vec<Received>,
    outbound: BTreeMap<String, OutboundStatus>,
    /// Each row's last raw failure code, for a failure message: a status
    /// class can stand for more than one code.
    codes: BTreeMap<String, TransportError>,
    _store_dir: tempfile::TempDir,
}

impl Person {
    /// The facade over `home`'s daemon; nothing is asked of it until the
    /// first [`Self::step`].
    pub fn new(home: &Home) -> Self {
        // Owner-only whatever the umask: the store refuses a
        // group-writable ancestor (ADR-0028 A 2026-10-08).
        let store_dir = super::private_tempdir();
        let store = HumanStore::open(
            &store_dir.path().join("state/human.sqlite"),
            &human(),
            StoreOptions::default(),
        )
        .expect("a store");
        let client = TransportClient::new(
            home.binding(),
            home.binding(),
            store,
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human()],
                channels: Vec::new(),
                max_payload_bytes: MAX_PAYLOAD_BYTES,
            },
            Box::new(wall_ms),
            0,
        )
        .expect("an empty store's pending rows");
        Self {
            client,
            clock: Instant::now(),
            received: Vec::new(),
            outbound: BTreeMap::new(),
            codes: BTreeMap::new(),
            _store_dir: store_dir,
        }
    }

    fn now(&self) -> u64 {
        u64::try_from(self.clock.elapsed().as_millis()).expect("ms")
    }

    /// One turn of the facade's loop: tick, drain, read the events.
    pub async fn step(&mut self) {
        let now = self.now();
        Box::pin(self.client.tick(now)).await;
        let drained = Box::pin(self.client.drain(64, now)).await;
        self.received.extend(drained);
        while let Some(event) = self.client.next_event() {
            if let ClientEvent::Outbound(update) = event {
                let id = update.app_message_id.as_str().to_owned();
                if let Some(code) = update.last_code {
                    self.codes.insert(id.clone(), code);
                }
                self.outbound.insert(id, update.status);
            }
        }
    }

    /// Step until `done` holds, failing with `logs()` at [`PATIENCE`].
    pub async fn until(
        &mut self,
        what: &str,
        logs: impl Fn() -> String,
        done: impl Fn(&Self) -> bool,
    ) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.step().await;
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{what} did not happen\n{}\n{}",
                self.state(),
                logs()
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Whether B's session is up: its lease held, sends attempted.
    pub fn is_ready(&self) -> bool {
        matches!(self.client.session_state(), SessionState::Ready { .. })
    }

    /// Send `envelope` to `to`'s `endpoint` and step B until A's daemon
    /// has admitted it (`Accepted`). Every attempt, the first included,
    /// waits for a step, so a case that then waits on A alone sends
    /// through here.
    pub async fn deliver(
        &mut self,
        to: &TransportIdentity,
        endpoint: EndpointId,
        envelope: &HumanChatV2,
        logs: impl Fn() -> String,
    ) {
        let now = self.now();
        Box::pin(self.client.send(
            Destination::Direct {
                peer: to.clone(),
                endpoint: Some(endpoint),
            },
            envelope,
            now,
        ))
        .await
        .expect("the facade commits it");
        let id = envelope.app_message_id.clone();
        self.until("B's send admitted at A", logs, |p| {
            matches!(p.outbound.get(&id), Some(OutboundStatus::Accepted { .. }))
        })
        .await;
    }

    /// What B received directly from a sender asserting `endpoint` as its
    /// source.
    pub fn received_from(&self, endpoint: &EndpointId) -> Vec<&Received> {
        self.received
            .iter()
            .filter(|r| matches!(&r.origin, Origin::Direct { endpoint: e, .. } if e == endpoint))
            .collect()
    }

    /// B's side of a wait that timed out: its session, each outbound
    /// row's last status and last raw failure code, by application id --
    /// what the daemons' logs do not record.
    pub fn state(&self) -> String {
        format!(
            "B's facade: {:?}, outbound {:?}, last codes {:?}",
            self.client.session_state(),
            self.outbound,
            self.codes
        )
    }
}

/// One unread row of the desktop's store: whose, and under which of the
/// profile's identities it landed -- never its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landed {
    /// The sender's application id.
    pub app_message_id: String,
    /// The authenticated sending node.
    pub source_peer: String,
    /// The local identity the row is stored under.
    pub local_endpoint: EndpointId,
}

/// The unread rows of the desktop's store under `home`, read-only under
/// the store's key while the desktop may run.
///
/// # Panics
/// When the store file is missing: an absent store read as "no rows"
/// would pass every wait for none.
pub fn landed(home: &Home) -> Vec<Landed> {
    let path = home
        .paths
        .human_dir()
        .join(interweave_human_store::STORE_FILE);
    assert!(
        path.exists(),
        "the desktop's store is at {}",
        path.display()
    );
    let conn = interweave_human_store::at_rest::open_read_only(&home.paths, &FilesystemCustody)
        .expect("the desktop's store opens read-only under its key");
    conn.busy_timeout(Duration::from_secs(5))
        .expect("a timeout");
    let mut stmt = conn
        .prepare("SELECT app_message_id, source_peer, local_endpoint_id FROM unread_inbound")
        .expect("a select");
    stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })
    .expect("rows")
    .map(|r| {
        let (app_message_id, source_peer, local) = r.expect("a row");
        Landed {
            app_message_id,
            source_peer,
            local_endpoint: EndpointId::parse_derived(local.clone())
                .unwrap_or_else(|e| panic!("a stored local endpoint {local:?}: {e:?}")),
        }
    })
    .collect()
}

/// Until the desktop's store holds `app_message_id` unread; the local
/// identity it landed under.
///
/// # Panics
/// At [`PATIENCE`], with what landed and `logs()`; when the id landed
/// under more than one identity.
pub async fn until_landed(
    home: &Home,
    app_message_id: &str,
    logs: impl Fn() -> String,
) -> EndpointId {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let rows = landed(home);
        let mut under: Vec<&EndpointId> = Vec::new();
        for row in rows.iter().filter(|r| r.app_message_id == app_message_id) {
            if !under.contains(&&row.local_endpoint) {
                under.push(&row.local_endpoint);
            }
        }
        match under.as_slice() {
            [] => {}
            [one] => return (*one).clone(),
            more => panic!("{app_message_id} landed under {more:?}\n{}", logs()),
        }
        assert!(
            Instant::now() < deadline,
            "{app_message_id} never landed (unread: {rows:?})\n{}",
            logs()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
