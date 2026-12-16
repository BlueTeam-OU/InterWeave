// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster carries an add form's Create, its leaving and the settle
//! of pending-add records (`design/2026-11-04-identities.md` §6.2;
//! ADR-0061 decision 7; architect-cto's rulings of 2026-11-27): over the
//! fake network for the sessions, an admin binding whose endpoint list,
//! add, remove, seed and advertise calls are scripted beside the fake's
//! own, a real store and a real `endpoint-keys/` under a private
//! directory.
//!
//! What this does NOT prove: the daemon's add and remove (the scripted
//! port answers as the contract says; `crates/transport/composition`
//! proves the daemon's), a window, the desktop's facade thread.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
//! or generated into a temporary directory).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use interweave_human_app_core::{
    AddAct, AddFactory, AddTold, CardSaved, Command, ParkedForm, Roster, RosterConfig, Update,
};
use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{HumanStore, PENDING_ADD_CAP, StoreOptions};
use interweave_human_transport_client::{ADD_WAIT_MS, AddOutcome};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, DataCapability, DataSessionBinding,
    DataSessionPort as _, EndpointAddChange, EndpointAdminView, EndpointRemoveChange,
    EndpointSource, Generation, LocalAdminPort, SessionRequest, TrustAdminView, TrustChange,
    TrustSeed,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode, FakeSession};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    DirectDestination, EndpointId, MediaType, MessageId, Payload, TransportError, TransportIdentity,
};

const WALL: u64 = 1_786_600_000_000;

fn wall() -> u64 {
    WALL
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn node() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

/// One thing asked of the runtime, in the order asked.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// An admin connection opened, holding these.
    Opened(BTreeSet<AdminCapability>),
    /// `admin.endpoints.list` asked.
    Listed,
    /// `admin.endpoints.add` asked with this alias and these kinds.
    Added { alias: String, kinds: Vec<String> },
    /// `admin.endpoints.remove` asked.
    Removed(EndpointId),
    /// `admin.trust.seed` asked.
    Seeded(EndpointId),
    /// An endpoint's `advertise` set.
    Advertised(EndpointId, bool),
    /// A session open naming this endpoint.
    Open(EndpointId),
    /// `admin.status` asked.
    Status,
}

/// How the next call of a kind is answered.
#[derive(Debug, Clone)]
enum Reply<T> {
    Now(T),
    /// Never answered.
    Holds,
}

#[derive(Default)]
struct Script {
    steps: Vec<Step>,
    /// What a list answers.
    listed: Vec<EndpointAdminView>,
    /// The next adds' answers; once empty, `Added`.
    adds: VecDeque<Reply<Result<EndpointAddChange, TransportError>>>,
    /// The next seeds' answers; once empty, `seeded`.
    seeds: VecDeque<Reply<Result<TrustSeed, TransportError>>>,
    /// `admin.status` is taken and never answered: the daemon stopped.
    status_holds: bool,
    /// An add answers only once this is set, however often it is polled
    /// before: an add that ends later than the step that started it.
    adds_wait_for: Option<Arc<std::sync::atomic::AtomicBool>>,
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Script>>);

impl Log {
    fn with<T>(&self, f: impl FnOnce(&mut Script) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn steps(&self) -> Vec<Step> {
        self.with(|s| s.steps.clone())
    }

    fn push(&self, step: Step) {
        self.with(|s| s.steps.push(step));
    }

    fn count(&self, f: impl Fn(&Step) -> bool) -> usize {
        self.steps().iter().filter(|s| f(s)).count()
    }
}

async fn answer<T>(reply: Reply<T>) -> T {
    match reply {
        Reply::Now(answer) => answer,
        Reply::Holds => std::future::pending().await,
    }
}

/// The fake's data sessions, each open logged.
#[derive(Clone)]
struct Data {
    node: FakeNode,
    log: Log,
}

impl DataSessionBinding for Data {
    type Session = FakeSession;

    async fn open(&self, request: SessionRequest) -> Result<FakeSession, TransportError> {
        if let Some(endpoint) = request.endpoint() {
            self.log.push(Step::Open(endpoint.clone()));
        }
        self.node.open(request).await
    }
}

/// The fake's admin connections, with the endpoint list, add, remove,
/// seed and advertise answered as scripted.
#[derive(Clone)]
struct Admins {
    node: FakeNode,
    log: Log,
}

struct Port {
    inner: <FakeNode as AdminBinding>::Admin,
    log: Log,
}

impl AdminBinding for Admins {
    type Admin = Port;

    async fn admin(&self, capabilities: BTreeSet<AdminCapability>) -> Result<Port, TransportError> {
        self.log.push(Step::Opened(capabilities.clone()));
        Ok(Port {
            inner: self.node.admin(capabilities).await?,
            log: self.log.clone(),
        })
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        let holds = self.log.with(|s| {
            s.steps.push(Step::Status);
            s.status_holds
        });
        if holds {
            std::future::pending::<()>().await;
        }
        self.inner.status().await
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        std::future::ready(self.log.with(|s| {
            s.steps.push(Step::Listed);
            Ok(s.listed.clone())
        }))
    }
    async fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> Result<EndpointAddChange, TransportError> {
        let id = interweave_profile_config::endpoint_key::parse_key_file_name(&key)
            .expect("a key file's name");
        let reply = self.log.with(|s| {
            s.steps.push(Step::Added {
                alias,
                kinds: allowed_client_kinds,
            });
            s.adds
                .pop_front()
                .unwrap_or(Reply::Now(Ok(EndpointAddChange::Added(id))))
        });
        if let Some(open) = self.log.with(|s| s.adds_wait_for.clone()) {
            while !open.load(std::sync::atomic::Ordering::SeqCst) {
                tokio::task::yield_now().await;
            }
        }
        answer(reply).await
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        self.log.push(Step::Removed(endpoint));
        std::future::ready(Ok(EndpointRemoveChange::Removed {
            revoked_epoch: None,
        }))
    }
    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.log.push(Step::Advertised(endpoint, advertise));
        std::future::ready(Ok(()))
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        let reply = self.log.with(|s| {
            s.steps.push(Step::Seeded(endpoint));
            s.seeds
                .pop_front()
                .unwrap_or(Reply::Now(Ok(TrustSeed::Seeded)))
        });
        answer(reply).await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.inner.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        self.inner.set_endpoint_enabled(endpoint, enabled).await
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        self.inner.set_default_endpoint(endpoint).await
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

/// One test's device: the node, the log, a private profile directory.
struct Device {
    node: FakeNode,
    peer: FakeNode,
    log: Log,
    _dir: tempfile::TempDir,
    paths: ProfilePaths,
    /// A handle of the roster's store open, read past the roster.
    rows: Option<HumanStore>,
}

impl Device {
    fn new() -> Self {
        let (node, peer) = FakeNetwork::pair(node(), node());
        let dir = common::private_tempdir();
        let paths = ProfilePaths::resolve_embedded(
            "default",
            interweave_profile_config::TrustBoundary::new(dir.path()).expect("a boundary"),
        )
        .expect("paths");
        Self {
            node,
            peer,
            log: Log::default(),
            _dir: dir,
            paths,
            rows: None,
        }
    }

    /// Every id the pending-add record names now.
    fn records(&self) -> Vec<EndpointId> {
        self.rows
            .as_ref()
            .expect("a roster built")
            .pending_adds()
            .expect("the record reads")
    }

    /// An identity's own card, as the store holds it now.
    fn card(
        &self,
        endpoint: &EndpointId,
    ) -> Result<Option<interweave_human_store::OwnCard>, interweave_human_store::StoreError> {
        self.rows
            .as_ref()
            .expect("a roster built")
            .own_card(endpoint)
    }

    fn data(&self) -> Data {
        Data {
            node: self.node.clone(),
            log: self.log.clone(),
        }
    }

    fn admins(&self) -> Admins {
        Admins {
            node: self.node.clone(),
            log: self.log.clone(),
        }
    }

    /// The roster over `store`, the identities in `others` besides the
    /// first, able to hold an identity made while it runs.
    fn roster(&mut self, store: HumanStore, others: Vec<EndpointId>) -> Roster<Data, Admins> {
        self.rows = Some(store.handle_speaking_as(human()));
        let (data, admins) = (self.data(), self.admins());
        let mut endpoints = vec![human()];
        endpoints.extend(others.iter().cloned());
        let (d, a) = (data.clone(), admins.clone());
        Roster::new(
            RosterConfig {
                client_kind: "human-client".to_owned(),
                endpoints,
                channels: Vec::new(),
                max_payload_bytes: 49_152,
                others,
                default: None,
                aliases: BTreeMap::new(),
            },
            store,
            move |_| (d.clone(), a.clone()),
            wall,
            0,
        )
        .expect("a roster")
        .adding(AddFactory {
            bindings: Box::new(move |_| (data.clone(), admins.clone())),
            admin: Arc::new(self.admins()),
            paths: self.paths.clone(),
            cipher: Arc::new(FilesystemCustody),
        })
    }

    fn script(&self, f: impl FnOnce(&mut Script)) {
        self.log.with(f);
    }

    fn key_file(&self, endpoint: &EndpointId) -> bool {
        identity_key::key_path(&self.paths, endpoint).exists()
    }

    /// A key sealed in `endpoint-keys/` and a record naming it, as a
    /// form whose add ended unknown left them.
    fn left_by_a_form(&self, store: &mut HumanStore) -> EndpointId {
        let id = identity_key::create(&self.paths, &FilesystemCustody)
            .expect("a key")
            .endpoint()
            .clone();
        store.add_pending_add(&id).expect("a record");
        id
    }
}

fn memory() -> HumanStore {
    HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store")
}

fn view(endpoint: &EndpointId, alias: &str) -> EndpointAdminView {
    EndpointAdminView {
        endpoint: endpoint.clone(),
        enabled: true,
        default: false,
        persisted: true,
        lease: None,
        alias: Some(alias.to_owned()),
        source: EndpointSource::Added,
        advertise: false,
    }
}

fn create(name: &str) -> AddAct {
    AddAct::Create {
        name: name.to_owned(),
        surname: Some("Rossi".to_owned()),
        photo: None,
    }
}

/// The roster's first turns, done: the first identity open, and the
/// settle at the first turn over.
async fn started(roster: &mut Roster<Data, Admins>) {
    for now in 0..3 {
        roster.turn(now).await;
    }
}

/// An add form opened and Create offered, the seed answered at once.
fn offered(roster: &mut Roster<Data, Admins>, now: u64) {
    roster.add(AddAct::Opened, now);
    assert_eq!(
        roster.take_add_told(),
        [AddTold::WaitsSeed, AddTold::Offered],
        "asked and answered at once"
    );
    roster.add(AddAct::Opened, now);
    assert_eq!(roster.take_add_told(), [AddTold::Offered], "seeded now");
}

fn created(told: &[AddTold]) -> (EndpointId, Option<String>, Option<CardSaved>) {
    told.iter()
        .find_map(|t| match t {
            AddTold::Ended {
                outcome: AddOutcome::Created { endpoint, alias },
                card,
            } => Some((endpoint.clone(), alias.clone(), *card)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("created: {told:?}"))
}

/// Create is the gated control, not the form: the form opens in a run
/// where no seed answered, asks for the seed itself on an `admin.trust`
/// connection of its own, and Create is not offered meanwhile -- a Create
/// then makes nothing, writes no record and sends no add. The ask
/// unanswered for the wait ends not offered; opening the form again asks
/// once more, and once that answers Create is offered, the run's flag
/// set, and a Create runs. Mutations: `AddAct::Create` carried out
/// without the gate -- an add is sent before the seed answered; the open
/// telling `Offered` whatever the seed -- the first told is wrong.
#[tokio::test]
async fn add_is_offered_only_once_the_first_seed_answered() {
    let mut device = Device::new();
    device.script(|s| s.seeds.push_back(Reply::Holds));
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    assert!(!roster.first_seeded(), "the premise: no seed answered yet");

    roster.add(AddAct::Opened, 10);
    assert_eq!(roster.take_add_told(), [AddTold::WaitsSeed]);
    assert_eq!(
        device
            .log
            .count(|s| matches!(s, Step::Seeded(e) if e == &human())),
        1,
        "{:?}",
        device.log.steps()
    );
    roster.add(create("Anna"), 11);
    assert_eq!(roster.take_add_told(), [AddTold::CreateWaitsSeed]);
    roster.turn(10 + ADD_WAIT_MS - 1).await;
    assert!(roster.take_add_told().is_empty(), "still waited for");
    assert_eq!(device.log.count(|s| matches!(s, Step::Added { .. })), 0);
    assert!(device.records().is_empty(), "no record written");

    roster.turn(10 + ADD_WAIT_MS).await;
    assert_eq!(roster.take_add_told(), [AddTold::NoSeed]);
    roster.add(create("Anna"), 10 + ADD_WAIT_MS);
    assert_eq!(roster.take_add_told(), [AddTold::CreateNoSeed]);
    assert_eq!(device.log.count(|s| matches!(s, Step::Added { .. })), 0);

    // Opened again: asked once more, answered this time.
    let now = 20 + ADD_WAIT_MS;
    roster.add(AddAct::Opened, now);
    assert_eq!(
        roster.take_add_told(),
        [AddTold::WaitsSeed, AddTold::Offered]
    );
    assert!(roster.first_seeded(), "the run's flag");
    roster.add(create("Anna"), now);
    let (endpoint, _, _) = created(&roster.take_add_told());
    assert!(roster.held().any(|e| e == &endpoint));
}

/// F25's second case at the engine (identities §6.2, "Create waits for
/// the first identity's seed"): after the form's own ask ended `NoSeed`,
/// a trust act of the first identity answers the seed on its own
/// connection, and the next poll tells `Offered`, once -- later polls
/// tell nothing more -- with no second ask of the form's; a Create then
/// runs. Mutation: the check for a seed answered elsewhere removed --
/// nothing is told after the trust act.
#[tokio::test]
async fn a_seed_answered_on_another_connection_offers_create_on_the_open_form() {
    let mut device = Device::new();
    device.script(|s| s.seeds.push_back(Reply::Holds));
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    roster.add(AddAct::Opened, 10);
    assert_eq!(roster.take_add_told(), [AddTold::WaitsSeed]);
    roster.turn(10 + ADD_WAIT_MS).await;
    assert_eq!(roster.take_add_told(), [AddTold::NoSeed]);
    assert!(!roster.first_seeded(), "the premise: nothing answered yet");

    let now = 20 + ADD_WAIT_MS;
    roster
        .execute(&human(), Command::ReadTrust, now)
        .await
        .expect("held");
    assert!(
        roster.first_seeded(),
        "answered on the trust act's connection"
    );
    let seeds = device.log.count(|s| matches!(s, Step::Seeded(_)));
    roster.turn(now + 1).await;
    assert_eq!(roster.take_add_told(), [AddTold::Offered]);
    roster.turn(now + 2).await;
    assert!(roster.take_add_told().is_empty(), "told once");
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Seeded(_))),
        seeds,
        "the form asked nothing more"
    );
    roster.add(create("Anna"), now + 3);
    let (endpoint, _, _) = created(&roster.take_add_told());
    assert!(roster.held().any(|e| e == &endpoint));
}

/// A Create the daemon answers `added` deletes the record, writes the new
/// identity's card -- name, surname -- holds it at once and leaves the
/// front as it was; the add sent the alias the name makes and the
/// client's kind, and the new identity is asserted unadvertised before
/// its lease. Mutations: the card not written -- the card reads none;
/// `hold_added` not called -- not held; the front set to it -- the front
/// changes.
#[tokio::test]
async fn a_create_that_lands_deletes_the_record_holds_the_identity_and_writes_its_card() {
    let mut device = Device::new();
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let told = roster.take_add_told();
    let (endpoint, alias, card) = created(&told);
    assert_eq!(alias.as_deref(), Some("anna"));
    assert_eq!(card, Some(CardSaved::Saved));
    assert!(told.contains(&AddTold::Held(endpoint.clone())), "{told:?}");
    assert!(device.log.steps().contains(&Step::Added {
        alias: "anna".to_owned(),
        kinds: vec!["human-client".to_owned()],
    }));
    assert!(device.records().is_empty(), "the record is deleted");
    assert!(device.key_file(&endpoint), "its key is kept");
    let card = device
        .card(&endpoint)
        .expect("the card reads")
        .expect("a card");
    assert_eq!(
        (card.name.as_str(), card.surname.as_deref()),
        ("Anna", Some("Rossi"))
    );
    // The name is the person's, typed in the form: no "No name yet"
    // (contact-cards §5.7.6). Mutation (as run): the roster's `ended`
    // writing `person_saved: false` -- the card reads unsaved.
    assert!(card.person_saved, "the form's name is saved");
    assert_eq!(roster.front(), &human(), "the front does not change");
    let more = roster.take_held_more();
    assert_eq!(more.len(), 1);
    assert_eq!(more[0].0, endpoint);

    let before = device.log.steps().len();
    for now in 6..9 {
        roster.turn(now).await;
    }
    let steps = device.log.steps()[before..].to_vec();
    let asserted = steps
        .iter()
        .position(|s| s == &Step::Advertised(endpoint.clone(), false))
        .expect("asserted unadvertised");
    let opened = steps
        .iter()
        .position(|s| s == &Step::Open(endpoint.clone()))
        .expect("leased");
    assert!(asserted < opened, "{steps:?}");
    assert_eq!(roster.front(), &human());
}

/// While a record names the id -- its add not answered -- nothing is
/// written under it and nothing leases it: no card, no session, not held,
/// however many turns run. A Create while one runs does not start and is
/// told so. Mutations: the card written as the Create starts -- a card
/// stands under the id; a Create that does not start telling nothing --
/// no `NotStarted`.
#[tokio::test]
async fn while_a_record_names_the_id_nothing_is_written_under_it() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Holds));
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    assert!(roster.take_add_told().is_empty(), "the add is waited for");
    roster.add(create("Anna"), 5);
    assert_eq!(roster.take_add_told(), [AddTold::NotStarted], "one runs");
    let records = device.records();
    assert_eq!(records.len(), 1, "the record names the form's key");
    let id = records[0].clone();
    for now in 6..12 {
        roster.turn(now).await;
    }
    assert_eq!(device.card(&id).expect("the card reads"), None);
    assert!(!device.log.steps().contains(&Step::Open(id.clone())));
    assert!(!roster.held().any(|e| e == &id));
    assert!(roster.take_held_more().is_empty());
}

/// A card that cannot be written still ends Created: the identity is
/// held, its record deleted, and the card is marked not saved. The store
/// refuses every write to the own cards through a trigger laid by a
/// second connection. Mutation: a failed card write ending the Create as
/// failed -- no Created is told.
#[tokio::test]
async fn a_card_that_cannot_be_written_still_ends_created_with_the_card_not_saved() {
    let mut device = Device::new();
    let dir = common::private_tempdir();
    let path = dir.path().join("human.sqlite3");
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("a store");
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch(
            "CREATE TRIGGER no_card BEFORE INSERT ON own_cards
                 BEGIN SELECT RAISE(ABORT, 'refused'); END;
             CREATE TRIGGER no_card_change BEFORE UPDATE ON own_cards
                 BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .expect("the triggers");
    let mut roster = device.roster(store, Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let told = roster.take_add_told();
    let (endpoint, _, card) = created(&told);
    assert_eq!(card, Some(CardSaved::NotSaved));
    assert!(told.contains(&AddTold::Held(endpoint.clone())), "{told:?}");
    assert_eq!(device.card(&endpoint).expect("the card reads"), None);
    assert!(device.records().is_empty());
}

/// A Create the daemon does not answer holds no other identity's turn:
/// while its add is waited for, the first identity's session takes a
/// message and commits it unread. Run on a thread of its own and waited
/// for with `recv_timeout`, so a Create that blocks the turn fails here
/// instead of hanging the suite. Mutation: the roster polling the form
/// until it ends -- the turn never returns.
#[test]
fn a_create_never_holds_another_identitys_turn() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let mut device = Device::new();
            device.script(|s| s.adds.push_back(Reply::Holds));
            let store = memory();
            let rows = store.handle_speaking_as(human());
            let mut roster = device.roster(store, Vec::new());
            started(&mut roster).await;
            offered(&mut roster, 5);
            roster.add(create("Anna"), 5);
            let from = device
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
            let id = format!("{:032x}", 7);
            from.send_direct(
                DirectDestination {
                    peer: device.node.peer().clone(),
                    endpoint: Some(human()),
                },
                MessageId::from_bytes([7; 16]),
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
            let mut unread = 0;
            for now in 6..40 {
                let routed = roster.turn(now).await;
                assert!(
                    routed
                        .iter()
                        .all(|(_, u)| u.iter().all(|u| !matches!(u, Update::Failed { .. }))),
                    "{routed:?}"
                );
                unread = rows
                    .unread_counts()
                    .expect("counts")
                    .iter()
                    .map(|c| c.unread)
                    .sum::<u64>();
                if unread > 0 {
                    break;
                }
            }
            assert_eq!(unread, 1, "the first identity drained its message");
            assert!(
                roster.take_add_told().is_empty(),
                "the add still waited for"
            );
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the turns ran while the add was waited for");
}

/// A daemon that stops answering holds no add past its own bound: with
/// the first identity's status read taken and never answered, and the
/// add taken and never answered too, the add is told `Unknown` at the
/// first turn at or past `ADD_WAIT_MS` from its Create, not later. Every
/// wait the turn could make on the daemon is held across turns and
/// polled, never awaited, so no turn waits for one; the worst case is
/// that bound plus the step between two turns. Run on a thread of its
/// own and waited for with `recv_timeout`. Mutation: the status read
/// awaited inside the turn (`TransportClient::tick_connectivity`) -- the
/// turn never returns.
#[test]
fn a_status_read_never_answered_holds_no_add_past_its_bound() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async {
            let mut device = Device::new();
            let mut roster = device.roster(memory(), Vec::new());
            started(&mut roster).await;
            device.script(|s| {
                s.status_holds = true;
                s.adds.push_back(Reply::Holds);
            });
            let asked = device.log.count(|s| *s == Step::Status);
            offered(&mut roster, 5);
            roster.add(create("Anna"), 5);
            let ended = |told: &[AddTold]| told.iter().any(|t| matches!(t, AddTold::Ended { .. }));
            let first = roster.take_add_told();
            assert!(!ended(&first), "the add waited for: {first:?}");
            let mut now = 6;
            let told = loop {
                roster.turn(now).await;
                let told = roster.take_add_told();
                if ended(&told) {
                    break told;
                }
                assert!(now < 5 + ADD_WAIT_MS, "told by its bound: {now}");
                now += 1_000;
            };
            assert!(now >= 5 + ADD_WAIT_MS, "not before its bound: {now}");
            assert!(
                told.contains(&AddTold::Ended {
                    outcome: AddOutcome::Unknown,
                    card: None
                }),
                "{told:?}"
            );
            assert!(
                device.log.count(|s| *s == Step::Status) > asked,
                "the premise: a status read was asked of the stopped daemon"
            );
        });
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("the turns ran while the status read was waited for");
}

/// The settle runs at the first turn, at the list's opening and at a
/// write refused at the bound, and at no other turn: a record left by an
/// earlier run, unlisted, is discarded at the first turn; one planted
/// later stays through idle turns and is discarded when the list opens;
/// with the record full, a Create settles the others and writes once
/// more. Mutations: the first turn's settle not owed -- the earlier run's
/// record stays; the list's opening not a moment -- the planted one
/// stays.
#[tokio::test]
async fn the_settle_runs_at_the_first_turn_at_the_lists_opening_and_at_the_bound() {
    let mut device = Device::new();
    let mut store = memory();
    let earlier = device.left_by_a_form(&mut store);
    let mut rows = store.handle_speaking_as(human());
    let mut roster = device.roster(store, Vec::new());
    roster.turn(0).await;
    assert!(
        device.log.steps().contains(&Step::Removed(earlier.clone())),
        "{:?}",
        device.log.steps()
    );
    assert!(device.records().is_empty());
    assert!(!device.key_file(&earlier), "its key path emptied");

    let later = device.left_by_a_form(&mut rows);
    for now in 1..6 {
        roster.turn(now).await;
    }
    assert_eq!(
        device.records(),
        std::slice::from_ref(&later),
        "no moment yet"
    );
    roster.add(AddAct::ListOpened, 6);
    roster.turn(7).await;
    assert!(device.log.steps().contains(&Step::Removed(later.clone())));
    assert!(device.records().is_empty());

    let full: Vec<EndpointId> = (0..PENDING_ADD_CAP)
        .map(|_| device.left_by_a_form(&mut rows))
        .collect();
    offered(&mut roster, 8);
    roster.add(create("Anna"), 8);
    let (endpoint, _, _) = created(&roster.take_add_told());
    for id in &full {
        assert!(device.log.steps().contains(&Step::Removed(id.clone())));
    }
    assert!(device.records().is_empty(), "settled and made");
    assert!(roster.held().any(|e| e == &endpoint));
}

/// An identity a settle at the first turn finds -- a record whose id is
/// listed with its key file there, which the profile's list names
/// besides the first -- is not held at construction and is held at the
/// settle, with no restart: told held, its record deleted, handed to the
/// root, then asserted and leased. Mutation: a `Settled::Identity` not
/// held -- it is not told.
#[tokio::test]
async fn an_identity_the_start_settle_finds_is_held_without_a_restart() {
    let mut device = Device::new();
    let mut store = memory();
    let found = device.left_by_a_form(&mut store);
    device.script(|s| s.listed = vec![view(&found, "found")]);
    let mut roster = device.roster(store, vec![found.clone()]);
    assert!(!roster.held().any(|e| e == &found), "a record names it");
    roster.turn(0).await;
    assert_eq!(roster.take_add_told(), [AddTold::Held(found.clone())]);
    assert!(device.records().is_empty());
    assert!(device.key_file(&found));
    assert_eq!(roster.take_held_more().len(), 1);
    for now in 1..4 {
        roster.turn(now).await;
    }
    let steps = device.log.steps();
    assert!(steps.contains(&Step::Advertised(found.clone(), false)));
    assert!(steps.contains(&Step::Open(found.clone())), "{steps:?}");
    assert_eq!(roster.front(), &human());
}

/// A form's closing settles its own record, with one identity held:
/// the add ended unknown, so the form keeps its key and record while it
/// is open -- a settle at the list's opening leaves that record alone --
/// and its leaving is a settle moment that covers it: listed nowhere, it
/// is discarded, key path first and the remove after. Mutations: the
/// leaving owing no settle -- the record stays; the list's settle taking
/// the open form's record -- it is removed while the form is open.
#[tokio::test]
async fn a_forms_closing_settles_its_own_record_with_one_identity_held() {
    let mut device = Device::new();
    device.script(|s| {
        s.adds.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    assert_eq!(roster.held().len(), 1);
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let told = roster.take_add_told();
    assert!(
        told.contains(&AddTold::Ended {
            outcome: AddOutcome::Unknown,
            card: None
        }),
        "{told:?}"
    );
    let records = device.records();
    assert_eq!(records.len(), 1);
    let own = records[0].clone();
    assert!(device.key_file(&own), "kept while the form is open");

    roster.add(AddAct::ListOpened, 6);
    roster.turn(7).await;
    assert!(!device.log.steps().contains(&Step::Removed(own.clone())));
    assert_eq!(
        device.records(),
        std::slice::from_ref(&own),
        "the open form's"
    );

    roster.add(AddAct::Left, 8);
    roster.turn(9).await;
    assert!(device.records().is_empty(), "settled at the closing");
    assert!(!device.key_file(&own), "discarded");
    assert!(device.log.steps().contains(&Step::Removed(own.clone())));
    assert_eq!(roster.held().len(), 1, "nothing held");
}

/// An identity whose hold is refused after its record is deleted is told
/// [`AddTold::NotHeld`] and held at a later poll, with no restart. The
/// record is put behind a view by a second connection, so that every
/// read of it fails once a delete ran, until the test clears that: the
/// Create's delete then fails the hold's read of the record. Mutations:
/// the refusal told nothing -- no `NotHeld`; the hold not tried again --
/// never held.
#[tokio::test]
async fn an_identity_whose_hold_is_refused_is_told_and_held_at_a_later_poll() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let dir = common::private_tempdir();
    let path = dir.path().join("human.sqlite3");
    let store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("a store");
    let mut roster = device.roster(store, Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let told = roster.take_add_told();
    assert!(
        told.contains(&AddTold::Ended {
            outcome: AddOutcome::Unknown,
            card: None
        }),
        "{told:?}"
    );
    let records = device.records();
    assert_eq!(records.len(), 1);
    let id = records[0].clone();

    // abs() of i64::MIN is an error, so the view fails every read while
    // `fail_reads` holds a row, rows or none (the second SELECT runs once
    // and yields nothing); the record's delete writes one.
    let second = rusqlite::Connection::open(&path).expect("a second connection");
    second
        .execute_batch(
            "CREATE TABLE fail_reads (n INTEGER);
             ALTER TABLE pending_adds RENAME TO pending_adds_rows;
             CREATE VIEW pending_adds AS
                 SELECT rowid AS rowid, endpoint_id FROM pending_adds_rows
                 UNION ALL SELECT 0, NULL
                 WHERE abs(-9223372036854775807 - (SELECT COUNT(*) FROM fail_reads)) < 0;
             CREATE TRIGGER pending_adds_delete INSTEAD OF DELETE ON pending_adds
                 BEGIN
                     DELETE FROM pending_adds_rows WHERE endpoint_id = OLD.endpoint_id;
                     INSERT INTO fail_reads VALUES (1);
                 END;",
        )
        .expect("the view");
    assert_eq!(
        device.records(),
        std::slice::from_ref(&id),
        "reads until a delete"
    );

    device.script(|s| s.listed = vec![view(&id, "anna")]);
    roster.add(create("Anna"), 6);
    let told = roster.take_add_told();
    let (endpoint, _, _) = created(&told);
    assert_eq!(endpoint, id);
    assert!(told.contains(&AddTold::NotHeld(id.clone())), "{told:?}");
    assert!(!told.contains(&AddTold::Held(id.clone())), "{told:?}");
    assert!(!roster.held().any(|e| e == &id), "not held yet");
    roster.turn(7).await;
    assert!(
        roster.take_add_told().is_empty(),
        "still refused, told once"
    );
    assert!(!roster.held().any(|e| e == &id));

    second
        .execute("DELETE FROM fail_reads", [])
        .expect("reads again");
    roster.turn(8).await;
    assert_eq!(roster.take_add_told(), [AddTold::Held(id.clone())]);
    assert!(roster.held().any(|e| e == &id), "held with no restart");
    assert_eq!(roster.take_held_more().len(), 1);
}

/// Done closes the form (identities §6.2; contact cards §5.2, "A way of
/// leaving"): a Create that ends Created leaves no form open, so a
/// Create then is told not started; the next opening makes a new form,
/// whose Create makes a second key and tells a second outcome; and the
/// closing is a settle moment, so a record planted after Done is settled
/// at the next turn. Mutations: the form not cleared at Created -- the
/// second Create is told not started and nothing is made; the closing
/// owing no settle -- the planted record stays.
#[tokio::test]
async fn done_closes_the_form_and_the_next_opens_a_new_one() {
    let mut device = Device::new();
    let store = memory();
    let mut rows = store.handle_speaking_as(human());
    let mut roster = device.roster(store, Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let (first, _, _) = created(&roster.take_add_told());

    let planted = device.left_by_a_form(&mut rows);
    roster.turn(6).await;
    assert!(
        device.log.steps().contains(&Step::Removed(planted.clone())),
        "settled at Done's closing: {:?}",
        device.log.steps()
    );
    assert!(device.records().is_empty());

    roster.add(create("Bruno"), 7);
    assert_eq!(
        roster.take_add_told(),
        [AddTold::NotStarted],
        "no form open"
    );

    roster.add(AddAct::Opened, 8);
    assert_eq!(roster.take_add_told(), [AddTold::Offered]);
    roster.add(create("Bruno"), 8);
    let told = roster.take_add_told();
    let (second, alias, _) = created(&told);
    assert_ne!(second, first, "a key of its own");
    assert_eq!(alias.as_deref(), Some("bruno"));
    assert!(told.contains(&AddTold::Held(second.clone())), "{told:?}");
    assert!(device.key_file(&first) && device.key_file(&second));
    assert_eq!(device.log.count(|s| matches!(s, Step::Added { .. })), 2);
    assert_eq!(roster.held().len(), 3);
}

/// A PNG of `w` × `h`, as a person's file might hold one.
fn png(w: u32, h: u32) -> Vec<u8> {
    let image = image::RgbImage::from_fn(w, h, |x, y| {
        image::Rgb([
            u8::try_from(x % 256).unwrap_or(0),
            u8::try_from(y % 256).unwrap_or(0),
            90,
        ])
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(image)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("a PNG");
    out
}

/// Turns until the form's photo is told, every update they routed kept.
async fn photo_told(roster: &mut Roster<Data, Admins>, from: u64) -> (Vec<AddTold>, Vec<Update>) {
    let mut routed = Vec::new();
    for now in from..from + 500 {
        for (_, updates) in roster.turn(now).await {
            routed.extend(updates);
        }
        let told = roster.take_add_told();
        if told
            .iter()
            .any(|t| matches!(t, AddTold::PhotoPrepared { .. }))
        {
            return (told, routed);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the photo was never told");
}

/// The add form's photo is the roster's to prepare, for no identity
/// (identities §6.2; cards §5.2's photo rules): told by its number with
/// the re-encoded bytes and their decoded square, while no update reaches
/// any held identity -- no own photo prepared -- and the first identity's
/// own card is as it was. A Create then carries those bytes, and they are
/// the new identity's card's photo. Mutations: the photo written to the
/// first identity's own card; the photo told to the front as its own
/// photo's update.
#[tokio::test]
async fn a_forms_photo_is_prepared_and_touches_no_identitys_card() {
    let mut device = Device::new();
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    let before = device.card(&human()).expect("the card reads");
    roster.add(
        AddAct::PreparePhoto {
            chosen: png(40, 30),
            seq: 7,
        },
        5,
    );
    let (told, routed) = photo_told(&mut roster, 6).await;
    let photo = match told.as_slice() {
        [
            AddTold::PhotoPrepared {
                seq: 7,
                photo: Some(photo),
            },
        ] => photo.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!((photo.shown.width, photo.shown.height), (30, 30), "square");
    assert_eq!(&photo.bytes[..2], &[0xFF, 0xD8], "re-encoded as JPEG");
    assert!(
        !routed
            .iter()
            .any(|u| matches!(u, Update::OwnPhotoPrepared { .. })),
        "{routed:?}"
    );
    assert_eq!(device.card(&human()).expect("the card reads"), before);

    offered(&mut roster, 2_000);
    roster.add(
        AddAct::Create {
            name: "Anna".to_owned(),
            surname: None,
            photo: Some(photo.bytes.clone()),
        },
        2_000,
    );
    let (endpoint, _, card) = created(&roster.take_add_told());
    assert_eq!(card, Some(CardSaved::Saved));
    let card = device
        .card(&endpoint)
        .expect("the card reads")
        .expect("a card");
    assert_eq!(card.photo, Some(photo.bytes));
    assert_eq!(device.card(&human()).expect("the card reads"), before);
}

/// A roster made again over the same profile takes over the form the one
/// before it parked (identities §6.2, "When the network service stops or
/// starts under the form"): the record of a form whose add ended unknown
/// is the open form's, so the start settle skips it; no seed is asked,
/// since the key was made after one answered; and a Create sends the same
/// key, so the record's id becomes the one identity. Mutations run, each
/// failing it: `Roster::adopt_form` not taking the form -- the settle at
/// the first turn removes the record; `adopt_form` not answering the
/// seed -- the Create is told `CreateWaitsSeed`/`CreateNoSeed`, not created;
/// `Roster::park_form` returning `None` -- the first expect fails.
#[tokio::test]
async fn a_parked_form_is_adopted_and_its_record_skipped_by_the_start_settle() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    assert_eq!(parked.endpoint(), Some(&own));
    drop(first);
    let seeds = device.log.count(|s| matches!(s, Step::Seeded(_)));

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    started(&mut second).await;
    assert!(
        !device.log.steps().contains(&Step::Removed(own.clone())),
        "the settle at the start left the open form's record"
    );
    assert_eq!(device.records(), std::slice::from_ref(&own));
    assert!(device.key_file(&own));

    second.add(create("Anna"), 3_000);
    let told = second.take_add_told();
    let (endpoint, _, _) = created(&told);
    assert_eq!(endpoint, own, "the same key: one identity");
    assert!(device.records().is_empty(), "the record is deleted at Done");
    assert_eq!(second.held().len(), 2);
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Seeded(_))),
        seeds,
        "no seed asked: {:?}",
        device.log.steps()
    );
}

/// A parked form whose key file is gone is not adopted: no form holds a
/// key it does not have, a Create is told not started, and the record is
/// the settle's. A form with no key and no photo parks nothing.
/// Mutation: `adopt_form` taking the form whatever the key -- the Create
/// is not told `NotStarted`.
#[tokio::test]
async fn a_parked_form_whose_key_is_gone_is_not_adopted() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    assert!(first.park_form().is_none(), "no key and no photo");
    first.add(AddAct::Opened, 6);
    first.take_add_told();
    first.add(create("Anna"), 6);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    drop(first);
    std::fs::remove_file(identity_key::key_path(&device.paths, &own)).expect("the file goes");

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    second.add(create("Anna"), 10);
    assert_eq!(second.take_add_told(), [AddTold::NotStarted]);
}

/// The photo preparation under way belongs to the form the view shows,
/// not to its key: a parked form whose key file is gone is not adopted
/// as a keyed form, and its photo is still adopted, told by its number
/// (the view's form stays "preparing" until it is). Mutation: `adopt_form`
/// returning before it takes the photo, as it did when the key could not
/// be read -- the wait for `PhotoPrepared` ends at its
/// `the photo was never told` panic. The `photo_choice` assert reads the
/// first roster's park, before `adopt_form` runs, so only a mutated
/// `park_form` trips it.
///
/// `add` polls the photo before it returns, so a photo that finished
/// while a loaded host held the caller back is told there and nothing is
/// left to park: the photo is then chosen again, at most five times, and
/// what is parked is asserted to be the photo itself.
#[tokio::test]
async fn a_parked_photo_goes_on_whatever_became_of_the_key() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let mut seq = 9;
    loop {
        first.add(
            AddAct::PreparePhoto {
                chosen: png(40, 30),
                seq,
            },
            6,
        );
        let told = first.take_add_told();
        if !told
            .iter()
            .any(|t| matches!(t, AddTold::PhotoPrepared { seq: s, .. } if *s == seq))
        {
            break;
        }
        assert!(seq < 13, "the photo finished inside add five times running");
        seq += 1;
    }
    let parked = first.park_form().expect("a keyed form parks");
    assert_eq!(parked.photo_choice(), Some(seq), "the photo itself parks");
    drop(first);
    std::fs::remove_file(identity_key::key_path(&device.paths, &own)).expect("the file goes");

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    let (told, _) = photo_told(&mut second, 10).await;
    assert!(
        matches!(
            told.as_slice(),
            [AddTold::PhotoPrepared {
                seq: s,
                photo: Some(_)
            }] if *s == seq
        ),
        "{told:?}"
    );
}

/// A start made while an older facade may still park its form
/// (`Roster::hold_form`) settles nothing and makes no form of its own:
/// the record the form protects stays, an `Opened` is deferred, and the form
/// the older facade parks late is adopted at the release, so the Create
/// that follows sends the parked key -- one identity, not two. Mutations:
/// `poll_adding` starting the settle while held -- the first assert fails
/// (`Step::Removed` logged); `add`'s `Opened` not kept while held -- the
/// `the Opened is deferred` assert fails; `release_form` not adopting -- the
/// `Offered` assert after the release fails (`WaitsSeed` is told, the
/// form being a fresh one).
#[tokio::test]
async fn a_start_held_for_an_older_facade_settles_nothing_and_adopts_its_late_form() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    drop(first);

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.hold_form();
    started(&mut second).await;
    second.add(AddAct::Opened, 10);
    second.turn(11).await;
    assert!(
        !device.log.steps().contains(&Step::Removed(own.clone())),
        "no settle while an older facade may park: {:?}",
        device.log.steps()
    );
    assert_eq!(device.records(), std::slice::from_ref(&own));
    assert_eq!(second.take_add_told(), [], "the Opened is deferred");

    second.release_form(Some(parked), 12);
    assert_eq!(second.take_add_told(), [AddTold::Offered]);
    started(&mut second).await;
    assert_eq!(
        device.records(),
        std::slice::from_ref(&own),
        "its record skipped"
    );
    second.add(create("Anna"), 3_000);
    let (endpoint, _, _) = created(&second.take_add_told());
    assert_eq!(endpoint, own, "the same key: one identity");
    assert_eq!(second.held().len(), 2);
}

/// The older facade ended with no form to park (it held none, or
/// panicked): the release gives the start back what it held -- the settle
/// runs and the deferred `Opened` makes the form. Mutation: `release_form`
/// not carrying out the deferred acts -- the told assert fails.
#[tokio::test]
async fn a_hold_released_with_no_form_settles_and_opens_the_kept_form() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    drop(first);

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.hold_form();
    started(&mut second).await;
    second.add(AddAct::Opened, 10);
    assert!(device.records().contains(&own));
    second.release_form(None, 12);
    assert_eq!(
        second.take_add_told(),
        [AddTold::WaitsSeed, AddTold::Offered]
    );
    started(&mut second).await;
    assert!(
        device.records().is_empty(),
        "the settle ran: {:?}",
        device.log.steps()
    );
}

/// A roster over the profile `device` holds, made again after another.
fn later_roster(device: &mut Device) -> Roster<Data, Admins> {
    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    device.roster(store, Vec::new())
}

/// A keyed form whose add ended unknown, parked by the roster that made it.
async fn keyed_and_parked(device: &mut Device) -> (EndpointId, ParkedForm) {
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    drop(first);
    (own, parked)
}

/// A `Left` that comes while the start waits for an older facade's form
/// leaves the form the release adopts: its record is the settle's, and no
/// form stays open that no view shows (identities §6.2: leaving is a
/// settle moment). Opened-then-Left ends as Left alone; Left-then-Opened
/// leaves the adopted form and opens a new one with a key of its own.
/// Mutations (as run): `add` not deferring a `Left` while held -- the
/// record is not removed and the Create is not told `NotStarted`;
/// `DeferredActs::push` not clearing on a `Left` -- the Opened-then-Left
/// case tells `Offered`.
#[tokio::test]
async fn a_left_during_the_hold_leaves_the_form_the_release_adopts() {
    let mut device = Device::new();
    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut second = later_roster(&mut device);
    second.hold_form();
    started(&mut second).await;
    second.add(AddAct::Left, 10);
    assert!(device.records().contains(&own), "no settle while held");
    second.release_form(Some(parked), 12);
    started(&mut second).await;
    assert!(
        device.log.steps().contains(&Step::Removed(own.clone())),
        "the left form's record settled: {:?}",
        device.log.steps()
    );
    second.add(create("Anna"), 3_000);
    assert_eq!(
        second.take_add_told(),
        [AddTold::NotStarted],
        "no form open"
    );

    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut third = later_roster(&mut device);
    third.hold_form();
    started(&mut third).await;
    third.add(AddAct::Opened, 10);
    third.add(AddAct::Left, 11);
    third.release_form(Some(parked), 12);
    assert_eq!(third.take_add_told(), [], "Opened then Left is a Left");
    started(&mut third).await;
    assert!(device.log.steps().contains(&Step::Removed(own)));

    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut fourth = later_roster(&mut device);
    fourth.hold_form();
    started(&mut fourth).await;
    fourth.add(AddAct::Left, 10);
    fourth.add(AddAct::Opened, 11);
    fourth.release_form(Some(parked), 12);
    assert_eq!(fourth.take_add_told(), [AddTold::Offered], "a new form");
    started(&mut fourth).await;
    assert!(device.log.steps().contains(&Step::Removed(own.clone())));
    fourth.add(create("Bruno"), 3_000);
    let (endpoint, _, _) = created(&fourth.take_add_told());
    assert_ne!(endpoint, own, "the form left was not the one that made it");
}

/// A Create that comes while the start waits is not told `NotStarted`:
/// it is carried out after the release adopts the form, and sends the
/// adopted form's key -- one identity. Mutations (as run): `add` not
/// deferring a Create while held -- the first told is `NotStarted`;
/// `release_form` carrying the acts out before `adopt_form` -- the
/// Create is told `NotStarted`.
#[tokio::test]
async fn a_create_during_the_hold_is_carried_out_on_the_adopted_form() {
    let mut device = Device::new();
    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut second = later_roster(&mut device);
    second.hold_form();
    started(&mut second).await;
    second.add(create("Anna"), 10);
    assert_eq!(second.take_add_told(), [], "no answer yet: it runs");
    second.release_form(Some(parked), 12);
    let (endpoint, _, _) = created(&second.take_add_told());
    assert_eq!(endpoint, own, "the same key: one identity");
}

/// What a held roster that ends parks is its deferred acts, flagged, and
/// no form; a facade released between carries them on, ahead of the
/// next one's own. Mutations (as run): `park_form` returning `None` for a
/// held roster -- the first assert fails; `release_form` carrying a
/// parked form's acts out after the roster's own -- the Create is made on
/// the adopted form and sends its key.
#[tokio::test]
async fn a_held_roster_parks_its_deferred_acts_and_no_form() {
    let mut device = Device::new();
    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut middle = later_roster(&mut device);
    middle.hold_form();
    started(&mut middle).await;
    assert!(
        middle.park_form().is_some_and(|p| p.is_held()),
        "held with nothing deferred still parks, flagged"
    );
    middle.add(AddAct::Left, 10);
    middle.add(AddAct::Opened, 11);
    let carried = middle.park_form().expect("a held roster parks");
    assert!(carried.is_held() && carried.endpoint().is_none());
    assert_eq!(carried.carried_acts(), [AddAct::Left, AddAct::Opened]);

    let mut last = later_roster(&mut device);
    last.hold_form();
    started(&mut last).await;
    last.add(create("Bruno"), 13);
    last.release_form(Some(parked.then_acts(carried)), 14);
    let told = last.take_add_told();
    let (endpoint, _, _) = created(&told);
    assert_ne!(endpoint, own, "the adopted form was left, a new one made");
    assert!(told.contains(&AddTold::Offered), "{told:?}");
}

/// What a held facade left alone -- its deferred acts, no form -- adopts no
/// form at the release: a Create that came to the held roster is not
/// among them (the next test), so the park carries nothing, and a Create
/// pressed after the release finds no form open and is told
/// `NotStarted`. Mutation: `adopt_form` making a form for a parked form
/// with neither key nor photo -- the later Create is told `CreateNoSeed`,
/// a form having been made.
#[tokio::test]
async fn a_release_of_acts_alone_adopts_no_form() {
    let mut device = Device::new();
    let mut middle = device.roster(memory(), Vec::new());
    started(&mut middle).await;
    middle.hold_form();
    middle.add(create("Anna"), 10);
    let carried = middle.park_form().expect("a held roster parks");
    assert!(carried.is_held() && carried.carried_acts().is_empty());
    let mut last = later_roster(&mut device);
    last.hold_form();
    started(&mut last).await;
    last.release_form(Some(carried), 12);
    assert_eq!(last.take_add_told(), []);
    last.add(create("Anna"), 3_000);
    assert_eq!(last.take_add_told(), [AddTold::NotStarted]);
}

/// A Create never crosses from one facade to the next as an act: the view
/// ends every running Create `Unknown` at each stop and start, so one
/// replayed by the next facade would end on a form the view no longer
/// shows running, its `Ended` ignored and every later press told
/// `NotStarted`. A held roster that defers a Create and parks leaves the
/// other acts; the next roster adopts the keyed park and those acts, tells
/// no `Ended` at the release, and a Create then creates with the adopted
/// key. Mutation: `DeferredActs::carried` (or `ParkedForm`'s acts) keeping
/// the Create -- the Create runs at the release and its `Ended` is told,
/// failing the no-`Ended` assert.
#[tokio::test]
async fn a_deferred_create_is_not_carried_to_the_next_facade() {
    let mut device = Device::new();
    let (own, parked) = keyed_and_parked(&mut device).await;
    let mut middle = later_roster(&mut device);
    middle.hold_form();
    started(&mut middle).await;
    middle.add(AddAct::Opened, 10);
    middle.add(create("Anna"), 11);
    assert_eq!(middle.take_add_told(), [], "deferred: the view sees it run");
    let carried = middle.park_form().expect("a held roster parks");
    assert_eq!(carried.carried_acts(), [AddAct::Opened], "no Create");

    let mut last = later_roster(&mut device);
    last.hold_form();
    started(&mut last).await;
    last.release_form(Some(parked.then_acts(carried)), 14);
    let told = last.take_add_told();
    assert_eq!(told, [AddTold::Offered], "no Ended told at the release");
    last.add(create("Anna"), 3_000);
    let (endpoint, _, _) = created(&last.take_add_told());
    assert_eq!(endpoint, own, "the adopted key");
}

/// A roster the hub stopped serving takes no step on the add form: its
/// add, answering after the stop, is not polled, so no `Ended` goes to a
/// view that cannot hear it; the acts after the stop are deferred and a
/// Create among them dropped; the form parks as it stands, its key kept,
/// and the next roster's Create sends the same key. Mutation: `poll_adding`
/// not returning for a stopped roster -- the add ends `Created`, an
/// `Ended` is told and `park_form` has no form, failing the first told
/// assert.
#[tokio::test]
async fn a_roster_the_hub_stopped_serving_takes_no_step_on_the_form() {
    let mut device = Device::new();
    let open = Arc::new(std::sync::atomic::AtomicBool::new(false));
    device.script(|s| s.adds_wait_for = Some(Arc::clone(&open)));
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    assert!(roster.take_add_told().is_empty(), "the add is waited for");
    let own = device.records().first().cloned().expect("a record");
    roster.stop_serving();
    open.store(true, std::sync::atomic::Ordering::SeqCst);
    roster.add(AddAct::Opened, 6);
    roster.add(create("Bruno"), 6);
    roster.add(AddAct::ListOpened, 6);
    roster.turn(7).await;
    roster.turn(8).await;
    assert_eq!(roster.take_add_told(), [], "nothing is told to no view");
    let parked = roster.park_form().expect("the form parks as it stands");
    assert_eq!(parked.endpoint(), Some(&own), "the key is kept");
    assert_eq!(parked.carried_acts(), [AddAct::Opened], "no Create");
    drop(roster);

    let mut next = later_roster(&mut device);
    next.hold_form();
    started(&mut next).await;
    next.release_form(Some(parked), 20);
    assert_eq!(next.take_add_told(), [AddTold::Offered]);
    next.add(create("Anna"), 3_000);
    let (endpoint, _, _) = created(&next.take_add_told());
    assert_eq!(endpoint, own, "the same key: one identity");
}

/// A roster the hub stopped serving starts and polls no settle, and it
/// polls none already running: a record an earlier run left stays for the
/// next facade, none of its rows deleted. Mutation: `poll_adding` not
/// returning for a stopped roster -- the first turn's settle removes the
/// record.
#[tokio::test]
async fn a_roster_the_hub_stopped_serving_settles_nothing() {
    let mut device = Device::new();
    let mut store = memory();
    let earlier = device.left_by_a_form(&mut store);
    let mut roster = device.roster(store, Vec::new());
    roster.stop_serving();
    started(&mut roster).await;
    roster.add(AddAct::ListOpened, 10);
    roster.turn(11).await;
    assert!(
        !device.log.steps().contains(&Step::Removed(earlier.clone())),
        "{:?}",
        device.log.steps()
    );
    assert_eq!(device.records(), [earlier], "the record stays");
}

/// The hub's flag stops a roster too: a turn already under way when the
/// hub retires the facade reads it at the top of its poll
/// (`Roster::serve_while`). Mutation: `stopped` not reading the flag --
/// the add ends and its `Ended` is told.
#[tokio::test]
async fn a_cleared_serving_flag_stops_the_next_poll() {
    let mut device = Device::new();
    let open = Arc::new(std::sync::atomic::AtomicBool::new(false));
    device.script(|s| s.adds_wait_for = Some(Arc::clone(&open)));
    let serving = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let mut roster = device.roster(memory(), Vec::new());
    roster.serve_while(Arc::clone(&serving));
    started(&mut roster).await;
    offered(&mut roster, 5);
    roster.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    serving.store(false, std::sync::atomic::Ordering::SeqCst);
    open.store(true, std::sync::atomic::Ordering::SeqCst);
    roster.turn(7).await;
    assert_eq!(roster.take_add_told(), [], "no step after the retire");
    let parked = roster.park_form().expect("the form parks");
    assert_eq!(parked.endpoint(), Some(&own));
}

/// What a held roster defers is bounded by construction: whatever the
/// person does, at most a Left, an Opened, one photo and one Create are
/// kept, the photo the latest, and a Left clears what came before it; the
/// park carries the first three and never the Create. Mutation (as run):
/// `DeferredActs::push` keeping the first photo instead of the latest --
/// the first assert reads `photo(0)`. A `Left` not clearing is caught by
/// `a_left_during_the_hold_leaves_the_form_the_release_adopts`, not here;
/// the Create kept, by
/// `a_held_roster_carries_out_the_latest_create_it_deferred`.
#[tokio::test]
async fn a_held_roster_keeps_at_most_four_acts_whatever_the_person_does() {
    let mut device = Device::new();
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    roster.hold_form();
    let photo = |seq| AddAct::PreparePhoto {
        chosen: Vec::new(),
        seq,
    };
    for round in 0..200 {
        roster.add(AddAct::Opened, 10);
        roster.add(photo(round), 10);
        roster.add(create(&format!("Anna{round}")), 10);
        roster.add(AddAct::Opened, 10);
    }
    let parked = roster.park_form().expect("a held roster parks");
    assert_eq!(
        parked.carried_acts(),
        [AddAct::Opened, photo(199)],
        "the Create is the roster's own to carry out, never the next facade's"
    );

    roster.add(AddAct::Left, 11);
    roster.add(AddAct::Left, 11);
    roster.add(AddAct::Opened, 11);
    roster.add(AddAct::Left, 11);
    roster.add(AddAct::Opened, 11);
    roster.add(photo(1), 11);
    roster.add(photo(2), 11);
    let parked = roster.park_form().expect("a held roster parks");
    assert_eq!(
        parked.carried_acts(),
        [AddAct::Left, AddAct::Opened, photo(2)],
        "a Left clears what came before it"
    );
}

/// Of the Creates a held roster defers, the latest is the one its own
/// release carries out -- the Create is never parked, so the release is
/// where it shows. Mutation: `DeferredActs::push` keeping the first Create
/// instead of the latest -- the alias made is `anna0`, not `bruno`.
#[tokio::test]
async fn a_held_roster_carries_out_the_latest_create_it_deferred() {
    let mut device = Device::new();
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    roster.hold_form();
    for round in 0..200 {
        roster.add(AddAct::Opened, 10);
        roster.add(create(&format!("Anna{round}")), 10);
    }
    roster.add(create("Bruno"), 10);
    assert_eq!(roster.take_add_told(), [], "nothing is told while held");
    roster.release_form(None, 20);
    let (_, alias, _) = created(&roster.take_add_told());
    assert_eq!(alias.as_deref(), Some("bruno"), "the latest Create");
}

/// The start tells every carried form it is open (`ModelSide::carry_add`),
/// and a form the roster did not adopt -- its key file gone, as a
/// key that failed to install leaves it -- is made by that `Opened`, so
/// the Create that follows is not told `NotStarted`: it makes a form of
/// its own, with a key of its own. Mutation: `Roster::add`'s `Opened`
/// leaving the form unmade when `adopt_form` took none -- the Create is
/// told `NotStarted`.
#[tokio::test]
async fn a_form_the_roster_did_not_adopt_is_made_by_the_opened_of_the_start() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    drop(first);
    std::fs::remove_file(identity_key::key_path(&device.paths, &own)).expect("the file goes");

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    started(&mut second).await;
    // The one `Opened` the view sends at the start.
    second.add(AddAct::Opened, 10);
    let told = second.take_add_told();
    assert!(told.contains(&AddTold::Offered), "{told:?}");
    second.add(create("Anna"), 3_000);
    let told = second.take_add_told();
    assert!(!told.contains(&AddTold::NotStarted), "{told:?}");
    let (endpoint, _, _) = created(&told);
    assert_ne!(endpoint, own, "a key of its own");
}

/// The same form with the new roster's seed reply late: the view offers
/// Create at once, so the Create that comes before `Offered` is told
/// `CreateWaitsSeed` -- no add began, nothing is made -- and the one after
/// the seed answered runs. Mutation: `Roster::add`'s Create passing on
/// while the seed is not answered -- the first told is not
/// `CreateWaitsSeed`.
#[tokio::test]
async fn a_create_before_the_new_rosters_seed_answers_waits_and_the_next_runs() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Now(Err(TransportError::Internal))));
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    offered(&mut first, 5);
    first.add(create("Anna"), 5);
    let own = device.records().first().cloned().expect("a record");
    let parked = first.park_form().expect("a keyed form parks");
    drop(first);
    std::fs::remove_file(identity_key::key_path(&device.paths, &own)).expect("the file goes");

    device.script(|s| s.seeds.push_back(Reply::Holds));
    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    started(&mut second).await;
    second.add(AddAct::Opened, 10);
    assert_eq!(second.take_add_told(), [AddTold::WaitsSeed]);
    second.add(create("Anna"), 11);
    assert_eq!(second.take_add_told(), [AddTold::CreateWaitsSeed]);
    assert!(
        device.records().iter().all(|r| r == &own),
        "nothing made: {:?}",
        device.records()
    );
    second.turn(10 + ADD_WAIT_MS).await;
    assert_eq!(second.take_add_told(), [AddTold::NoSeed]);
    second.add(AddAct::Opened, 20 + ADD_WAIT_MS);
    let told = second.take_add_told();
    assert!(told.contains(&AddTold::Offered), "{told:?}");
    second.add(create("Anna"), 20 + ADD_WAIT_MS);
    let (endpoint, _, _) = created(&second.take_add_told());
    assert_ne!(endpoint, own);
}

/// The photo being prepared when the roster stops goes on: its thread
/// answers the roster that adopts it, by the number of its choice.
/// Mutation: `park_form` not keeping the photo -- `park_form` answers
/// `None` and the first expect fails; `adopt_form` not keeping it -- the
/// photo is never told.
///
/// `add` polls the photo before it returns, so a photo that finished
/// while a loaded host held the caller back is told there and nothing is
/// left to park (met once in about fifty runs at a host load of 60). The
/// form is then opened and the photo chosen again, at most five times; a
/// park that answers `None` with the photo not told fails at once.
#[tokio::test]
async fn a_photo_under_preparation_goes_on_in_the_roster_that_adopts_it() {
    let mut device = Device::new();
    let mut first = device.roster(memory(), Vec::new());
    started(&mut first).await;
    let mut seq = 9;
    let parked = loop {
        first.add(AddAct::Opened, 4);
        first.add(
            AddAct::PreparePhoto {
                chosen: png(40, 30),
                seq,
            },
            5,
        );
        if let Some(parked) = first.park_form() {
            break parked;
        }
        let told = first.take_add_told();
        assert!(
            told.iter()
                .any(|t| matches!(t, AddTold::PhotoPrepared { seq: s, .. } if *s == seq)),
            "a photo under way parks: nothing parked, and the photo not told: {told:?}"
        );
        assert!(seq < 13, "the photo finished inside add five times running");
        seq += 1;
    };
    assert_eq!(parked.photo_choice(), Some(seq));
    assert_eq!(parked.endpoint(), None, "no key was made");
    drop(first);

    let store = device
        .rows
        .as_ref()
        .expect("a roster built")
        .handle_speaking_as(human());
    let mut second = device.roster(store, Vec::new());
    second.adopt_form(parked);
    started(&mut second).await;
    let (told, _) = photo_told(&mut second, 10).await;
    assert!(
        matches!(
            told.as_slice(),
            [AddTold::PhotoPrepared {
                seq: s,
                photo: Some(_)
            }] if *s == seq
        ),
        "{told:?}"
    );
}

/// A file that is no image a card can carry is told so -- the form shows
/// `PhotoUnusable` -- by its own number, and nothing else is told.
/// Mutation: an unusable file told as prepared.
#[tokio::test]
async fn a_photo_that_cannot_be_used_is_told_so() {
    let mut device = Device::new();
    let mut roster = device.roster(memory(), Vec::new());
    started(&mut roster).await;
    roster.add(
        AddAct::PreparePhoto {
            chosen: b"not an image".to_vec(),
            seq: 3,
        },
        5,
    );
    let (told, _) = photo_told(&mut roster, 6).await;
    assert_eq!(
        told,
        [AddTold::PhotoPrepared {
            seq: 3,
            photo: None
        }]
    );
}
