// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Remove of an added identity (`design/2026-11-04-identities.md` §7;
//! ADR-0061 decision 7, A 2026-11-23, A 2026-11-24), over a scripted
//! admin port, a real `endpoint-keys/` under a private directory, a
//! scripted platform key and a scripted delete of the rows. Everything
//! the client did, on the key path, the platform key, the rows and the
//! port, goes to one log in the order it was done. Isolation only: what
//! the daemon's remove does is proved beside it
//! (`crates/transport/composition/tests/endpoint_set.rs`), what the
//! store's delete does in `crates/human/store/tests/identity_rows.rs`.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::os::unix::fs::PermissionsExt as _;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_store::StoreError;
use interweave_human_store::identity_key::{self, CipherFailure, Custody, KeyCipher, KeyPathTaken};
use interweave_human_transport_client::{
    ADD_WAIT_MS, IdentityRows, KeysTaken, RemoveEnd, Stopped, begin_remove,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAddChange, EndpointAdminView,
    EndpointRemoveChange, EndpointRemoveRefusal, EndpointSource, Generation, LocalAdminPort,
    TrustAdminView, TrustChange, TrustSeed,
};
use interweave_profile_config::TrustBoundary;
use interweave_profile_config::endpoint_key;
use interweave_profile_config::paths::ProfilePaths;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};
use zeroize::Zeroizing;

/// One thing the client did, in the order it did it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// An admin connection opened, holding these.
    Opened(BTreeSet<AdminCapability>),
    /// An admin connection closed.
    Closed,
    /// `admin.endpoints.list` asked.
    Listed,
    /// `admin.endpoints.remove` asked, and whether anything stood at the
    /// id's key path when it was.
    Removed {
        endpoint: EndpointId,
        key_path: bool,
    },
    /// The platform key under this alias was retired, and whether
    /// anything stood at the key path when it was.
    Retired { alias: String, key_path: bool },
    /// The id's rows were deleted, and whether anything stood at its key
    /// path when they were.
    RowsDeleted {
        endpoint: EndpointId,
        key_path: bool,
    },
}

/// How the next call of a kind is answered.
#[derive(Debug, Clone)]
enum Reply<T> {
    Now(T),
    /// Never answered: the call stays pending until it is dropped.
    Holds,
}

#[derive(Default)]
struct Script {
    steps: Vec<Step>,
    /// The next lists' answers; once empty, `listed`.
    lists: VecDeque<Reply<Result<(), TransportError>>>,
    /// What a list answers.
    listed: Vec<EndpointAdminView>,
    /// The next removes' answers; once empty, `Removed` with no epoch.
    removes: VecDeque<Reply<Result<EndpointRemoveChange, TransportError>>>,
    /// Where key files are, for the steps that say whether one stood.
    paths: Option<ProfilePaths>,
    /// Every platform key retire fails while this is set.
    refuse_retires: bool,
    /// Every rows' delete fails while this is set.
    refuse_rows: bool,
    /// Connections closed rather than dropped.
    closes: usize,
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

    fn take(&self) -> Vec<Step> {
        self.with(|s| std::mem::take(&mut s.steps))
    }

    fn push(&self, step: Step) {
        self.with(|s| s.steps.push(step));
    }

    /// Whether anything stands at `endpoint`'s key path, a link included.
    fn key_path(&self, endpoint: &EndpointId) -> bool {
        self.with(|s| {
            s.paths.as_ref().is_some_and(|p| {
                std::fs::symlink_metadata(identity_key::key_path(p, endpoint)).is_ok()
            })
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
        let log = self.0.clone();
        log.push(Step::Opened(capabilities.clone()));
        std::future::ready(Ok(ScriptedPort {
            log,
            port: LocalAdminPort::new(
                Generation::parse("identity-remove-admin-port").unwrap(),
                capabilities,
            ),
        }))
    }
}

/// A reply as a future: one answered now, or one never answered.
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

impl AdminPort for ScriptedPort {
    fn port(&self) -> &LocalAdminPort {
        &self.port
    }
    /// Counted apart from the steps, which log a connection's end at its
    /// drop whether it was closed or dropped.
    fn close(self) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.log.with(|s| s.closes += 1);
        drop(self);
        std::future::ready(Ok(()))
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        let answer = self.log.with(|s| {
            s.steps.push(Step::Listed);
            let views = s.listed.clone();
            match s.lists.pop_front().unwrap_or(Reply::Now(Ok(()))) {
                Reply::Now(Ok(())) => Reply::Now(Ok(views)),
                Reply::Now(Err(e)) => Reply::Now(Err(e)),
                Reply::Holds => Reply::Holds,
            }
        });
        reply(answer)
    }
    fn add_endpoint(
        &self,
        _: String,
        _: String,
        _: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        let key_path = self.log.key_path(&endpoint);
        let answer = self.log.with(|s| {
            s.steps.push(Step::Removed { endpoint, key_path });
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
        _: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        std::future::ready(Err(TransportError::ProtocolUnsupported))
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

/// The desktop's custody, its retire written to the log.
struct Keys(Log);

impl KeyCipher for Keys {
    fn custody(&self) -> Custody {
        Custody::FilesystemOnly
    }
    fn seal(&self, _: &str, _: &[u8], secret: &[u8; 32]) -> Result<Vec<u8>, CipherFailure> {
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
        // A device here holds one identity's key path: anything in the
        // key directory is at it.
        let key_path = self.0.with(|s| {
            s.paths.as_ref().is_some_and(|p| {
                std::fs::read_dir(p.state_dir().join(endpoint_key::ENDPOINT_KEYS_DIR))
                    .is_ok_and(|mut d| d.next().is_some())
            })
        });
        self.0.push(Step::Retired {
            alias: alias.to_owned(),
            key_path,
        });
        Ok(())
    }
}

/// The store's delete of one identity's rows, written to the log, failed
/// when the script says so.
struct Rows(Log);

impl IdentityRows for Rows {
    fn remove_identity_rows(&mut self, endpoint: &EndpointId) -> Result<(), StoreError> {
        if self.0.with(|s| s.refuse_rows) {
            return Err(StoreError::Degraded);
        }
        let key_path = self.0.key_path(endpoint);
        self.0.push(Step::RowsDeleted {
            endpoint: endpoint.clone(),
            key_path,
        });
        Ok(())
    }
}

/// One test's device: a private state root holding one added identity's
/// key file, its rows and the log.
struct Device {
    _dir: tempfile::TempDir,
    paths: ProfilePaths,
    keys: Keys,
    rows: Rows,
    log: Log,
    id: EndpointId,
}

impl Device {
    fn new() -> Self {
        let dir = common::private_tempdir();
        let boundary = TrustBoundary::new(dir.path()).expect("a boundary");
        let paths = ProfilePaths::resolve_embedded("default", boundary).expect("paths");
        let log = Log::default();
        log.with(|s| s.paths = Some(paths.clone()));
        let keys = Keys(log.clone());
        let id = identity_key::create(&paths, &keys)
            .expect("a key")
            .endpoint()
            .clone();
        Self {
            _dir: dir,
            paths,
            keys,
            rows: Rows(log.clone()),
            log,
            id,
        }
    }

    fn admins(&self) -> Arc<Admins> {
        Arc::new(Admins(self.log.clone()))
    }

    fn begin(&self) -> Result<KeysTaken<Admins>, Stopped> {
        begin_remove(self.admins(), self.id.clone(), &self.paths, &self.keys)
    }

    /// A Remove run through, its remove sent at `sent` and polled at each
    /// of `times` until it ends.
    fn remove(&mut self, sent: u64, times: &[u64]) -> Option<RemoveEnd> {
        let keys = self.begin().expect("the keys taken");
        let deleted = keys.delete_rows(&mut self.rows).expect("the rows deleted");
        let mut removal = deleted.send(sent);
        times.iter().find_map(|now| removal.poll(*now))
    }

    fn key_path(&self) -> bool {
        self.log.key_path(&self.id)
    }

    fn script(&self, f: impl FnOnce(&mut Script)) {
        self.log.with(f);
    }

    fn view(&self) -> EndpointAdminView {
        EndpointAdminView {
            endpoint: self.id.clone(),
            enabled: true,
            default: false,
            persisted: true,
            lease: None,
            alias: Some("anna".to_owned()),
            source: EndpointSource::Added,
            advertise: false,
        }
    }

    fn removes(&self) -> usize {
        self.log.count(|s| matches!(s, Step::Removed { .. }))
    }

    fn lists(&self) -> usize {
        self.log.count(|s| *s == Step::Listed)
    }
}

/// The key path, then the platform key, then the rows, and the remove
/// only once a Remove holds a value its rows' delete made. Mutation: the
/// remove sent in `begin_remove` -- it comes before the rows' delete.
#[test]
fn the_key_path_then_the_platform_key_and_the_remove_only_after_the_rows() {
    let mut device = Device::new();
    assert!(device.key_path(), "the key file stands");
    let keys = device.begin().expect("the keys taken");
    assert_eq!(keys.key_path(), KeyPathTaken::Taken);
    assert!(!device.key_path(), "the key path is taken by begin");
    assert_eq!(device.removes(), 0, "begin sends nothing");
    let deleted = keys
        .delete_rows(&mut device.rows)
        .expect("the rows deleted");
    assert_eq!(device.removes(), 0, "the rows' delete sends nothing");
    // Where the session's close goes: no connection is open here.
    assert_eq!(
        device.log.count(|s| matches!(s, Step::Opened(_))),
        0,
        "nothing open between the rows and the send"
    );
    let mut removal = deleted.send(0);
    assert_eq!(device.removes(), 0, "nothing sent until the first poll");
    assert_eq!(removal.poll(0), Some(RemoveEnd::Done));
    let id = device.id.clone();
    assert_eq!(
        device.log.steps(),
        vec![
            Step::Retired {
                alias: identity_key::alias("default", &id),
                key_path: false,
            },
            Step::RowsDeleted {
                endpoint: id.clone(),
                key_path: false,
            },
            Step::Opened(BTreeSet::from([AdminCapability::Endpoints])),
            Step::Removed {
                endpoint: id,
                key_path: false,
            },
            Step::Closed,
        ],
        "the key path, the platform key, the rows, then the remove"
    );
    assert!(!removal.is_running());
    assert_eq!(removal.poll(1), None, "nothing after the end");
}

/// A key file that cannot be unlinked stops Remove with the file where it
/// was, no platform key retired, no row deleted and no call.
#[test]
fn a_key_file_that_cannot_be_unlinked_stops_with_nothing_changed_and_no_call() {
    let device = Device::new();
    let dir = device
        .paths
        .state_dir()
        .join(endpoint_key::ENDPOINT_KEYS_DIR);
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o500)).unwrap();
    let begun = device.begin();
    std::fs::set_permissions(&dir, mode(0o700)).unwrap();
    assert!(matches!(begun, Err(Stopped::KeyPath)));
    assert!(device.key_path(), "the file stands");
    assert_eq!(
        device.log.steps(),
        vec![],
        "nothing retired, deleted or sent"
    );
}

/// A key file unlinked whose directory cannot then be synced stops Remove
/// after the key, apart from the stop that changed nothing: the file gone,
/// no platform key retired, no row deleted and no call. A `0300` directory
/// allows the unlink and refuses the open the sync needs; root opens it
/// anyway, so the test is skipped as root (effective uid 0), saying so.
#[test]
fn a_key_directory_that_cannot_be_synced_stops_remove_after_the_key() {
    if interweave_test_support::net::effective_uid() == Some(0) {
        eprintln!("skipped: as root a 0300 directory opens, so the sync cannot be made to fail");
        return;
    }
    let device = Device::new();
    let dir = device
        .paths
        .state_dir()
        .join(endpoint_key::ENDPOINT_KEYS_DIR);
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o300)).unwrap();
    let opens = std::fs::File::open(&dir).is_ok();
    let begun = device.begin();
    std::fs::set_permissions(&dir, mode(0o700)).unwrap();
    assert!(
        !opens,
        "the premise: this process cannot open the directory"
    );
    assert!(
        matches!(begun, Err(Stopped::KeyPathUnsynced)),
        "told apart from a refused unlink"
    );
    assert!(!device.key_path(), "the file is gone");
    assert_eq!(
        device.log.steps(),
        vec![],
        "nothing retired, deleted or sent"
    );
}

/// A Remove of an identity whose rows are there and whose key entry is
/// already absent, its directory unsyncable, stops as an unlink unsynced
/// does (human-client-ui.md §13; ADR-0063 decision 2, A 2026-11-30):
/// an absence that was not synced may not survive a crash, so it is not
/// the key path taken -- no platform key retired, no row deleted, no
/// remove sent. Asked again it stops the same, and once the directory
/// syncs it completes. Skipped as root, as above. Mutation: persist
/// answering an absent entry without the directory's sync (613d2136d)
/// -- the first Remove goes on past the key.
#[test]
fn a_remove_with_the_key_entry_absent_and_the_directory_unsynced_stops_until_it_syncs() {
    if interweave_test_support::net::effective_uid() == Some(0) {
        eprintln!("skipped: as root a 0300 directory opens, so the sync cannot be made to fail");
        return;
    }
    let mut device = Device::new();
    std::fs::remove_file(identity_key::key_path(&device.paths, &device.id)).unwrap();
    let dir = device
        .paths
        .state_dir()
        .join(endpoint_key::ENDPOINT_KEYS_DIR);
    let mode = |m| std::fs::Permissions::from_mode(m);
    std::fs::set_permissions(&dir, mode(0o300)).unwrap();
    let opens = std::fs::File::open(&dir).is_ok();
    let first = device.begin();
    let again = device.begin();
    std::fs::set_permissions(&dir, mode(0o700)).unwrap();
    assert!(
        !opens,
        "the premise: this process cannot open the directory"
    );
    assert!(
        matches!(first, Err(Stopped::KeyPathUnsynced)),
        "an absence unsynced is not the key path taken"
    );
    assert!(
        matches!(again, Err(Stopped::KeyPathUnsynced)),
        "asked again, the same"
    );
    assert_eq!(
        device.log.steps(),
        vec![],
        "nothing retired, deleted or sent"
    );
    let keys = device.begin().expect("the directory syncs: the keys taken");
    assert_eq!(keys.key_path(), KeyPathTaken::Nothing);
    let mut removal = keys
        .delete_rows(&mut device.rows)
        .expect("the rows deleted")
        .send(0);
    assert_eq!(removal.poll(0), Some(RemoveEnd::Done), "it completes");
    assert_eq!(device.removes(), 1);
}

/// A platform key that cannot be retired stops Remove after the key path
/// was taken: no row deleted, and nothing sent.
#[test]
fn a_platform_key_that_cannot_be_retired_stops_after_the_file_and_sends_nothing() {
    let device = Device::new();
    device.script(|s| s.refuse_retires = true);
    assert!(matches!(device.begin(), Err(Stopped::PlatformKey)));
    assert!(!device.key_path(), "the key path is taken");
    assert_eq!(device.log.steps(), vec![], "no row deleted, nothing sent");
}

/// Rows that cannot be deleted keep the Remove from any value that sends
/// the remove.
#[test]
fn rows_that_cannot_be_deleted_send_no_remove() {
    let mut device = Device::new();
    device.script(|s| s.refuse_rows = true);
    let keys = device.begin().expect("the keys taken");
    assert!(keys.delete_rows(&mut device.rows).is_err());
    assert_eq!(device.removes(), 0);
    assert_eq!(device.log.count(|s| matches!(s, Step::Opened(_))), 0);
}

/// `removed` is done whether or not it names a revoked lease's epoch, and
/// reads no list. Mutation: done only with an epoch -- the answer with
/// none is not finished.
#[test]
fn removed_is_done_with_or_without_a_revoked_epoch() {
    for epoch in [
        None,
        Some(Generation::parse("revoked-lease-epoch-7").unwrap()),
    ] {
        let mut device = Device::new();
        device.script(|s| {
            s.removes
                .push_back(Reply::Now(Ok(EndpointRemoveChange::Removed {
                    revoked_epoch: epoch.clone(),
                })));
        });
        assert_eq!(device.remove(0, &[0]), Some(RemoveEnd::Done), "{epoch:?}");
        assert_eq!(device.lists(), 0, "no list read: {epoch:?}");
    }
}

/// A refusal (`default`, `authored`), `Internal` and any other failure
/// that is not a lost answer are not finished, with no list read: the
/// client does not tell `Internal` from an overlay left ahead. Mutation:
/// `Internal` read as a lost answer -- its list lacks the id here and it
/// ends done.
#[test]
fn a_refusal_and_internal_are_not_finished() {
    let refused = |reason| {
        Ok(EndpointRemoveChange::Refused {
            reason,
            detail: String::new(),
        })
    };
    for answer in [
        refused(EndpointRemoveRefusal::Default),
        refused(EndpointRemoveRefusal::Authored),
        Err(TransportError::Internal),
        Err(TransportError::InvalidArgument),
        Err(TransportError::CapabilityDenied),
    ] {
        let mut device = Device::new();
        let shown = format!("{answer:?}");
        // The list would lack the id: a read back would end done.
        device.script(|s| s.removes.push_back(Reply::Now(answer)));
        assert_eq!(
            device.remove(0, &[0]),
            Some(RemoveEnd::NotFinished),
            "{shown}"
        );
        assert_eq!(device.lists(), 0, "no list read: {shown}");
    }
}

/// `EndpointUnknown` is done only once a list lacks the id: a list that
/// holds it, or fails, is not finished. Mutation: done on the answer
/// alone -- the list holding the id ends done.
#[test]
fn endpoint_unknown_is_done_only_once_a_list_lacks_the_id() {
    let unknown = |s: &mut Script| {
        s.removes
            .push_back(Reply::Now(Err(TransportError::EndpointUnknown)));
    };
    let mut device = Device::new();
    device.script(unknown);
    assert_eq!(device.remove(0, &[0]), Some(RemoveEnd::Done), "absent");
    assert_eq!(device.lists(), 1);

    let mut device = Device::new();
    let view = device.view();
    device.script(|s| {
        unknown(s);
        s.listed = vec![view];
    });
    assert_eq!(
        device.remove(0, &[0]),
        Some(RemoveEnd::NotFinished),
        "listed"
    );

    let mut device = Device::new();
    device.script(|s| {
        unknown(s);
        s.lists
            .push_back(Reply::Now(Err(TransportError::BackendUnavailable)));
    });
    assert_eq!(
        device.remove(0, &[0]),
        Some(RemoveEnd::NotFinished),
        "the list failed"
    );
}

/// A lost answer -- an error that says the call may have reached the
/// daemon, or none at all -- is read back: the id absent is done, present
/// or a list that does not answer is not finished. Mutation: a lost
/// answer read as not finished -- the absent runs end not finished.
#[test]
fn a_lost_answer_is_read_back() {
    for lost in [
        Reply::Now(Err(TransportError::BackendUnavailable)),
        Reply::Now(Err(TransportError::Timeout)),
        Reply::Holds,
    ] {
        let shown = format!("{lost:?}");
        let times = [0, ADD_WAIT_MS];

        let mut device = Device::new();
        device.script(|s| s.removes.push_back(lost.clone()));
        assert_eq!(
            device.remove(0, &times),
            Some(RemoveEnd::Done),
            "absent: {shown}"
        );
        assert_eq!(device.lists(), 1, "{shown}");

        let mut device = Device::new();
        let view = device.view();
        device.script(|s| {
            s.removes.push_back(lost.clone());
            s.listed = vec![view];
        });
        assert_eq!(
            device.remove(0, &times),
            Some(RemoveEnd::NotFinished),
            "present: {shown}"
        );

        let mut device = Device::new();
        device.script(|s| {
            s.removes.push_back(lost.clone());
            s.lists
                .push_back(Reply::Now(Err(TransportError::BackendUnavailable)));
        });
        assert_eq!(
            device.remove(0, &times),
            Some(RemoveEnd::NotFinished),
            "the list failed: {shown}"
        );

        let mut device = Device::new();
        device.script(|s| {
            s.removes.push_back(lost.clone());
            s.lists.push_back(Reply::Holds);
        });
        assert_eq!(
            device.remove(0, &[0, ADD_WAIT_MS, 2 * ADD_WAIT_MS]),
            Some(RemoveEnd::NotFinished),
            "the list unanswered: {shown}"
        );
    }
}

/// A remove unanswered for the wait, counted from its send, is dropped --
/// its connection closed before the read back opens its own -- and the
/// list read back. Mutation: the wait counted from the rows' delete
/// (`send` with the delete's time) -- here, 40 s before the send, so the
/// remove is dropped at its first poll.
#[test]
fn a_remove_unanswered_for_the_wait_is_dropped_and_read_back() {
    let mut device = Device::new();
    device.script(|s| s.removes.push_back(Reply::Holds));
    let keys = device.begin().expect("the keys taken");
    let deleted = keys
        .delete_rows(&mut device.rows)
        .expect("the rows deleted");
    // The session's close takes its time between the two.
    let sent = 40_000;
    let mut removal = deleted.send(sent);
    device.log.take();
    assert_eq!(removal.poll(sent), None, "waited for at its send");
    assert_eq!(removal.poll(sent + ADD_WAIT_MS - 1), None, "29,999 ms");
    assert!(removal.is_running());
    assert_eq!(device.lists(), 0, "no list read yet");
    assert_eq!(removal.poll(sent + ADD_WAIT_MS), Some(RemoveEnd::Done));
    let steps = device.log.steps();
    let closed = steps.iter().position(|s| *s == Step::Closed).unwrap();
    let listed = steps.iter().position(|s| *s == Step::Listed).unwrap();
    assert!(
        closed < listed,
        "the remove's connection closed before the list: {steps:?}"
    );
    assert_eq!(
        steps.iter().filter(|s| **s == Step::Closed).count(),
        2,
        "both connections closed: {steps:?}"
    );
}

/// A Remove again with the key path holding nothing completes: the key
/// step finds nothing, the platform key is retired again, and the rows
/// and the remove follow.
#[test]
fn a_remove_again_with_the_key_path_empty_completes() {
    let mut device = Device::new();
    std::fs::remove_file(identity_key::key_path(&device.paths, &device.id)).unwrap();
    let keys = device.begin().expect("the keys taken");
    assert_eq!(keys.key_path(), KeyPathTaken::Nothing);
    let mut removal = keys
        .delete_rows(&mut device.rows)
        .expect("the rows deleted")
        .send(0);
    assert_eq!(removal.poll(0), Some(RemoveEnd::Done));
    assert_eq!(device.removes(), 1);
}

/// A directory that holds anything at the key path is left with what is
/// in it, and the step completes.
#[test]
fn a_directory_that_holds_anything_at_the_key_path_is_left_and_remove_goes_on() {
    let mut device = Device::new();
    let path = identity_key::key_path(&device.paths, &device.id);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("kept"), b"not the client's").unwrap();
    let keys = device.begin().expect("the keys taken");
    assert_eq!(keys.key_path(), KeyPathTaken::DirectoryLeft);
    assert!(path.join("kept").exists(), "what is in it stays");
    let mut removal = keys
        .delete_rows(&mut device.rows)
        .expect("the rows deleted")
        .send(0);
    assert_eq!(removal.poll(0), Some(RemoveEnd::Done));
}

/// Every connection a Remove opens -- its remove, and the list read back
/// after an answer that is not its own -- is closed, whether the remove
/// answered `Removed` or failed. Mutation: `admin_call::remove`'s close
/// taken out (one connection fewer closed than opened).
#[test]
fn every_connection_a_remove_opens_is_closed_answered_or_failed() {
    for failed in [false, true] {
        let mut device = Device::new();
        if failed {
            device.script(|s| {
                s.removes
                    .push_back(Reply::Now(Err(TransportError::Internal)));
            });
        }
        assert!(device.remove(0, &[0]).is_some(), "failed {failed}: ended");
        let opened = device.log.count(|s| matches!(s, Step::Opened(_)));
        assert!(opened >= 1, "failed {failed}: the premise, a remove sent");
        assert_eq!(
            device.log.with(|s| s.closes),
            opened,
            "failed {failed}: each connection closed"
        );
    }
}
