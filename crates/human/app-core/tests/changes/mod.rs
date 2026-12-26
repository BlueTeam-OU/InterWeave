// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//
// The device the identity-change tests share (removing.rs): the fake
// network for the sessions, with each open and each close logged -- the
// close with whether the store still held a row of its identity at that
// moment -- and an admin binding whose endpoint list, remove and default
// change are scripted beside the fake's own, the remove logged with
// whether the fake still leased its endpoint when it arrived. A real
// store on disk, so a test can plant a refusal in it, and a real
// `endpoint-keys/` under a private directory.
//
// Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
// or generated into a temporary directory).
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_app_core::{AddFactory, ClosedIdentities, Roster, RosterConfig};
use interweave_human_store::identity_key::{
    self, CipherFailure, Custody, FilesystemCustody, KeyCipher,
};
use interweave_human_store::{HumanStore, OwnCard, StoreOptions};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, DataCapability, DataSessionBinding,
    DataSessionPort, EndpointAddChange, EndpointAddRefusal, EndpointAdminView,
    EndpointRemoveChange, EndpointSetKind, EndpointSource, EndpointTrustView, Generation,
    LocalAdminPort, SessionEvent, SessionLosses, SessionRequest, TrustAdminView, TrustChange,
    TrustDirection, TrustSeed, TrustSource, TrustedPeer,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode, FakeSession};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointDirectoryV1, EndpointId, MediaType,
    MessageId, Payload, TransportError, TransportIdentity,
};

pub(crate) const WALL: u64 = 1_786_600_000_000;

pub(crate) fn wall() -> u64 {
    WALL
}

/// The first identity.
pub(crate) fn human() -> EndpointId {
    endpoint_id("human")
}

/// One thing asked of the runtime, in the order asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    /// A session open naming this endpoint.
    Open(EndpointId),
    /// A session leasing `endpoint` closed; `rows_there` says whether
    /// the store held a row of that identity as it closed.
    Close {
        endpoint: EndpointId,
        rows_there: bool,
    },
    /// `admin.endpoints.list` asked.
    Listed,
    /// `admin.endpoints.remove` asked; `leased` says whether the fake
    /// still leased the endpoint when it arrived.
    Removed { endpoint: EndpointId, leased: bool },
    /// `admin.endpoints.set_default` asked.
    Default(Option<EndpointId>),
    /// `admin.endpoints.add` asked, for the key file's endpoint.
    Added { endpoint: EndpointId, alias: String },
    /// `admin.trust.set` asked on the endpoint dimension.
    TrustSet(EndpointId, TransportIdentity),
    /// `admin.endpoints.set_enabled` asked.
    Enabled(EndpointId, bool),
}

/// One endpoint's own trusted set, as the scripted trust answers it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sets {
    pub(crate) set: Option<EndpointSetKind>,
    pub(crate) inbound: Vec<TransportIdentity>,
    pub(crate) outbound: Vec<TransportIdentity>,
}

impl Sets {
    /// An own set trusting `peers` both ways, in that order.
    pub(crate) fn own(peers: &[TransportIdentity]) -> Self {
        Self {
            set: Some(EndpointSetKind::Own),
            inbound: peers.to_vec(),
            outbound: peers.to_vec(),
        }
    }
}

/// How the next call of a kind is answered.
#[derive(Debug, Clone)]
pub(crate) enum Reply<T> {
    Now(T),
    /// Never answered.
    Holds,
    /// This answer, fixed when the call is asked, given once the gate is
    /// open: what the daemon computed before a later call applied. The
    /// roster polls its calls without waiting, so a poll with the gate
    /// shut is simply not answered yet.
    Gated(Arc<AtomicBool>, T),
}

#[derive(Default)]
pub(crate) struct Script {
    pub(crate) steps: Vec<Step>,
    /// What a list answers once `lists` is empty.
    pub(crate) listed: Vec<EndpointAdminView>,
    /// The next lists' answers.
    pub(crate) lists: VecDeque<Reply<Result<Vec<EndpointAdminView>, TransportError>>>,
    /// The next removes' answers; once empty, `removed`.
    pub(crate) removes: VecDeque<Reply<Result<EndpointRemoveChange, TransportError>>>,
    /// The next default changes' answers; once empty, `Ok`.
    pub(crate) defaults: VecDeque<Reply<Result<(), TransportError>>>,
    /// The next enabled changes' answers, given in place of the fake's;
    /// once empty, the fake answers and applies them.
    pub(crate) enables: VecDeque<Reply<Result<Option<Generation>, TransportError>>>,
    /// A handle of the roster's store, read as a session closes.
    pub(crate) probe: Option<HumanStore>,
    /// The next adds' answers; once empty, `added`.
    pub(crate) adds: VecDeque<Reply<Result<EndpointAddChange, TransportError>>>,
    /// The endpoint dimension of `admin.trust`, answered from here when
    /// set (an endpoint absent holds an empty own set, as an add gives
    /// one); unset, as the trait's default answers it.
    pub(crate) trust: Option<BTreeMap<EndpointId, Sets>>,
    /// How many more peers a write may add before it is refused
    /// `InvalidArgument`, the overlay's row bound; unset, no bound.
    pub(crate) trust_room: Option<usize>,
    /// The profile, whose key paths an add reads.
    pub(crate) paths: Option<ProfilePaths>,
    /// Every advertise assertion asked, by endpoint, in order. Kept apart
    /// from `steps`, which tests compare whole.
    pub(crate) asserted: Vec<EndpointId>,
    /// The ids no entry of the node holds, as the daemon answers them:
    /// an assertion of one is answered `EndpointUnknown` before the fake
    /// is asked. Emptied, the node configures the endpoint again, as one
    /// added back by another client does.
    pub(crate) unknown: BTreeSet<EndpointId>,
    /// Every join a session leasing an endpoint asked, in order. Kept
    /// apart from `steps`, which tests compare whole.
    pub(crate) joins: Vec<(EndpointId, ChannelId)>,
    /// Every leave a session leasing an endpoint asked, in order.
    pub(crate) leaves: Vec<(EndpointId, ChannelId)>,
    /// Every broadcast a session leasing an endpoint asked, in order.
    pub(crate) broadcasts: Vec<(EndpointId, ChannelId)>,
    /// Joins of these channels are refused, as the runtime refuses a
    /// full subscription table.
    pub(crate) refuse_joins: BTreeSet<ChannelId>,
    /// Broadcasts to these channels are refused `Overloaded`, an error
    /// that says the message never left: the row holds an attempt that
    /// reached no one.
    pub(crate) refuse_broadcasts: BTreeSet<ChannelId>,
    /// Joins of these channels are made on the node and answered only
    /// once their gate opens; a gate never opened is an answer lost.
    pub(crate) held_joins: BTreeMap<ChannelId, Arc<AtomicBool>>,
}

#[derive(Clone, Default)]
pub(crate) struct Log(Arc<Mutex<Script>>);

impl Log {
    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Script) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    pub(crate) fn steps(&self) -> Vec<Step> {
        self.with(|s| s.steps.clone())
    }

    pub(crate) fn push(&self, step: Step) {
        self.with(|s| s.steps.push(step));
    }

    pub(crate) fn count(&self, f: impl Fn(&Step) -> bool) -> usize {
        self.steps().iter().filter(|s| f(s)).count()
    }
}

async fn answer<T>(reply: Reply<T>) -> T {
    match reply {
        Reply::Now(answer) => answer,
        Reply::Holds => std::future::pending().await,
        Reply::Gated(gate, answer) => {
            std::future::poll_fn(|_| {
                if gate.load(Ordering::SeqCst) {
                    Poll::Ready(())
                } else {
                    Poll::Pending
                }
            })
            .await;
            answer
        }
    }
}

/// The fake's data sessions, each open and close logged.
#[derive(Clone)]
pub(crate) struct Data {
    node: FakeNode,
    log: Log,
}

pub(crate) struct Session {
    inner: FakeSession,
    endpoint: Option<EndpointId>,
    log: Log,
}

impl DataSessionBinding for Data {
    type Session = Session;

    async fn open(&self, request: SessionRequest) -> Result<Session, TransportError> {
        let endpoint = request.endpoint().cloned();
        if let Some(endpoint) = &endpoint {
            self.log.push(Step::Open(endpoint.clone()));
        }
        Ok(Session {
            inner: self.node.open(request).await?,
            endpoint,
            log: self.log.clone(),
        })
    }
}

impl DataSessionPort for Session {
    fn session(&self) -> &interweave_local_client_api::LocalDataSession {
        self.inner.session()
    }

    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        let (refused, gate) = self.log.with(|s| {
            if let Some(endpoint) = &self.endpoint {
                s.joins.push((endpoint.clone(), channel.clone()));
            }
            (
                s.refuse_joins.contains(&channel),
                s.held_joins.get(&channel).cloned(),
            )
        });
        if refused {
            return Err(TransportError::Overloaded);
        }
        self.inner.join(channel).await?;
        if let Some(gate) = gate {
            answer(Reply::Gated(gate, ())).await;
        }
        Ok(())
    }

    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        if let Some(endpoint) = &self.endpoint {
            self.log
                .with(|s| s.leaves.push((endpoint.clone(), channel.clone())));
        }
        self.inner.leave(channel).await
    }

    async fn broadcast(
        &self,
        channel: ChannelId,
        message: BroadcastMessageV1,
    ) -> Result<(), TransportError> {
        if let Some(endpoint) = &self.endpoint {
            self.log
                .with(|s| s.broadcasts.push((endpoint.clone(), channel.clone())));
        }
        if self.log.with(|s| s.refuse_broadcasts.contains(&channel)) {
            return Err(TransportError::Overloaded);
        }
        self.inner.broadcast(channel, message).await
    }

    async fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.inner
            .send_direct(destination, message_id, payload)
            .await
    }

    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        self.inner.events(max).await
    }

    async fn ready(&self) -> Result<(), TransportError> {
        self.inner.ready().await
    }

    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<EndpointDirectoryV1, TransportError> {
        self.inner.query_endpoints(peer).await
    }

    async fn losses(&self) -> Result<SessionLosses, TransportError> {
        self.inner.losses().await
    }

    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        if let Some(endpoint) = &self.endpoint {
            let rows_there = self.log.with(|s| {
                s.probe.as_ref().is_some_and(|store| {
                    store
                        .identities_with_rows()
                        .expect("the rows read")
                        .contains(endpoint)
                })
            });
            self.log.push(Step::Close {
                endpoint: endpoint.clone(),
                rows_there,
            });
        }
        self.inner.close().await
    }
}

/// The fake's admin connections, with the endpoint list, remove and
/// default change answered as scripted.
#[derive(Clone)]
pub(crate) struct Admins {
    node: FakeNode,
    log: Log,
}

pub(crate) struct Port {
    inner: <FakeNode as AdminBinding>::Admin,
    node: FakeNode,
    log: Log,
}

impl AdminBinding for Admins {
    type Admin = Port;

    async fn admin(&self, capabilities: BTreeSet<AdminCapability>) -> Result<Port, TransportError> {
        Ok(Port {
            inner: self.node.admin(capabilities).await?,
            node: self.node.clone(),
            log: self.log.clone(),
        })
    }
}

/// Whether `node` leases `endpoint` now.
pub(crate) async fn leased_on(node: &FakeNode, endpoint: &EndpointId) -> bool {
    let admin = node
        .admin([AdminCapability::Endpoints].into_iter().collect())
        .await
        .expect("an admin connection");
    admin
        .leases()
        .await
        .expect("the fake's list")
        .iter()
        .any(|v| &v.endpoint == endpoint && v.lease.is_some())
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        self.inner.status().await
    }
    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        let reply = self.log.with(|s| {
            s.steps.push(Step::Listed);
            s.lists
                .pop_front()
                .unwrap_or_else(|| Reply::Now(Ok(s.listed.clone())))
        });
        answer(reply).await
    }
    async fn add_endpoint(
        &self,
        key: String,
        alias: String,
        _allowed_client_kinds: Vec<String>,
    ) -> Result<EndpointAddChange, TransportError> {
        let id = interweave_profile_config::endpoint_key::parse_key_file_name(&key)
            .expect("a key file's name");
        let reply = self.log.with(|s| {
            s.steps.push(Step::Added {
                endpoint: id.clone(),
                alias,
            });
            // As the daemon reads it: a key file at the id's key path.
            let key_file = s
                .paths
                .as_ref()
                .is_none_or(|paths| identity_key::key_path(paths, &id).exists());
            s.adds.pop_front().unwrap_or_else(|| {
                Reply::Now(Ok(if key_file {
                    EndpointAddChange::Added(id)
                } else {
                    EndpointAddChange::Refused {
                        reason: EndpointAddRefusal::KeyMissing,
                        detail: String::new(),
                    }
                }))
            })
        });
        answer(reply).await
    }
    fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> impl Future<Output = Result<EndpointTrustView, TransportError>> + Send {
        let held = self.log.with(|s| {
            s.trust
                .as_ref()
                .map(|t| t.get(&endpoint).cloned().unwrap_or_default())
        });
        std::future::ready(held.ok_or(TransportError::ProtocolUnsupported).map(|sets| {
            let peers = match direction {
                TrustDirection::Inbound => sets.inbound,
                TrustDirection::Outbound => sets.outbound,
            };
            EndpointTrustView {
                set: sets.set.unwrap_or(EndpointSetKind::Own),
                allowed: peers
                    .into_iter()
                    .map(|peer| TrustedPeer {
                        peer,
                        persisted: true,
                        source: TrustSource::Administered,
                    })
                    .collect(),
            }
        }))
    }
    fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        std::future::ready(self.log.with(|s| {
            s.steps.push(Step::TrustSet(endpoint.clone(), peer.clone()));
            if s.trust.is_none() {
                return Err(TransportError::ProtocolUnsupported);
            }
            if allowed {
                match s.trust_room {
                    Some(0) => return Err(TransportError::InvalidArgument),
                    Some(n) => s.trust_room = Some(n - 1),
                    None => {}
                }
            }
            let sets = s
                .trust
                .as_mut()
                .expect("set above")
                .entry(endpoint)
                .or_default();
            for list in [&mut sets.inbound, &mut sets.outbound] {
                list.retain(|p| p != &peer);
                if allowed {
                    list.push(peer.clone());
                }
            }
            Ok(TrustChange::Set)
        }))
    }
    async fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> Result<EndpointRemoveChange, TransportError> {
        let leased = leased_on(&self.node, &endpoint).await;
        let reply = self.log.with(|s| {
            s.steps.push(Step::Removed {
                endpoint: endpoint.clone(),
                leased,
            });
            s.removes
                .pop_front()
                .unwrap_or(Reply::Now(Ok(EndpointRemoveChange::Removed {
                    revoked_epoch: None,
                })))
        });
        answer(reply).await
    }
    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        let unknown = self.log.with(|s| {
            s.asserted.push(endpoint.clone());
            s.unknown.contains(&endpoint)
        });
        let inner = self.inner.set_endpoint_advertise(endpoint, advertise);
        async move {
            if unknown {
                return Err(TransportError::EndpointUnknown);
            }
            inner.await
        }
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        self.inner.seed_endpoint_trust(endpoint).await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.inner.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        let scripted = self.log.with(|s| {
            s.steps.push(Step::Enabled(endpoint.clone(), enabled));
            s.enables.pop_front()
        });
        match scripted {
            Some(reply) => answer(reply).await,
            None => self.inner.set_endpoint_enabled(endpoint, enabled).await,
        }
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        let reply = self.log.with(|s| {
            s.steps.push(Step::Default(endpoint.clone()));
            s.defaults.pop_front().unwrap_or(Reply::Now(Ok(())))
        });
        answer(reply).await
    }
    async fn trust(&self) -> Result<TrustAdminView, TransportError> {
        self.inner.trust().await
    }
    async fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.inner.set_trust(peer, allowed).await
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
}

/// A platform custody whose retire is refused: the Keystore alias that
/// cannot be deleted (identities §7), on the desktop's floor otherwise.
pub(crate) struct RetireRefused;

impl KeyCipher for RetireRefused {
    fn custody(&self) -> Custody {
        FilesystemCustody.custody()
    }
    fn seal(&self, alias: &str, aad: &[u8], secret: &[u8; 32]) -> Result<Vec<u8>, CipherFailure> {
        FilesystemCustody.seal(alias, aad, secret)
    }
    fn open(
        &self,
        alias: &str,
        aad: &[u8],
        sealed: &[u8],
    ) -> Result<zeroize::Zeroizing<[u8; 32]>, CipherFailure> {
        FilesystemCustody.open(alias, aad, sealed)
    }
    fn retire(&self, _alias: &str) -> Result<(), CipherFailure> {
        Err(CipherFailure::Platform("refused".to_owned()))
    }
}

/// One test's device: the node and its peer, the log, a private profile
/// directory with a key for each added identity, and a store on disk.
pub(crate) struct Device {
    pub(crate) node: FakeNode,
    pub(crate) peer: FakeNode,
    pub(crate) log: Log,
    /// The profile's private directory, removed with the device; none for
    /// a device reopened over another's ([`Self::reopen`]).
    pub(crate) dir: Option<tempfile::TempDir>,
    pub(crate) root: PathBuf,
    pub(crate) paths: ProfilePaths,
    pub(crate) store_path: PathBuf,
    /// The added identities, each with its key file, in the order made.
    pub(crate) added: Vec<EndpointId>,
}

fn fake(endpoints: &[EndpointId]) -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: endpoints
            .iter()
            .map(|e| FakeEndpoint::open(e.clone(), false))
            .collect(),
        default_endpoint: endpoints.first().cloned(),
        queue_bound: 16,
    }
}

impl Device {
    /// A device holding the first identity and `added` more, each with a
    /// key file and an own card, every one configured on the fake.
    pub(crate) fn new(added: usize) -> Self {
        let dir = crate::common::private_tempdir();
        let root = dir.path().to_path_buf();
        let paths = Self::paths_under(&root);
        let added: Vec<EndpointId> = (0..added)
            .map(|_| {
                identity_key::create(&paths, &FilesystemCustody)
                    .expect("a key")
                    .endpoint()
                    .clone()
            })
            .collect();
        let device = Self::over(Some(dir), root, added);
        let mut store = device.open(StoreOptions::default());
        for (n, endpoint) in device.added.iter().enumerate() {
            store
                .set_own_card(
                    &OwnCard {
                        endpoint: endpoint.clone(),
                        name: format!("Added {n}"),
                        surname: None,
                        photo: None,
                        person_saved: true,
                    },
                    WALL + u64::try_from(n).expect("small"),
                )
                .expect("a card");
        }
        device
    }

    fn paths_under(root: &std::path::Path) -> ProfilePaths {
        ProfilePaths::resolve_embedded(
            "default",
            interweave_profile_config::TrustBoundary::new(root).expect("a boundary"),
        )
        .expect("paths")
    }

    /// A device over the profile at `root`, holding the first identity
    /// and `added`, every one configured on a new fake: the network and
    /// the script are this device's, the files the profile's.
    fn over(dir: Option<tempfile::TempDir>, root: PathBuf, added: Vec<EndpointId>) -> Self {
        let paths = Self::paths_under(&root);
        let mut endpoints = vec![human()];
        endpoints.extend(added.iter().cloned());
        let (node, peer) = FakeNetwork::pair(fake(&endpoints), fake(&[human()]));
        let store_path = root.join("human.sqlite");
        let log = Log::default();
        log.with(|s| s.paths = Some(paths.clone()));
        Self {
            node,
            peer,
            log,
            dir,
            root,
            paths,
            store_path,
            added,
        }
    }

    /// The device another made at `root`, as a process started again over
    /// its files finds it: its store and keys as they were left, a new
    /// fake and a new script. Removes nothing when dropped.
    pub(crate) fn reopen(root: PathBuf, added: Vec<EndpointId>) -> Self {
        Self::over(None, root, added)
    }

    /// The `n`th added identity.
    pub(crate) fn added(&self, n: usize) -> EndpointId {
        self.added[n].clone()
    }

    /// The store, opened on disk as the first identity.
    pub(crate) fn open(&self, options: StoreOptions) -> HumanStore {
        HumanStore::open(&self.store_path, &human(), options).expect("store")
    }

    /// A raw connection to the store's file, past the store.
    pub(crate) fn sql(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(&self.store_path).expect("open")
    }

    /// The roster over `store`, every added identity held, `default` the
    /// profile's default, its keys under `cipher`, able to change them.
    pub(crate) fn roster_with(
        &self,
        store: HumanStore,
        default: Option<EndpointId>,
        cipher: Arc<dyn KeyCipher + Send + Sync>,
    ) -> Roster<Data, Admins> {
        self.roster_over(store, default, cipher, Vec::new(), ClosedIdentities::new())
    }

    /// [`Self::roster`] over `closed`, the partly removed identities a
    /// roster built before it in the same process left
    /// ([`Roster::new_carrying`]).
    pub(crate) fn roster_carrying(
        &self,
        default: Option<EndpointId>,
        closed: ClosedIdentities,
    ) -> Roster<Data, Admins> {
        self.roster_over(
            self.open(StoreOptions::default()),
            default,
            Arc::new(FilesystemCustody),
            Vec::new(),
            closed,
        )
    }

    /// [`Self::roster`] with the profile's `channels.desired` as
    /// `channels`.
    pub(crate) fn roster_desiring(
        &self,
        default: Option<EndpointId>,
        channels: Vec<ChannelId>,
    ) -> Roster<Data, Admins> {
        self.roster_over(
            self.open(StoreOptions::default()),
            default,
            Arc::new(FilesystemCustody),
            channels,
            ClosedIdentities::new(),
        )
    }

    fn roster_over(
        &self,
        store: HumanStore,
        default: Option<EndpointId>,
        cipher: Arc<dyn KeyCipher + Send + Sync>,
        channels: Vec<ChannelId>,
        closed: ClosedIdentities,
    ) -> Roster<Data, Admins> {
        self.log
            .with(|s| s.probe = Some(store.handle_speaking_as(human())));
        let data = Data {
            node: self.node.clone(),
            log: self.log.clone(),
        };
        let admins = Admins {
            node: self.node.clone(),
            log: self.log.clone(),
        };
        let mut endpoints = vec![human()];
        endpoints.extend(self.added.iter().cloned());
        let aliases: BTreeMap<EndpointId, String> = self
            .added
            .iter()
            .enumerate()
            .map(|(n, e)| (e.clone(), format!("added-{n}")))
            .collect();
        let (d, a) = (data.clone(), admins.clone());
        Roster::new_carrying(
            RosterConfig {
                client_kind: "human-client".to_owned(),
                endpoints,
                channels,
                max_payload_bytes: 49_152,
                others: self.added.clone(),
                default,
                aliases,
            },
            store,
            move |_| (d.clone(), a.clone()),
            wall,
            0,
            closed,
        )
        .expect("a roster")
        .adding(AddFactory {
            bindings: Box::new(move |_| (data.clone(), admins.clone())),
            admin: Arc::new(Admins {
                node: self.node.clone(),
                log: self.log.clone(),
            }),
            paths: self.paths.clone(),
            cipher,
        })
    }

    /// [`Self::roster_with`] over the store as it opens, the desktop's
    /// custody.
    pub(crate) fn roster(&self, default: Option<EndpointId>) -> Roster<Data, Admins> {
        self.roster_with(
            self.open(StoreOptions::default()),
            default,
            Arc::new(FilesystemCustody),
        )
    }

    pub(crate) fn script(&self, f: impl FnOnce(&mut Script)) {
        self.log.with(f);
    }

    pub(crate) fn key_file(&self, endpoint: &EndpointId) -> bool {
        identity_key::key_path(&self.paths, endpoint).exists()
    }

    /// Whether the store holds a row of `endpoint` in any table a Remove
    /// deletes from.
    pub(crate) fn rows_of(&self, endpoint: &EndpointId) -> bool {
        self.open(StoreOptions::default())
            .identities_with_rows()
            .expect("the rows read")
            .contains(endpoint)
    }

    /// `endpoint`'s unread messages.
    pub(crate) fn unread_of(&self, endpoint: &EndpointId) -> u64 {
        self.open(StoreOptions::default())
            .handle_speaking_as(endpoint.clone())
            .unread_counts()
            .expect("counts")
            .iter()
            .map(|c| c.unread)
            .sum()
    }

    /// Whether the fake leases `endpoint` now.
    pub(crate) async fn leased(&self, endpoint: &EndpointId) -> bool {
        leased_on(&self.node, endpoint).await
    }

    /// A text message from the peer to `endpoint`, queued at the node.
    pub(crate) async fn deliver(&self, endpoint: &EndpointId, n: u8) {
        let from = self
            .peer
            .open(
                SessionRequest::new(
                    "raw",
                    Some(human()),
                    [DataCapability::Commands, DataCapability::Events],
                )
                .expect("bounds"),
            )
            .await
            .expect("leases");
        let id = format!("{n:032x}");
        from.send_direct(
            DirectDestination {
                peer: self.node.peer().clone(),
                endpoint: Some(endpoint.clone()),
            },
            MessageId::from_bytes([n; 16]),
            Payload::at_ceiling(
                Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("media"),
                ),
                format!(r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"hi"}}"#)
                    .into_bytes(),
            )
            .expect("bounds"),
        )
        .await
        .expect("delivered");
        drop(from.close().await);
    }
}

impl Device {
    /// A text post from the peer to `channel`, the peer's session joining
    /// it first (the fake publishes only to a joined channel).
    pub(crate) async fn publish(&self, channel: &ChannelId, n: u8) {
        let from = self
            .peer
            .open(
                SessionRequest::new(
                    "raw",
                    Some(human()),
                    [DataCapability::Commands, DataCapability::Events],
                )
                .expect("bounds"),
            )
            .await
            .expect("leases");
        from.join(channel.clone()).await.expect("the peer joins");
        let id = format!("{n:032x}");
        from.broadcast(
            channel.clone(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([n; 16]),
                sent_at_ms: 0,
                payload: Payload::at_ceiling(
                    Some(
                        MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                            .expect("media"),
                    ),
                    format!(r#"{{"v":2,"kind":"text","app_message_id":"{id}","text":"post"}}"#)
                        .into_bytes(),
                )
                .expect("bounds"),
            },
        )
        .await
        .expect("published");
        drop(from.close().await);
    }

    /// `endpoint`'s unread messages of `channel`.
    pub(crate) fn unread_in(&self, endpoint: &EndpointId, channel: &ChannelId) -> u64 {
        self.open(StoreOptions::default())
            .handle_speaking_as(endpoint.clone())
            .unread_counts()
            .expect("counts")
            .iter()
            .filter(|c| {
                c.conversation
                    == interweave_human_store::StoreConversation::Channel(channel.clone())
            })
            .map(|c| c.unread)
            .sum()
    }

    /// `endpoint`'s stored joins, by channel.
    pub(crate) fn joined(&self, endpoint: &EndpointId) -> Vec<ChannelId> {
        self.open(StoreOptions::default())
            .handle_speaking_as(endpoint.clone())
            .channel_joins()
            .expect("the joins read")
            .into_iter()
            .map(|j| j.channel)
            .collect()
    }

    /// The joins asked by sessions leasing `endpoint`, in order.
    pub(crate) fn joins_of(&self, endpoint: &EndpointId) -> Vec<ChannelId> {
        self.log.with(|s| {
            s.joins
                .iter()
                .filter(|(e, _)| e == endpoint)
                .map(|(_, c)| c.clone())
                .collect()
        })
    }
}

/// An endpoint list's row for `endpoint`, on and not the default.
pub(crate) fn view(endpoint: &EndpointId) -> EndpointAdminView {
    EndpointAdminView {
        endpoint: endpoint.clone(),
        enabled: true,
        default: false,
        persisted: true,
        lease: None,
        alias: None,
        source: EndpointSource::Added,
        advertise: false,
    }
}

/// An endpoint list's row for `endpoint`, on and the default.
pub(crate) fn as_default(endpoint: &EndpointId) -> EndpointAdminView {
    let mut v = view(endpoint);
    v.default = true;
    v
}

/// `told` as short tags, each identity named by `names`, so a test can
/// compare a batch's order whole: `Left(b)`, `DefaultEnded(b,Done)`,
/// `EnabledEnded(b,on,Done)`, `Profile(default=a;human,a)` (an endpoint
/// off suffixed `-off`); any other told is `Other`.
pub(crate) fn tags(
    told: &[interweave_human_app_core::IdentityTold],
    names: &[(&EndpointId, &str)],
) -> Vec<String> {
    use interweave_human_app_core::IdentityTold;
    let name = |e: &str| {
        names
            .iter()
            .find(|(id, _)| id.as_str() == e)
            .map_or_else(|| e.to_owned(), |(_, n)| (*n).to_owned())
    };
    told.iter()
        .map(|t| match t {
            IdentityTold::Left(e) => format!("Left({})", name(e.as_str())),
            IdentityTold::DefaultEnded { to, ending } => {
                format!("DefaultEnded({},{ending:?})", name(to.as_str()))
            }
            IdentityTold::EnabledEnded {
                identity,
                on,
                ending,
            } => format!(
                "EnabledEnded({},{},{ending:?})",
                name(identity.as_str()),
                if *on { "on" } else { "off" }
            ),
            IdentityTold::Profile(f) => format!(
                "Profile(default={};{})",
                f.default
                    .as_ref()
                    .map_or_else(|| "-".to_owned(), |d| name(d.as_str())),
                f.endpoints
                    .iter()
                    .map(|e| {
                        let n = name(e.key.as_str());
                        if e.on { n } else { format!("{n}-off") }
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            _ => "Other".to_owned(),
        })
        .collect()
}

/// The roster's first turns, done: every session open.
pub(crate) async fn started(roster: &mut Roster<Data, Admins>) {
    for now in 0..3 {
        roster.turn(now).await;
    }
}
