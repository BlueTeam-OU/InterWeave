// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `e2e::served`'s own tests: each thing plan §30 gate (b)'s desktop
//! cases take from it, reached the way those cases reach it -- the
//! home's sockets through `Home::binding()`, the runtime's side through
//! the helper -- each with its control beside it.

#![cfg(all(unix, feature = "served-runtime"))]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use interweave_ipc_client::IpcSession;
use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, DataCapability, DataSessionBinding as _,
    DataSessionPort as _, EndpointAddChange, SessionRequest, TrustChange,
};
use interweave_profile_config::endpoint_key;
use interweave_test_support::e2e::served::{
    OverlayFault, ServedRuntime, TrustedQuerier, example_human_advertised, reset_advertise,
};
use interweave_test_support::e2e::{
    Home, PATIENCE, example, free_port, human, lease_request, stranger,
};
use interweave_transport_api::{EndpointId, TransportError, TransportRuntime as _};

/// A home whose desktop profile authors `human` advertised, with its key,
/// listening on loopback.
fn home() -> Home {
    let home = Home::new("human-desktop");
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&example_human_advertised(&stranger(), &listen));
    home.write_key();
    home
}

/// `admin.endpoints.set_advertise {human, advertise}` over the home's
/// admin socket.
async fn set_advertise_over_ipc(home: &Home, advertise: bool) -> Result<(), TransportError> {
    let port = home
        .binding()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("an admin connection");
    port.set_endpoint_advertise(human(), advertise).await
}

/// The runtime-side lease read, bounded: a read that waited on the held
/// driver would fail here rather than hang the case.
async fn read_bounded(served: &ServedRuntime) -> bool {
    tokio::time::timeout(Duration::from_secs(5), served.try_lease_held(&human()))
        .await
        .expect("the lease read answers during the hold")
        .expect("the list")
}

/// The failed publish reaches the admin socket as an error, and the value
/// in force stays the authored one; the CONTROL is the same call, the
/// failure spent, answered `Ok` and in force. Mutation: `fail_publishes`
/// not forwarded to the runtime makes the first call `Ok`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_publish_answers_set_advertise_with_an_error_over_the_admin_socket() {
    let home = home();
    let served = ServedRuntime::start(&home).await;
    assert!(served.advertised(&human()).await, "authored advertised");

    served.fail_publishes(1).await;
    let failed = set_advertise_over_ipc(&home, false).await;
    assert!(
        failed.is_err(),
        "the failed publish is answered: {failed:?}"
    );
    assert!(
        served.advertised(&human()).await,
        "restored after the failure"
    );

    set_advertise_over_ipc(&home, false)
        .await
        .expect("the control: the same call, no failure queued");
    assert!(!served.advertised(&human()).await, "in force");
    served.stop().await;
}

/// A held publish holds the admin socket's answer until released, and
/// the lease read on the runtime's side answers WHILE it is held -- the
/// read a "no lease yet" case makes. The CONTROL for that read is a lease
/// taken over the data socket during the same hold: the read then says
/// `true`, so `false` is a reading, not a read that cannot see a lease.
/// Mutation: `lease_held` asked through the composition's driver times
/// out here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_held_publish_holds_the_answer_and_the_lease_is_read_during_it() {
    let home = home();
    let served = ServedRuntime::start(&home).await;
    let mut hold = served.hold_next_endpoint_publish().await;
    let answer = tokio::spawn({
        let binding = home.binding();
        async move {
            let port = binding
                .admin([AdminCapability::Endpoints].into())
                .await
                .expect("an admin connection");
            port.set_endpoint_advertise(human(), false).await
        }
    });
    tokio::time::timeout(PATIENCE, hold.reached())
        .await
        .expect("the set reached its publish")
        .expect("the hold is taken");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!answer.is_finished(), "the answer waits for the release");

    assert!(!read_bounded(&served).await, "no lease during the hold");
    let session = home
        .binding()
        .open(lease_request())
        .await
        .expect("a lease taken over the data socket during the hold");
    assert!(
        read_bounded(&served).await,
        "the control: the taken lease is read"
    );
    session.close().await.expect("closes");
    assert!(!answer.is_finished(), "still held");

    hold.release();
    tokio::time::timeout(PATIENCE, answer)
        .await
        .expect("answered once released")
        .expect("the task")
        .expect("the held set is answered Ok");
    assert!(!served.advertised(&human()).await);
    served.stop().await;
}

/// `lease_held` follows a lease over the data socket: `false`, `true`
/// while a session holds it, `false` once it is closed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_lease_read_follows_a_lease_over_the_data_socket() {
    let home = home();
    let served = ServedRuntime::start(&home).await;
    assert!(!served.lease_held(&human()).await);
    let session = home.binding().open(lease_request()).await.expect("a lease");
    assert!(served.lease_held(&human()).await);
    session.close().await.expect("closes");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while served.lease_held(&human()).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the lease is released"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    served.stop().await;
}

/// Stopped and served again on the same home, the runtime keeps what the
/// overlay holds and the same peer; `reset_advertise` between a stop and
/// a start drops the delta, and the next start composes the authored
/// value. The CONTROL for the reset is the restart before it, which kept
/// the set.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_on_the_same_home_keeps_the_overlay_until_it_is_reset() {
    let home = home();
    let served = ServedRuntime::start(&home).await;
    let peer = served.runtime().local_identity();
    set_advertise_over_ipc(&home, false).await.expect("set");
    served.stop().await;

    let served = ServedRuntime::start(&home).await;
    assert_eq!(served.runtime().local_identity(), peer, "the same key");
    assert!(
        !served.advertised(&human()).await,
        "the restart kept the set"
    );
    // Served again, so the sockets answer: a client reconnects as to a
    // restarted daemon.
    set_advertise_over_ipc(&home, false)
        .await
        .expect("answers after the restart");
    served.stop().await;

    reset_advertise(&home, &human());
    let served = ServedRuntime::start(&home).await;
    assert!(
        served.advertised(&human()).await,
        "the authored value again"
    );
    served.stop().await;
}

/// The profile's lock is held while served, as the daemon holds it: the
/// overlay reset, which takes it, refuses then and works once stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_profile_is_locked_while_served() {
    let home = home();
    let served = ServedRuntime::start(&home).await;
    let refused = std::panic::catch_unwind(|| reset_advertise(&home, &human()));
    assert!(refused.is_err(), "refused while served");
    served.stop().await;
    reset_advertise(&home, &human());
}

/// A failed overlay write, either fault, reaches the admin socket as
/// `Internal`, the value in force stays the authored one, and the lease
/// read on the runtime's side still answers; the CONTROL is the same
/// call, no fault queued, answered `Ok` and in force. Mutation:
/// `fail_overlay_writes` not forwarded to the runtime makes the first
/// call `Ok`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_overlay_write_answers_set_advertise_over_the_admin_socket() {
    for fault in [OverlayFault::BeforeRename, OverlayFault::AfterRename] {
        let home = home();
        let served = ServedRuntime::start(&home).await;
        assert!(served.advertised(&human()).await, "authored advertised");

        served.fail_overlay_writes(vec![fault]).await;
        let failed = set_advertise_over_ipc(&home, false).await;
        assert_eq!(
            failed,
            Err(TransportError::Internal),
            "{fault:?}: the failed write is answered Internal"
        );
        assert!(served.advertised(&human()).await, "{fault:?}: not in force");
        assert!(
            !read_bounded(&served).await,
            "{fault:?}: the lease read answers"
        );

        set_advertise_over_ipc(&home, false)
            .await
            .expect("the control: the same call, no fault queued");
        assert!(!served.advertised(&human()).await, "{fault:?}: in force");
        served.stop().await;
    }
}

/// A home serving the shipped desktop example with `trusted` its one
/// allowed peer, `human` authored advertised or (the example's own value)
/// not, with its key, listening on loopback.
fn home_trusting(trusted: &TrustedQuerier, human_advertised: bool) -> Home {
    let home = Home::new("human-desktop");
    let listen = format!(
        "/ip4/127.0.0.1/tcp/{}",
        free_port(std::net::Ipv4Addr::LOCALHOST)
    );
    home.write_config(&if human_advertised {
        example_human_advertised(trusted.peer(), &listen)
    } else {
        example("human-desktop.yaml", trusted.peer(), &listen, None)
    });
    home.write_key();
    home
}

/// The example's `claude` endpoint, authored advertised. The directory
/// lists an advertised endpoint only while it is leased (the registry's
/// `an_unleased_advertised_endpoint_is_not_listed`), so each case leases
/// it ([`lease_claude`])
/// and a trusted peer's answer that lists `claude` and no identity is a
/// directory read, not an empty one.
fn claude() -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id("claude")
}

/// A key minted into the home's `endpoint-keys/` and added over the
/// admin socket under `alias`, for the human client, then `trusted`
/// written into its own set (`admin.trust.set {endpoint, peer}`). An
/// added endpoint's own sets start EMPTY and admit nobody (the
/// composition's `an_added_endpoint_admits_nobody_until_its_set_names_a_peer`),
/// and the directory lists an endpoint only to a peer its inbound set
/// admits (the registry's
/// `an_endpoint_whose_policy_excludes_the_querier_is_not_listed`):
/// without the write, the added endpoint is listed to no peer whatever
/// its `advertise`, and a negative on it would hold for that reason
/// alone. Each case that asserts it unlisted lists it once advertised.
async fn add_over_ipc(home: &Home, alias: &str, trusted: &TrustedQuerier) -> EndpointId {
    let id = endpoint_key::mint_filesystem(&home.paths).expect("a key minted");
    let port = home
        .binding()
        .admin([AdminCapability::Endpoints, AdminCapability::Trust].into())
        .await
        .expect("an admin connection");
    assert_eq!(
        port.add_endpoint(
            endpoint_key::key_file_name(&id),
            alias.to_owned(),
            vec!["human-client".to_owned()],
        )
        .await,
        Ok(EndpointAddChange::Added(id.clone()))
    );
    assert_eq!(
        port.set_endpoint_trust(id.clone(), trusted.peer().clone(), true)
            .await,
        Ok(TrustChange::Set),
        "the querier written into the added endpoint's own set"
    );
    id
}

/// `admin.endpoints.set_advertise {endpoint, advertise}` over the home's
/// admin socket, expected answered.
async fn advertise_over_ipc(home: &Home, endpoint: &EndpointId, advertise: bool) {
    let port = home
        .binding()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("an admin connection");
    port.set_endpoint_advertise(endpoint.clone(), advertise)
        .await
        .expect("set_advertise answered");
}

/// A lease on `endpoint` over the home's data socket, as the human
/// client takes it, read leased on the runtime's side.
async fn lease_over_ipc(home: &Home, served: &ServedRuntime, endpoint: &EndpointId) -> IpcSession {
    lease_as(home, served, endpoint, "human-client").await
}

/// The `claude` endpoint leased over the home's data socket by the client
/// kind the example allows it, `claude-channel`.
async fn lease_claude(home: &Home, served: &ServedRuntime) -> IpcSession {
    lease_as(home, served, &claude(), "claude-channel").await
}

/// A lease on `endpoint` over the home's data socket as `kind`, read
/// leased on the runtime's side.
async fn lease_as(
    home: &Home,
    served: &ServedRuntime,
    endpoint: &EndpointId,
    kind: &str,
) -> IpcSession {
    let session = home
        .binding()
        .open(
            SessionRequest::new(
                kind,
                Some(endpoint.clone()),
                [DataCapability::Events, DataCapability::Commands],
            )
            .expect("a request"),
        )
        .await
        .expect("a lease");
    assert!(
        served.lease_held(endpoint).await,
        "{} leased",
        endpoint.as_str()
    );
    session
}

/// Plan §30 gate (b) over real sockets: `human`, authored unadvertised,
/// and an endpoint ADDED over the admin socket (its own set admitting the
/// querier), both leased, are listed to a trusted peer by neither -- its
/// answer is `claude` alone, the one
/// the example authors advertised, leased, so it is a directory read and
/// not an empty answer. The CONTROL, in the same home: the added endpoint
/// advertised over the admin socket is then listed to the same peer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trusted_peer_is_listed_no_unadvertised_identity_while_leased() {
    let mut querier = TrustedQuerier::new();
    let home = home_trusting(&querier, false);
    let served = ServedRuntime::start(&home).await;
    let channel = lease_claude(&home, &served).await;
    let first = lease_over_ipc(&home, &served, &human()).await;
    let added = add_over_ipc(&home, "second", &querier).await;
    let second = lease_over_ipc(&home, &served, &added).await;

    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "neither identity is listed to a trusted peer"
    );

    advertise_over_ipc(&home, &added, true).await;
    let listed = querier.list(&served).await.expect("answered");
    assert!(
        listed.contains(&added),
        "the control: advertised, listed: {listed:?}"
    );
    assert!(!listed.contains(&human()), "{listed:?}");

    for session in [channel, first, second] {
        session.close().await.expect("closes");
    }
    served.stop().await;
}

/// The CONTROL for the negatives, in a home of its own: `human` authored
/// advertised and leased is listed to the same kind of trusted peer, so a
/// querier that lists no identity is not one that cannot see `human`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trusted_peer_is_listed_human_once_advertised() {
    let mut querier = TrustedQuerier::new();
    let home = home_trusting(&querier, true);
    let served = ServedRuntime::start(&home).await;
    let channel = lease_claude(&home, &served).await;
    let session = lease_over_ipc(&home, &served, &human()).await;

    let listed = querier.list(&served).await.expect("answered");
    assert!(listed.contains(&human()), "advertised, listed: {listed:?}");
    assert!(listed.contains(&claude()), "{listed:?}");

    for session in [channel, session] {
        session.close().await.expect("closes");
    }
    served.stop().await;
}

/// Both `human` and the added endpoint leased, then a stop and a start
/// on the same home -- the restart the client re-leases across -- and
/// both leased again: neither is listed before or after; the CONTROLS
/// after the same restart are each advertised over the admin socket in
/// turn, then listed -- the added one's showing its own set still
/// admits the querier, so `advertise` is what kept it unlisted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trusted_peer_is_listed_no_identity_after_a_restart() {
    let mut querier = TrustedQuerier::new();
    let home = home_trusting(&querier, false);
    let served = ServedRuntime::start(&home).await;
    let channel = lease_claude(&home, &served).await;
    let added = add_over_ipc(&home, "second", &querier).await;
    let first = lease_over_ipc(&home, &served, &human()).await;
    let second = lease_over_ipc(&home, &served, &added).await;
    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "before the restart, neither identity is listed"
    );
    for session in [channel, first, second] {
        session.close().await.expect("closes");
    }
    served.stop().await;

    let served = ServedRuntime::start(&home).await;
    let channel = lease_claude(&home, &served).await;
    let first = lease_over_ipc(&home, &served, &human()).await;
    let second = lease_over_ipc(&home, &served, &added).await;
    assert_eq!(
        querier.list(&served).await,
        Ok(vec![claude()]),
        "after the restart, neither identity is listed"
    );

    advertise_over_ipc(&home, &human(), true).await;
    let listed = querier.list(&served).await.expect("answered");
    assert!(listed.contains(&human()), "the control: {listed:?}");
    assert!(!listed.contains(&added), "{listed:?}");

    advertise_over_ipc(&home, &added, true).await;
    let listed = querier.list(&served).await.expect("answered");
    assert!(
        listed.contains(&added),
        "the added one's control: its own set still admits the querier: {listed:?}"
    );

    for session in [channel, first, second] {
        session.close().await.expect("closes");
    }
    served.stop().await;
}

/// A refusal is an error, never an empty list: a querier the home does
/// NOT allow (the home trusts another) gets `Err` from `list`, whichever
/// side ends the exchange -- the home closes a connection from a peer it
/// does not allow, so the error is not asserted to be the directory's
/// own refusal. The CONTROL is
/// the trusted querier on the same home, answered `Ok` with `claude`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_untrusted_querier_is_answered_an_error_not_an_empty_list() {
    let mut trusted = TrustedQuerier::new();
    let mut untrusted = TrustedQuerier::new();
    let home = home_trusting(&trusted, false);
    let served = ServedRuntime::start(&home).await;
    let channel = lease_claude(&home, &served).await;

    let refused = untrusted.list(&served).await;
    assert!(refused.is_err(), "not trusted, refused: {refused:?}");
    assert_eq!(
        trusted.list(&served).await,
        Ok(vec![claude()]),
        "the control"
    );
    channel.close().await.expect("closes");
    served.stop().await;
}
