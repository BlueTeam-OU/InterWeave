// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `identities create` and `remove` over a scripted admin port, a real
//! store behind a wrapper that can fail one write, a real
//! `endpoint-keys/` under a private directory, and a clock that moves on
//! at each pause: the endings a real daemon cannot be made to produce
//! (an unknown outcome, a record that will not delete, a remove left
//! unfinished), which `tests/desktop-e2e/tests/human_cli.rs` cannot reach.
//! What the engines decide is proved beside them
//! (`crates/human/transport-client/tests/identity_add.rs`,
//! `identity_remove.rs`); this is what the command line makes of it.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::cell::Cell;
use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_store::identity_key::{self, FilesystemCustody};
use interweave_human_store::{HumanStore, OwnCard, StoreError, StoreOptions};
use interweave_human_transport_client::{ADD_WAIT_MS, Local, PendingAddStore};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, AliasChange, EndpointAddChange,
    EndpointAddRefusal, EndpointAdminView, EndpointRemoveChange, EndpointSource, Generation,
    LocalAdminPort, TrustAdminView, TrustChange, TrustSeed,
};
use interweave_profile_config::{ProfilePaths, XdgRoots};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

use interweave_human_store::StorageHealth;
use interweave_human_transport_client::IdentityRows;

use crate::identities::{
    Clock, CreateEnding, NewCard, OwnCards, RemoveEnding, RemoveRefusal, RemoveStore, Target,
    create, create_outcome, recheck, removable, remove, remove_outcome,
};

/// One call the port was asked, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    Seeded(EndpointId),
    Listed,
    Added(String),
    Removed(EndpointId),
    Aliased(EndpointId, String),
}

/// How the next call of a kind is answered.
#[derive(Debug, Clone)]
pub(crate) enum Reply<T> {
    Now(T),
    /// Never answered: the call is waited for until it is dropped.
    Holds,
}

#[derive(Default)]
pub(crate) struct Script {
    pub(crate) calls: Vec<Call>,
    /// Every connection refuses to open with this.
    pub(crate) open_fails: Option<TransportError>,
    /// Every connection's open is never answered, from the next one on.
    pub(crate) open_holds: bool,
    /// The next seeds' answers; once empty, `seeded`.
    pub(crate) seeds: VecDeque<Reply<Result<TrustSeed, TransportError>>>,
    /// The next lists' answers; once empty, `listed`.
    pub(crate) lists: VecDeque<Reply<Result<(), TransportError>>>,
    /// The next adds' answers; once empty, `Added` of the key's id.
    pub(crate) adds: VecDeque<Reply<Result<EndpointAddChange, TransportError>>>,
    /// The next removes' answers; once empty, `Removed`.
    pub(crate) removes: VecDeque<Reply<Result<EndpointRemoveChange, TransportError>>>,
    /// The next `set_alias` answers; once empty, `Renamed`. A `Renamed`
    /// answer sets the alias on the listed row, as the daemon does.
    pub(crate) aliases: VecDeque<Reply<Result<AliasChange, TransportError>>>,
    /// Set the alias on the listed row whatever the answer: the daemon
    /// applied it and the answer was lost.
    pub(crate) alias_applied: bool,
    /// What a list answers.
    pub(crate) listed: Vec<EndpointAdminView>,
    /// Every id an add is asked for joins `listed`, whatever the add is
    /// answered: the daemon applied it.
    pub(crate) list_added: bool,
}

/// The admin side: connections that answer as scripted.
#[derive(Clone, Default)]
pub(crate) struct Admins(pub(crate) Arc<Mutex<Script>>);

impl Admins {
    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Script) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.with(|s| s.calls.clone())
    }
}

pub(crate) struct Port {
    admins: Admins,
    port: LocalAdminPort,
}

impl AdminBinding for Admins {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        let (opened, holds) = self.with(|s| (s.open_fails.map_or(Ok(()), Err), s.open_holds));
        let admins = self.clone();
        let opened = opened.map(|()| Port {
            admins,
            port: LocalAdminPort::new(
                Generation::parse("identities-admin-port").unwrap(),
                capabilities,
            ),
        });
        reply(if holds {
            Reply::Holds
        } else {
            Reply::Now(opened)
        })
    }
}

fn reply<T: Send + 'static>(reply: Reply<T>) -> impl Future<Output = T> + Send + 'static {
    let mut held = Some(reply);
    std::future::poll_fn(move |_| match held.take() {
        Some(Reply::Now(answer)) => Poll::Ready(answer),
        Some(Reply::Holds) | None => {
            held = Some(Reply::Holds);
            Poll::Pending
        }
    })
}

/// A list's row for `endpoint`, added, as a daemon lists one.
pub(crate) fn row(endpoint: &EndpointId, default: bool) -> EndpointAdminView {
    EndpointAdminView {
        endpoint: endpoint.clone(),
        enabled: true,
        default,
        persisted: true,
        lease: None,
        alias: Some("ada".to_owned()),
        source: EndpointSource::Added,
        advertise: false,
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        &self.port
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        let answer = self.admins.with(|s| {
            s.calls.push(Call::Listed);
            match s.lists.pop_front().unwrap_or(Reply::Now(Ok(()))) {
                Reply::Now(Ok(())) => Reply::Now(Ok(s.listed.clone())),
                Reply::Now(Err(e)) => Reply::Now(Err(e)),
                Reply::Holds => Reply::Holds,
            }
        });
        reply(answer)
    }
    fn add_endpoint(
        &self,
        key: String,
        _alias: String,
        _kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        let id = interweave_profile_config::endpoint_key::parse_key_file_name(&key)
            .expect("a key file's name");
        let answer = self.admins.with(|s| {
            s.calls.push(Call::Added(key));
            let answer = s
                .adds
                .pop_front()
                .unwrap_or(Reply::Now(Ok(EndpointAddChange::Added(id.clone()))));
            if s.list_added {
                s.listed.push(row(&id, false));
            }
            answer
        });
        reply(answer)
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        let answer = self.admins.with(|s| {
            s.calls.push(Call::Removed(endpoint.clone()));
            let answer =
                s.removes
                    .pop_front()
                    .unwrap_or(Reply::Now(Ok(EndpointRemoveChange::Removed {
                        revoked_epoch: None,
                    })));
            if matches!(answer, Reply::Now(Ok(EndpointRemoveChange::Removed { .. }))) {
                s.listed.retain(|r| r.endpoint != endpoint);
            }
            answer
        });
        reply(answer)
    }
    fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        let answer = self.admins.with(|s| {
            s.calls.push(Call::Seeded(endpoint));
            s.seeds
                .pop_front()
                .unwrap_or(Reply::Now(Ok(TrustSeed::Seeded)))
        });
        reply(answer)
    }
    fn set_endpoint_alias(
        &self,
        endpoint: EndpointId,
        alias: String,
    ) -> impl Future<Output = Result<AliasChange, TransportError>> + Send {
        let answer = self.admins.with(|s| {
            s.calls.push(Call::Aliased(endpoint.clone(), alias.clone()));
            let answer = s
                .aliases
                .pop_front()
                .unwrap_or(Reply::Now(Ok(AliasChange::Renamed)));
            if s.alias_applied || matches!(answer, Reply::Now(Ok(AliasChange::Renamed))) {
                for row in s.listed.iter_mut().filter(|r| r.endpoint == endpoint) {
                    row.alias = Some(alias.clone());
                }
            }
            answer
        });
        reply(answer)
    }
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn revoke_endpoint(
        &self,
        _: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn set_endpoint_enabled(
        &self,
        _: EndpointId,
        _: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn set_default_endpoint(
        &self,
        _: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn set_trust(
        &self,
        _: TransportIdentity,
        _: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn shutdown(&self, _: Duration) -> impl Future<Output = Result<(), TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
}

/// A clock that moves a second on at each pause, and counts them.
pub(crate) struct Ticks {
    now: Cell<u64>,
    pub(crate) pauses: Cell<u64>,
}

impl Ticks {
    pub(crate) fn new() -> Self {
        Self {
            now: Cell::new(1),
            pauses: Cell::new(0),
        }
    }
}

impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.now.get()
    }
    fn pause(&self) -> impl Future<Output = ()> {
        self.now.set(self.now.get() + 1_000);
        self.pauses.set(self.pauses.get() + 1);
        std::future::ready(())
    }
}

/// A real store, whose record deletes and rows delete fail while the
/// test says so.
#[allow(
    clippy::struct_excessive_bools,
    reason = "one switch per fault a test injects"
)]
pub(crate) struct Store {
    pub(crate) inner: HumanStore,
    pub(crate) refuse_forgets: bool,
    pub(crate) refuse_cards: bool,
    pub(crate) refuse_rows: bool,
    pub(crate) degraded: bool,
    /// The next reads of the records answer these, in order, in place of
    /// the store's (`None` a read that fails); once empty, the store's.
    pub(crate) reads: Mutex<VecDeque<Option<Vec<EndpointId>>>>,
}

impl IdentityRows for Store {
    fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        if self.refuse_rows {
            return Err(StoreError::Degraded);
        }
        self.inner.remove_identity_rows(endpoint)
    }
}

impl RemoveStore for Store {
    fn health(&self) -> StorageHealth {
        if self.degraded {
            StorageHealth::Degraded
        } else {
            self.inner.health()
        }
    }
}

impl PendingAddStore for Store {
    fn add_pending_add(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        self.inner.add_pending_add(endpoint)
    }
    fn pending_adds(&self) -> Result<Vec<EndpointId>, StoreError> {
        match self.reads.lock().unwrap().pop_front() {
            Some(read) => read.ok_or(StoreError::Degraded),
            None => self.inner.pending_adds(),
        }
    }
    fn forget_pending_add(&mut self, endpoint: &EndpointId) -> Result<bool, StoreError> {
        if self.refuse_forgets {
            return Err(StoreError::Degraded);
        }
        self.inner.forget_pending_add(endpoint)
    }
}

impl OwnCards for Store {
    fn set_own_card(&mut self, card: &OwnCard, at_ms: u64) -> Result<(), StoreError> {
        if self.refuse_cards {
            return Err(StoreError::Degraded);
        }
        self.inner.set_own_card(card, at_ms)
    }
}

/// One test's device: a private profile directory, a store, the port.
pub(crate) struct Device {
    _dir: tempfile::TempDir,
    pub(crate) paths: ProfilePaths,
    pub(crate) store: Store,
    pub(crate) admins: Admins,
}

pub(crate) fn first() -> EndpointId {
    endpoint_id("human")
}

impl Device {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700))
            .expect("private");
        for sub in ["config", "data", "state", "cache", "run"] {
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(dir.path().join(sub))
                .expect("an xdg dir");
        }
        let roots = XdgRoots {
            config_home: dir.path().join("config"),
            data_home: dir.path().join("data"),
            state_home: dir.path().join("state"),
            cache_home: dir.path().join("cache"),
            runtime_dir: Some(dir.path().join("run")),
        };
        let paths = ProfilePaths::resolve("p", &roots).expect("paths");
        Self {
            _dir: dir,
            paths,
            store: Store {
                inner: HumanStore::open_in_memory(&first(), StoreOptions::default())
                    .expect("a store"),
                refuse_forgets: false,
                refuse_cards: false,
                refuse_rows: false,
                degraded: false,
                reads: Mutex::default(),
            },
            admins: Admins::default(),
        }
    }

    pub(crate) fn key_file(&self, endpoint: &EndpointId) -> bool {
        identity_key::key_path(&self.paths, endpoint).exists()
    }

    pub(crate) fn records(&self) -> Vec<EndpointId> {
        self.store.pending_adds().expect("the record")
    }

    /// Create `Ada Lovelace` with no photo, at the clock `ticks`.
    pub(crate) async fn create(&mut self, ticks: &Ticks) -> CreateEnding {
        let binding = Arc::new(self.admins.clone());
        let mut local = Local {
            store: &mut self.store,
            paths: &self.paths,
            cipher: &FilesystemCustody,
        };
        create(
            &binding,
            &first(),
            &mut local,
            NewCard {
                name: "Ada".to_owned(),
                surname: Some("Lovelace".to_owned()),
                photo: None,
            },
            7,
            ticks,
        )
        .await
    }

    /// An identity the client added: its key made at its path, its card
    /// written, and the daemon listing it, `default` or not.
    fn added(&mut self, default: bool) -> EndpointId {
        let key = identity_key::create(&self.paths, &FilesystemCustody).expect("a key");
        let id = key.endpoint().clone();
        self.store
            .inner
            .set_own_card(
                &OwnCard {
                    endpoint: id.clone(),
                    name: "Ada".to_owned(),
                    surname: None,
                    photo: None,
                    person_saved: true,
                },
                1,
            )
            .expect("its card");
        self.admins.with(|s| s.listed.push(row(&id, default)));
        id
    }

    /// An id a create left open: its key made at its path and a
    /// pending-add record naming it, no card, and the daemon not listing
    /// it unless the test says so.
    fn recorded(&mut self) -> EndpointId {
        let key = identity_key::create(&self.paths, &FilesystemCustody).expect("a key");
        let id = key.endpoint().clone();
        self.store.inner.add_pending_add(&id).expect("the record");
        id
    }

    fn card(&self, id: &EndpointId) -> bool {
        self.store.inner.own_card(id).expect("read").is_some()
    }

    fn removes(&self) -> usize {
        self.admins
            .calls()
            .iter()
            .filter(|c| matches!(c, Call::Removed(_)))
            .count()
    }

    /// Remove `id`, an identity the profile holds.
    async fn remove(&mut self, id: &EndpointId) -> RemoveEnding {
        self.remove_at(id, &Ticks::new()).await
    }

    /// Remove `id`, held, at the clock `ticks`.
    async fn remove_at(&mut self, id: &EndpointId, ticks: &Ticks) -> RemoveEnding {
        self.remove_target(&Target::Held(id.clone()), ticks).await
    }

    /// Remove `target` at the clock `ticks`.
    async fn remove_target(&mut self, target: &Target, ticks: &Ticks) -> RemoveEnding {
        let binding = Arc::new(self.admins.clone());
        let mut local = Local {
            store: &mut self.store,
            paths: &self.paths,
            cipher: &FilesystemCustody,
        };
        remove(&binding, target, &mut local, ticks).await
    }

    fn adds(&self) -> usize {
        self.admins
            .calls()
            .iter()
            .filter(|c| matches!(c, Call::Added(_)))
            .count()
    }
}

/// A Create the daemon answers `added`: the identity is made, its record
/// gone, its key at its path, and its card written as typed; the seed was
/// asked before anything else. Mutation: the card's write skipped -- the
/// own card is missing.
#[tokio::test]
async fn a_create_answered_added_makes_the_identity_and_writes_its_card() {
    let mut device = Device::new();
    let ticks = Ticks::new();
    let ending = device.create(&ticks).await;
    let CreateEnding::Created {
        endpoint,
        card_saved: true,
    } = ending
    else {
        panic!("created, its card saved: {ending:?}");
    };
    assert_eq!(device.admins.calls()[0], Call::Seeded(first()));
    assert!(device.records().is_empty(), "the record is deleted");
    assert!(device.key_file(&endpoint), "the key stays at its path");
    let card = device
        .store
        .inner
        .own_card(&endpoint)
        .expect("read")
        .expect("the card");
    assert_eq!(
        (card.name.as_str(), card.surname.as_deref()),
        ("Ada", Some("Lovelace"))
    );
    // The name is the command's argument, the person's: no "No name yet"
    // (contact-cards §5.7.6). Mutation (as run): `create` writing
    // `person_saved: false` -- the card reads unsaved.
    assert!(card.person_saved, "the argument's name is saved");
}

/// A card the store does not write leaves the identity created: the
/// ending says so, exit 0. Mutation: a card not saved ending `failed`.
#[tokio::test]
async fn a_card_not_saved_is_still_created() {
    let mut device = Device::new();
    device.store.refuse_cards = true;
    let ending = device.create(&Ticks::new()).await;
    assert!(
        matches!(
            ending,
            CreateEnding::Created {
                card_saved: false,
                ..
            }
        ),
        "{ending:?}"
    );
    let printed = create_outcome(&ending, true);
    assert!(printed.result.is_ok());
    let line: serde_json::Value = serde_json::from_str(&printed.out).expect("json");
    assert_eq!(line["ending"], "created");
    assert_eq!(line["card"], "not_saved");
}

/// Before a seed is answered nothing is made: no key, no record, no add
/// (plan §30's note of 2026-11-26 (iii)). A seed refused is exit 1, and
/// no daemon answering exit 3. Mutation: the seed's answer not read
/// before the Create -- an add is sent.
#[tokio::test]
async fn no_seed_answered_makes_no_key_no_record_and_no_add() {
    let mut device = Device::new();
    device
        .admins
        .with(|s| s.seeds.push_back(Reply::Now(Err(TransportError::Internal))));
    let ending = device.create(&Ticks::new()).await;
    assert_eq!(ending, CreateEnding::NoSeed { unreachable: false });
    assert_eq!(device.adds(), 0, "no add");
    assert!(device.records().is_empty(), "no record");
    let keys = identity_key::key_path(&device.paths, &first());
    let dir = keys.parent().expect("endpoint-keys");
    assert!(
        std::fs::read_dir(dir).map_or(true, |mut d| d.next().is_none()),
        "no key"
    );
    assert_eq!(create_outcome(&ending, false).result.unwrap_err().code(), 1);

    let mut device = Device::new();
    device
        .admins
        .with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    let ending = device.create(&Ticks::new()).await;
    assert_eq!(ending, CreateEnding::NoSeed { unreachable: true });
    assert_eq!(create_outcome(&ending, false).result.unwrap_err().code(), 3);
}

/// An add whose outcome is not known, every list after it failing too,
/// ends `unknown`: the key and the record are kept, for a later settle.
/// The next create's settle, with a list that answers and holds the id,
/// makes it an identity, its record deleted. Mutation: `create` reading
/// `Unknown` as failed -- the ending is `failed`.
#[tokio::test]
async fn an_unknown_outcome_keeps_the_key_and_record_and_a_later_settle_decides() {
    let mut device = Device::new();
    device.admins.with(|s| {
        s.adds.push_back(Reply::Holds);
        // The list before the add answers; the one after it and the
        // settle's after the form do not.
        s.lists.push_back(Reply::Now(Ok(())));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let ending = device.create(&Ticks::new()).await;
    let CreateEnding::Unknown(id) = &ending else {
        panic!("unknown: {ending:?}");
    };
    assert_eq!(
        device.records(),
        std::slice::from_ref(id),
        "the record is kept"
    );
    assert!(device.key_file(id), "the key is kept");
    assert_eq!(create_outcome(&ending, false).result.unwrap_err().code(), 8);

    // The next run settles before it asks the seed: its first call is the
    // settle's list, which finds the id listed, its key there. Mutation:
    // the settle before the seed deleted -- the first call is the seed
    // (the settle after the form would still decide the record, so the
    // records alone do not tell the two apart).
    device.admins.with(|s| s.listed.push(row(id, false)));
    let before = device.admins.calls().len();
    let next = device.create(&Ticks::new()).await;
    assert!(
        matches!(next, CreateEnding::Created { .. }),
        "the next run makes its own: {next:?}"
    );
    assert_eq!(
        device.admins.calls()[before..before + 2],
        [Call::Listed, Call::Seeded(first())],
        "the settle's list, then the seed"
    );
    assert!(device.records().is_empty(), "both records settled");
    assert!(device.key_file(id), "the first id is an identity");
}

/// The settle after the form decides an ending the Create left open: an
/// id it finds listed with its key is created, its card written then;
/// one it finds absent is discarded, failed, its key and record gone.
/// Mutation: the settle's report not read -- the ending stays `unknown`.
#[tokio::test]
async fn a_settle_after_the_form_decides_an_unknown_ending() {
    // Absent: discarded.
    let mut device = Device::new();
    device.admins.with(|s| {
        s.adds.push_back(Reply::Holds);
        s.lists.push_back(Reply::Now(Ok(())));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let ending = device.create(&Ticks::new()).await;
    assert_eq!(ending, CreateEnding::Failed);
    assert!(device.records().is_empty(), "discarded");
    assert_eq!(create_outcome(&ending, false).result.unwrap_err().code(), 1);

    // Listed: an identity, its card written. The daemon applied the add
    // and its answer never came; the list after it failed, and the
    // settle's list holds the id.
    let mut device = Device::new();
    device.admins.with(|s| {
        s.adds.push_back(Reply::Holds);
        s.lists.push_back(Reply::Now(Ok(())));
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        s.list_added = true;
    });
    let ending = device.create(&Ticks::new()).await;
    let CreateEnding::Created {
        endpoint,
        card_saved: true,
    } = &ending
    else {
        panic!("created by the settle: {ending:?}");
    };
    assert!(device.records().is_empty());
    assert!(
        device
            .store
            .inner
            .own_card(endpoint)
            .expect("read")
            .is_some(),
        "its card"
    );
}

/// The endpoint is made and its record will not delete: `not_finished`,
/// exit 7, the record kept and no identity listed; a later run whose
/// record delete succeeds finishes it (which of its two settles does is
/// `an_unknown_outcome_keeps_the_key_and_record_and_a_later_settle_decides`'s
/// to tell). Mutation:
/// `NotFinished` read as created -- the ending is `created`.
#[tokio::test]
async fn a_record_that_will_not_delete_is_not_finished_and_a_later_run_finishes_it() {
    let mut device = Device::new();
    device.admins.with(|s| s.list_added = true);
    device.store.refuse_forgets = true;
    let ending = device.create(&Ticks::new()).await;
    let CreateEnding::NotFinished(id) = &ending else {
        panic!("not finished: {ending:?}");
    };
    assert_eq!(device.records(), std::slice::from_ref(id));
    assert_eq!(create_outcome(&ending, false).result.unwrap_err().code(), 7);

    device.store.refuse_forgets = false;
    let _ = device.create(&Ticks::new()).await;
    assert!(device.records().is_empty(), "finished by the next settle");
    assert!(device.key_file(id));
}

/// An add refused at the profile's bound ends `limit`, exit 1, with its
/// key and record deleted on leaving the form, nothing created.
/// Mutation: `Limit` printed as `failed` -- the token differs.
#[tokio::test]
async fn an_add_refused_at_the_bound_is_the_limit_and_leaves_nothing() {
    let mut device = Device::new();
    device.admins.with(|s| {
        s.adds.push_back(Reply::Now(Ok(EndpointAddChange::Refused {
            reason: EndpointAddRefusal::Bound,
            detail: String::new(),
        })));
    });
    let ending = device.create(&Ticks::new()).await;
    assert_eq!(ending, CreateEnding::Limit);
    assert!(device.records().is_empty());
    let printed = create_outcome(&ending, true);
    let line: serde_json::Value = serde_json::from_str(&printed.out).expect("json");
    assert_eq!(line["ending"], "limit");
    assert_eq!(line["endpoint"], serde_json::Value::Null);
    assert_eq!(printed.result.unwrap_err().code(), 1);
}

/// Run `body` on a thread of its own, on a runtime of its own, and wait
/// up to `deadline` for its value: a run that never ends fails the test
/// with `what` instead of hanging the suite.
///
/// The worker is joined before its value is returned, so its runtime,
/// the device it built (a store, a key directory) and the thread's own
/// locals are gone before the test can end. Sending the value from inside
/// the run let the last test of the binary return while its worker still
/// dropped them, and the binary's exit freed under them: `double free or
/// corruption` after a pass (#975, CI run 51884993393). A run that panics
/// is the test's panic, with its own words.
/// `on_own_runtime_returns_once_its_worker_has_ended` and
/// `on_own_runtime_fails_with_the_runs_own_words` are the tests.
fn on_own_runtime<T, F>(
    deadline: Duration,
    what: &str,
    body: impl FnOnce() -> F + Send + 'static,
) -> T
where
    T: Send + 'static,
    F: Future<Output = T>,
{
    let (done, ended) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let _ = done.send(runtime.block_on(body()));
    });
    match ended.recv_timeout(deadline) {
        Ok(value) => {
            worker.join().expect("the worker ends once it has sent");
            value
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => std::panic::resume_unwind(
            worker
                .join()
                .expect_err("a worker that sent nothing panicked"),
        ),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            panic!("{what}: not within {deadline:?}")
        }
    }
}

/// [`on_own_runtime`] returns its value only once the worker's thread has
/// ended: a thread-local the run set, whose drop is slow, has dropped by
/// then. Mutation: the worker not joined -- the drop is not yet seen.
#[test]
fn on_own_runtime_returns_once_its_worker_has_ended() {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Slow(Arc<AtomicBool>);
    impl Drop for Slow {
        fn drop(&mut self) {
            std::thread::sleep(Duration::from_millis(200));
            self.0.store(true, Ordering::SeqCst);
        }
    }
    thread_local! {
        static HELD: RefCell<Option<Slow>> = const { RefCell::new(None) };
    }
    let dropped = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&dropped);
    let value = on_own_runtime(
        Duration::from_secs(10),
        "the run ends",
        move || async move {
            HELD.with(|held| *held.borrow_mut() = Some(Slow(flag)));
            7
        },
    );
    assert_eq!(value, 7);
    assert!(
        dropped.load(Ordering::SeqCst),
        "the worker's thread had ended"
    );
}

/// A run that panics fails the test with its own words, not the wait's.
/// Mutation: a worker that sent nothing read as the deadline passing.
#[test]
#[should_panic(expected = "the run's own words")]
fn on_own_runtime_fails_with_the_runs_own_words() {
    on_own_runtime(Duration::from_secs(10), "the wait's words", || async {
        panic!("the run's own words")
    });
}

/// A daemon that answers nothing ends every step within its wait: the
/// seed ask, and with the seed answered the add and each list after it,
/// each dropped once [`ADD_WAIT_MS`] has passed by the run's clock, so the
/// run ends. Mutation: `until` polling without the clock moving -- the
/// test never ends (it is run by [`on_own_runtime`], with a deadline).
#[test]
fn a_daemon_that_never_answers_ends_each_step_within_its_wait() {
    let (seedless, seed_pauses, unknown, pauses) =
        on_own_runtime(Duration::from_secs(60), "the runs end", || async {
            let mut device = Device::new();
            device.admins.with(|s| s.seeds.push_back(Reply::Holds));
            let ticks = Ticks::new();
            let seedless = device.create(&ticks).await;
            let mut device = Device::new();
            device.admins.with(|s| {
                s.adds.push_back(Reply::Holds);
                for _ in 0..4 {
                    s.lists.push_back(Reply::Holds);
                }
            });
            let held = Ticks::new();
            let unknown = device.create(&held).await;
            (seedless, ticks.pauses.get(), unknown, held.pauses.get())
        });
    // A daemon that opens a connection and answers nothing on it is one
    // that is there: the seed refused, exit 1.
    assert_eq!(seedless, CreateEnding::NoSeed { unreachable: false });
    // The seed's one wait; the reachability ask opens at once.
    assert!(seed_pauses <= ADD_WAIT_MS / 1_000 + 1, "{seed_pauses}");
    assert!(matches!(unknown, CreateEnding::Unknown(_)), "{unknown:?}");
    // The list before the add, the add, the list after it, the settle's
    // list: four waits.
    assert!(pauses <= 4 * (ADD_WAIT_MS / 1_000 + 1), "{pauses}");
}

/// The calls this module awaits itself, outside the engines, end within
/// their own wait: remove's list, which reads the default, never
/// answered, refuses Remove with nothing taken; and create's
/// reachability probe, its connection never opening, ends the run with
/// no seed and no daemon. Mutation: `within` without its deadline -- the
/// runs never end (the test is run by [`on_own_runtime`], with a deadline).
#[test]
fn a_call_outside_the_engines_ends_within_its_wait() {
    let (removed, kept, remove_pauses, seedless, create_pauses) =
        on_own_runtime(Duration::from_secs(60), "the runs end", || async {
            let mut device = Device::new();
            let id = device.added(false);
            device.admins.with(|s| s.lists.push_back(Reply::Holds));
            let ticks = Ticks::new();
            let removed = device.remove_at(&id, &ticks).await;
            let kept = device.key_file(&id) && device.removes() == 0;

            let mut probed = Device::new();
            probed.admins.with(|s| s.open_holds = true);
            let held = Ticks::new();
            let seedless = probed.create(&held).await;
            (
                removed,
                kept,
                ticks.pauses.get(),
                seedless,
                held.pauses.get(),
            )
        });
    assert_eq!(removed, RemoveEnding::Refused(RemoveRefusal::ListFailed));
    assert!(kept, "nothing taken, no remove sent");
    // The list's one wait.
    assert!(remove_pauses <= ADD_WAIT_MS / 1_000 + 1, "{remove_pauses}");
    // A connection that never opens is no daemon there.
    assert_eq!(seedless, CreateEnding::NoSeed { unreachable: true });
    // The seed's wait, then the probe's.
    assert!(
        create_pauses <= 2 * (ADD_WAIT_MS / 1_000 + 1),
        "{create_pauses}"
    );
}

/// Each ending prints its token and exits by its class: created 0,
/// failed, limit, key gone and a seed refused 1, no daemon 3, not
/// finished 7, unknown 8; `--json` names the ending, the endpoint where
/// there is one, and the card on created. Mutation: unknown exiting 7.
#[test]
fn each_create_ending_prints_its_token_and_exits_by_its_class() {
    let id = endpoint_id("made");
    for (ending, token, code) in [
        (
            CreateEnding::Created {
                endpoint: id.clone(),
                card_saved: true,
            },
            "created",
            0,
        ),
        (CreateEnding::Failed, "failed", 1),
        (CreateEnding::Limit, "limit", 1),
        (CreateEnding::KeyGone, "key_gone", 1),
        (CreateEnding::NoSeed { unreachable: false }, "no_seed", 1),
        (CreateEnding::NotFinished(id.clone()), "not_finished", 7),
        (CreateEnding::Unknown(id.clone()), "unknown", 8),
    ] {
        let printed = create_outcome(&ending, true);
        assert_eq!(
            printed
                .result
                .as_ref()
                .map_or_else(crate::Failure::code, |()| 0),
            code,
            "{token}"
        );
        let line: serde_json::Value = serde_json::from_str(&printed.out).expect("one line");
        assert_eq!(line["ending"], token);
        let named = matches!(
            ending,
            CreateEnding::Created { .. } | CreateEnding::NotFinished(_) | CreateEnding::Unknown(_)
        );
        assert_eq!(
            line["endpoint"].as_str(),
            named.then_some(id.as_str()),
            "{token}"
        );
        assert_eq!(
            line["card"].as_str(),
            matches!(ending, CreateEnding::Created { .. }).then_some("saved"),
            "{token}"
        );
    }
    let text = create_outcome(
        &CreateEnding::Created {
            endpoint: id.clone(),
            card_saved: true,
        },
        false,
    );
    assert_eq!(text.out, format!("created {}\n", id.as_str()));
    let unreachable = create_outcome(&CreateEnding::NoSeed { unreachable: true }, true);
    assert_eq!(unreachable.result.unwrap_err().code(), 3);
}

/// A name or surname outside a card's bounds is a usage error, exit 2;
/// one inside them is the card. A photo file that is no image is refused,
/// exit 1. Mutation: `new_card` without its `check_draft` -- the long
/// name is taken.
#[test]
fn a_card_outside_its_bounds_is_a_usage_error() {
    use crate::cli::PhotoArg;
    let long = "a".repeat(10_000);
    for (name, surname) in [
        (long.as_str(), None),
        ("", None),
        ("Ada", Some(long.as_str())),
    ] {
        let refused =
            crate::identities::new_card(name, surname, &PhotoArg::Keep).expect_err("out of bounds");
        assert_eq!(refused.code(), 2, "{refused:?}");
    }
    assert_eq!(
        crate::identities::new_card("Ada", Some("Lovelace"), &PhotoArg::Remove).expect("a card"),
        NewCard {
            name: "Ada".to_owned(),
            surname: Some("Lovelace".to_owned()),
            photo: None,
        }
    );
    let dir = tempfile::tempdir().expect("tempdir");
    let file = dir.path().join("not-an-image");
    std::fs::write(&file, b"plain text").expect("written");
    let refused =
        crate::identities::new_card("Ada", None, &PhotoArg::File(file)).expect_err("no image");
    assert_eq!(refused.code(), 1, "{refused:?}");
}

/// A confirmed Remove of an added identity takes its key, its card and
/// its rows, then the daemon's endpoint: `removed`, exit 0. Mutation:
/// `RemoveEnd::Done` read as `unfinished_rows` -- the ending differs.
#[tokio::test]
async fn a_confirmed_remove_takes_the_key_the_rows_and_the_endpoint() {
    let mut device = Device::new();
    let id = device.added(false);
    assert_eq!(device.remove(&id).await, RemoveEnding::Removed);
    assert!(!device.key_file(&id), "the key is gone");
    assert!(!device.card(&id), "the card is gone");
    assert_eq!(device.removes(), 1);
    assert!(device.admins.with(|s| s.listed.is_empty()), "the endpoint");
}

/// The profile's default, or a store that cannot hold writes, refuses
/// Remove with nothing changed: the key, the card and the endpoint stay,
/// and no remove is sent. Mutations: the default's check removed -- the
/// default is removed; the health check removed -- the degraded store's
/// identity is removed.
#[tokio::test]
async fn the_default_or_a_degraded_store_refuses_remove_with_nothing_changed() {
    let mut device = Device::new();
    let id = device.added(true);
    assert_eq!(
        device.remove(&id).await,
        RemoveEnding::Refused(RemoveRefusal::Default)
    );
    assert!(device.key_file(&id) && device.card(&id));
    assert_eq!(device.removes(), 0);

    let mut device = Device::new();
    let id = device.added(false);
    device.store.degraded = true;
    assert_eq!(
        device.remove(&id).await,
        RemoveEnding::Refused(RemoveRefusal::Degraded)
    );
    assert!(device.key_file(&id) && device.card(&id));
    assert_eq!(device.removes(), 0);
}

/// A daemon that does not answer refuses Remove before anything is
/// taken: exit 3, the key and the card where they were. Mutation: the
/// list's failure read as not the default -- the key is taken.
#[tokio::test]
async fn with_no_daemon_remove_takes_nothing() {
    let mut device = Device::new();
    let id = device.added(false);
    device
        .admins
        .with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    assert_eq!(device.remove(&id).await, RemoveEnding::Unreachable);
    assert!(device.key_file(&id) && device.card(&id));
}

/// A Remove stopped part way is finished by the next run of the same
/// verb: one whose rows' delete failed ends `unfinished` with its rows
/// kept, and one whose daemon refused the remove ends `unfinished_rows`
/// with its rows gone; each, run again, ends `removed`. Mutation: a
/// rows' delete that failed read as removed -- the first run ends
/// `removed`.
#[tokio::test]
async fn a_remove_left_unfinished_is_finished_by_the_next_run() {
    let mut device = Device::new();
    let id = device.added(false);
    device.store.refuse_rows = true;
    assert_eq!(device.remove(&id).await, RemoveEnding::Unfinished);
    assert!(!device.key_file(&id), "the key's step ran");
    assert!(device.card(&id), "the rows are kept");
    assert_eq!(device.removes(), 0, "no remove sent");
    device.store.refuse_rows = false;
    assert_eq!(device.remove(&id).await, RemoveEnding::Removed);
    assert!(!device.card(&id));

    let mut device = Device::new();
    let id = device.added(false);
    device.admins.with(|s| {
        s.removes
            .push_back(Reply::Now(Err(TransportError::Internal)));
    });
    assert_eq!(device.remove(&id).await, RemoveEnding::UnfinishedRows);
    assert!(!device.card(&id), "the rows are gone");
    assert!(
        device
            .admins
            .with(|s| s.listed.iter().any(|r| r.endpoint == id)),
        "the daemon still holds it"
    );
    assert_eq!(device.remove(&id).await, RemoveEnding::Removed);
    assert!(device.admins.with(|s| s.listed.is_empty()));
}

/// An id a pending-add record names (a create that ended `unknown`, say)
/// is settled before Remove, and Remove goes by what the settle decided:
/// listed with its key there, it is an identity and is removed; not
/// listed, the settle discards it -- its key taken, the daemon's remove
/// sent once -- and the run ends `undone` with no second remove; a list
/// that fails keeps the record, and the run ends `recorded` with no
/// remove sent and the key where it was. Mutations: the settle before
/// Remove deleted -- the first case ends `recorded`; the settle's
/// discard not read -- the second runs Remove again and ends `removed`;
/// the re-read of the
/// records dropped -- the third takes the key and ends `removed`.
#[tokio::test]
async fn a_remove_of_a_recorded_id_goes_by_what_the_settle_decides() {
    // Listed, its key there: an identity, removed.
    let mut device = Device::new();
    let id = device.recorded();
    device.admins.with(|s| s.listed.push(row(&id, false)));
    assert_eq!(device.remove(&id).await, RemoveEnding::Removed);
    assert!(device.records().is_empty(), "the settle deleted the record");
    assert!(!device.key_file(&id), "Remove took the key");
    assert_eq!(device.removes(), 1, "Remove's own");

    // Not listed: discarded by the settle, and Remove's steps not run.
    let mut device = Device::new();
    let id = device.recorded();
    assert_eq!(device.remove(&id).await, RemoveEnding::Undone);
    assert!(device.records().is_empty(), "the settle deleted the record");
    assert!(!device.key_file(&id), "the settle took the key");
    assert_eq!(
        device.admins.calls(),
        [Call::Listed, Call::Removed(id.clone())],
        "the settle's list and remove, and nothing of Remove's"
    );

    // The list fails: the record kept, nothing of Remove's done.
    let mut device = Device::new();
    let id = device.recorded();
    device.admins.with(|s| {
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
        s.listed.push(row(&id, false));
    });
    assert_eq!(device.remove(&id).await, RemoveEnding::Recorded);
    assert_eq!(device.records(), std::slice::from_ref(&id), "kept");
    assert!(device.key_file(&id), "the key where it was");
    assert_eq!(device.removes(), 0, "no remove sent");
    let printed = remove_outcome(RemoveEnding::Recorded, &id, false);
    let Err(crate::Failure::Refused(why)) = printed.result else {
        panic!("refused: {:?}", printed.result);
    };
    assert!(!why.contains("nothing changed"), "{why}");
}

/// `id` as `main` admits it to `identities remove`: resolved over
/// `profile`, whose overlay holds no entry for it, then read again as
/// under the lock, both reads of `device`'s records.
fn admitted(profile: &crate::startup::Profile, device: &Device, id: &EndpointId) -> Target {
    let selector = interweave_profile_config::EndpointSelector::Id(id.clone());
    let target = removable(profile, &selector, || device.store.pending_adds())
        .expect("admitted by its record");
    assert!(
        matches!(&target, Target::Recorded { id: named, .. } if named == id),
        "{target:?}"
    );
    recheck(target, || device.store.pending_adds()).expect("still named under the lock")
}

/// An add the daemon never applied leaves a record naming an id the
/// profile does not hold (its overlay has no entry for it), as a create
/// ending `unknown` does; `identities remove <id> --confirm remove`
/// admits it by its record and goes by what the settle decides: not
/// listed, the settle discards it and the run ends `undone`, the settle's
/// list and remove the only calls, so Remove's own steps never ran; a
/// list that fails keeps the record and the run ends `recorded`, the key
/// where it was and no remove sent; listed with its key there, the
/// settle makes it an identity and Remove removes it. Mutations: the
/// settle's discard not read -- the first ends `recorded`; the
/// `Settled::Identity` lift dropped from `after_settle` -- the third
/// ends `recorded`; `removable` refusing every unknown id -- `admitted`
/// fails.
#[tokio::test]
async fn a_confirmed_remove_settles_an_id_only_its_record_names() {
    let (_dir, profile) = crate::startup::tests::resolved(&[]);

    let mut device = Device::new();
    let id = device.recorded();
    let target = admitted(&profile, &device, &id);
    assert_eq!(
        device.remove_target(&target, &Ticks::new()).await,
        RemoveEnding::Undone
    );
    assert!(device.records().is_empty(), "the settle deleted the record");
    assert_eq!(
        device.admins.calls(),
        [Call::Listed, Call::Removed(id.clone())],
        "the settle's list and remove, and nothing of Remove's"
    );

    let mut device = Device::new();
    let id = device.recorded();
    device.admins.with(|s| {
        s.lists.push_back(Reply::Now(Err(TransportError::Internal)));
    });
    let target = admitted(&profile, &device, &id);
    assert_eq!(
        device.remove_target(&target, &Ticks::new()).await,
        RemoveEnding::Recorded
    );
    assert_eq!(device.records(), std::slice::from_ref(&id), "kept");
    assert!(device.key_file(&id), "the key where it was");
    assert_eq!(device.removes(), 0, "no remove sent");

    let mut device = Device::new();
    let id = device.recorded();
    device.admins.with(|s| s.listed.push(row(&id, false)));
    let target = admitted(&profile, &device, &id);
    assert_eq!(
        device.remove_target(&target, &Ticks::new()).await,
        RemoveEnding::Removed
    );
    assert!(device.records().is_empty(), "the settle deleted the record");
    assert!(!device.key_file(&id), "Remove took the key");
    assert_eq!(device.removes(), 1, "Remove's own");
}

/// Remove's key step never runs for an id admitted only by its record
/// unless the settle reported it an identity: here the settle reads no
/// record (its read fails) and the read after it finds none, the daemon
/// listing the id with its key there, and the run ends `recorded` with
/// the key where it was and no remove sent. The control, the same store
/// and daemon for an id the profile holds, is removed. Mutation:
/// `after_settle` passing every recorded id -- its key is taken and the
/// run ends `removed`.
#[tokio::test]
async fn a_recorded_id_the_settle_did_not_make_an_identity_takes_no_key_step() {
    for held in [false, true] {
        let mut device = Device::new();
        let id = device.recorded();
        device.admins.with(|s| s.listed.push(row(&id, false)));
        *device.store.reads.lock().unwrap() = VecDeque::from([None, Some(Vec::new())]);
        let target = if held {
            Target::Held(id.clone())
        } else {
            Target::Recorded {
                id: id.clone(),
                unknown: crate::Failure::Refused("unknown".to_owned()),
            }
        };
        let ending = device.remove_target(&target, &Ticks::new()).await;
        if held {
            assert_eq!(ending, RemoveEnding::Removed, "the control");
        } else {
            assert_eq!(ending, RemoveEnding::Recorded);
        }
        assert_eq!(device.key_file(&id), !held, "{held}: the key step");
        assert_eq!(device.removes(), usize::from(held), "{held}");
    }
}

/// Under the lock an id admitted by its record is read again: still
/// named, it is admitted; no longer named, it is refused with the
/// refusal it had as unknown; records that cannot be read refuse it as
/// the store's failure. A held identity passes with no read. Mutation:
/// `recheck` passing a recorded id unread -- the second case passes.
#[test]
fn a_record_gone_by_the_lock_refuses_the_id_as_unknown() {
    let id = endpoint_id("ghost");
    let recorded = || Target::Recorded {
        id: endpoint_id("ghost"),
        unknown: crate::Failure::Refused("unknown".to_owned()),
    };
    assert!(matches!(
        recheck(recorded(), || Ok(vec![endpoint_id("ghost")])),
        Ok(Target::Recorded { id: named, .. }) if named == id
    ));
    assert!(matches!(
        recheck(recorded(), || Ok(vec![endpoint_id("other")])),
        Err(crate::Failure::Refused(why)) if why == "unknown"
    ));
    assert!(matches!(
        recheck(recorded(), || Err(StoreError::Degraded)),
        Err(crate::Failure::Store(_))
    ));
    assert!(matches!(
        recheck(Target::Held(id.clone()), || -> Result<Vec<EndpointId>, StoreError> {
            panic!("read for a held id")
        }),
        Ok(Target::Held(named)) if named == id
    ));
}

/// Each Remove ending prints its token and exits by its class: removed
/// and undone 0, refused and recorded 1, no daemon 3 with no line,
/// unfinished and `unfinished_rows` 7. Mutation: `unfinished_rows`
/// exiting 1.
#[test]
fn each_remove_ending_prints_its_token_and_exits_by_its_class() {
    let id = endpoint_id("added");
    for (ending, token, code) in [
        (RemoveEnding::Removed, "removed", 0),
        (RemoveEnding::Refused(RemoveRefusal::Default), "refused", 1),
        (RemoveEnding::Refused(RemoveRefusal::Degraded), "refused", 1),
        (RemoveEnding::Unfinished, "unfinished", 7),
        (RemoveEnding::UnfinishedRows, "unfinished_rows", 7),
        (RemoveEnding::Undone, "undone", 0),
        (RemoveEnding::Recorded, "recorded", 1),
    ] {
        let printed = remove_outcome(ending, &id, true);
        assert_eq!(
            printed
                .result
                .as_ref()
                .map_or_else(crate::Failure::code, |()| 0),
            code,
            "{token}"
        );
        let line: serde_json::Value = serde_json::from_str(&printed.out).expect("one line");
        assert_eq!(line["ending"], token);
        assert_eq!(line["endpoint"], id.as_str());
    }
    assert_eq!(
        remove_outcome(RemoveEnding::Removed, &id, false).out,
        format!("removed {}\n", id.as_str())
    );
    let unreachable = remove_outcome(RemoveEnding::Unreachable, &id, true);
    assert!(unreachable.out.is_empty());
    assert_eq!(unreachable.result.unwrap_err().code(), 3);
}

/// What Remove's list counts is that identity's pending messages alone,
/// read through a store speaking as it, and of those the ones a send was
/// attempted for; a store speaking as another identity counts that one's.
/// Without `--confirm remove` the verb lists them, removes nothing, and
/// exits 1, as `store discard` without `--confirm` does. Mutation: the
/// store's count of attempted rows (`HumanStore::pending_counts`) made to
/// count every row -- every pending message counts as one that may have
/// arrived.
#[test]
fn the_list_counts_that_identitys_pending_messages_alone() {
    use interweave_human_store::{AppMessageId, NewOutbound, OutboundDestination};
    use interweave_transport_api::{DirectDestination, MessageId};
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).expect("private");
    let path = dir.path().join("store.sqlite");
    let added = endpoint_id("added");
    let peer = TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
        .expect("a PeerId");
    let commit = |store: &mut HumanStore, n: u8| {
        store
            .commit_pending_outbound(&NewOutbound {
                app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("an id"),
                transport_message_id: MessageId::from_bytes([n; 16]),
                destination: OutboundDestination::Direct(DirectDestination::to_default(
                    peer.clone(),
                )),
                media_type: None,
                payload: b"{}".to_vec(),
                created_at: 1,
            })
            .expect("committed")
    };
    let open = || HumanStore::open(&path, &first(), StoreOptions::default()).expect("a store");
    {
        let mut store = open().speaking_as(added.clone());
        let tried = commit(&mut store, 1);
        commit(&mut store, 2);
        store.record_attempt(tried, 5).expect("an attempt");
    }
    commit(&mut open(), 3);
    let counts =
        crate::identities::pending_counts(&open().speaking_as(added.clone())).expect("read");
    assert_eq!(counts, (2, 1));
    assert_eq!(
        crate::identities::pending_counts(&open()).expect("read"),
        (1, 0)
    );
    let listed = crate::identities::listed_outcome(&added, counts, true);
    // Refused, exit 1: a script that left out --confirm never reads it
    // as done. Mutation: `result: Ok(())` fails here.
    assert!(matches!(listed.result, Err(crate::Failure::Refused(_))));
    let line: serde_json::Value = serde_json::from_str(&listed.out).expect("json");
    assert_eq!(line["ending"], "listed");
    assert_eq!(line["pending"], 2);
    assert_eq!(line["may_have_reached"], 1);
    assert_eq!(line["removed"], false);
}

/// Remove's list says, third, what the people who saved the identity as a
/// contact still have, as the dialog's `IdentityRemoveOthersKeep` does
/// (Stage 22's gate: Remove's confirmation says what counterparties
/// keep), in language-culture-en's words; `--json` names it as a field.
/// Mutation: the line dropped from the text form fails the line count
/// and the third line; the field dropped fails the JSON half.
#[test]
fn the_list_says_what_the_people_who_saved_the_identity_still_have() {
    let added = endpoint_id("added");
    let text = crate::identities::listed_outcome(&added, (2, 1), false);
    assert!(matches!(text.result, Err(crate::Failure::Refused(_))));
    let lines: Vec<&str> = text.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", text.out);
    assert!(lines[0].starts_with("remove "), "{}", text.out);
    assert!(lines[1].starts_with("pending 2:"), "{}", text.out);
    assert_eq!(
        lines[2],
        "people who saved this identity as a contact still have its name and photo; \
         their messages to it reach no one; to them, a new identity you add later is a \
         different one"
    );
    let json: serde_json::Value =
        serde_json::from_str(&crate::identities::listed_outcome(&added, (2, 1), true).out)
            .expect("json");
    assert_eq!(
        json["others_still_have"],
        serde_json::json!(["name", "photo"])
    );
}

/// Remove's list counts every pending message of the identity, past one
/// page of the store's pending read (256 rows), which refuses a table
/// that large: 300 pending, 3 of them attempted, are listed as 300 and 3.
/// Mutation: `pending_counts` read back through `pending_outbound()` and
/// counted -- the read is refused `TooManyRows` and nothing is listed.
#[test]
fn the_list_counts_pending_messages_past_one_page() {
    use interweave_human_store::{AppMessageId, NewOutbound, OutboundDestination};
    use interweave_transport_api::{DirectDestination, MessageId};
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).expect("private");
    let path = dir.path().join("store.sqlite");
    let added = endpoint_id("added");
    let peer = TransportIdentity::parse("12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN")
        .expect("a PeerId");
    let mut store = HumanStore::open(&path, &first(), StoreOptions::default())
        .expect("a store")
        .speaking_as(added.clone());
    for n in 1..=300_u32 {
        let row = store
            .commit_pending_outbound(&NewOutbound {
                app_message_id: AppMessageId::parse(format!("{n:032x}")).expect("an id"),
                transport_message_id: MessageId::from_bytes(u128::from(n).to_be_bytes()),
                destination: OutboundDestination::Direct(DirectDestination::to_default(
                    peer.clone(),
                )),
                media_type: None,
                payload: b"{}".to_vec(),
                created_at: 1,
            })
            .expect("committed");
        if n <= 3 {
            store.record_attempt(row, 5).expect("an attempt");
        }
    }
    let counts = crate::identities::pending_counts(&store).expect("counted whole");
    assert_eq!(counts, (300, 3));
    let line: serde_json::Value =
        serde_json::from_str(&crate::identities::listed_outcome(&added, counts, true).out)
            .expect("json");
    assert_eq!(line["pending"], 300);
    assert_eq!(line["may_have_reached"], 3);
}

// ---- identities rename ----------------------------------------------------

use crate::identities::{AliasEnding, RenameEnding, rename, rename_alias, rename_outcome};
use interweave_local_client_api::AliasRefusal;

/// One rename over `admins`: whether the card closure ran, and the ending.
/// The card closure answers `card`.
async fn renamed(
    admins: &Admins,
    id: &EndpointId,
    alias: Option<&str>,
    card: Option<Result<(), crate::Failure>>,
) -> (RenameEnding, bool) {
    let wrote = Cell::new(false);
    let ending = rename(
        admins,
        id,
        alias,
        card.map(|answer| {
            let wrote = &wrote;
            move || async move {
                wrote.set(true);
                answer
            }
        }),
        &Ticks::new(),
    )
    .await;
    (ending, wrote.get())
}

fn alias_calls(admins: &Admins) -> usize {
    admins
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Aliased(..)))
        .count()
}

/// `renamed` and `unchanged` both let the card be written, after the
/// alias. Mutation: the card written before the alias call (the order
/// check on `calls`), or `Unchanged` stopping the rename.
#[tokio::test]
async fn a_renamed_or_unchanged_alias_is_followed_by_the_card() {
    for (answer, expected) in [
        (AliasChange::Renamed, AliasEnding::Renamed),
        (AliasChange::Unchanged, AliasEnding::Unchanged),
    ] {
        let mut device = Device::new();
        let id = device.added(false);
        device
            .admins
            .with(|s| s.aliases.push_back(Reply::Now(Ok(answer))));
        let (ending, wrote) = renamed(&device.admins, &id, Some("ada2"), Some(Ok(()))).await;
        assert_eq!(
            ending,
            RenameEnding::Done {
                alias: Some(expected),
                card: true
            }
        );
        assert!(wrote);
        assert_eq!(
            device.admins.calls(),
            [Call::Aliased(id.clone(), "ada2".to_owned())]
        );
        assert_eq!(
            rename_outcome(&ending, &id, false).result.map_or(1, |()| 0),
            0
        );
    }
}

/// Each refusal, in the contract's names, and an unknown endpoint, stop
/// the rename with the card closure never run, and are exit 1 naming the
/// reason. Mutation: the alias result ignored before the card.
#[tokio::test]
async fn a_refused_alias_leaves_the_card_unwritten() {
    for reason in AliasRefusal::ALL {
        let mut device = Device::new();
        let id = device.added(false);
        device.admins.with(|s| {
            s.aliases.push_back(Reply::Now(Ok(AliasChange::Refused {
                reason,
                detail: String::new(),
            })));
        });
        let (ending, wrote) = renamed(&device.admins, &id, Some("x"), Some(Ok(()))).await;
        assert_eq!(
            ending,
            RenameEnding::AliasStopped(AliasEnding::Refused(reason))
        );
        assert!(!wrote, "{reason:?}");
        let printed = rename_outcome(&ending, &id, false);
        let failure = printed.result.unwrap_err();
        assert_eq!(failure.code(), 1);
        assert!(failure.message().contains(reason.as_str()), "{reason:?}");
    }
    let mut device = Device::new();
    let id = device.added(false);
    device.admins.with(|s| {
        s.aliases
            .push_back(Reply::Now(Err(TransportError::EndpointUnknown)));
    });
    let (ending, wrote) = renamed(&device.admins, &id, Some("x"), Some(Ok(()))).await;
    assert_eq!(
        ending,
        RenameEnding::AliasStopped(AliasEnding::EndpointUnknown)
    );
    assert!(!wrote);
    assert_eq!(
        rename_outcome(&ending, &id, false)
            .result
            .unwrap_err()
            .code(),
        1
    );
}

/// The first (authored) identity given an alias is SENT to the daemon,
/// which answers `authored`: nothing is checked on this side, and the
/// card is not written. Mutation: a client-side check skipping the call
/// (the call count is then 0).
#[tokio::test]
async fn an_authored_first_identity_with_an_alias_is_refused_by_the_daemons_answer() {
    let device = Device::new();
    device.admins.with(|s| {
        s.aliases.push_back(Reply::Now(Ok(AliasChange::Refused {
            reason: AliasRefusal::Authored,
            detail: String::new(),
        })));
    });
    let (ending, wrote) = renamed(&device.admins, &first(), Some("home"), Some(Ok(()))).await;
    assert_eq!(
        ending,
        RenameEnding::AliasStopped(AliasEnding::Refused(AliasRefusal::Authored))
    );
    assert!(!wrote);
    assert_eq!(alias_calls(&device.admins), 1);
}

/// A name alone sends no alias call at all, and writes the card.
/// Mutation: an alias derived from the name and sent.
#[tokio::test]
async fn a_name_alone_never_touches_the_alias() {
    let mut device = Device::new();
    let id = device.added(false);
    let (ending, wrote) = renamed(&device.admins, &id, None, Some(Ok(()))).await;
    assert_eq!(
        ending,
        RenameEnding::Done {
            alias: None,
            card: true
        }
    );
    assert!(wrote);
    assert!(device.admins.calls().is_empty());
}

/// An alias whose answer is not known (Internal, another error, no
/// answer) is read back from the list: the new alias on this endpoint is
/// `Renamed` (card then written); the old alias, the id missing from the
/// list, a list that fails and a list that never answers all stay `NotKnown`
/// with the card not written; the call is made once. Mutation: a missing
/// id read as "not renamed" or as renamed; a retry of the call.
#[tokio::test]
async fn an_unknown_set_alias_is_read_from_the_list() {
    let unknowns = [
        Reply::Now(Err(TransportError::Internal)),
        Reply::Now(Err(TransportError::Timeout)),
        Reply::Holds,
    ];
    for unknown in unknowns {
        // The daemon applied it and the answer was lost.
        let mut device = Device::new();
        let id = device.added(false);
        device.admins.with(|s| {
            s.aliases.push_back(unknown.clone());
            s.alias_applied = true;
        });
        let (ending, wrote) = renamed(&device.admins, &id, Some("ada2"), Some(Ok(()))).await;
        assert_eq!(
            ending,
            RenameEnding::Done {
                alias: Some(AliasEnding::Renamed),
                card: true
            },
            "{unknown:?}"
        );
        assert!(wrote);
        assert_eq!(alias_calls(&device.admins), 1, "never retried");

        // Not applied: the list shows the old alias.
        let mut device = Device::new();
        let id = device.added(false);
        device.admins.with(|s| s.aliases.push_back(unknown.clone()));
        let (ending, wrote) = renamed(&device.admins, &id, Some("ada2"), Some(Ok(()))).await;
        assert_eq!(ending, RenameEnding::AliasStopped(AliasEnding::NotKnown));
        assert!(!wrote);
        assert_eq!(alias_calls(&device.admins), 1);
        let printed = rename_outcome(&ending, &id, true);
        assert_eq!(printed.result.unwrap_err().code(), 8);
        let line: serde_json::Value = serde_json::from_str(&printed.out).expect("a line");
        assert_eq!(line["ending"], "not_known");
        assert_eq!(line["card"], "not_written");

        // The list lacks the id: not known, never "not renamed".
        let device = Device::new();
        device.admins.with(|s| s.aliases.push_back(unknown.clone()));
        let (ending, wrote) = renamed(
            &device.admins,
            &endpoint_id("gone"),
            Some("ada2"),
            Some(Ok(())),
        )
        .await;
        assert_eq!(ending, RenameEnding::AliasStopped(AliasEnding::NotKnown));
        assert!(!wrote);

        // The list itself fails or never answers.
        for list in [Reply::Now(Err(TransportError::Internal)), Reply::Holds] {
            let mut device = Device::new();
            let id = device.added(false);
            device.admins.with(|s| {
                s.aliases.push_back(unknown.clone());
                s.alias_applied = true;
                s.lists.push_back(list.clone());
            });
            let (ending, wrote) = renamed(&device.admins, &id, Some("ada2"), Some(Ok(()))).await;
            assert_eq!(ending, RenameEnding::AliasStopped(AliasEnding::NotKnown));
            assert!(!wrote);
        }
    }
}

/// The card's own failure, as `card_set` answers it.
fn no_key() -> crate::Failure {
    crate::Failure::Refused("no key".to_owned())
}

/// A card that fails after the alias was renamed is its own ending and
/// exit 9, saying the alias is set, whatever the card's class; a card
/// that fails alone exits by `card set`'s class: a refusal 1, a store that
/// cannot be used 5. Mutation: the failure after the alias reported as
/// exit 1 or as done; the card's failure flattened to a refusal.
#[tokio::test]
async fn a_card_failing_after_the_alias_is_its_own_ending() {
    let mut device = Device::new();
    let id = device.added(false);
    let (ending, wrote) = renamed(&device.admins, &id, Some("ada2"), Some(Err(no_key()))).await;
    assert!(wrote);
    assert_eq!(
        ending,
        RenameEnding::AliasOnly {
            alias: AliasEnding::Renamed,
            why: "no key".to_owned()
        }
    );
    let printed = rename_outcome(&ending, &id, true);
    let failure = printed.result.unwrap_err();
    assert_eq!(failure.code(), 9);
    assert!(
        failure.message().contains("renamed"),
        "{}",
        failure.message()
    );
    assert!(failure.message().contains("not written"));
    let line: serde_json::Value = serde_json::from_str(&printed.out).expect("a line");
    assert_eq!(line["ending"], "alias_only");
    assert_eq!(line["alias"], "renamed");
    assert_eq!(line["card"], "not_written");

    // `unchanged` then a failing card: also its own ending.
    device
        .admins
        .with(|s| s.aliases.push_back(Reply::Now(Ok(AliasChange::Unchanged))));
    let (ending, _) = renamed(&device.admins, &id, Some("ada2"), Some(Err(no_key()))).await;
    assert!(matches!(
        ending,
        RenameEnding::AliasOnly {
            alias: AliasEnding::Unchanged,
            ..
        }
    ));

    // A store failure after the alias: still 9, the alias did change.
    let store = || crate::Failure::Store("the store cannot be used".to_owned());
    let (ending, _) = renamed(&device.admins, &id, Some("ada2"), Some(Err(store()))).await;
    assert_eq!(
        rename_outcome(&ending, &id, false)
            .result
            .unwrap_err()
            .code(),
        9
    );

    // A card alone failing never claims an alias.
    let (ending, _) = renamed(&device.admins, &id, None, Some(Err(no_key()))).await;
    assert_eq!(ending, RenameEnding::CardFailed(no_key()));
    assert_eq!(
        rename_outcome(&ending, &id, false)
            .result
            .unwrap_err()
            .code(),
        1
    );

    // A card alone that the store cannot record exits 5, as `card set`.
    let (ending, _) = renamed(&device.admins, &id, None, Some(Err(store()))).await;
    assert_eq!(ending, RenameEnding::CardFailed(store()));
    let failure = rename_outcome(&ending, &id, false).result.unwrap_err();
    assert_eq!(failure.code(), 5);
    assert_eq!(failure.message(), "the store cannot be used");
}

/// No daemon: nothing was sent, exit 3. Other open failures are not
/// asked, nothing sent, exit 1. Mutation: any other open failure read as
/// `NotKnown` (exit 8) or as no daemon (exit 3).
#[tokio::test]
async fn a_rename_with_no_daemon_sends_nothing() {
    let device = Device::new();
    device
        .admins
        .with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    let ending = rename_alias(&device.admins, &first(), "x", &Ticks::new()).await;
    assert_eq!(ending, AliasEnding::Unreachable);
    assert!(device.admins.calls().is_empty());
    let printed = rename_outcome(&RenameEnding::AliasStopped(ending), &first(), false);
    assert_eq!(printed.result.unwrap_err().code(), 3);

    let device = Device::new();
    device
        .admins
        .with(|s| s.open_fails = Some(TransportError::Internal));
    let ending = rename_alias(&device.admins, &first(), "x", &Ticks::new()).await;
    assert_eq!(ending, AliasEnding::NotAsked);
    assert!(device.admins.calls().is_empty());
    let printed = rename_outcome(&RenameEnding::AliasStopped(ending), &first(), false);
    assert_eq!(printed.result.unwrap_err().code(), 1);
}

/// Each rename ending prints its token and exits by its class: done 0;
/// refused (by the daemon or an unknown endpoint) and not asked 1; a card
/// that failed alone by its own class (refused 1, store 5); no daemon 3
/// with no line, as `identities create`
/// and `remove` print none; alias not known 8; alias set and card not
/// written 9. Mutation: `NotAsked` exiting 3, or no daemon printing a
/// line.
#[test]
fn each_rename_ending_prints_its_token_and_exits_by_its_class() {
    let id = endpoint_id("added");
    let rows: [(RenameEnding, Option<&str>, u8); 11] = [
        (
            RenameEnding::Done {
                alias: Some(AliasEnding::Renamed),
                card: true,
            },
            Some("renamed"),
            0,
        ),
        (
            RenameEnding::Done {
                alias: None,
                card: true,
            },
            Some("renamed"),
            0,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::Refused(AliasRefusal::Authored)),
            Some("refused"),
            1,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::EndpointUnknown),
            Some("refused"),
            1,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::Unreachable),
            None,
            3,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::NotAsked),
            Some("failed"),
            1,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::NotKnown),
            Some("not_known"),
            8,
        ),
        (
            RenameEnding::AliasStopped(AliasEnding::Renamed),
            Some("failed"),
            1,
        ),
        (RenameEnding::CardFailed(no_key()), Some("failed"), 1),
        (
            RenameEnding::CardFailed(crate::Failure::Store("no store".to_owned())),
            Some("failed"),
            5,
        ),
        (
            RenameEnding::AliasOnly {
                alias: AliasEnding::Renamed,
                why: "no key".to_owned(),
            },
            Some("alias_only"),
            9,
        ),
    ];
    for (ending, token, code) in rows {
        let printed = rename_outcome(&ending, &id, true);
        assert_eq!(
            printed
                .result
                .as_ref()
                .map_or_else(crate::Failure::code, |()| 0),
            code,
            "{ending:?}"
        );
        match token {
            Some(token) => {
                let line: serde_json::Value = serde_json::from_str(&printed.out).expect("one line");
                assert_eq!(line["ending"], token, "{ending:?}");
                assert_eq!(line["endpoint"], id.as_str());
            }
            None => assert!(printed.out.is_empty(), "{ending:?}"),
        }
    }
}

/// Done prints its lines and JSON.
#[test]
fn a_done_rename_prints_its_halves() {
    let id = endpoint_id("made");
    let done = RenameEnding::Done {
        alias: Some(AliasEnding::Unchanged),
        card: true,
    };
    let text = rename_outcome(&done, &id, false);
    assert_eq!(
        text.out,
        format!("renamed {}\nalias unchanged\ncard written\n", id.as_str())
    );
    let json = rename_outcome(&done, &id, true);
    let line: serde_json::Value = serde_json::from_str(&json.out).expect("a line");
    assert_eq!(line["ending"], "renamed");
    assert_eq!(line["endpoint"], id.as_str());
    assert_eq!(line["alias"], "unchanged");
    assert_eq!(line["card"], "written");
}
