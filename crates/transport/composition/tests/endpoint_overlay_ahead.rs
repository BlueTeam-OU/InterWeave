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

use common::chmod;
use endpoint_common::{ep, on_disk, rows, set_enabled, start, state};
use interweave_local_client_api::EndpointAdminView;
use interweave_transport_composition::{ComposedRuntime, InProcessAdmin, InProcessSession};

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

/// A runtime whose overlay is left ahead with `agent` off while the
/// runtime still serves it, leased: the disable's write installed and
/// then failed its sync, so nothing was published, and its restore
/// failed before its rename. Each step of the setup is asserted -- the
/// control the two tests below start from.
async fn ahead_with_agent_leased() -> (
    tempfile::TempDir,
    std::path::PathBuf,
    ComposedRuntime,
    InProcessSession,
    InProcessAdmin,
) {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, DataCapability,
        DataSessionBinding as _, SessionRequest,
    };
    use interweave_transport_composition::OverlayFault::{AfterRename, BeforeRename};

    let (dir, path) = state();
    let runtime = start(Some(&path)).await.expect("composes");
    let session = runtime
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
    runtime
        .fail_overlay_writes(vec![AfterRename, BeforeRename])
        .await
        .expect("queued");
    assert_eq!(
        port.set_endpoint_enabled(ep("agent"), false).await,
        Err(TransportError::Internal)
    );
    let row = agent(&port).await;
    assert!(row.enabled, "not published: agent still enabled");
    assert!(row.lease.is_some(), "the lease is still held");
    assert!(!on_disk(&path)[0].1, "ahead: disabled on disk");
    (dir, path, runtime, session, port)
}

/// `agent`'s row in the runtime's list.
async fn agent(port: &InProcessAdmin) -> EndpointAdminView {
    use interweave_local_client_api::AdminPort as _;
    port.leases()
        .await
        .expect("the list")
        .into_iter()
        .find(|row| row.endpoint == ep("agent"))
        .expect("agent listed")
}

/// While the overlay is ahead a `set_enabled` is judged by the overlay
/// (LOCAL-IPC.md `set_enabled`): from the ahead state, the disable sent
/// again is a value the overlay holds, so it writes nothing -- answered
/// with the state directory read-only, where any write is `Internal` --
/// and is still published: the lease the runtime held is revoked and its
/// epoch answered. A set judged by the runtime's view would be a move,
/// written, and answered `Internal` here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disable_the_overlay_already_holds_is_published_and_revokes_the_lease() {
    use interweave_local_client_api::AdminPort as _;

    let (dir, path, runtime, _session, port) = ahead_with_agent_leased().await;
    let ahead = std::fs::read(&path).expect("read");

    chmod(dir.path(), 0o500);
    let again = port.set_endpoint_enabled(ep("agent"), false).await;
    chmod(dir.path(), 0o700);
    assert!(
        matches!(again, Ok(Some(_))),
        "nothing written, published: the held lease revoked, its epoch answered: {again:?}"
    );
    assert_eq!(std::fs::read(&path).expect("read"), ahead);
    let row = agent(&port).await;
    assert!(!row.enabled, "the runtime now agrees");
    assert!(row.lease.is_none(), "revoked");
    runtime.stop().await.expect("stops");
}

/// From the same ahead state, an enable -- the value the runtime's list
/// shows, which the overlay does not hold -- is a set that moves
/// something: with the state directory read-only it is answered
/// `Internal`, the write failing; writable, it is `ok`, the file holds
/// `agent` on again, and the lease is untouched.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_enable_the_list_shows_but_the_overlay_does_not_hold_is_written() {
    use interweave_local_client_api::AdminPort as _;

    let (dir, path, runtime, _session, port) = ahead_with_agent_leased().await;

    chmod(dir.path(), 0o500);
    let refused = port.set_endpoint_enabled(ep("agent"), true).await;
    chmod(dir.path(), 0o700);
    assert_eq!(refused, Err(TransportError::Internal), "a write was needed");
    assert!(!on_disk(&path)[0].1, "still ahead on disk");

    assert_eq!(port.set_endpoint_enabled(ep("agent"), true).await, Ok(None));
    assert!(on_disk(&path)[0].1, "written: agent on");
    let row = agent(&port).await;
    assert!(row.enabled);
    assert!(row.lease.is_some(), "the lease is untouched");
    runtime.stop().await.expect("stops");
}
