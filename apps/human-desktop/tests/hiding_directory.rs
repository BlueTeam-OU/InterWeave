// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Plan §30 exit gate (b)'s "a trusted peer's directory query lists no
//! identity", with the desktop's own session code doing the leasing and
//! the adding: a peer the home trusts asks the home's directory
//! (`/interweave/endpoints/2.0.0`) over a real connection, and is
//! answered neither the desktop's first identity nor one it added, while
//! the desktop holds a lease on each -- at the first lease, and at the
//! re-lease after a restart of the runtime on the same home.
//!
//! The desktop is composed as `window.rs` composes it -- the profile
//! resolved by `startup::resolve`, the store opened by
//! `startup::open_store`, the roster built by `ipc::facade_over_ipc` on
//! the IPC binding, run on the real facade thread -- and the second
//! identity is made by its own Add flow (`AddAct::Opened`, then
//! `AddAct::Create` once Create is offered). The runtime is the home's
//! profile served in this process (`interweave_test_support::e2e::served`)
//! behind the daemon's IPC server on the home's two sockets; leases and
//! the value of `advertise` in force are read on the runtime's side
//! (`ServedRuntime::try_lease_held`, `ServedRuntime::advertised`), not
//! from what the window is told. The querier is
//! `interweave_test_support::e2e::served::TrustedQuerier`: a second
//! composed runtime, fresh at each ask, so no answer comes from a cache.
//!
//! What each negative rests on, so that it proves what it says:
//!
//! - The directory lists an endpoint only while it is advertised, LEASED
//!   and admitted by its inbound set (`EndpointRegistry::advertised_for`;
//!   the registry's `a_leased_unadvertised_endpoint_is_not_listed`,
//!   `an_unleased_advertised_endpoint_is_not_listed` and
//!   `an_endpoint_whose_policy_excludes_the_querier_is_not_listed`). So `claude`, authored
//!   advertised, is leased over the data socket as `claude-channel` in
//!   every case: an answer `[claude]` is a directory read, not an empty
//!   one. And both identities are leased by the desktop whenever a
//!   negative is asserted, read on the runtime's side before and after
//!   each query, so neither is excluded by its lease.
//! - `human` is authored ADVERTISED here (`example_human_advertised`): it
//!   is the desktop's assertion made before every lease (ADR-0061
//!   decision 5) that unlists it. The daemon-side gate
//!   (`tests/support/tests/served_runtime.rs`) authors it unadvertised,
//!   where its negative holds with no client involved.
//! - An added endpoint's own inbound set starts EMPTY, so the test writes
//!   the querier into it (`admin.trust.set`): its negative is then not
//!   trust's. But an added endpoint is also UNADVERTISED from its add
//!   (`EndpointOverlay::add` writes the entry `advertise: false`), before
//!   the desktop asserts anything on it: the added identity's negative is
//!   the daemon's default as much as the desktop's assertion, and the
//!   mutation that removes the assertion leaves it standing at the
//!   first lease. What that negative proves is that the desktop's Add
//!   flow leaves the identity it made unlisted while leased. Across the
//!   restart the added identity is advertised before the stop, so the
//!   restart composes it advertised (read on the restarted runtime) and
//!   its negative after the restart rests on the desktop's re-assertion.
//!
//! The CONTROLS, in the same home after each negative: the added identity
//! advertised over the admin socket is listed (its set admits the
//! querier), then `human` advertised is listed -- so the querier is one
//! that sees each when it is advertised.
//!
//! What this does NOT prove: a window, a screen reader, the daemon
//! program's own start and stop around the runtime, or any route but
//! loopback (both ends listen on 127.0.0.1; the querier's route to the
//! home is its own profile's static entry).
//!
//! Every key here is TEST-ONLY (generated into a temporary home, or
//! minted by the desktop's Add flow into it).

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use interweave_human_app_core::{AddAct, AddTold, Update};
use interweave_human_desktop::daemon;
use interweave_human_desktop::facade_thread::{FacadeThread, FromFacade};
use interweave_human_desktop::ipc::facade_over_ipc;
use interweave_human_desktop::startup::{Launch, Opened, open_store, resolve};
use interweave_human_transport_client::{AddOutcome, ClientEvent, SessionState};
use interweave_ipc_client::IpcSession;
use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, DataCapability, DataSessionBinding as _,
    DataSessionPort as _, SessionRequest, TrustChange,
};
use interweave_test_support::e2e::served::{
    ServedRuntime, TrustedQuerier, example_human_advertised, reset_advertise,
};
use interweave_test_support::e2e::{Home, PATIENCE, free_port, human};
use interweave_transport_api::EndpointId;

/// The profile every case serves and the desktop opens.
const PROFILE: &str = "human-desktop";

/// How often a wait looks again.
const LOOK: Duration = Duration::from_millis(20);

/// A home whose desktop profile allowlists `querier` and authors `human`
/// advertised, with its key, listening on loopback: the desktop's
/// `set_advertise(human, false)` is then a change the runtime writes, and
/// what keeps `human` out of the directory.
fn home_trusting(querier: &TrustedQuerier) -> Home {
    let home = Home::new(PROFILE);
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example_human_advertised(querier.peer(), &listen));
    home.write_key();
    home
}

/// The example's `claude` endpoint, authored advertised: leased, it is
/// what makes an answer that lists no identity a directory read.
fn claude() -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id("claude")
}

async fn serve(home: &Home) -> ServedRuntime {
    tokio::time::timeout(PATIENCE, ServedRuntime::start(home))
        .await
        .expect("the runtime is served in time")
}

async fn stop(served: ServedRuntime) {
    tokio::time::timeout(PATIENCE, served.stop())
        .await
        .expect("the runtime stops in time");
}

/// Whether `endpoint` is leased, read on the runtime's side.
async fn leased(served: &ServedRuntime, endpoint: &EndpointId) -> bool {
    tokio::time::timeout(Duration::from_secs(5), served.try_lease_held(endpoint))
        .await
        .expect("the runtime's lease read answers")
        .expect("the runtime lists its endpoints")
}

/// `claude` leased over the home's data socket by the client kind the
/// example allows it, `claude-channel`, read leased on the runtime's side.
async fn lease_claude(home: &Home, served: &ServedRuntime) -> IpcSession {
    let session = tokio::time::timeout(
        PATIENCE,
        home.binding().open(
            SessionRequest::new(
                "claude-channel",
                Some(claude()),
                [DataCapability::Events, DataCapability::Commands],
            )
            .expect("a request"),
        ),
    )
    .await
    .expect("the claude lease answers in time")
    .expect("a lease on claude");
    assert!(leased(served, &claude()).await, "claude leased");
    session
}

async fn close_claude(session: IpcSession) {
    tokio::time::timeout(PATIENCE, session.close())
        .await
        .expect("the claude session closes in time")
        .expect("the claude session closes");
}

/// `admin.trust.set {endpoint, querier}` over the home's admin socket:
/// the querier written into the added endpoint's own inbound set, which
/// starts empty, so the added identity's negative is not trust's.
async fn trust_querier(home: &Home, endpoint: &EndpointId, querier: &TrustedQuerier) {
    let port = tokio::time::timeout(
        PATIENCE,
        home.binding()
            .admin([AdminCapability::Endpoints, AdminCapability::Trust].into()),
    )
    .await
    .expect("the admin connection answers in time")
    .expect("an admin connection");
    assert_eq!(
        tokio::time::timeout(
            PATIENCE,
            port.set_endpoint_trust(endpoint.clone(), querier.peer().clone(), true)
        )
        .await
        .expect("admin.trust.set answers in time"),
        Ok(TrustChange::Set),
        "the querier written into the added endpoint's own set"
    );
}

/// `admin.endpoints.set_advertise {endpoint, true}` over the home's admin
/// socket, expected answered.
async fn advertise(home: &Home, endpoint: &EndpointId) {
    let port = tokio::time::timeout(
        PATIENCE,
        home.binding().admin([AdminCapability::Endpoints].into()),
    )
    .await
    .expect("the admin connection answers in time")
    .expect("an admin connection");
    tokio::time::timeout(
        PATIENCE,
        port.set_endpoint_advertise(endpoint.clone(), true),
    )
    .await
    .expect("set_advertise answers in time")
    .expect("set_advertise answered");
}

/// The desktop's session code as `window.rs` starts it, and what it told
/// the window: each identity's session state and the add form's tellings.
struct Desktop {
    thread: Option<FacadeThread>,
    /// Each identity's session state, as last told.
    sessions: BTreeMap<EndpointId, SessionState>,
    /// What the add form was told, in order.
    added: Vec<AddTold>,
}

impl Desktop {
    fn start(home: &Home) -> Self {
        let launch = Launch {
            profile: PROFILE.to_owned(),
            store_max_pages: None,
        };
        let profile = resolve(&launch, &home.roots).expect("the desktop resolves the profile");
        assert_eq!(profile.endpoints.first(), Some(&human()), "human leads");
        let Opened::Ready(store) = open_store(&profile, launch.store_options()) else {
            panic!("the store opens");
        };
        let paths = profile.paths.clone();
        let thread = FacadeThread::spawn(
            facade_over_ipc(&profile, store),
            move || daemon::present(&paths),
            Arc::new(|| {}),
            |_| {},
        )
        .expect("the facade thread");
        Self {
            thread: Some(thread),
            sessions: BTreeMap::new(),
            added: Vec::new(),
        }
    }

    /// Take what the window was told.
    fn pump(&mut self) {
        let thread = self.thread.as_ref().expect("running");
        for message in thread.take() {
            match message {
                FromFacade::Update(identity, update) => {
                    if let Update::Client(ClientEvent::Session(state)) = *update {
                        self.sessions.insert(identity, state);
                    }
                }
                FromFacade::Add(told) => self.added.push(told),
                FromFacade::FacadeFailed(fault) => panic!("the facade failed: {fault:?}"),
                _ => {}
            }
        }
    }

    /// Whether `endpoint`'s session was last told ready, leasing it.
    fn ready(&self, endpoint: &EndpointId) -> bool {
        self.sessions.get(endpoint)
            == Some(&SessionState::Ready {
                endpoint: Some(endpoint.clone()),
            })
    }

    /// What the person did with the add form, carried to the roster.
    fn add(&self, act: AddAct) {
        assert!(
            self.thread.as_ref().expect("running").add(act),
            "the facade thread takes the add act"
        );
    }

    fn told(&self) -> String {
        format!("sessions {:?}, add told {:?}", self.sessions, self.added)
    }

    async fn close(mut self) {
        let thread = self.thread.take().expect("running");
        let closed = tokio::task::spawn_blocking(move || thread.close(Duration::from_secs(30)))
            .await
            .expect("the close");
        assert!(closed, "the facade thread closes");
    }
}

impl Drop for Desktop {
    // A case that fails mid-way still closes the facade's session.
    fn drop(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.close(Duration::from_secs(10));
        }
    }
}

/// Until the desktop is ready on each of `endpoints` and the runtime
/// holds a lease on each. What `advertise` is in force is deliberately not
/// asserted here: the trusted peer's directory answer is the assertion,
/// so a lease taken advertised fails on what the peer is listed.
async fn leased_by_desktop(
    desktop: &mut Desktop,
    served: &ServedRuntime,
    endpoints: &[EndpointId],
) {
    let wait = common::Wait::on(format!("the desktop's leases on {endpoints:?}"));
    loop {
        desktop.pump();
        let mut all = true;
        for endpoint in endpoints {
            if !(desktop.ready(endpoint) && leased(served, endpoint).await) {
                all = false;
                break;
            }
        }
        if all {
            break;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
}

/// An identity made by the desktop's own Add flow: the form opened, Create
/// waited for until offered (the first identity's trust seed answered in
/// this run), then Create. Its `EndpointId` is the one the told `Created`
/// outcome carries, and the roster then tells it held.
async fn add_through_the_desktop(desktop: &mut Desktop) -> EndpointId {
    desktop.add(AddAct::Opened);
    let wait = common::Wait::on("Create offered");
    loop {
        desktop.pump();
        if desktop.added.contains(&AddTold::Offered) {
            break;
        }
        assert!(
            !desktop.added.contains(&AddTold::NoSeed),
            "the form's seed ask ended unanswered: {}",
            desktop.told()
        );
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
    desktop.add(AddAct::Create {
        name: "Second".to_owned(),
        surname: None,
        photo: None,
    });
    let wait = common::Wait::on("Create ended");
    let created = loop {
        desktop.pump();
        if let Some(outcome) = desktop.added.iter().find_map(|t| match t {
            AddTold::Ended { outcome, .. } => Some(outcome.clone()),
            _ => None,
        }) {
            match outcome {
                AddOutcome::Created { endpoint, .. } => break endpoint,
                other => panic!("Create ended {other:?}: {}", desktop.told()),
            }
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    };
    let wait = common::Wait::on("the created identity told held");
    loop {
        desktop.pump();
        if desktop.added.contains(&AddTold::Held(created.clone())) {
            break;
        }
        wait.check_showing(|| desktop.told());
        tokio::time::sleep(LOOK).await;
    }
    assert_ne!(created, human(), "a second identity");
    created
}

/// Both desktop identities still leased on the runtime's side after a
/// directory query, so the `[claude]` it answered was not read in a gap
/// between leases.
async fn still_leased(served: &ServedRuntime, added: &EndpointId, when: &str) {
    for endpoint in [human(), added.clone()] {
        assert!(
            leased(served, &endpoint).await,
            "{when}: {} still leased after the query",
            endpoint.as_str()
        );
    }
}

/// The controls, in the home just asserted to list no identity: the
/// added identity advertised is listed (its own set admits the querier,
/// so trust did not hide it), then `human` advertised is listed too.
async fn controls(
    home: &Home,
    served: &ServedRuntime,
    querier: &mut TrustedQuerier,
    added: &EndpointId,
    when: &str,
) {
    advertise(home, added).await;
    let listed = querier.list(served).await.expect("answered");
    assert!(
        listed.contains(added),
        "{when}, the control: the added identity advertised is listed: {listed:?}"
    );
    assert!(!listed.contains(&human()), "{when}: {listed:?}");

    advertise(home, &human()).await;
    let listed = querier.list(served).await.expect("answered");
    assert!(
        listed.contains(&human()),
        "{when}, the control: human advertised is listed: {listed:?}"
    );
}

/// At the first lease: `human`, authored advertised, and an identity the
/// desktop's own Add flow made (its own set admitting the querier), both
/// leased by the desktop, are listed to a trusted peer by neither -- its
/// answer is `[claude]`. The CONTROLS in the same home: the added one
/// advertised over the admin socket is listed, then `human`. Mutation:
/// the assertion removed from `tick_session` (the lease taken at once)
/// lists `human`, authored advertised; the added identity's negative
/// stands under it, its add having written it unadvertised.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trusted_peer_is_listed_neither_desktop_identity_at_the_first_lease() {
    let mut querier = TrustedQuerier::new();
    let home = home_trusting(&querier);
    let served = serve(&home).await;
    let channel = lease_claude(&home, &served).await;
    let mut desktop = Desktop::start(&home);
    leased_by_desktop(&mut desktop, &served, &[human()]).await;

    let added = add_through_the_desktop(&mut desktop).await;
    trust_querier(&home, &added, &querier).await;
    leased_by_desktop(&mut desktop, &served, &[human(), added.clone()]).await;
    assert!(leased(&served, &claude()).await, "claude still leased");

    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "at the first lease, neither desktop identity is listed to a trusted peer"
    );
    still_leased(&served, &added, "at the first lease").await;

    controls(&home, &served, &mut querier, &added, "at the first lease").await;

    desktop.close().await;
    close_claude(channel).await;
    stop(served).await;
}

/// [`a_trusted_peer_is_listed_neither_desktop_identity_at_the_first_lease`]
/// across a restart: the same start, `[claude]` asserted before it; then
/// the runtime stopped, `human`'s advertise delta dropped
/// (`reset_advertise`) so the restart composes the authored `true`, and
/// the runtime served again on the same home. The added identity is no
/// authored entry -- `reset_advertise` refuses it, an added entry carrying
/// its own `advertise` in the overlay rather than a delta -- so it is
/// advertised over the admin socket before the stop (and listed, which
/// shows its set admits the querier); the restart composes that kept
/// `true`, read on the restarted runtime. Once the desktop has re-leased
/// both, the answer is `[claude]` again -- each identity unlisted by the
/// desktop's re-assertion -- then the same CONTROLS. Mutation: as there,
/// which lists `human` at the first assertion, before the restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trusted_peer_is_listed_neither_desktop_identity_after_a_restart() {
    let mut querier = TrustedQuerier::new();
    let home = home_trusting(&querier);
    let served = serve(&home).await;
    let channel = lease_claude(&home, &served).await;
    let mut desktop = Desktop::start(&home);
    leased_by_desktop(&mut desktop, &served, &[human()]).await;
    let added = add_through_the_desktop(&mut desktop).await;
    trust_querier(&home, &added, &querier).await;
    leased_by_desktop(&mut desktop, &served, &[human(), added.clone()]).await;
    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "before the restart, neither desktop identity is listed"
    );
    still_leased(&served, &added, "before the restart").await;
    // The added identity advertised before the stop, and listed (below):
    // the overlay keeps `true`, the restarted runtime composes it (read
    // there), and the negative after the restart is the re-assertion's.
    advertise(&home, &added).await;
    let listed = querier.list(&served).await.expect("answered");
    assert!(
        listed.contains(&added),
        "before the restart, the added identity advertised is listed: {listed:?}"
    );

    close_claude(channel).await;
    stop(served).await;
    reset_advertise(&home, &human());
    let served = serve(&home).await;
    assert!(
        served.advertised(&human()).await,
        "the restart composed human's authored value: the delta was dropped"
    );
    assert!(
        served.advertised(&added).await,
        "the restart composed the added identity advertised, as the overlay kept it"
    );
    let channel = lease_claude(&home, &served).await;
    leased_by_desktop(&mut desktop, &served, &[human(), added.clone()]).await;
    assert!(leased(&served, &claude()).await, "claude still leased");

    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "after the restart, neither desktop identity is listed"
    );
    still_leased(&served, &added, "after the restart").await;

    controls(&home, &served, &mut querier, &added, "after the restart").await;

    desktop.close().await;
    close_claude(channel).await;
    stop(served).await;
}
