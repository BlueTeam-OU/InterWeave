// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! An endpoint set left ahead of the runtime, through the composition: a
//! binary of its own, because the ahead warning it logs names no runtime
//! and `endpoint_overlay.rs` counts that warning in the one log its
//! binary shares. Run beside that count, this test raised it during a
//! case that expects none (8 of 8 runs on a ten-core host, 2026-10-11),
//! the class `trust_overlay_ahead.rs` was split out for (#215 re-review
//! N1).

#![allow(clippy::expect_used, clippy::panic)]

use interweave_transport_api::TransportError;

mod common;
mod endpoint_common;

use endpoint_common::{ep, on_disk, rows, set_enabled, start, state};

/// A failed publish whose restore then fails before its rename leaves
/// the overlay AHEAD: answered `Internal`, never the publish's own
/// `BackendUnavailable`, since the set does take effect at the next
/// start -- the file says so and the runtime does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_publish_whose_restore_fails_is_left_ahead() {
    use interweave_transport_composition::OverlayFault::{BeforeRename, Clean};

    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    runtime.fail_publishes(1).await.expect("queued");
    // The set's own write is clean; the restore's meets the fault.
    runtime
        .fail_overlay_writes(vec![Clean, BeforeRename])
        .await
        .expect("queued");
    assert_eq!(
        set_enabled(&runtime, "agent", false).await,
        Err(TransportError::Internal)
    );
    assert!(
        rows(&runtime).await[0].1,
        "not published: agent still enabled"
    );
    assert!(!on_disk(&path)[0].1, "ahead: disabled on disk");
    runtime.stop().await.expect("stops");
}

/// While the overlay is ahead a `set_enabled` is judged by the overlay
/// (LOCAL-IPC.md `set_enabled`): a disable whose write installed and then
/// failed its sync, nothing published, and whose restore failed before
/// its rename leaves the overlay holding `agent` off while the runtime
/// still serves it with a live lease. The same disable sent again is a
/// value the overlay holds: nothing is written, it is still published,
/// and the lease is revoked with its epoch answered. The control is the
/// state between the two: the first answered `Internal`, `agent` enabled
/// and leased in the runtime's list.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disable_the_overlay_already_holds_is_published_and_revokes_the_lease() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, DataCapability,
        DataSessionBinding as _, SessionRequest,
    };
    use interweave_transport_composition::OverlayFault::{AfterRename, BeforeRename};

    let (_dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    let _session = runtime
        .sessions()
        .open(
            SessionRequest::new("human-client", Some(ep("agent")), [DataCapability::Events])
                .expect("in bounds"),
        )
        .await
        .expect("leases agent");
    let port = runtime
        .sessions()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port");
    let agent = || async {
        port.leases()
            .await
            .expect("the list")
            .into_iter()
            .find(|row| row.endpoint == ep("agent"))
            .expect("agent listed")
    };

    runtime
        .fail_overlay_writes(vec![AfterRename, BeforeRename])
        .await
        .expect("queued");
    assert_eq!(
        port.set_endpoint_enabled(ep("agent"), false).await,
        Err(TransportError::Internal)
    );
    let row = agent().await;
    assert!(row.enabled, "not published: agent still enabled");
    assert!(row.lease.is_some(), "the lease is still held");
    assert!(!on_disk(&path)[0].1, "ahead: disabled on disk");
    let ahead = std::fs::read(&path).expect("read");

    let again = port.set_endpoint_enabled(ep("agent"), false).await;
    assert!(
        matches!(again, Ok(Some(_))),
        "published: the held lease revoked, its epoch answered: {again:?}"
    );
    assert_eq!(
        std::fs::read(&path).expect("read"),
        ahead,
        "nothing written"
    );
    let row = agent().await;
    assert!(!row.enabled, "the runtime now agrees");
    assert!(row.lease.is_none(), "revoked");
    runtime.stop().await.expect("stops");
}
