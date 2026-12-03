// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The transport client's half of "Replace with a new identity"
//! (`design/2026-10-24-identity-key.md` §5.3, §5.4): step 1, the settle of
//! a replaces record, the trust copy and "Which line shows", over a
//! scripted admin port, a real store's replaces record behind a wrapper
//! that can refuse a write, and a real `endpoint-keys/` under a private
//! directory. Everything the client did, on the port, in the store and on
//! the key, goes to one log in the order it was done. Isolation only:
//! what the daemon's add and trust writes do is proved beside them.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::future::Future;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_store::identity_key::{self, CipherFailure, Custody, KeyCipher};
use interweave_human_store::{HumanStore, StoreError, StoreOptions};
use interweave_human_transport_client::{
    ADD_WAIT_MS, CopyEnd, CopyStop, FirstSeed, Local, MintPoint, OtherIdentity, ReadingOthers,
    Replace, ReplaceOutcome, ReplaceStore, TrustCopy, TrustFullLine, which_line,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAddChange, EndpointAddRefusal,
    EndpointAdminView, EndpointRemoveChange, EndpointRemoveRefusal, EndpointSetKind,
    EndpointSource, EndpointTrustView, Generation, LocalAdminPort, TrustAdminView, TrustChange,
    TrustDirection, TrustRefusal, TrustSeed, TrustSource, TrustedPeer,
};
use interweave_profile_config::endpoint_key;
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_config::{AliasError, EndpointAlias, TrustBoundary};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};
use zeroize::Zeroizing;

/// One thing the client did, in the order it did it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Opened(BTreeSet<AdminCapability>),
    Closed,
    Listed,
    Seeded(EndpointId),
    /// `admin.endpoints.add`, and whether the key file stood at its key
    /// path when it was asked.
    Added {
        key: String,
        alias: String,
        kinds: Vec<String>,
        key_file: bool,
    },
    /// `admin.endpoints.remove`, and whether the key file stood.
    Removed {
        endpoint: EndpointId,
        key_file: bool,
    },
    Recorded(EndpointId, EndpointId),
    RecordRefused,
    /// The replacement discarded by its new id, and whether the key file
    /// stood.
    Discarded {
        new: EndpointId,
        key_file: bool,
    },
    Sealed(String),
    SealRefused(String),
    Retired(String),
    TrustRead(EndpointId, TrustDirection),
    TrustSet(EndpointId, TransportIdentity),
}

/// How the next call of a kind is answered.
#[derive(Debug, Clone)]
enum Reply<T> {
    Now(T),
    /// Never answered: the call stays pending until it is dropped.
    Holds,
}

/// One endpoint's trust as the daemon holds it.
#[derive(Debug, Clone)]
struct Sets {
    kind: EndpointSetKind,
    inbound: Vec<TransportIdentity>,
    outbound: Vec<TransportIdentity>,
}

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag refuses one act of the device, set apart"
)]
struct Script {
    steps: Vec<Step>,
    /// The next lists' answers; once empty, `listed`.
    lists: VecDeque<Reply<Result<(), TransportError>>>,
    /// The next adds' answers; once empty, `added` while the key file
    /// stands and `key_missing` while it does not, as the daemon reads it.
    adds: VecDeque<Reply<Result<EndpointAddChange, TransportError>>>,
    /// The next removes' answers; once empty, `removed`.
    removes: VecDeque<Reply<Result<EndpointRemoveChange, TransportError>>>,
    listed: Vec<EndpointAdminView>,
    paths: Option<ProfilePaths>,
    refuse_writes: bool,
    refuse_discards: bool,
    refuse_seals: bool,
    refuse_retires: bool,
    /// Each endpoint's trust.
    trust: BTreeMap<EndpointId, Sets>,
    /// Every trust read answers this error while set.
    trust_reads_fail: Option<TransportError>,
    /// The next trust writes' answers; once empty, `set`, written.
    trust_sets: VecDeque<Reply<Result<TrustChange, TransportError>>>,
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

    fn key_file(&self, endpoint: &EndpointId) -> bool {
        self.with(|s| {
            s.paths
                .as_ref()
                .is_some_and(|p| identity_key::key_path(p, endpoint).exists())
        })
    }

    fn count(&self, f: impl Fn(&Step) -> bool) -> usize {
        self.steps().iter().filter(|s| f(s)).count()
    }
}

#[derive(Clone)]
struct Admins(Log);

struct ScriptedPort {
    log: Log,
    port: LocalAdminPort,
}

impl Drop for ScriptedPort {
    fn drop(&mut self) {
        self.log.push(Step::Closed);
    }
}

impl AdminBinding for Admins {
    type Admin = ScriptedPort;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<ScriptedPort, TransportError>> + Send {
        self.0.push(Step::Opened(capabilities.clone()));
        std::future::ready(Ok(ScriptedPort {
            log: self.0.clone(),
            port: LocalAdminPort::new(
                Generation::parse("identity-replace-admin-port").unwrap(),
                capabilities,
            ),
        }))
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

fn row(peer: &TransportIdentity) -> TrustedPeer {
    TrustedPeer {
        peer: peer.clone(),
        persisted: true,
        source: TrustSource::Administered,
    }
}

impl AdminPort for ScriptedPort {
    fn port(&self) -> &LocalAdminPort {
        &self.port
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        let answer = self.log.with(|s| {
            s.steps.push(Step::Listed);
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
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        let id = endpoint_key::parse_key_file_name(&key).expect("a key file's name");
        let key_file = self.log.key_file(&id);
        let answer = self.log.with(|s| {
            s.steps.push(Step::Added {
                key,
                alias,
                kinds: allowed_client_kinds,
                key_file,
            });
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
        reply(answer)
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        let key_file = self.log.key_file(&endpoint);
        let answer = self.log.with(|s| {
            s.steps.push(Step::Removed { endpoint, key_file });
            s.removes
                .pop_front()
                .unwrap_or(Reply::Now(Ok(EndpointRemoveChange::Removed {
                    revoked_epoch: None,
                })))
        });
        reply(answer)
    }
    fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        self.log.push(Step::Seeded(endpoint));
        std::future::ready(Ok(TrustSeed::Present))
    }
    fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> impl Future<Output = Result<EndpointTrustView, TransportError>> + Send {
        let answer = self.log.with(|s| {
            s.steps.push(Step::TrustRead(endpoint.clone(), direction));
            if let Some(e) = s.trust_reads_fail {
                return Err(e);
            }
            let sets = s
                .trust
                .get(&endpoint)
                .ok_or(TransportError::EndpointUnknown)?;
            let peers = match direction {
                TrustDirection::Inbound => &sets.inbound,
                TrustDirection::Outbound => &sets.outbound,
            };
            Ok(EndpointTrustView {
                set: sets.kind,
                allowed: peers.iter().map(row).collect(),
            })
        });
        std::future::ready(answer)
    }
    fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        assert!(allowed, "the copy only adds");
        let answer = self.log.with(|s| {
            s.steps.push(Step::TrustSet(endpoint.clone(), peer.clone()));
            let answer = s
                .trust_sets
                .pop_front()
                .unwrap_or(Reply::Now(Ok(TrustChange::Set)));
            if let Reply::Now(Ok(TrustChange::Set)) = answer {
                let sets = s.trust.entry(endpoint).or_insert_with(|| own(&[], &[]));
                sets.kind = EndpointSetKind::Own;
                for list in [&mut sets.inbound, &mut sets.outbound] {
                    if !list.contains(&peer) {
                        list.push(peer.clone());
                    }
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

/// The real store's replaces record, each call logged, a write or a
/// discard refused when the script says so.
struct Records {
    store: HumanStore,
    log: Log,
}

impl ReplaceStore for Records {
    fn write_replaces(&mut self, old: &EndpointId, new: &EndpointId) -> Result<(), StoreError> {
        if self.log.with(|s| s.refuse_writes) {
            self.log.push(Step::RecordRefused);
            return Err(StoreError::Degraded);
        }
        self.store.write_replaces(old, new)?;
        self.log.push(Step::Recorded(old.clone(), new.clone()));
        Ok(())
    }

    fn discard_replacement(&mut self, new: &EndpointId) -> Result<Option<EndpointId>, StoreError> {
        if self.log.with(|s| s.refuse_discards) {
            return Err(StoreError::Degraded);
        }
        let key_file = self.log.key_file(new);
        let old = self.store.discard_replacement(new)?;
        self.log.push(Step::Discarded {
            new: new.clone(),
            key_file,
        });
        Ok(old)
    }
}

/// The desktop's custody, its seal and retire logged.
struct Keys(Log);

impl KeyCipher for Keys {
    fn custody(&self) -> Custody {
        Custody::FilesystemOnly
    }
    fn seal(&self, alias: &str, _: &[u8], secret: &[u8; 32]) -> Result<Vec<u8>, CipherFailure> {
        if self.0.with(|s| s.refuse_seals) {
            self.0.push(Step::SealRefused(alias.to_owned()));
            return Err(CipherFailure::KeyUnavailable);
        }
        self.0.push(Step::Sealed(alias.to_owned()));
        Ok(secret.to_vec())
    }
    fn open(&self, _: &str, _: &[u8], sealed: &[u8]) -> Result<Zeroizing<[u8; 32]>, CipherFailure> {
        let secret: [u8; 32] = sealed.try_into().map_err(|_| CipherFailure::Unauthentic)?;
        Ok(Zeroizing::new(secret))
    }
    fn retire(&self, alias: &str) -> Result<(), CipherFailure> {
        if self.0.with(|s| s.refuse_retires) {
            return Err(CipherFailure::KeyUnavailable);
        }
        self.0.push(Step::Retired(alias.to_owned()));
        Ok(())
    }
}

/// A test's alias rule: the name lowercased, `-2`, `-3` … past the
/// aliases in use. app-core's rule is proved beside it.
fn rule(name: &str, in_use: &[EndpointAlias]) -> Result<EndpointAlias, AliasError> {
    let base = name.to_ascii_lowercase();
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        if !in_use.iter().any(|a| a.as_str() == candidate) {
            return EndpointAlias::parse(candidate);
        }
        n += 1;
    }
}

const KIND: &str = "human-client";

struct Device {
    _dir: tempfile::TempDir,
    paths: ProfilePaths,
    records: Records,
    keys: Keys,
    log: Log,
    old: EndpointId,
}

impl Device {
    fn new() -> Self {
        let dir = common::private_tempdir();
        let boundary = TrustBoundary::new(dir.path()).expect("a boundary");
        let paths = ProfilePaths::resolve_embedded("default", boundary).expect("paths");
        let log = Log::default();
        log.with(|s| s.paths = Some(paths.clone()));
        let old = endpoint_id("human");
        let store = HumanStore::open_in_memory(&old, StoreOptions::default()).expect("store");
        Self {
            _dir: dir,
            paths,
            records: Records {
                store,
                log: log.clone(),
            },
            keys: Keys(log.clone()),
            log,
            old,
        }
    }

    fn admins(&self) -> Arc<Admins> {
        Arc::new(Admins(self.log.clone()))
    }

    fn mint(&self, name: &str) -> Replace<Admins> {
        Replace::mint(
            self.admins(),
            vec![KIND.to_owned()],
            rule,
            self.old.clone(),
            name,
        )
    }

    fn settle(&self, new: &EndpointId, name: &str) -> Replace<Admins> {
        Replace::settle(
            self.admins(),
            vec![KIND.to_owned()],
            rule,
            new.clone(),
            name,
        )
    }

    fn poll(&mut self, replace: &mut Replace<Admins>, now: u64) -> Option<ReplaceOutcome> {
        let mut local = Local {
            store: &mut self.records,
            paths: &self.paths,
            cipher: &self.keys,
        };
        replace.poll(now, &mut local)
    }

    /// Run to its end without waiting.
    fn run(&mut self, mut replace: Replace<Admins>) -> (ReplaceOutcome, Option<EndpointId>) {
        let outcome = self.poll(&mut replace, 0).expect("it ends without waiting");
        (outcome, replace.new_identity().cloned())
    }

    /// A record whose add was left ahead: the key sealed at the new
    /// identity's key path and the record naming it, as a step 1 cut
    /// after its seal leaves them.
    fn left_ahead(&mut self) -> EndpointId {
        let new = identity_key::create(&self.paths, &self.keys)
            .expect("a key")
            .endpoint()
            .clone();
        self.records
            .store
            .write_replaces(&self.old, &new)
            .expect("a record");
        self.log.with(|s| s.steps.clear());
        new
    }

    fn records(&self) -> Vec<(EndpointId, EndpointId)> {
        self.records
            .store
            .replaces()
            .expect("the record reads")
            .into_iter()
            .map(|r| (r.old, r.new))
            .collect()
    }

    fn key_file(&self, endpoint: &EndpointId) -> bool {
        identity_key::key_path(&self.paths, endpoint).exists()
    }

    fn keys_dir(&self) -> std::path::PathBuf {
        self.paths.state_dir().join(endpoint_key::ENDPOINT_KEYS_DIR)
    }

    fn script(&self, f: impl FnOnce(&mut Script)) {
        self.log.with(f);
    }

    fn steps(&self) -> Vec<Step> {
        self.log.steps()
    }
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

fn refused(reason: EndpointAddRefusal) -> Reply<Result<EndpointAddChange, TransportError>> {
    Reply::Now(Ok(EndpointAddChange::Refused {
        reason,
        detail: String::new(),
    }))
}

fn position(steps: &[Step], f: impl Fn(&Step) -> bool) -> usize {
    steps
        .iter()
        .position(f)
        .unwrap_or_else(|| panic!("the step was taken: {steps:?}"))
}

fn added(steps: &[Step]) -> Vec<&Step> {
    steps
        .iter()
        .filter(|s| matches!(s, Step::Added { .. }))
        .collect()
}

fn removed(steps: &[Step]) -> usize {
    steps
        .iter()
        .filter(|s| matches!(s, Step::Removed { .. }))
        .count()
}

// ---- step 1 ---------------------------------------------------------------

#[test]
fn the_record_is_written_before_the_key_is_sealed_and_the_seal_before_the_add() {
    let mut device = Device::new();
    let (outcome, new) = device.run(device.mint("Anna"));
    let new = new.expect("the record was written");
    assert_eq!(
        outcome,
        ReplaceOutcome::Registered {
            new: new.clone(),
            alias: Some("anna".to_owned()),
        }
    );
    let steps = device.steps();
    let recorded = position(&steps, |s| matches!(s, Step::Recorded(..)));
    let sealed = position(&steps, |s| matches!(s, Step::Sealed(_)));
    let listed = position(&steps, |s| *s == Step::Listed);
    let add = position(&steps, |s| matches!(s, Step::Added { .. }));
    assert!(recorded < sealed, "the record before the seal: {steps:?}");
    assert!(sealed < listed && listed < add, "the seal before the add");
    assert_eq!(
        steps[add],
        Step::Added {
            key: endpoint_key::key_file_name(&new),
            alias: "anna".to_owned(),
            kinds: vec![KIND.to_owned()],
            key_file: true,
        }
    );
    assert_eq!(
        steps[recorded],
        Step::Recorded(device.old.clone(), new.clone())
    );
    assert_eq!(device.records(), vec![(device.old.clone(), new.clone())]);
    assert!(device.key_file(&new));
}

#[test]
fn a_record_that_cannot_be_written_seals_nothing_and_sends_no_add() {
    let mut device = Device::new();
    device.script(|s| s.refuse_writes = true);
    let (outcome, new) = device.run(device.mint("Anna"));
    assert_eq!(outcome, ReplaceOutcome::Failed);
    assert_eq!(new, None, "no record names a new identity");
    let steps = device.steps();
    assert_eq!(
        steps,
        vec![Step::RecordRefused],
        "nothing sealed, nothing sent"
    );
    assert!(
        std::fs::read_dir(device.keys_dir()).map_or(true, |mut d| d.next().is_none()),
        "no key file"
    );
    assert!(device.records().is_empty());
}

#[test]
fn a_seal_that_fails_after_the_record_empties_the_key_path_and_settles_at_once() {
    let mut device = Device::new();
    device.script(|s| s.refuse_seals = true);
    let (outcome, new) = device.run(device.mint("Anna"));
    let new = new.expect("the record was written");
    assert_eq!(outcome, ReplaceOutcome::Failed);
    let steps = device.steps();
    let recorded = position(&steps, |s| matches!(s, Step::Recorded(..)));
    let seal = position(&steps, |s| matches!(s, Step::SealRefused(_)));
    let retired = position(&steps, |s| matches!(s, Step::Retired(_)));
    let add = position(&steps, |s| matches!(s, Step::Added { .. }));
    let remove = position(&steps, |s| matches!(s, Step::Removed { .. }));
    let discard = position(&steps, |s| matches!(s, Step::Discarded { .. }));
    assert!(
        recorded < seal && seal < retired && retired < add,
        "{steps:?}"
    );
    assert!(add < remove && remove < discard);
    assert!(
        matches!(
            &steps[add],
            Step::Added {
                key_file: false,
                ..
            }
        ),
        "the add finds no key"
    );
    assert_eq!(
        steps[discard],
        Step::Discarded {
            new: new.clone(),
            key_file: false
        }
    );
    assert!(device.records().is_empty(), "no record is left");
}

#[test]
fn a_seal_that_fails_with_a_key_path_that_cannot_be_emptied_keeps_the_record_and_sends_no_add() {
    let mut device = Device::new();
    device.script(|s| {
        s.refuse_seals = true;
        s.refuse_retires = true;
    });
    let (outcome, new) = device.run(device.mint("Anna"));
    let new = new.expect("the record was written");
    assert_eq!(outcome, ReplaceOutcome::Unknown { new: new.clone() });
    let steps = device.steps();
    assert!(added(&steps).is_empty(), "no add: {steps:?}");
    assert_eq!(removed(&steps), 0);
    assert!(!steps.contains(&Step::Listed));
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn a_failed_list_in_step_1_reads_as_empty_and_the_add_is_sent() {
    for answer in [
        Reply::Now(Err(TransportError::BackendUnavailable)),
        Reply::Holds,
    ] {
        let mut device = Device::new();
        let held = matches!(answer, Reply::Holds);
        device.script(|s| {
            s.lists.push_back(answer);
            s.listed = vec![view(&endpoint_id("other"), "anna")];
        });
        let mut replace = device.mint("Anna");
        let outcome = if held {
            assert_eq!(device.poll(&mut replace, 0), None, "the list is waited for");
            device.poll(&mut replace, ADD_WAIT_MS)
        } else {
            device.poll(&mut replace, 0)
        };
        let new = replace.new_identity().cloned().unwrap();
        assert_eq!(
            outcome,
            Some(ReplaceOutcome::Registered {
                new,
                alias: Some("anna".to_owned()),
            }),
            "the alias is chosen past nothing"
        );
    }
}

#[test]
fn the_alias_is_chosen_past_the_aliases_the_list_holds() {
    let mut device = Device::new();
    device.script(|s| s.listed = vec![view(&endpoint_id("other"), "anna")]);
    let (outcome, new) = device.run(device.mint("Anna"));
    assert_eq!(
        outcome,
        ReplaceOutcome::Registered {
            new: new.unwrap(),
            alias: Some("anna-2".to_owned()),
        }
    );
}

#[test]
fn an_unchanged_add_registers_the_new_identity() {
    let mut device = Device::new();
    let mut replace = device.mint("Anna");
    // Answered for whichever id the key derives.
    device.script(|s| s.adds.push_back(Reply::Holds));
    assert_eq!(device.poll(&mut replace, 0), None);
    let new = replace.new_identity().cloned().unwrap();
    // The held add, dropped at the wait, is an answer not known; a fresh
    // settle's add answered `unchanged` registers it.
    assert_eq!(
        device.poll(&mut replace, ADD_WAIT_MS),
        Some(ReplaceOutcome::Unknown { new: new.clone() })
    );
    device.script(|s| {
        s.adds
            .push_back(Reply::Now(Ok(EndpointAddChange::Unchanged(new.clone()))));
    });
    let (outcome, _) = device.run(device.settle(&new, "Anna"));
    assert_eq!(
        outcome,
        ReplaceOutcome::Registered {
            new,
            alias: Some("anna".to_owned()),
        }
    );
}

#[test]
fn a_refused_add_empties_the_key_path_before_the_remove_and_discards_after_it() {
    for reason in [
        EndpointAddRefusal::AliasTaken,
        EndpointAddRefusal::Exists,
        EndpointAddRefusal::KeyMissing,
        EndpointAddRefusal::Bound,
    ] {
        let mut device = Device::new();
        device.script(|s| s.adds.push_back(refused(reason)));
        let (outcome, new) = device.run(device.mint("Anna"));
        let new = new.unwrap();
        assert_eq!(outcome, ReplaceOutcome::Failed, "{reason:?}");
        let steps = device.steps();
        let add = position(&steps, |s| matches!(s, Step::Added { .. }));
        let retired = position(&steps, |s| matches!(s, Step::Retired(_)));
        let remove = position(&steps, |s| matches!(s, Step::Removed { .. }));
        let discard = position(&steps, |s| matches!(s, Step::Discarded { .. }));
        assert!(
            add < retired && retired < remove && remove < discard,
            "{steps:?}"
        );
        assert_eq!(
            steps[remove],
            Step::Removed {
                endpoint: new.clone(),
                key_file: false,
            },
            "the remove is sent once the key path is empty"
        );
        assert!(!device.key_file(&new));
        assert!(device.records().is_empty(), "the record is discarded");
    }
}

#[test]
fn a_remove_answered_endpoint_unknown_discards_the_record() {
    let mut device = Device::new();
    device.script(|s| {
        s.adds.push_back(refused(EndpointAddRefusal::AliasTaken));
        s.removes
            .push_back(Reply::Now(Err(TransportError::EndpointUnknown)));
    });
    let (outcome, _) = device.run(device.mint("Anna"));
    assert_eq!(outcome, ReplaceOutcome::Failed);
    assert!(device.records().is_empty());
}

#[test]
fn a_refused_add_with_a_key_path_that_cannot_be_emptied_sends_no_remove_and_keeps_the_record() {
    // A record and its sealed key, settled with the key file in a
    // directory nobody may delete from.
    let mut device = Device::new();
    let new = device.left_ahead();
    device.script(|s| s.adds.push_back(refused(EndpointAddRefusal::AliasTaken)));
    let (outcome, _) = {
        let dir = device.keys_dir();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        let ran = device.run(device.settle(&new, "Anna"));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        ran
    };
    assert_eq!(outcome, ReplaceOutcome::Unknown { new: new.clone() });
    assert!(device.key_file(&new), "the key file stands");
    assert_eq!(removed(&device.steps()), 0, "no remove");
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn a_refused_add_whose_platform_key_cannot_be_retired_sends_no_remove_and_keeps_the_record() {
    let mut device = Device::new();
    device.script(|s| {
        s.adds.push_back(refused(EndpointAddRefusal::Exists));
        s.refuse_retires = true;
    });
    let (outcome, new) = device.run(device.mint("Anna"));
    let new = new.unwrap();
    assert_eq!(outcome, ReplaceOutcome::Unknown { new: new.clone() });
    assert_eq!(removed(&device.steps()), 0, "no remove");
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn a_refused_remove_keeps_the_record() {
    for answer in [
        Reply::Now(Ok(EndpointRemoveChange::Refused {
            reason: EndpointRemoveRefusal::Authored,
            detail: String::new(),
        })),
        Reply::Now(Err(TransportError::BackendUnavailable)),
        Reply::Holds,
    ] {
        let mut device = Device::new();
        let held = matches!(answer, Reply::Holds);
        device.script(|s| {
            s.adds.push_back(refused(EndpointAddRefusal::AliasTaken));
            s.removes.push_back(answer);
        });
        let mut replace = device.mint("Anna");
        let outcome = if held {
            assert_eq!(device.poll(&mut replace, 0), None);
            device.poll(&mut replace, ADD_WAIT_MS)
        } else {
            device.poll(&mut replace, 0)
        };
        let new = replace.new_identity().cloned().unwrap();
        assert_eq!(outcome, Some(ReplaceOutcome::Unknown { new: new.clone() }));
        assert_eq!(device.records(), vec![(device.old.clone(), new)]);
        assert_eq!(device.log.count(|s| matches!(s, Step::Discarded { .. })), 0);
    }
}

#[test]
fn a_discard_that_fails_keeps_the_record_and_is_not_known() {
    let mut device = Device::new();
    device.script(|s| {
        s.adds.push_back(refused(EndpointAddRefusal::AliasTaken));
        s.refuse_discards = true;
    });
    let (outcome, new) = device.run(device.mint("Anna"));
    let new = new.unwrap();
    assert_eq!(outcome, ReplaceOutcome::Unknown { new: new.clone() });
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn any_other_add_answer_keeps_the_record_and_the_key() {
    for answer in [
        Reply::Now(Err(TransportError::BackendUnavailable)),
        Reply::Now(Err(TransportError::InvalidArgument)),
        Reply::Now(Err(TransportError::Internal)),
        Reply::Holds,
    ] {
        let mut device = Device::new();
        let held = matches!(answer, Reply::Holds);
        device.script(|s| s.adds.push_back(answer));
        let mut replace = device.mint("Anna");
        let outcome = if held {
            assert_eq!(device.poll(&mut replace, 0), None);
            assert_eq!(device.poll(&mut replace, ADD_WAIT_MS - 1), None);
            device.poll(&mut replace, ADD_WAIT_MS)
        } else {
            device.poll(&mut replace, 0)
        };
        let new = replace.new_identity().cloned().unwrap();
        assert_eq!(outcome, Some(ReplaceOutcome::Unknown { new: new.clone() }));
        assert!(device.key_file(&new), "the key stays");
        assert_eq!(removed(&device.steps()), 0, "no remove");
        assert_eq!(device.records(), vec![(device.old.clone(), new)]);
    }
}

#[test]
fn an_add_unanswered_for_the_wait_closes_its_connection() {
    let mut device = Device::new();
    device.script(|s| s.adds.push_back(Reply::Holds));
    let mut replace = device.mint("Anna");
    assert_eq!(device.poll(&mut replace, 0), None);
    let opened = device.log.count(|s| matches!(s, Step::Opened(_)));
    let closed = device.log.count(|s| *s == Step::Closed);
    assert_eq!(opened, closed + 1, "the add's connection is open");
    let _ = device.poll(&mut replace, ADD_WAIT_MS);
    assert_eq!(
        device.log.count(|s| *s == Step::Closed),
        opened,
        "every connection closed"
    );
}

// ---- the settle -----------------------------------------------------------

#[test]
fn an_unlisted_new_identity_is_added_again_and_never_discarded_on_the_list_alone() {
    // An add left ahead of the running device: the key file at its key
    // path, the list without the id.
    let mut device = Device::new();
    let new = device.left_ahead();
    device.script(|s| s.listed = vec![view(&endpoint_id("other"), "bob")]);
    let (outcome, _) = device.run(device.settle(&new, "Bob"));
    assert_eq!(
        outcome,
        ReplaceOutcome::Registered {
            new: new.clone(),
            alias: Some("bob-2".to_owned()),
        },
        "the alias chosen again from the name as it is now"
    );
    let steps = device.steps();
    assert_eq!(
        added(&steps),
        vec![&Step::Added {
            key: endpoint_key::key_file_name(&new),
            alias: "bob-2".to_owned(),
            kinds: vec![KIND.to_owned()],
            key_file: true,
        }]
    );
    assert_eq!(removed(&steps), 0);
    assert!(device.key_file(&new));
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn an_unlisted_new_identity_whose_add_is_refused_exists_is_discarded() {
    // The entry left ahead carries an alias the settle no longer chooses.
    let mut device = Device::new();
    let new = device.left_ahead();
    device.script(|s| s.adds.push_back(refused(EndpointAddRefusal::Exists)));
    let (outcome, _) = device.run(device.settle(&new, "Renamed"));
    assert_eq!(outcome, ReplaceOutcome::Failed);
    assert!(!device.key_file(&new));
    assert!(device.records().is_empty());
}

#[test]
fn a_listed_new_identity_with_its_key_is_registered_and_no_add_is_sent() {
    let mut device = Device::new();
    let new = device.left_ahead();
    device.script(|s| s.listed = vec![view(&new, "anna")]);
    let (outcome, _) = device.run(device.settle(&new, "Anna"));
    assert_eq!(
        outcome,
        ReplaceOutcome::Registered {
            new: new.clone(),
            alias: Some("anna".to_owned()),
        }
    );
    assert!(added(&device.steps()).is_empty());
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn a_listed_new_identity_without_its_key_is_new_key_missing() {
    let mut device = Device::new();
    let new = device.left_ahead();
    std::fs::remove_file(identity_key::key_path(&device.paths, &new)).unwrap();
    device.script(|s| s.listed = vec![view(&new, "anna")]);
    let (outcome, _) = device.run(device.settle(&new, "Anna"));
    assert_eq!(outcome, ReplaceOutcome::NewKeyMissing { new: new.clone() });
    let steps = device.steps();
    assert!(added(&steps).is_empty());
    assert_eq!(removed(&steps), 0);
    assert_eq!(device.records(), vec![(device.old.clone(), new)]);
}

#[test]
fn a_settle_whose_list_failed_keeps_the_record_and_sends_no_add() {
    for answer in [
        Reply::Now(Err(TransportError::BackendUnavailable)),
        Reply::Holds,
    ] {
        let mut device = Device::new();
        let new = device.left_ahead();
        let held = matches!(answer, Reply::Holds);
        device.script(|s| s.lists.push_back(answer));
        let mut replace = device.settle(&new, "Anna");
        let outcome = if held {
            assert_eq!(device.poll(&mut replace, 0), None);
            device.poll(&mut replace, ADD_WAIT_MS)
        } else {
            device.poll(&mut replace, 0)
        };
        assert_eq!(outcome, Some(ReplaceOutcome::Unknown { new: new.clone() }));
        assert!(added(&device.steps()).is_empty());
        assert_eq!(device.records(), vec![(device.old.clone(), new)]);
    }
}

#[test]
fn a_settle_of_a_record_cut_before_its_seal_ends_failed() {
    // The record written, no key sealed: the add is refused `key_missing`.
    let mut device = Device::new();
    let new = endpoint_id("never-sealed");
    device
        .records
        .store
        .write_replaces(&device.old, &new)
        .unwrap();
    let (outcome, _) = device.run(device.settle(&new, "Anna"));
    assert_eq!(outcome, ReplaceOutcome::Failed);
    let steps = device.steps();
    assert!(matches!(
        added(&steps)[..],
        [Step::Added {
            key_file: false,
            ..
        }]
    ));
    assert!(device.records().is_empty());
}

/// The points a caller's test build cuts step 1 at are told in order, each
/// once the device has done what it names and before the next act: at
/// `KeyGenerated` nothing is recorded, at `Recorded` the record is written
/// and nothing sealed, at `Sealed` the key is sealed and nothing listed or
/// added. A settle tells none. Mutations: `Recorded` told before the
/// write -- its step list lacks the record; `Sealed` told after the list
/// starts -- its step list holds `Listed`; a settle told `KeyGenerated` --
/// its list is not empty.
#[test]
fn each_mint_point_is_told_as_it_is_passed_and_none_on_a_settle() {
    type Seen = Vec<(MintPoint, Vec<Step>)>;
    let mut device = Device::new();
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let (log, into) = (device.log.clone(), Arc::clone(&seen));
    let mint = device.mint("Anna").observing(Box::new(move |point| {
        into.lock().unwrap().push((point, log.steps()));
    }));
    let (outcome, new) = device.run(mint);
    assert!(matches!(outcome, ReplaceOutcome::Registered { .. }));
    let new = new.expect("a record");
    let seen = seen.lock().unwrap().clone();
    let points: Vec<MintPoint> = seen.iter().map(|(p, _)| *p).collect();
    assert_eq!(
        points,
        [
            MintPoint::KeyGenerated,
            MintPoint::Recorded,
            MintPoint::Sealed
        ]
    );
    let recorded = |steps: &[Step]| steps.iter().any(|s| matches!(s, Step::Recorded(..)));
    let sealed = |steps: &[Step]| steps.iter().any(|s| matches!(s, Step::Sealed(_)));
    let sent = |steps: &[Step]| {
        steps
            .iter()
            .any(|s| *s == Step::Listed || matches!(s, Step::Added { .. }))
    };
    let (_, at_key) = &seen[0];
    assert!(!recorded(at_key) && !sealed(at_key) && !sent(at_key));
    let (_, at_record) = &seen[1];
    assert!(recorded(at_record) && !sealed(at_record) && !sent(at_record));
    let (_, at_seal) = &seen[2];
    assert!(recorded(at_seal) && sealed(at_seal) && !sent(at_seal));

    let told: Arc<Mutex<Vec<MintPoint>>> = Arc::default();
    let into = Arc::clone(&told);
    let settle = device
        .settle(&new, "Anna")
        .observing(Box::new(move |point| into.lock().unwrap().push(point)));
    device.run(settle);
    assert!(told.lock().unwrap().is_empty(), "a settle passes no point");
}

fn peers(n: usize) -> Vec<TransportIdentity> {
    let mut peers: Vec<TransportIdentity> = (0..n)
        .map(|_| ProfileIdentity::generate().transport_identity().unwrap())
        .collect();
    peers.sort();
    peers
}

fn own(inbound: &[TransportIdentity], outbound: &[TransportIdentity]) -> Sets {
    Sets {
        kind: EndpointSetKind::Own,
        inbound: inbound.to_vec(),
        outbound: outbound.to_vec(),
    }
}

struct Copying {
    log: Log,
    old: EndpointId,
    new: EndpointId,
}

impl Copying {
    fn new(old: Sets, new: Sets) -> Self {
        let log = Log::default();
        let (o, n) = (endpoint_id("old"), endpoint_id("new"));
        log.with(|s| {
            s.trust.insert(o.clone(), old);
            s.trust.insert(n.clone(), new);
        });
        Self {
            log,
            old: o,
            new: n,
        }
    }

    fn copy(&self, seed: Option<FirstSeed>) -> TrustCopy<Admins> {
        TrustCopy::new(
            &Arc::new(Admins(self.log.clone())),
            self.old.clone(),
            self.new.clone(),
            seed,
            0,
        )
    }

    fn run(&self) -> CopyEnd {
        self.copy(None).poll(0).expect("it ends without waiting")
    }

    fn held(&self, endpoint: &EndpointId) -> Sets {
        self.log.with(|s| s.trust[endpoint].clone())
    }

    fn writes(&self) -> Vec<TransportIdentity> {
        self.log
            .steps()
            .into_iter()
            .filter_map(|s| match s {
                Step::TrustSet(_, peer) => Some(peer),
                _ => None,
            })
            .collect()
    }
}

/// The old identity's lists: the inbound one in the reverse of the peers'
/// order, the outbound one in their order, so neither a sort nor the
/// outbound answer's order is the inbound answer's. `p[3]` is in the
/// inbound list alone and `p[4]` in the outbound one alone.
fn old_lists(p: &[TransportIdentity]) -> Sets {
    own(
        &[p[3].clone(), p[2].clone(), p[1].clone(), p[0].clone()],
        &[p[0].clone(), p[1].clone(), p[2].clone(), p[4].clone()],
    )
}

#[test]
fn the_copy_writes_the_peers_both_old_lists_hold_in_the_inbound_order_on_one_connection() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    assert_eq!(copying.run(), CopyEnd::Copied { copied: 3 });
    let both = vec![p[2].clone(), p[1].clone(), p[0].clone()];
    assert_eq!(copying.writes(), both, "inbound order, one-list peers left");
    let new = copying.held(&copying.new);
    assert_eq!(new.inbound, both, "both directions written per peer");
    assert_eq!(new.outbound, both);
    let steps = copying.log.steps();
    assert_eq!(
        steps
            .iter()
            .filter(|s| matches!(s, Step::Opened(_)))
            .collect::<Vec<_>>(),
        vec![&Step::Opened(BTreeSet::from([AdminCapability::Trust]))],
        "one admin.trust connection"
    );
    assert_eq!(steps.last(), Some(&Step::Closed), "closed at the end");
    // The old identity is only read.
    assert_eq!(copying.held(&copying.old).inbound, old_lists(&p).inbound);
}

#[test]
fn a_copy_stopped_part_way_holds_the_first_peers_and_no_others() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    copying.log.with(|s| {
        s.trust_sets.extend([
            Reply::Now(Ok(TrustChange::Set)),
            Reply::Now(Err(TransportError::InvalidArgument)),
        ]);
    });
    assert_eq!(copying.run(), CopyEnd::Full { copied: 1 });
    let new = copying.held(&copying.new);
    assert_eq!(
        new.inbound,
        vec![p[2].clone()],
        "the first peer and no other"
    );
    assert_eq!(new.outbound, vec![p[2].clone()]);
    assert_eq!(
        copying.writes(),
        vec![p[2].clone(), p[1].clone()],
        "no write after the refusal"
    );
}

/// A caller's cut after the n-th peer stands for a kill there: each count
/// is told once its write is answered and before the next write is sent,
/// and a refused write is told nothing. Mutations: the count told before
/// the write's answer -- the first sees no write; told after the next
/// write -- it sees two; told on a refusal -- a third count appears.
#[test]
fn each_written_peer_is_told_before_the_next_write() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    copying.log.with(|s| {
        s.trust_sets.extend([
            Reply::Now(Ok(TrustChange::Set)),
            Reply::Now(Ok(TrustChange::Set)),
            Reply::Now(Err(TransportError::InvalidArgument)),
        ]);
    });
    let seen: Arc<Mutex<Vec<(usize, usize)>>> = Arc::default();
    let (log, into) = (copying.log.clone(), Arc::clone(&seen));
    let mut copy = copying.copy(None).observing(Box::new(move |n| {
        let writes = log
            .steps()
            .iter()
            .filter(|s| matches!(s, Step::TrustSet(..)))
            .count();
        into.lock().unwrap().push((n, writes));
    }));
    assert_eq!(copy.poll(0), Some(CopyEnd::Full { copied: 2 }));
    assert_eq!(*seen.lock().unwrap(), [(1, 1), (2, 2)]);
}

#[test]
fn a_copy_run_again_writes_only_the_peers_not_yet_held() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    copying.log.with(|s| {
        s.trust_sets.extend([
            Reply::Now(Ok(TrustChange::Set)),
            Reply::Now(Err(TransportError::InvalidArgument)),
        ]);
    });
    assert_eq!(copying.run(), CopyEnd::Full { copied: 1 });
    copying.log.with(|s| s.steps.clear());
    assert_eq!(copying.run(), CopyEnd::Copied { copied: 2 });
    assert_eq!(copying.writes(), vec![p[1].clone(), p[0].clone()]);
    let both = vec![p[2].clone(), p[1].clone(), p[0].clone()];
    assert_eq!(copying.held(&copying.new).inbound, both);
    copying.log.with(|s| s.steps.clear());
    assert_eq!(copying.run(), CopyEnd::Copied { copied: 0 }, "nothing left");
    assert!(copying.writes().is_empty());
}

#[test]
fn a_peer_the_new_identity_holds_in_one_list_alone_is_written() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[p[1].clone()]));
    assert_eq!(copying.run(), CopyEnd::Copied { copied: 3 });
    assert_eq!(
        copying.writes(),
        vec![p[2].clone(), p[1].clone(), p[0].clone()]
    );
}

#[test]
fn a_copy_stops_at_any_other_refusal() {
    let cases = [
        (
            Reply::Now(Ok(TrustChange::Refused(TrustRefusal::Superseded))),
            CopyStop::Refused(TrustRefusal::Superseded),
        ),
        (
            Reply::Now(Err(TransportError::Internal)),
            CopyStop::Error(TransportError::Internal),
        ),
        (
            Reply::Now(Err(TransportError::EndpointUnknown)),
            CopyStop::Error(TransportError::EndpointUnknown),
        ),
    ];
    for (answer, why) in cases {
        let p = peers(5);
        let copying = Copying::new(old_lists(&p), own(&[], &[]));
        copying.log.with(|s| {
            s.trust_sets
                .extend([Reply::Now(Ok(TrustChange::Set)), answer]);
        });
        assert_eq!(copying.run(), CopyEnd::Stopped { copied: 1, why });
        assert_eq!(copying.writes().len(), 2, "no write after it");
        assert_eq!(copying.held(&copying.new).inbound, vec![p[2].clone()]);
    }
}

#[test]
fn a_write_unanswered_for_the_wait_stops_the_copy_and_closes_its_connection() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    copying.log.with(|s| {
        s.trust_sets
            .extend([Reply::Now(Ok(TrustChange::Set)), Reply::Holds]);
    });
    let mut copy = copying.copy(None);
    assert_eq!(copy.poll(10), None);
    // Each write waits from when it was sent.
    assert_eq!(copy.poll(ADD_WAIT_MS + 9), None);
    assert_eq!(
        copy.poll(ADD_WAIT_MS + 10),
        Some(CopyEnd::Stopped {
            copied: 1,
            why: CopyStop::NoAnswer,
        })
    );
    assert_eq!(copying.log.steps().last(), Some(&Step::Closed));
}

#[test]
fn a_copy_whose_read_fails_writes_nothing() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    copying
        .log
        .with(|s| s.trust_reads_fail = Some(TransportError::BackendUnavailable));
    assert_eq!(
        copying.run(),
        CopyEnd::Stopped {
            copied: 0,
            why: CopyStop::Error(TransportError::BackendUnavailable),
        }
    );
    assert!(copying.writes().is_empty());
}

#[test]
fn a_copy_asks_the_seed_first_where_given() {
    let p = peers(5);
    let copying = Copying::new(old_lists(&p), own(&[], &[]));
    let seed = FirstSeed::new(endpoint_id("first"));
    let end = copying.copy(Some(seed.clone())).poll(0);
    assert_eq!(end, Some(CopyEnd::Copied { copied: 3 }));
    let steps = copying.log.steps();
    assert_eq!(steps[1], Step::Seeded(endpoint_id("first")), "{steps:?}");
    assert!(seed.answered());
}

// ---- which line shows -----------------------------------------------------

fn other(
    first: bool,
    inbound: EndpointSetKind,
    outbound: EndpointSetKind,
    trusted: usize,
) -> OtherIdentity {
    OtherIdentity {
        endpoint: endpoint_id(if first { "first" } else { "added" }),
        first,
        inbound,
        outbound,
        trusted,
    }
}

use EndpointSetKind::{Authored, Inherited, Own};

#[test]
fn where_that_read_is_not_answered_the_page_shows_key_replace_unfinished_alone() {
    // "where that read is not answered, the page shows
    // `KeyReplaceUnfinished` alone"
    assert_eq!(which_line(None), TrustFullLine::Unread);
}

#[test]
fn an_identity_with_its_own_set_trusting_a_peer_shows_key_replace_trust_full() {
    // "where at least one of them with its own set trusts at least one
    // peer, the page shows `KeyReplaceTrustFull`"; and
    // `KeyReplaceTrustFullRemove` "only where the node has such an
    // identity" (an added one other than these two).
    let others = [other(false, Own, Own, 1)];
    assert_eq!(
        which_line(Some(&others)),
        TrustFullLine::Full { remove_line: true }
    );
    // The first identity, turned off, with its own set, trusting a peer.
    let others = [other(true, Own, Own, 2)];
    assert_eq!(
        which_line(Some(&others)),
        TrustFullLine::Full { remove_line: false },
        "\"where the only other identity is the first one ... the line is not shown\""
    );
    // An added identity that trusts nobody still offers its removal.
    let others = [other(true, Own, Own, 2), other(false, Own, Own, 0)];
    assert_eq!(
        which_line(Some(&others)),
        TrustFullLine::Full { remove_line: true }
    );
}

#[test]
fn key_replace_trust_full_wins_over_an_inherited_first_identity() {
    // The first bullet decides wherever one identity with its own set
    // trusts a peer, the first identity's inherited peers notwithstanding.
    let others = [
        other(true, Inherited, Inherited, 3),
        other(false, Own, Own, 1),
    ];
    assert_eq!(
        which_line(Some(&others)),
        TrustFullLine::Full { remove_line: true }
    );
}

#[test]
fn no_identity_trusting_anyone_shows_key_replace_trust_full_outside() {
    // "where none of them with its own set trusts anyone, and the first
    // identity, where it is not this one and has no own set, shows no peer
    // as trusted ... the page shows `KeyReplaceTrustFullOutside`"
    for others in [
        vec![],
        vec![other(true, Own, Own, 0)],
        vec![
            other(true, Inherited, Inherited, 0),
            other(false, Own, Own, 0),
        ],
        vec![other(true, Authored, Authored, 0)],
    ] {
        assert_eq!(
            which_line(Some(&others)),
            TrustFullLine::Outside,
            "{others:?}"
        );
    }
}

#[test]
fn an_identity_without_its_own_set_counts_toward_no_key_replace_trust_full() {
    // "It counts toward a line only where its `admin.trust.list` answer
    // carries `set: own`": an added identity answering `inherited` or
    // `authored` (which the design says an added one never is) frees no
    // row, and is not the first identity's case either.
    for others in [
        vec![other(false, Inherited, Inherited, 4)],
        vec![other(false, Authored, Authored, 4)],
        // One answer `own` and the other not: not its own set.
        vec![other(false, Own, Inherited, 4)],
    ] {
        assert_eq!(
            which_line(Some(&others)),
            TrustFullLine::Outside,
            "{others:?}"
        );
    }
}

#[test]
fn a_first_identity_without_its_own_set_showing_trusted_peers_shows_key_replace_trust_full_inherited()
 {
    // "where none of them with its own set trusts anyone and the first
    // identity is not this one, has no own set and shows trusted peers ...
    // The page shows `KeyReplaceTrustFullInherited`"
    for others in [
        vec![other(true, Inherited, Inherited, 1)],
        vec![
            other(true, Authored, Authored, 2),
            other(false, Own, Own, 0),
        ],
        vec![other(true, Own, Inherited, 1)],
    ] {
        assert_eq!(
            which_line(Some(&others)),
            TrustFullLine::Inherited,
            "{others:?}"
        );
    }
}

#[test]
fn the_others_read_carries_each_answers_set_kind_and_the_peers_both_lists_hold() {
    let p = peers(5);
    let log = Log::default();
    let (first, added) = (endpoint_id("first"), endpoint_id("added"));
    log.with(|s| {
        s.trust.insert(
            first.clone(),
            Sets {
                kind: Inherited,
                inbound: vec![p[0].clone(), p[1].clone()],
                outbound: vec![p[1].clone()],
            },
        );
        s.trust.insert(added.clone(), own(&[p[2].clone()], &[]));
    });
    let admins = Arc::new(Admins(log.clone()));
    let mut read = ReadingOthers::new(
        &admins,
        vec![(first.clone(), true), (added.clone(), false)],
        None,
        0,
    );
    let others = read
        .poll(0)
        .expect("answered now")
        .expect("the read answered");
    assert_eq!(
        others,
        vec![
            OtherIdentity {
                endpoint: first,
                first: true,
                inbound: Inherited,
                outbound: Inherited,
                trusted: 1,
            },
            OtherIdentity {
                endpoint: added,
                first: false,
                inbound: Own,
                outbound: Own,
                trusted: 0,
            },
        ]
    );
    assert_eq!(which_line(Some(&others)), TrustFullLine::Inherited);
    assert_eq!(
        log.count(|s| matches!(s, Step::Opened(_))),
        1,
        "one connection"
    );

    log.with(|s| s.trust_reads_fail = Some(TransportError::BackendUnavailable));
    let mut read = ReadingOthers::new(&admins, vec![(endpoint_id("first"), true)], None, 0);
    assert_eq!(read.poll(0), Some(None), "not answered");
}
