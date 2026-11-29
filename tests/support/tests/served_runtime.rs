// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `e2e::served`'s own tests: each thing plan §30 gate (b)'s desktop
//! cases take from it, reached the way those cases reach it -- the
//! home's sockets through `Home::binding()`, the runtime's side through
//! the helper -- each with its control beside it.

#![cfg(all(unix, feature = "served-runtime"))]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, DataSessionBinding as _,
    DataSessionPort as _,
};
use interweave_test_support::e2e::served::{
    OverlayFault, ServedRuntime, example_human_advertised, reset_advertise,
};
use interweave_test_support::e2e::{Home, PATIENCE, free_port, human, lease_request, stranger};
use interweave_transport_api::{TransportError, TransportRuntime as _};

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
