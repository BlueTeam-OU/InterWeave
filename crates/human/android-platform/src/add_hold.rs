// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The debug build's gate on the identity add (`DebugHooks.holdIdentityAdds`,
//! apps/human-android's jni.rs): while it holds, `admin.endpoints.add`
//! waits before it is sent, so a device case can kill the process or stop
//! the network service while a Create is in flight by construction, not by
//! timing; while it refuses, the add is answered as one the daemon
//! refused with nothing created, so a form shows the failed line without
//! a daemon that refuses (identities section 14, items 10 and 11f).
//!
//! DEBUG BUILDS ONLY: this module is compiled under `dev-stand-ins`, so
//! the release library carries neither the gate nor its lines
//! (`verifyReleaseNative` looks for [`HELD_LINE`] and [`REFUSED_LINE`]).

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use interweave_local_client_api::{
    AddressChange, AddressesChange, AdminBinding, AdminCapability, AdminPort, AdminStatus,
    AliasChange, BootstrapAddress, EndpointAddChange, EndpointAdminView, EndpointRemoveChange,
    EndpointTrustView, Generation, LocalAdminPort, OwnAddresses, PeerGateView, TrustAdminView,
    TrustChange, TrustDirection, TrustSeed,
};
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

/// The line said, once per add, when an add starts to wait: what a device
/// case waits for before it kills the process or stops the service.
pub const HELD_LINE: &str = "identity add: held by the debug hook";

/// The line said when an add is answered refused by the gate.
pub const REFUSED_LINE: &str = "identity add: refused by the debug hook";

/// How often a held add looks at the gate again.
const LOOK: Duration = Duration::from_millis(50);

/// What the gate does to an add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The add is sent.
    Off,
    /// The add waits until the mode changes.
    Hold,
    /// The add is answered `InvalidArgument`, which the form's add takes
    /// for a refusal with nothing created (transport-client's
    /// `identity_add`), and is not sent.
    Refuse,
}

impl Mode {
    /// The mode a hook's number names (0 off, 1 hold, 2 refuse); any
    /// other is off.
    #[must_use]
    pub const fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Hold,
            2 => Self::Refuse,
            _ => Self::Off,
        }
    }

    const fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::Hold => 1,
            Self::Refuse => 2,
        }
    }
}

/// What the gate does now, and where its lines are said.
pub struct Gate {
    mode: AtomicU8,
    say: Mutex<Option<fn(&str)>>,
}

impl Gate {
    /// A gate that is off and says nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            mode: AtomicU8::new(0),
            say: Mutex::new(None),
        }
    }

    /// The process's gate, the one the service's roster is wired to.
    #[must_use]
    pub fn global() -> &'static Self {
        static GLOBAL: Gate = Gate::new();
        &GLOBAL
    }

    /// From now on adds meet `mode`; `say` is given each line the gate
    /// says.
    pub fn set(&self, mode: Mode, say: fn(&str)) {
        *self.say.lock().unwrap_or_else(PoisonError::into_inner) = Some(say);
        self.mode.store(mode.code(), Ordering::SeqCst);
    }

    /// What adds meet now.
    #[must_use]
    pub fn mode(&self) -> Mode {
        Mode::from_code(i32::from(self.mode.load(Ordering::SeqCst)))
    }

    fn say(&self, line: &str) {
        let say = *self.say.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(say) = say {
            say(line);
        }
    }

    /// The gate's answer to an add: it goes on, or it is refused. A hold
    /// is waited out, its line said once, and the mode then decides again.
    async fn meet(&self) -> Result<(), TransportError> {
        let mut held = false;
        loop {
            match self.mode() {
                Mode::Off => return Ok(()),
                Mode::Refuse => {
                    self.say(REFUSED_LINE);
                    return Err(TransportError::InvalidArgument);
                }
                Mode::Hold => {
                    if !held {
                        held = true;
                        self.say(HELD_LINE);
                    }
                    tokio::time::sleep(LOOK).await;
                }
            }
        }
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

/// An admin binding whose ports put `add_endpoint` through the gate and
/// forward everything else.
pub struct HoldAdds<A> {
    inner: A,
    gate: &'static Gate,
}

impl<A> HoldAdds<A> {
    /// `inner` behind `gate`.
    #[must_use]
    pub const fn new(inner: A, gate: &'static Gate) -> Self {
        Self { inner, gate }
    }
}

impl<A: Clone> Clone for HoldAdds<A> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            gate: self.gate,
        }
    }
}

impl<A: AdminBinding + Sync> AdminBinding for HoldAdds<A>
where
    A::Admin: Send,
{
    type Admin = Held<A::Admin>;

    async fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> Result<Self::Admin, TransportError> {
        let inner = self.inner.admin(capabilities).await?;
        Ok(Held {
            inner,
            gate: self.gate,
        })
    }
}

/// An admin port behind the gate.
pub struct Held<P> {
    inner: P,
    gate: &'static Gate,
}

// Every method is forwarded by hand: a trait default would answer
// `ProtocolUnsupported` in the debug build alone
// (`every_method_reaches_the_port_behind_the_gate`).
impl<P: AdminPort> AdminPort for Held<P> {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        self.inner.status()
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        self.inner.leases()
    }
    fn revoke_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.revoke_endpoint(endpoint)
    }
    fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send {
        self.inner.set_endpoint_enabled(endpoint, enabled)
    }
    fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.set_default_endpoint(endpoint)
    }
    fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        let gate = self.gate;
        let add = self.inner.add_endpoint(key, alias, allowed_client_kinds);
        async move {
            gate.meet().await?;
            add.await
        }
    }
    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        self.inner.remove_endpoint(endpoint)
    }
    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.set_endpoint_advertise(endpoint, advertise)
    }
    fn set_endpoint_alias(
        &self,
        endpoint: EndpointId,
        alias: String,
    ) -> impl Future<Output = Result<AliasChange, TransportError>> + Send {
        self.inner.set_endpoint_alias(endpoint, alias)
    }
    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send {
        self.inner.trust()
    }
    fn peers(&self) -> impl Future<Output = Result<Vec<PeerGateView>, TransportError>> + Send {
        self.inner.peers()
    }
    fn add_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        self.inner.add_bootstrap_address(address)
    }
    fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> impl Future<Output = Result<AddressesChange, TransportError>> + Send {
        self.inner.add_bootstrap_addresses(addresses)
    }
    fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        self.inner.remove_bootstrap_address(address)
    }
    fn bootstrap_addresses(
        &self,
    ) -> impl Future<Output = Result<Vec<BootstrapAddress>, TransportError>> + Send {
        self.inner.bootstrap_addresses()
    }
    fn own_addresses(&self) -> impl Future<Output = Result<OwnAddresses, TransportError>> + Send {
        self.inner.own_addresses()
    }
    fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        self.inner.set_trust(peer, allowed)
    }
    fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> impl Future<Output = Result<EndpointTrustView, TransportError>> + Send {
        self.inner.endpoint_trust(endpoint, direction)
    }
    fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        self.inner.set_endpoint_trust(endpoint, peer, allowed)
    }
    fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        self.inner.seed_endpoint_trust(endpoint)
    }
    fn shutdown(&self, grace: Duration) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.shutdown(grace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records the name of each call and answers `BackendUnavailable`.
    struct Recording {
        port: LocalAdminPort,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Recording {
        fn new() -> Self {
            Self {
                port: LocalAdminPort::new(
                    Generation::parse("0123456789abcdef").expect("a generation"),
                    [AdminCapability::Status],
                ),
                calls: Mutex::new(Vec::new()),
            }
        }

        fn note<T>(&self, name: &'static str) -> Result<T, TransportError> {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(name);
            Err(TransportError::BackendUnavailable)
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    // Written out beside `Held`'s, so a method added to the trait with a
    // default is noticed by the list `every_method_reaches_the_port_behind_the_gate`
    // keeps, not by this fake answering the default.
    #[allow(
        clippy::unused_async_trait_impl,
        reason = "the trait's methods are futures; the fake answers at once"
    )]
    impl AdminPort for Recording {
        fn port(&self) -> &LocalAdminPort {
            &self.port
        }
        async fn status(&self) -> Result<AdminStatus, TransportError> {
            self.note("status")
        }
        async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
            self.note("leases")
        }
        async fn revoke_endpoint(&self, _: EndpointId) -> Result<(), TransportError> {
            self.note("revoke_endpoint")
        }
        async fn set_endpoint_enabled(
            &self,
            _: EndpointId,
            _: bool,
        ) -> Result<Option<Generation>, TransportError> {
            self.note("set_endpoint_enabled")
        }
        async fn set_default_endpoint(&self, _: Option<EndpointId>) -> Result<(), TransportError> {
            self.note("set_default_endpoint")
        }
        async fn add_endpoint(
            &self,
            _: String,
            _: String,
            _: Vec<String>,
        ) -> Result<EndpointAddChange, TransportError> {
            self.note("add_endpoint")
        }
        async fn remove_endpoint(
            &self,
            _: EndpointId,
        ) -> Result<EndpointRemoveChange, TransportError> {
            self.note("remove_endpoint")
        }
        async fn set_endpoint_advertise(
            &self,
            _: EndpointId,
            _: bool,
        ) -> Result<(), TransportError> {
            self.note("set_endpoint_advertise")
        }
        async fn set_endpoint_alias(
            &self,
            _: EndpointId,
            _: String,
        ) -> Result<AliasChange, TransportError> {
            self.note("set_endpoint_alias")
        }
        async fn trust(&self) -> Result<TrustAdminView, TransportError> {
            self.note("trust")
        }
        async fn peers(&self) -> Result<Vec<PeerGateView>, TransportError> {
            self.note("peers")
        }
        async fn add_bootstrap_address(&self, _: String) -> Result<AddressChange, TransportError> {
            self.note("add_bootstrap_address")
        }
        async fn add_bootstrap_addresses(
            &self,
            _: Vec<String>,
        ) -> Result<AddressesChange, TransportError> {
            self.note("add_bootstrap_addresses")
        }
        async fn remove_bootstrap_address(
            &self,
            _: String,
        ) -> Result<AddressChange, TransportError> {
            self.note("remove_bootstrap_address")
        }
        async fn bootstrap_addresses(&self) -> Result<Vec<BootstrapAddress>, TransportError> {
            self.note("bootstrap_addresses")
        }
        async fn own_addresses(&self) -> Result<OwnAddresses, TransportError> {
            self.note("own_addresses")
        }
        async fn set_trust(
            &self,
            _: TransportIdentity,
            _: bool,
        ) -> Result<TrustChange, TransportError> {
            self.note("set_trust")
        }
        async fn endpoint_trust(
            &self,
            _: EndpointId,
            _: TrustDirection,
        ) -> Result<EndpointTrustView, TransportError> {
            self.note("endpoint_trust")
        }
        async fn set_endpoint_trust(
            &self,
            _: EndpointId,
            _: TransportIdentity,
            _: bool,
        ) -> Result<TrustChange, TransportError> {
            self.note("set_endpoint_trust")
        }
        async fn seed_endpoint_trust(&self, _: EndpointId) -> Result<TrustSeed, TransportError> {
            self.note("seed_endpoint_trust")
        }
        async fn shutdown(&self, _: Duration) -> Result<(), TransportError> {
            self.note("shutdown")
        }
    }

    fn gate() -> &'static Gate {
        Box::leak(Box::new(Gate::new()))
    }

    fn id() -> EndpointId {
        interweave_test_support::endpoint_keys::endpoint_id("held")
    }

    fn peer() -> TransportIdentity {
        interweave_profile_identity::ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer id")
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime")
    }

    /// Every method of the trait, in the order of [`METHODS`], `add_endpoint`
    /// only when `with_add`.
    async fn call_every_method(held: &Held<Recording>, with_add: bool) {
        let _ = held.status().await;
        let _ = held.leases().await;
        let _ = held.revoke_endpoint(id()).await;
        let _ = held.set_endpoint_enabled(id(), true).await;
        let _ = held.set_default_endpoint(None).await;
        if with_add {
            let _ = held
                .add_endpoint(String::new(), String::new(), vec![])
                .await;
        }
        let _ = held.remove_endpoint(id()).await;
        let _ = held.set_endpoint_advertise(id(), true).await;
        let _ = held.set_endpoint_alias(id(), String::new()).await;
        let _ = held.trust().await;
        let _ = held.peers().await;
        let _ = held.add_bootstrap_address(String::new()).await;
        let _ = held.add_bootstrap_addresses(vec![]).await;
        let _ = held.remove_bootstrap_address(String::new()).await;
        let _ = held.bootstrap_addresses().await;
        let _ = held.own_addresses().await;
        let _ = held.set_trust(peer(), true).await;
        let _ = held.endpoint_trust(id(), TrustDirection::Inbound).await;
        let _ = held.set_endpoint_trust(id(), peer(), true).await;
        let _ = held.seed_endpoint_trust(id()).await;
        let _ = held.shutdown(Duration::ZERO).await;
    }

    /// The trait's methods as the port behind the gate records them.
    const METHODS: [&str; 21] = [
        "status",
        "leases",
        "revoke_endpoint",
        "set_endpoint_enabled",
        "set_default_endpoint",
        "add_endpoint",
        "remove_endpoint",
        "set_endpoint_advertise",
        "set_endpoint_alias",
        "trust",
        "peers",
        "add_bootstrap_address",
        "add_bootstrap_addresses",
        "remove_bootstrap_address",
        "bootstrap_addresses",
        "own_addresses",
        "set_trust",
        "endpoint_trust",
        "set_endpoint_trust",
        "seed_endpoint_trust",
        "shutdown",
    ];

    /// The gate off, every one of the trait's methods reaches the port
    /// behind it, `add_endpoint` among them. Mutation: a method left to
    /// the trait's default -- it answers `ProtocolUnsupported` and its
    /// name is missing from the list.
    #[test]
    fn every_method_reaches_the_port_behind_the_gate() {
        let held = Held {
            inner: Recording::new(),
            gate: gate(),
        };
        runtime().block_on(call_every_method(&held, true));
        assert_eq!(held.inner.calls(), METHODS);
    }

    /// The gate holding or refusing, every method but `add_endpoint` still
    /// returns and reaches the port: only the add meets the gate (service.rs
    /// says so where it wires it). Mutation: the gate met in another
    /// method, `status` say -- the held round does not finish inside its
    /// time, and the refused one's calls miss the method.
    #[test]
    fn only_the_add_meets_the_gate() {
        let others: Vec<&str> = METHODS
            .iter()
            .copied()
            .filter(|m| *m != "add_endpoint")
            .collect();
        for mode in [Mode::Hold, Mode::Refuse] {
            let gate = gate();
            gate.set(mode, said);
            let held = Held {
                inner: Recording::new(),
                gate,
            };
            runtime().block_on(async {
                let all = call_every_method(&held, false);
                let done = tokio::time::timeout(Duration::from_secs(5), all).await;
                assert!(done.is_ok(), "{mode:?}: a method waited at the gate");
            });
            assert_eq!(held.inner.calls(), others, "{mode:?}");
        }
    }

    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn said(line: &str) {
        SAID.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line.to_owned());
    }

    /// How many times `line` was said: tests run on threads of one
    /// process, so each counts the line only its own gate says.
    fn times_said(line: &str) -> usize {
        SAID.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|l| *l == line)
            .count()
    }

    /// While the gate holds the add is not sent and its line is said
    /// once; off, it is sent, and only then. Mutations: the gate left out
    /// of `add_endpoint` -- the add is sent at once; the line not said
    /// -- the count fails; the line said at every look -- the count passes
    /// 1.
    #[test]
    fn a_held_add_is_not_sent_until_the_gate_is_off() {
        let gate = gate();
        gate.set(Mode::Hold, said);
        let held = Held {
            inner: Recording::new(),
            gate,
        };
        let rt = runtime();
        rt.block_on(async {
            let add = held.add_endpoint(String::new(), String::new(), vec![]);
            tokio::pin!(add);
            let waited = tokio::time::timeout(Duration::from_millis(300), &mut add).await;
            assert!(waited.is_err(), "the add was held");
            assert!(held.inner.calls().is_empty(), "and not sent");
            assert_eq!(times_said(HELD_LINE), 1, "the line said once");
            gate.set(Mode::Off, said);
            let _ = add.await;
        });
        assert_eq!(held.inner.calls(), ["add_endpoint"]);
    }

    /// A refusing gate answers the add `InvalidArgument` and sends
    /// nothing. Mutation: the refusal answering `BackendUnavailable` --
    /// the form's add would end unknown, not failed -- fails the error
    /// assert; the add sent beside the refusal -- the calls assert fails.
    #[test]
    fn a_refused_add_is_answered_invalid_and_not_sent() {
        let gate = gate();
        gate.set(Mode::Refuse, said);
        let held = Held {
            inner: Recording::new(),
            gate,
        };
        let answer = runtime().block_on(held.add_endpoint(String::new(), String::new(), vec![]));
        assert!(matches!(answer, Err(TransportError::InvalidArgument)));
        assert!(held.inner.calls().is_empty());
        assert_eq!(times_said(REFUSED_LINE), 1);
    }

    #[test]
    fn a_hooks_number_names_its_mode() {
        for mode in [Mode::Off, Mode::Hold, Mode::Refuse] {
            assert_eq!(Mode::from_code(i32::from(mode.code())), mode);
        }
        assert_eq!(Mode::from_code(7), Mode::Off);
        assert_eq!(Mode::from_code(-1), Mode::Off);
    }
}
