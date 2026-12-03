// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint list, the default's change and an endpoint turned on or
//! off, as the identities' pages ask them
//! (`design/2026-10-21-contact-cards.md` §5.2, Make default and Turn off
//! this identity; `LOCAL-IPC.md`, `admin.endpoints.list`, `set_default`
//! and `set_enabled`), over a scripted admin port. Everything the client
//! did on the port goes to one log in the order it was done. Isolation
//! only: what the daemon's list and changes do is proved beside it.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_transport_client::{
    ADD_WAIT_MS, DefaultChange, DefaultEnd, EnabledChange, EndpointsRead, ListFailed,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAddChange, EndpointAdminView,
    EndpointRemoveChange, EndpointSource, Generation, LocalAdminPort, TrustAdminView, TrustChange,
    TrustSeed,
};
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

/// One thing the client did, in the order it did it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// An admin connection opened, holding these.
    Opened(BTreeSet<AdminCapability>),
    /// An admin connection closed.
    Closed,
    /// `admin.endpoints.list` asked.
    Listed,
    /// `admin.endpoints.set_default` asked.
    SetDefault(Option<EndpointId>),
    /// `admin.endpoints.set_enabled` asked.
    SetEnabled(EndpointId, bool),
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
    /// Every connection refuses to open with this.
    open_fails: Option<TransportError>,
    /// The next lists' answers; once empty, `listed`.
    lists: VecDeque<Reply<Result<Vec<EndpointAdminView>, TransportError>>>,
    /// What a list answers once `lists` is empty.
    listed: Vec<EndpointAdminView>,
    /// The next default changes' answers; once empty, done.
    defaults: VecDeque<Reply<Result<(), TransportError>>>,
    /// The next enabled changes' answers; once empty, done.
    enables: VecDeque<Reply<Result<Option<Generation>, TransportError>>>,
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Script>>);

impl Log {
    fn with<T>(&self, f: impl FnOnce(&mut Script) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn take(&self) -> Vec<Step> {
        self.with(|s| std::mem::take(&mut s.steps))
    }

    fn steps(&self) -> Vec<Step> {
        self.with(|s| s.steps.clone())
    }
}

/// The admin side: connections that answer as scripted.
struct Admins(Log);

struct ScriptedPort {
    log: Log,
    port: LocalAdminPort,
}

impl Drop for ScriptedPort {
    fn drop(&mut self) {
        self.log.with(|s| s.steps.push(Step::Closed));
    }
}

impl AdminBinding for Admins {
    type Admin = ScriptedPort;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<ScriptedPort, TransportError>> + Send {
        let log = self.0.clone();
        let opened = log.with(|s| {
            if let Some(error) = s.open_fails {
                return Err(error);
            }
            s.steps.push(Step::Opened(capabilities.clone()));
            Ok(())
        });
        std::future::ready(opened.map(|()| ScriptedPort {
            log,
            port: LocalAdminPort::new(
                Generation::parse("endpoint-admin-port").unwrap(),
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

fn unsupported<T: Send>() -> impl Future<Output = Result<T, TransportError>> + Send {
    std::future::ready(Err(TransportError::ProtocolUnsupported))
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
            s.lists
                .pop_front()
                .unwrap_or_else(|| Reply::Now(Ok(s.listed.clone())))
        });
        reply(answer)
    }
    fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        let answer = self.log.with(|s| {
            s.steps.push(Step::SetDefault(endpoint));
            s.defaults.pop_front().unwrap_or(Reply::Now(Ok(())))
        });
        reply(answer)
    }
    fn add_endpoint(
        &self,
        _: String,
        _: String,
        _: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        unsupported()
    }
    fn remove_endpoint(
        &self,
        _: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        unsupported()
    }
    fn seed_endpoint_trust(
        &self,
        _: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        unsupported()
    }
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        unsupported()
    }
    fn revoke_endpoint(
        &self,
        _: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        unsupported()
    }
    fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send {
        let answer = self.log.with(|s| {
            s.steps.push(Step::SetEnabled(endpoint, enabled));
            s.enables.pop_front().unwrap_or(Reply::Now(Ok(None)))
        });
        reply(answer)
    }
    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send {
        unsupported()
    }
    fn set_trust(
        &self,
        _: TransportIdentity,
        _: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        unsupported()
    }
    fn shutdown(&self, _: Duration) -> impl Future<Output = Result<(), TransportError>> + Send {
        unsupported()
    }
}

fn admins() -> (Log, Arc<Admins>) {
    let log = Log::default();
    (log.clone(), Arc::new(Admins(log)))
}

fn view(endpoint: &EndpointId, default: bool) -> EndpointAdminView {
    EndpointAdminView {
        endpoint: endpoint.clone(),
        enabled: true,
        default,
        persisted: true,
        lease: None,
        alias: Some("anna".to_owned()),
        source: EndpointSource::Added,
        advertise: false,
    }
}

fn endpoints() -> BTreeSet<AdminCapability> {
    BTreeSet::from([AdminCapability::Endpoints])
}

/// The steps of one list on a connection of its own.
fn one_list() -> Vec<Step> {
    vec![Step::Opened(endpoints()), Step::Listed, Step::Closed]
}

#[test]
fn a_list_that_answers_is_its_rows_on_a_connection_of_its_own_holding_endpoints_alone() {
    let (log, binding) = admins();
    let anna = endpoint_id("anna");
    log.with(|s| s.listed = vec![view(&anna, true)]);
    let mut read = EndpointsRead::new(&binding, 0);
    assert!(log.steps().is_empty(), "nothing is sent until the poll");
    assert_eq!(read.poll(0), Some(Ok(vec![view(&anna, true)])));
    assert_eq!(log.take(), one_list(), "the connection closed as it ended");
    assert!(!read.is_running());
    assert_eq!(read.poll(1), None, "a read that ended answers nothing more");
    assert!(log.steps().is_empty(), "and sends nothing more");
}

#[test]
fn a_list_unanswered_for_the_wait_is_a_list_that_failed() {
    let (log, binding) = admins();
    log.with(|s| s.lists.push_back(Reply::Holds));
    let mut read = EndpointsRead::new(&binding, 100);
    assert_eq!(read.poll(100), None);
    assert_eq!(read.poll(100 + ADD_WAIT_MS - 1), None, "still waited for");
    assert!(read.is_running());
    assert!(
        !log.steps().contains(&Step::Closed),
        "the connection is open while the list is waited for"
    );
    assert_eq!(read.poll(100 + ADD_WAIT_MS), Some(Err(ListFailed)));
    assert_eq!(log.take(), one_list(), "dropped, its connection closed");
}

#[test]
fn a_list_that_errs_is_failed_and_never_empty() {
    let (log, binding) = admins();
    log.with(|s| {
        s.lists
            .push_back(Reply::Now(Err(TransportError::BackendUnavailable)));
    });
    let mut read = EndpointsRead::new(&binding, 0);
    assert_eq!(read.poll(0), Some(Err(ListFailed)), "an error is no list");
    assert_eq!(log.take(), one_list());

    log.with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    let mut read = EndpointsRead::new(&binding, 0);
    assert_eq!(
        read.poll(0),
        Some(Err(ListFailed)),
        "a connection that did not open is no list"
    );
    assert!(log.take().is_empty(), "and asked nothing");
}

#[test]
fn a_default_set_is_done_and_a_refusal_changed_nothing() {
    let (log, binding) = admins();
    let anna = endpoint_id("anna");
    let set = vec![
        Step::Opened(endpoints()),
        Step::SetDefault(Some(anna.clone())),
        Step::Closed,
    ];

    let mut change = DefaultChange::new(Arc::clone(&binding), anna.clone(), 0);
    assert_eq!(change.endpoint(), &anna);
    assert!(log.steps().is_empty(), "nothing is sent until the poll");
    assert_eq!(change.poll(0), Some(DefaultEnd::Set));
    assert_eq!(log.take(), set, "set, its connection closed, no list read");
    assert!(!change.is_running());
    assert_eq!(
        change.poll(1),
        None,
        "a change that ended answers nothing more"
    );

    for refusal in [
        TransportError::EndpointUnknown,
        TransportError::EndpointDisabled,
    ] {
        log.with(|s| s.defaults.push_back(Reply::Now(Err(refusal))));
        let mut change = DefaultChange::new(Arc::clone(&binding), anna.clone(), 0);
        assert_eq!(change.poll(0), Some(DefaultEnd::Refused), "{refusal:?}");
        assert_eq!(log.take(), set, "{refusal:?}: no list is read back");
    }

    log.with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    let mut change = DefaultChange::new(Arc::clone(&binding), anna, 0);
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Refused),
        "a change whose connection did not open was not sent"
    );
    assert!(log.take().is_empty());
}

#[test]
fn a_default_change_unanswered_for_the_wait_is_dropped() {
    let (log, binding) = admins();
    let anna = endpoint_id("anna");
    log.with(|s| {
        s.defaults.push_back(Reply::Holds);
        s.listed = vec![view(&anna, false)];
    });
    let mut change = DefaultChange::new(Arc::clone(&binding), anna.clone(), 100);
    assert_eq!(change.poll(100), None);
    assert_eq!(change.poll(100 + ADD_WAIT_MS - 1), None, "still waited for");
    assert!(change.is_running());
    assert_eq!(
        log.steps(),
        vec![
            Step::Opened(endpoints()),
            Step::SetDefault(Some(anna.clone()))
        ],
        "the change's connection is open while it is waited for"
    );
    assert_eq!(
        change.poll(100 + ADD_WAIT_MS),
        Some(DefaultEnd::Refused),
        "the list read back answered without it the default"
    );
    let mut steps = vec![
        Step::Opened(endpoints()),
        Step::SetDefault(Some(anna)),
        Step::Closed,
    ];
    steps.extend(one_list());
    assert_eq!(
        log.take(),
        steps,
        "dropped and its connection closed before the list is read back"
    );
}

#[test]
fn a_default_change_whose_answer_is_lost_is_read_back() {
    let anna = endpoint_id("anna");
    let bert = endpoint_id("bert");
    let lost = |list: Reply<Result<Vec<EndpointAdminView>, TransportError>>| {
        let (log, binding) = admins();
        log.with(|s| {
            s.defaults
                .push_back(Reply::Now(Err(TransportError::Internal)));
            s.lists.push_back(list);
        });
        (log, DefaultChange::new(binding, anna.clone(), 0))
    };
    let mut steps = vec![
        Step::Opened(endpoints()),
        Step::SetDefault(Some(anna.clone())),
        Step::Closed,
    ];
    steps.extend(one_list());

    let (log, mut change) = lost(Reply::Now(Ok(vec![view(&bert, false), view(&anna, true)])));
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Set),
        "the list read back names it the default"
    );
    assert_eq!(log.take(), steps);

    let (log, mut change) = lost(Reply::Now(Ok(vec![view(&bert, true), view(&anna, false)])));
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Refused),
        "the list read back names another the default"
    );
    assert_eq!(log.take(), steps);

    let (_, mut change) = lost(Reply::Now(Ok(Vec::new())));
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Refused),
        "the list read back does not hold it"
    );

    let (_, mut change) = lost(Reply::Now(Err(TransportError::BackendUnavailable)));
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Unknown),
        "the list read back erred: not known, never refused"
    );

    let (log, mut change) = lost(Reply::Holds);
    assert_eq!(change.poll(10), None, "the list read back is waited for");
    assert_eq!(change.poll(10 + ADD_WAIT_MS - 1), None);
    assert_eq!(
        change.poll(10 + ADD_WAIT_MS),
        Some(DefaultEnd::Unknown),
        "the list read back did not answer in its own wait"
    );
    assert_eq!(log.take(), steps);
}

/// `view` on or off.
fn view_on(endpoint: &EndpointId, on: bool) -> EndpointAdminView {
    EndpointAdminView {
        enabled: on,
        ..view(endpoint, false)
    }
}

/// An endpoint turned on or off: `set_enabled` asked with the value
/// wanted on a connection of its own, done on its answer; refused by name
/// -- `EndpointUnknown`, or `InvalidArgument` for a result the composed
/// profile would refuse, nothing written -- or not sent, it changed
/// nothing, and no list is read back. Mutation: `InvalidArgument` read
/// back as a lost answer -- a list is read.
#[test]
fn an_enabled_change_is_done_or_refused_by_name() {
    let (log, binding) = admins();
    let anna = endpoint_id("anna");
    for on in [false, true] {
        let set = vec![
            Step::Opened(endpoints()),
            Step::SetEnabled(anna.clone(), on),
            Step::Closed,
        ];
        let mut change = EnabledChange::new(Arc::clone(&binding), anna.clone(), on, 0);
        assert_eq!(change.endpoint(), &anna);
        assert_eq!(change.on(), on);
        assert!(log.steps().is_empty(), "nothing is sent until the poll");
        assert_eq!(change.poll(0), Some(DefaultEnd::Set));
        assert_eq!(log.take(), set, "made, its connection closed");
        assert!(!change.is_running());
        assert_eq!(change.poll(1), None);

        for refusal in [
            TransportError::EndpointUnknown,
            TransportError::InvalidArgument,
        ] {
            log.with(|s| s.enables.push_back(Reply::Now(Err(refusal))));
            let mut change = EnabledChange::new(Arc::clone(&binding), anna.clone(), on, 0);
            assert_eq!(change.poll(0), Some(DefaultEnd::Refused), "{refusal:?}");
            assert_eq!(log.take(), set, "{refusal:?}: no list is read back");
        }
    }
    log.with(|s| s.open_fails = Some(TransportError::BackendUnavailable));
    let mut change = EnabledChange::new(Arc::clone(&binding), anna, false, 0);
    assert_eq!(change.poll(0), Some(DefaultEnd::Refused), "not sent");
    assert!(log.take().is_empty());
}

/// A Turn off or Turn on whose answer is lost -- `Internal`, another
/// error, or none within the wait -- is read back: the endpoint listed on
/// or off as asked is done, a list that answers otherwise refused, and a
/// list that does not answer not known, never refused. Mutation: the read
/// back taking any row of the endpoint as made -- a list naming it still
/// on ends a Turn off done.
#[test]
fn an_enabled_change_whose_answer_is_lost_is_read_back() {
    let anna = endpoint_id("anna");
    let bert = endpoint_id("bert");
    let lost = |error: Option<TransportError>,
                list: Reply<Result<Vec<EndpointAdminView>, TransportError>>| {
        let (log, binding) = admins();
        log.with(|s| {
            s.enables
                .push_back(error.map_or(Reply::Holds, |e| Reply::Now(Err(e))));
            s.lists.push_back(list);
        });
        (log, EnabledChange::new(binding, anna.clone(), false, 0))
    };
    let mut steps = vec![
        Step::Opened(endpoints()),
        Step::SetEnabled(anna.clone(), false),
        Step::Closed,
    ];
    steps.extend(one_list());

    let off = || Reply::Now(Ok(vec![view_on(&bert, true), view_on(&anna, false)]));
    let (log, mut change) = lost(Some(TransportError::Internal), off());
    assert_eq!(change.poll(0), Some(DefaultEnd::Set), "listed off");
    assert_eq!(log.take(), steps);

    let (_, mut change) = lost(
        Some(TransportError::BackendUnavailable),
        Reply::Now(Ok(vec![view_on(&bert, false), view_on(&anna, true)])),
    );
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Refused),
        "listed on: not made"
    );

    let (_, mut change) = lost(
        Some(TransportError::Internal),
        Reply::Now(Ok(vec![view_on(&bert, false)])),
    );
    assert_eq!(
        change.poll(0),
        Some(DefaultEnd::Refused),
        "the list does not hold it"
    );

    let (_, mut change) = lost(
        Some(TransportError::Internal),
        Reply::Now(Err(TransportError::BackendUnavailable)),
    );
    assert_eq!(change.poll(0), Some(DefaultEnd::Unknown));

    let (log, mut change) = lost(None, off());
    assert_eq!(change.poll(0), None);
    assert_eq!(change.poll(ADD_WAIT_MS - 1), None);
    assert_eq!(
        change.poll(ADD_WAIT_MS),
        Some(DefaultEnd::Set),
        "no answer within the wait, read back"
    );
    assert_eq!(log.take(), steps);

    let (_, mut change) = lost(Some(TransportError::Internal), Reply::Holds);
    assert_eq!(change.poll(10), None);
    assert_eq!(
        change.poll(10 + ADD_WAIT_MS),
        Some(DefaultEnd::Unknown),
        "the list read back did not answer in its own wait"
    );
}
